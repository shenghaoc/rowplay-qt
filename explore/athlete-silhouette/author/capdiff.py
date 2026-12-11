#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pixels whose largest channel delta exceeds a threshold, between two
capture directories, per frame and summed by group (chase / close-up).

    capdiff.py BASE_DIR OTHER_DIR [threshold=4] [--rows]
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

base, other = Path(sys.argv[1]), Path(sys.argv[2])
thr = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3].isdigit() else 4
rows = '--rows' in sys.argv
groups = {'chase': 0, 'closeup': 0, 'strip': 0}
alpha_bad = 0
for a in sorted(base.glob('*.png')):
    b = other / a.name
    if not b.exists():
        print('missing', a.name); continue
    x = np.asarray(Image.open(a).convert('RGBA')).astype(int)
    y = np.asarray(Image.open(b).convert('RGBA')).astype(int)
    if (x[..., 3] != 255).any() or (y[..., 3] != 255).any():
        alpha_bad += 1
    d = np.abs(x[..., :3] - y[..., :3]).max(axis=2)
    n = int((d > thr).sum())
    kind = 'strip' if a.name.startswith('step') else 'closeup' if ('closeup' in a.name or 'blades' in a.name) else 'chase'
    groups[kind] += n
    if rows:
        print(f'{a.stem:34s} {n:8d}  max {int(d.max()):3d}  any {int((d > 0).sum()):8d}')
print('SUM', groups, 'alpha_not_255_frames', alpha_bad)
