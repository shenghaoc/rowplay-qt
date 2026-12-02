# SPDX-License-Identifier: GPL-3.0-or-later
# Before/after sheets for the baked sport skies: the two captures side by
# side, a 4x crop across the horizon, and the difference amplified 25x.
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

S = Path(sys.argv[1])
out = Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
exec(open(S / "bin/skydiff.py").read().split("a, b = ppm")[0])

def label(img, text):
    draw = ImageDraw.Draw(img)
    draw.rectangle((0, 0, 8 * len(text) + 12, 22), fill=(0, 0, 0))
    draw.text((6, 5), text, fill=(255, 255, 255))
    return img

for scheme, before, after in (("light", "before-light", "after-light"),
                              ("dark", "before-dark-gtk", "after-dark-gtk")):
    for sport in ("ski", "bike"):
        a = ppm(S / "caps" / before / f"replay-{sport}.ppm").astype(np.uint8)
        b = ppm(S / "caps" / after / f"replay-{sport}.ppm").astype(np.uint8)
        d = np.abs(a.astype(int) - b.astype(int)).max(-1)
        h, w, _ = a.shape
        top = Image.new("RGB", (2 * w, h))
        top.paste(label(Image.fromarray(a), f"before: procedural ({scheme})"), (0, 0))
        top.paste(label(Image.fromarray(b), f"after: baked ({scheme})"), (w, 0))
        # The horizon: the rows where the difference peaks, 300 px wide.
        row = int(np.argmax(d.max(axis=1))) if d.max() > 3 else h // 4
        y0 = max(row - 20, 0); y1 = y0 + 40
        col = int(np.argmax(d[y0:y1].sum(axis=0))) if d.max() > 3 else w // 2
        x0 = min(max(col - 150, 0), w - 300); x1 = x0 + 300
        crops = [Image.fromarray(img[y0:y1, x0:x1]).resize((600, 80), Image.NEAREST)
                 for img in (a, b)]
        amp = np.repeat((d[y0:y1, x0:x1, None] * 25).clip(0, 255), 3, -1).astype(np.uint8)
        crops.append(Image.fromarray(amp).resize((600, 80), Image.NEAREST))
        strip = Image.new("RGB", (2 * w, 120), (24, 24, 24))
        draw = ImageDraw.Draw(strip)
        for i, (c, t) in enumerate(zip(crops, ("before, 2x", "after, 2x", "|after - before| x25"))):
            draw.text((i * 800 + 100, 8), t, fill=(255, 255, 255))
            strip.paste(c, (i * 800 + 100, 28))
        diff = np.repeat((d[:, :, None] * 25).clip(0, 255), 3, -1).astype(np.uint8)
        dimg = Image.fromarray(diff).resize((w // 2, h // 2))
        sheet = Image.new("RGB", (2 * w, h + 120 + 30 + h // 2), (24, 24, 24))
        sheet.paste(top, (0, 0)); sheet.paste(strip, (0, h))
        ImageDraw.Draw(sheet).text((w - w // 4, h + 128),
            f"whole frame, |after - before| x25 (rows {y0}-{y1}, columns {x0}-{x1} zoomed above)",
            fill=(255, 255, 255))
        sheet.paste(dimg, (w - w // 4, h + 150))
        sheet.save(out / f"replay-{sport}-{scheme}.png", optimize=True)
        n = np.count_nonzero(d)
        print(f"{scheme} {sport}: {n} px differ ({n / d.size:.1%}), max delta {d.max()}, "
              f"px above delta 3: {np.count_nonzero(d > 3)}, horizon crop rows {y0}-{y1}")
