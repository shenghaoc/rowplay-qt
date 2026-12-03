#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""CPU estimate of corrective morphs at recorded native poses (before Qt).

    python3 eval_correctives.py BUILD_DIR CAPTURE_DIR [--rest 175]

Weights follow the probe's rule: w = clamp((rest - angle) / (rest - key)).
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import deform_metrics as d  # noqa: E402


def angle(rec, a, b, c):
    inv = np.linalg.inv(d.matrix(rec['rig']))
    pa, pb, pc = (d.transform(d.matrix(rec['nodes'][n])[:3, 3][None], inv)[0] for n in (a, b, c))
    u, v = pa - pb, pc - pb
    return float(np.degrees(np.arccos(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1))))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('build', type=Path)
    parser.add_argument('capture', type=Path)
    parser.add_argument('--rest', type=float, default=175)
    args = parser.parse_args()
    np.seterr(all='ignore')
    base = d.Glb(d.ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    morph = d.Glb(args.build / 'rowplay-athlete.glb')
    shapes = json.loads((args.build / 'correctives.json').read_text())['shapes']
    order = sorted(shapes)
    rows = []
    for r in json.loads((args.capture / 'frames.json').read_text()):
        if not r['name'].endswith('-chase'):
            continue
        w = [float(np.clip((args.rest - angle(r, *shapes[k]['bones'])) /
                           (args.rest - shapes[k]['includedAngleDeg']), 0, 1)) for k in order]
        m0, m1 = d.metrics(base, r), d.metrics(d.MorphedGlb(morph, w), r)
        rows.append({'name': r['name'], 'weights': dict(zip(order, w)), 'before': m0, 'after': m1})
        print(r['name'], 'weights', [round(x, 2) for x in w])
        for j in ['LeftElbow', 'RightElbow', 'LeftKnee', 'RightKnee']:
            a0, a1 = m0['joints'][j], m1['joints'][j]
            print(f"   {j:10s} {a0['includedAngleDeg']:5.1f} deg  thickness p05 {a0['thicknessRatio']['p05']:.2f} -> "
                  f"{a1['thicknessRatio']['p05']:.2f}  median {a0['thicknessRatio']['median']:.2f} -> "
                  f"{a1['thicknessRatio']['median']:.2f}  <0.8 {a0['fractionThinnerThan80']*100:4.1f}% -> "
                  f"{a1['fractionThinnerThan80']*100:4.1f}%  >1.2 {a0['fractionThickerThan120']*100:4.1f}% -> "
                  f"{a1['fractionThickerThan120']*100:4.1f}%")
        for reg in ['forearms', 'upper_arms', 'thighs', 'shins']:
            print(f"   {reg:10s} compressed<1/2 {m0['regions'][reg]['compressedBelowHalf']*100:.2f}% -> "
                  f"{m1['regions'][reg]['compressedBelowHalf']*100:.2f}%  stretched>2 "
                  f"{m0['regions'][reg]['stretchedOverTwo']*100:.2f}% -> {m1['regions'][reg]['stretchedOverTwo']*100:.2f}%")
    (args.build / f'eval-{args.capture.name}.json').write_text(json.dumps(rows) + '\n')


if __name__ == '__main__':
    main()
