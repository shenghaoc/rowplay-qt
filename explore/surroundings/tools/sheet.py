#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Contact sheets of exploration captures (labels drawn in the corner)."""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--cols", type=int, default=3)
    p.add_argument("--width", type=int, default=640)
    p.add_argument("--quality", type=int, default=88)
    p.add_argument("images", nargs="+", type=Path)
    a = p.parse_args()
    ims = [Image.open(i).convert("RGB") for i in a.images]
    w = a.width; h = round(ims[0].height * w / ims[0].width)
    rows = (len(ims) + a.cols - 1) // a.cols
    sheet = Image.new("RGB", (a.cols * w, rows * h), "black")
    for k, (im, path) in enumerate(zip(ims, a.images)):
        tile = im.resize((w, h), Image.LANCZOS)
        d = ImageDraw.Draw(tile)
        label = path.stem.replace("x-", "")
        d.rectangle([0, 0, 8 + 7 * len(label), 16], fill=(0, 0, 0))
        d.text((4, 2), label, fill=(255, 255, 255))
        sheet.paste(tile, ((k % a.cols) * w, (k // a.cols) * h))
    a.output.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(a.output, quality=a.quality)
    print(a.output, sheet.size)

if __name__ == "__main__":
    main()
