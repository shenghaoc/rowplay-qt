# SPDX-License-Identifier: GPL-3.0-or-later
"""PNG in and out with zlib and numpy only (no PIL on this machine), plus the
exploration's contact sheets and pixel statistics.

Run inside Blender (headless), whose image loader decodes the PNGs and
whose Python carries numpy:

    B="/c/Program Files/Blender Foundation/Blender 5.3/blender.exe"
    "$B" -b --factory-startup --python-exit-code 1 -P explore/venue/tools/img.py --         sheet OUT.png --cols 3 --scale 0.5 A.png B.png ...
    ... -- diff A.png B.png
    ... -- crop IN.png OUT.png x y w h [--scale 2]
    ... -- stats IN.png x y w h
"""

import json
import struct
import sys
import zlib

import numpy as np


def read_png(path):
    try:
        import bpy
    except ImportError:
        return read_png_python(path)
    image = bpy.data.images.load(str(path), check_existing=False)
    width, height = image.size
    buffer = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(buffer)
    bpy.data.images.remove(image)
    img = np.rint(buffer.reshape(height, width, 4) * 255).astype(np.uint8)
    return img[::-1]


def read_png_python(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", path
    pos, idat, header = 8, [], None
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        chunk = data[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", chunk)
        elif kind == b"IDAT":
            idat.append(chunk)
        elif kind == b"IEND":
            break
        pos += 12 + length
    width, height, depth, colour, _, _, interlace = header
    assert depth == 8 and interlace == 0, (path, depth, interlace)
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[colour]
    raw = np.frombuffer(zlib.decompress(b"".join(idat)), dtype=np.uint8)
    stride = width * channels
    raw = raw.reshape(height, stride + 1)
    out = np.zeros((height, stride), dtype=np.int32)
    prev = np.zeros(stride, dtype=np.int32)
    for y in range(height):
        f, line = raw[y, 0], raw[y, 1:].astype(np.int32)
        if f == 0:
            cur = line
        elif f == 1:
            cur = line.copy()
            for x in range(channels, stride, channels):
                cur[x:x + channels] = (cur[x:x + channels] + cur[x - channels:x]) & 255
            # vectorised alternative is cumulative per channel:
        elif f == 2:
            cur = (line + prev) & 255
        elif f == 3:
            cur = line.copy()
            for x in range(stride):
                left = cur[x - channels] if x >= channels else 0
                cur[x] = (cur[x] + ((left + prev[x]) >> 1)) & 255
        elif f == 4:
            cur = line.copy()
            for x in range(stride):
                a = cur[x - channels] if x >= channels else 0
                b = prev[x]
                c = prev[x - channels] if x >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                cur[x] = (cur[x] + pred) & 255
        else:
            raise ValueError(f"filter {f}")
        out[y] = cur
        prev = cur
    img = out.reshape(height, width, channels).astype(np.uint8)
    if channels == 1:
        img = np.repeat(img, 3, axis=2)
    elif channels == 2:
        img = np.concatenate([np.repeat(img[..., :1], 3, axis=2), img[..., 1:]], axis=2)
    return img


def write_png(path, img):
    img = np.ascontiguousarray(img.astype(np.uint8))
    height, width, channels = img.shape
    colour = {3: 2, 4: 6}[channels]
    raw = np.zeros((height, width * channels + 1), dtype=np.uint8)
    raw[:, 1:] = img.reshape(height, -1)

    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, colour, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw.tobytes(), 6)) + chunk(b"IEND", b"")
    open(path, "wb").write(png)


def rgb(img):
    """Composite over black when alpha is not 255 everywhere (AGENTS.md: a
    capture's colours are only as honest as its alpha)."""
    if img.shape[2] == 4:
        a = img[..., 3:4].astype(np.float32) / 255
        return (img[..., :3].astype(np.float32) * a).astype(np.uint8), int((img[..., 3] < 255).sum())
    return img[..., :3], 0


def downscale(img, factor):
    if factor == 1:
        return img
    if factor > 1:
        k = int(round(factor))
        return np.repeat(np.repeat(img, k, axis=0), k, axis=1)
    k = int(round(1 / factor))
    h, w = (img.shape[0] // k) * k, (img.shape[1] // k) * k
    return img[:h, :w].reshape(h // k, k, w // k, k, -1).mean(axis=(1, 3)).astype(np.uint8)


def sheet(out, paths, cols, scale, gap=6):
    tiles = [downscale(rgb(read_png(p))[0], scale) for p in paths]
    th = max(t.shape[0] for t in tiles)
    tw = max(t.shape[1] for t in tiles)
    rows = (len(tiles) + cols - 1) // cols
    canvas = np.full((rows * th + (rows - 1) * gap, cols * tw + (cols - 1) * gap, 3), 255, dtype=np.uint8)
    for i, t in enumerate(tiles):
        r, c = divmod(i, cols)
        y, x = r * (th + gap), c * (tw + gap)
        canvas[y:y + t.shape[0], x:x + t.shape[1]] = t
    write_png(out, canvas)


def luminance(img):
    f = img.astype(np.float32) / 255
    lin = np.where(f <= 0.04045, f / 12.92, ((f + 0.055) / 1.055) ** 2.4)
    y = 0.2126 * lin[..., 0] + 0.7152 * lin[..., 1] + 0.0722 * lin[..., 2]
    return np.where(y <= 0.0031308, 12.92 * y, 1.055 * y ** (1 / 2.4) - 0.055) * 255


def diff(a_path, b_path, threshold=8):
    a, alpha_a = rgb(read_png(a_path))
    b, alpha_b = rgb(read_png(b_path))
    d = np.abs(a.astype(np.int32) - b.astype(np.int32)).max(axis=2)
    h = d.shape[0]
    thirds = [round(float(d[i * h // 3:(i + 1) * h // 3].mean()), 2) for i in range(3)]
    return {"changed": round(float((d > threshold).mean() * 100), 2), "max": int(d.max()),
            "mean": round(float(d.mean()), 3), "thirds": thirds,
            "translucent": [alpha_a, alpha_b]}


def region_stats(path, x, y, w, h):
    img, _ = rgb(read_png(path))
    region = img[y:y + h, x:x + w]
    lum = luminance(region)
    return {"mean": [round(float(v), 1) for v in region.reshape(-1, 3).mean(axis=0)],
            "lum_mean": round(float(lum.mean()), 2), "lum_std": round(float(lum.std()), 2)}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    cmd = argv[0]
    args = argv[1:]
    if cmd == "sheet":
        out = args[0]
        cols, scale, paths = 3, 0.5, []
        i = 1
        while i < len(args):
            if args[i] == "--cols":
                cols = int(args[i + 1]); i += 2
            elif args[i] == "--scale":
                scale = float(args[i + 1]); i += 2
            else:
                paths.append(args[i]); i += 1
        sheet(out, paths, cols, scale)
    elif cmd == "diff":
        print(json.dumps(diff(args[0], args[1])))
    elif cmd == "diffmap":
        # Changed pixels (max channel delta over the threshold) in red over
        # the first image, dimmed; prints the changes' bounding box.
        a, _ = rgb(read_png(args[0]))
        b, _ = rgb(read_png(args[1]))
        threshold = int(args[3]) if len(args) > 3 else 8
        d = np.abs(a.astype(np.int32) - b.astype(np.int32)).max(axis=2)
        mask = d > threshold
        out = (a.astype(np.float32) * 0.45).astype(np.uint8)
        out[mask] = (255, 40, 40)
        write_png(args[2], out)
        ys, xs = np.nonzero(mask)
        box = [int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())] if len(xs) else None
        print(json.dumps({"changed_px": int(mask.sum()), "box": box}))
    elif cmd == "dirdiff":
        # dirdiff BASE_DIR VARIANT_DIR [threshold]: every capture both hold,
        # pixels whose largest channel delta passes the threshold (4: the
        # 3D noise bound in CONTRIBUTING.md), and the changes' box.
        import glob
        import os
        threshold = int(args[2]) if len(args) > 2 else 4
        out = {}
        for pa in sorted(glob.glob(os.path.join(args[0], "*.png"))):
            pb = os.path.join(args[1], os.path.basename(pa))
            if not os.path.exists(pb):
                continue
            a, _ = rgb(read_png(pa))
            b, _ = rgb(read_png(pb))
            d = np.abs(a.astype(np.int32) - b.astype(np.int32)).max(axis=2)
            mask = d > threshold
            ys, xs = np.nonzero(mask)
            out[os.path.basename(pa)[:-4]] = {
                "px": int(mask.sum()),
                "box": [int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())] if len(xs) else None}
        print("DIRDIFF " + json.dumps(out))
    elif cmd == "crop":
        img, _ = rgb(read_png(args[0]))
        x, y, w, h = (int(v) for v in args[2:6])
        scale = float(args[args.index("--scale") + 1]) if "--scale" in args else 1
        write_png(args[1], downscale(img[y:y + h, x:x + w], scale))
    elif cmd == "stats":
        x, y, w, h = (int(v) for v in args[1:5])
        print(json.dumps(region_stats(args[0], x, y, w, h)))
    elif cmd == "profile":
        # Mean luminance of each row of a region, for each image given:
        # profile x y w h A.png [B.png ...]
        x, y, w, h = (int(v) for v in args[0:4])
        rows = {}
        for path in args[4:]:
            img, _ = rgb(read_png(path))
            lum = luminance(img[y:y + h, x:x + w])
            rows[path] = [round(float(v), 1) for v in lum.mean(axis=1)]
        print(json.dumps({"y0": y, "rows": rows}))
    else:
        raise SystemExit(f"unknown command {cmd}")


if __name__ == "__main__":
    main()
