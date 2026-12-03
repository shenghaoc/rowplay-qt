#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Compare two capture directories PNG by PNG (alpha checked first)."""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def load(path):
    im = np.asarray(Image.open(path).convert('RGBA')).astype(int)
    return im


def main(a_dir, b_dir, threshold=4):
    a_dir, b_dir = Path(a_dir), Path(b_dir)
    rows = {}
    for a in sorted(a_dir.glob('*.png')):
        b = b_dir / a.name
        if not b.exists():
            rows[a.stem] = 'only in A'
            continue
        x, y = load(a), load(b)
        if x.shape != y.shape:
            rows[a.stem] = f'size {x.shape} vs {y.shape}'
            continue
        alpha = [int(x[..., 3].min()), int(y[..., 3].min())]
        d = np.abs(x[..., :3] - y[..., :3]).max(axis=2)
        changed = d > threshold
        rows[a.stem] = {'alphaMin': alpha, 'maxDelta': int(d.max()),
                        'pxOver': int(changed.sum()), 'pxAny': int((d > 0).sum()),
                        'meanDeltaOver': float(d[changed].mean()) if changed.any() else 0.0}
    print(json.dumps(rows, indent=1))


if __name__ == '__main__':
    main(*sys.argv[1:3], *(int(v) for v in sys.argv[3:4]))
