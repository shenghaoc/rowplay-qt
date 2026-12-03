# SPDX-License-Identifier: GPL-3.0-or-later
"""Lip-to-skin contrast in CIELAB, read from native face captures.

    /usr/bin/python3 explore/athlete/tools/lip_contrast.py \
        --root explore/athlete/captures --image ski-plant-face.png \
        --mask-from v-look-v1-light v-look-v2-light \
        --captures v-baseline v-look-v1-light v-look-v2-light ... [--out notes/lip-contrast.json]

The look variants differ only in vertex colour, so every capture of one pose
and view has the same geometry and one pixel mask serves them all. The lip
mask is the top tenth of the a* difference between the two `--mask-from`
captures inside the mouth window: where the two lip tints differ most. The
skin reference is the window's pixels whose a* those two captures leave
unchanged (|d| < 0.3), without the darkest fifth (the mouth line and the
chin crease). sRGB is converted to CIELAB with the D65 white point.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image

WINDOW = (slice(1000, 1200), slice(960, 1260))  # (y, x) around the mouth in the 2400x1600 ski-plant-face capture


def lab(rgb):
    c = rgb / 255.0
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    m = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = c @ m.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def load(root, cap, image):
    return lab(np.asarray(Image.open(root / cap / image).convert('RGB')).astype(float)[WINDOW])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--image', default='ski-plant-face.png')
    parser.add_argument('--mask-from', nargs=2, required=True)
    parser.add_argument('--captures', nargs='+', required=True)
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    d = load(args.root, args.mask_from[0], args.image)[..., 1] - load(args.root, args.mask_from[1], args.image)[..., 1]
    mask = d > np.percentile(d, 90)
    ring = np.abs(d) < 0.3
    ys, xs = np.nonzero(mask)
    result = {'image': args.image, 'maskFrom': args.mask_from, 'maskPixels': int(mask.sum()),
              'maskBox': [int(xs.min() + WINDOW[1].start), int(ys.min() + WINDOW[0].start),
                          int(xs.max() + WINDOW[1].start), int(ys.max() + WINDOW[0].start)],
              'captures': {}}
    for cap in args.captures:
        L = load(args.root, cap, args.image)
        lip = L[mask].mean(0)
        skin = L[ring & (L[..., 0] > np.percentile(L[..., 0], 20))].mean(0)
        dl = lip - skin
        result['captures'][cap] = {'lip': lip.round(2).tolist(), 'skin': skin.round(2).tolist(),
                                   'dL': round(float(dl[0]), 2), 'da': round(float(dl[1]), 2),
                                   'db': round(float(dl[2]), 2), 'dE': round(float(np.linalg.norm(dl)), 2)}
        print(f'{cap:20s} lip {lip.round(1)} skin {skin.round(1)} '
              f'dL*={dl[0]:+.1f} da*={dl[1]:+.1f} db*={dl[2]:+.1f} dE={np.linalg.norm(dl):.1f}')
    if args.out:
        args.out.write_text(json.dumps(result, indent=1) + '\n')


main()
