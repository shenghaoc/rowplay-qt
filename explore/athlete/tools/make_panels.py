#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Side-by-side review panels from native captures (crops, labels, diff).

    python3 make_panels.py --out panels/NAME.jpg --capture row-catch-face \
        --crop 600,80,1800,1400 A=captures/v-baseline B=captures/v-skin-wrap [--diff]

Every column is the same crop of the same capture from a different variant.
With --diff, a last column shows |B - A| amplified 4x (first two inputs).
Crops are in device pixels of the 2400 x 1600 grab.
"""
import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--capture', action='append', required=True)
    parser.add_argument('--crop', action='append', required=True)
    parser.add_argument('--diff', action='store_true')
    parser.add_argument('--width', type=int, default=1800)
    parser.add_argument('inputs', nargs='+', help='LABEL=DIR')
    args = parser.parse_args()
    inputs = [i.split('=', 1) for i in args.inputs]
    font = ImageFont.load_default(size=30)
    rows = []
    for capture, crop in zip(args.capture, args.crop if len(args.crop) == len(args.capture)
                             else args.crop * len(args.capture)):
        box = tuple(int(v) for v in crop.split(','))
        tiles = [Image.open(Path(d) / f'{capture}.png').convert('RGB').crop(box) for _, d in inputs]
        labels = [label for label, _ in inputs]
        if args.diff:
            a, b = (np.asarray(t).astype(int) for t in tiles[:2])
            tiles.append(Image.fromarray(np.clip(np.abs(b - a) * 4, 0, 255).astype(np.uint8)))
            labels.append(f'|{labels[1]} - {labels[0]}| x4')
        w, h = tiles[0].size
        row = Image.new('RGB', (w * len(tiles), h + 44), 'white')
        draw = ImageDraw.Draw(row)
        for k, (tile, label) in enumerate(zip(tiles, labels)):
            row.paste(tile, (k * w, 44))
            draw.text((k * w + 10, 6), f'{label}  ({capture})', fill='black', font=font)
        rows.append(row)
    width = max(r.width for r in rows)
    sheet = Image.new('RGB', (width, sum(r.height for r in rows)), 'white')
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    scale = min(1.0, args.width / sheet.width)
    sheet = sheet.resize((round(sheet.width * scale), round(sheet.height * scale)), Image.LANCZOS)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=88)
    print(args.out, sheet.size, args.out.stat().st_size)


if __name__ == '__main__':
    main()
