#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Side-by-side crops (scratch only) of the region two captures differ in.
    crop.py OUT.png FRAME DIR_A DIR_B [DIR_C ...] [--max 1800]"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
out, frame, dirs = sys.argv[1], sys.argv[2], [a for a in sys.argv[3:] if not a.startswith('--')]
ims = [Image.open(Path(d) / f'{frame}.png').convert('RGB') for d in dirs]
a = np.asarray(ims[0]).astype(int)
mask = np.zeros(a.shape[:2], bool)
for im in ims[1:]:
    mask |= np.abs(a - np.asarray(im).astype(int)).max(axis=2) > 4
mask[int(a.shape[0] * 0.82):, :] = False   # the HUD
ys, xs = np.where(mask)
if len(xs) == 0:
    sys.exit('no difference')
# The densest cluster: columns holding most of the changed pixels.
x0, x1 = np.percentile(xs, [1, 99]).astype(int); y0, y1 = np.percentile(ys, [1, 99]).astype(int)
pad = 30
box = (max(x0 - pad, 0), max(y0 - pad, 0), min(x1 + pad, a.shape[1]), min(y1 + pad, a.shape[0]))
crops = [im.crop(box) for im in ims]
w, h = crops[0].size
scale = min(3.0, 1800 / (w * len(crops)), 1100 / h)
crops = [c.resize((int(w * scale), int(h * scale)), Image.LANCZOS) for c in crops]
sheet = Image.new('RGB', (sum(c.width for c in crops) + 8 * (len(crops) - 1), crops[0].height), (255, 0, 255))
x = 0
for c in crops:
    sheet.paste(c, (x, 0)); x += c.width + 8
sheet.save(out)
print(out, box, round(scale, 2))
