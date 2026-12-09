#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""1:1 crops of captures into a labelled sheet: path:x:y:w:h entries."""
import sys
from pathlib import Path
from PIL import Image, ImageDraw
out = Path(sys.argv[1]); specs = sys.argv[2:]
cols = 2
tiles = []
for s in specs:
    path, x, y, w, h = s.rsplit(":", 4)
    im = Image.open(path).convert("RGB").crop((int(x), int(y), int(x) + int(w), int(y) + int(h)))
    d = ImageDraw.Draw(im); label = f"{Path(path).parent.name}/{Path(path).stem} @{x},{y}"
    d.rectangle([0, 0, 8 + 6 * len(label), 14], fill=(0, 0, 0)); d.text((3, 1), label, fill=(255, 255, 255))
    tiles.append(im)
W = max(t.width for t in tiles); H = max(t.height for t in tiles)
rows = (len(tiles) + cols - 1) // cols
sheet = Image.new("RGB", (cols * W, rows * H), "black")
for k, t in enumerate(tiles):
    sheet.paste(t, ((k % cols) * W, (k // cols) * H))
sheet.save(out, quality=90); print(out, sheet.size)
