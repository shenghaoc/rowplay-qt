#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Compact labelled JPEG grids for REPORT.md.

    /usr/bin/python3 tools/tiles.py --out report-images/x.jpg --cols 2 --width 960 \\
        "base, Medium=captures/e8-light/x-lap625-t1-base.png" \\
        "after, Medium=captures/e8-light/x-lap625-t1-best2g.png"

Each tile is "label=path" (the last '=' splits). Tiles are resized to
--width (16:9), labelled in a black box, and written at JPEG quality --quality.
Prints the output size in bytes.
"""

import argparse
import os

from PIL import Image, ImageDraw


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--cols", type=int, default=2)
    parser.add_argument("--width", type=int, default=960)
    parser.add_argument("--quality", type=int, default=82)
    parser.add_argument("--crop", default="", help="x0,y0,x1,y1 in source pixels, applied to every tile")
    parser.add_argument("tiles", nargs="+")
    args = parser.parse_args()
    crop = tuple(int(v) for v in args.crop.split(",")) if args.crop else None
    images = []
    for tile in args.tiles:
        label, path = tile.rsplit("=", 1)
        im = Image.open(path).convert("RGB")
        if crop:
            im = im.crop(crop)
        h = round(args.width * im.height / im.width)
        im = im.resize((args.width, h), Image.LANCZOS)
        draw = ImageDraw.Draw(im)
        draw.rectangle((0, 0, 10 + 7 * len(label), 21), fill=(0, 0, 0))
        draw.text((5, 5), label, fill=(255, 255, 255))
        images.append(im)
    rows = (len(images) + args.cols - 1) // args.cols
    cell_h = max(im.height for im in images)
    sheet = Image.new("RGB", (args.width * args.cols, cell_h * rows), (255, 255, 255))
    for i, im in enumerate(images):
        sheet.paste(im, ((i % args.cols) * args.width, (i // args.cols) * cell_h))
    sheet.save(args.out, quality=args.quality, optimize=True, progressive=True)
    print(args.out, os.path.getsize(args.out))


if __name__ == "__main__":
    main()
