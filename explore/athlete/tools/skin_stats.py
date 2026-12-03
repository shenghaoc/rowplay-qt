#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pixel statistics of the athlete's skin in native captures, per variant.

The skin mask is taken from the baseline and one changed variant together:
pixels whose colour the skin variant changed (> 3 levels) or whose
baseline colour is skin-like by hue (15-40 deg), saturation (0.12-0.65) and
value (> 0.5). Statistics: mean RGB, luminance spread (p05-p95), mean
saturation, the fraction of near-white pixels (S < 0.18, V > 0.85, the
"wet" specular streaks), and the red/green ratio in the darkest quarter
(warmth of the terminator).
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def hsv(rgb):
    r, g, b = (rgb[..., i] / 255.0 for i in range(3))
    mx, mn = np.maximum(np.maximum(r, g), b), np.minimum(np.minimum(r, g), b)
    v, d = mx, mx - mn
    s = np.where(mx > 0, d / np.maximum(mx, 1e-9), 0)
    h = np.zeros_like(mx)
    m = d > 1e-9
    rr = m & (mx == r); gg = m & (mx == g) & ~rr; bb = m & ~rr & ~gg
    h[rr] = (60 * ((g - b)[rr] / d[rr])) % 360
    h[gg] = 60 * ((b - r)[gg] / d[gg]) + 120
    h[bb] = 60 * ((r - g)[bb] / d[bb]) + 240
    return h, s, v


def load(d, name):
    return np.asarray(Image.open(Path(d) / f'{name}.png').convert('RGB')).astype(float)


def main(base, changed, names, variants):
    out = {}
    for name in names:
        a, c = load(base, name), load(changed, name)
        h, s, v = hsv(a)
        mask = (np.abs(a - c).max(axis=2) > 3) | ((h > 15) & (h < 40) & (s > .12) & (s < .65) & (v > .5))
        # Drop isolated changed pixels far from skin (shadows the skin casts).
        row = {'maskPixels': int(mask.sum())}
        for label, d in variants:
            x = load(d, name)[mask]
            lum = x @ [0.2126, 0.7152, 0.0722]
            hh, ss, vv = hsv(x[None])
            ss, vv = ss[0], vv[0]
            dark = lum <= np.quantile(lum, .25)
            row[label] = {'meanRGB': [round(float(m), 1) for m in x.mean(0)],
                          'lumP05P95': [round(float(q), 1) for q in np.quantile(lum, [.05, .95])],
                          'meanSat': round(float(ss.mean()), 3),
                          'nearWhite%': round(float(((ss < .18) & (vv > .85)).mean() * 100), 2),
                          'darkQuarterRG': round(float(x[dark, 0].mean() / max(x[dark, 1].mean(), 1)), 3)}
        out[name] = row
    print(json.dumps(out, indent=1))


if __name__ == '__main__':
    base, changed, names = sys.argv[1], sys.argv[2], sys.argv[3].split(',')
    main(base, changed, names, [v.split('=', 1) for v in sys.argv[4:]])
