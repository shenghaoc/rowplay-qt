#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Equirectangular sky (.npy from sky.py) -> Qt skybox faces and IBL probe.

Writes <name>_{posx,negx,posy,negy,posz,negz}.png (8-bit sRGB, dithered) for
CubeMapTexture's "%p" source, and, with --probe, a 128 px Qt IBL KTX through
the repository's own baker (tools/blender/probes.py: balsam + compact_ktx).

    /usr/bin/python3 explore/surroundings/tools/skybox.py --npy build/sky/overcast-clouds.npy \\
        --size 1024 --output build/sky/faces --probe build/sky/overcast-clouds.hdr

--debug writes direction-coded faces instead (R,G,B = 0.5 + 0.5 * Qt x,y,z)
to check the face orientation in a capture.
"""

import argparse
import importlib.util
import json
import math
import os
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]

# OpenGL cube face convention: for each face, the direction of the face
# centre and of +s (right) and +t (down) in the stored image.
FACES = {
    "posx": ((1, 0, 0), (0, 0, -1), (0, -1, 0)),
    "negx": ((-1, 0, 0), (0, 0, 1), (0, -1, 0)),
    "posy": ((0, 1, 0), (1, 0, 0), (0, 0, 1)),
    "negy": ((0, -1, 0), (1, 0, 0), (0, 0, -1)),
    "posz": ((0, 0, 1), (1, 0, 0), (0, -1, 0)),
    "negz": ((0, 0, -1), (-1, 0, 0), (0, -1, 0)),
}


def face_dirs(face, size):
    centre, right, down = (np.array(v, dtype=np.float64) for v in FACES[face])
    s = (np.arange(size) + 0.5) / size * 2 - 1
    sv, tv = np.meshgrid(s, s)  # tv rows (down), sv columns (right)
    d = centre[None, None, :] + sv[..., None] * right[None, None, :] + tv[..., None] * down[None, None, :]
    return d / np.linalg.norm(d, axis=-1, keepdims=True)


def blender_from_qt(d):
    """Qt (x, y-up, z) -> Blender (x, -z, y)."""
    return np.stack([d[..., 0], -d[..., 2], d[..., 1]], axis=-1)


def sample_equirect(eq, d_blender, calib):
    """Bilinear lookup of Blender world directions in the equirect render."""
    h, w, _ = eq.shape
    x, y, z = d_blender[..., 0], d_blender[..., 1], d_blender[..., 2]
    lon = np.arctan2(y * calib["sy"], x * calib["sx"])  # radians
    lat = np.arcsin(np.clip(z, -1, 1))
    u = (calib["u0"] + calib["du"] * lon / (2 * math.pi)) % 1.0
    v = 0.5 - lat / math.pi  # row 0 = zenith
    fx, fy = u * w - 0.5, np.clip(v * h - 0.5, 0, h - 1)
    x0 = np.floor(fx).astype(int)
    y0 = np.floor(fy).astype(int)
    ax, ay = (fx - x0)[..., None], (fy - y0)[..., None]
    x0 %= w
    x1 = (x0 + 1) % w
    y1 = np.clip(y0 + 1, 0, h - 1)
    top = eq[y0, x0] * (1 - ax) + eq[y0, x1] * ax
    bottom = eq[y1, x0] * (1 - ax) + eq[y1, x1] * ax
    return top * (1 - ay) + bottom * ay


def srgb8(linear, rng, encode=False):
    """8-bit faces. Qt Quick 3D samples PNG skybox faces as linear (a native
    capture of sRGB-encoded faces came out 23 levels brighter than the probe
    sky of the same radiance), so the default stores linear values."""
    c = np.clip(linear, 0, 1)
    s = np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4) - 0.055) if encode else c
    s = s * 255 + rng.uniform(-0.5, 0.5, s.shape)  # dither against banding
    return np.clip(np.round(s), 0, 255).astype(np.uint8)


def load_probes():
    spec = importlib.util.spec_from_file_location("probes", ROOT / "tools/blender/probes.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--npy", type=Path)
    parser.add_argument("--size", type=int, default=1024)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--name", default="sky")
    parser.add_argument("--probe", type=Path, help="equirect .hdr to bake into a 128 px Qt IBL KTX")
    parser.add_argument("--debug", action="store_true")
    parser.add_argument("--no-mirror", action="store_true", help="write the plain OpenGL convention")
    parser.add_argument("--calib", default='{"sx": 1, "sy": 1, "u0": 0.5, "du": -1}',
                        help="equirect longitude convention, from a debug render")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    calib = json.loads(args.calib)
    rng = np.random.default_rng(20261203)
    eq = None if args.debug else np.load(args.npy).astype(np.float64)
    stats = {}
    for face in FACES:
        d = face_dirs(face, args.size)
        if not args.no_mirror:
            # Qt Quick 3D samples a SkyBoxCubeMap x-mirrored against the
            # OpenGL face convention (checked with --debug faces in a native
            # capture: looking +X showed the -X colour), so each texel holds
            # the sky of the mirrored direction.
            d = d * np.array([-1.0, 1.0, 1.0])
        if args.debug:
            rgb = 0.5 + 0.5 * d
            pixels = np.clip(np.round(rgb * 255), 0, 255).astype(np.uint8)
        else:
            rgb = sample_equirect(eq, blender_from_qt(d), calib)
            pixels = srgb8(rgb, rng)
            stats[face] = rgb.reshape(-1, 3).mean(axis=0).round(4).tolist()
        Image.fromarray(pixels, "RGB").save(args.output / f"{args.name}_{face}.png", optimize=True)
    if args.probe:
        probes = load_probes()
        balsam = os.environ.get("ROWPLAY_BALSAM", str(Path.home() / "Qt/6.11.2/macos/bin/balsam"))
        out = args.output / f"{args.name}.ktx"
        probes.bake(args.probe.resolve(), out, balsam, args.output / "balsam")
        stats["probe"] = str(out)
    sizes = {p.name: p.stat().st_size for p in sorted(args.output.glob(f"{args.name}_*.png"))}
    print(json.dumps({"faces": stats, "png_bytes": sizes, "png_total": sum(sizes.values())}, indent=1))


if __name__ == "__main__":
    main()
