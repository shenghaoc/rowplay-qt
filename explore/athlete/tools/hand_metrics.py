#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Hand measurements: digit contact per phase, and finger flesh radius.

    python3 hand_metrics.py contacts CAPTURE      # -> CAPTURE/hand-contacts.json
    python3 hand_metrics.py radius [--glb G]      # finger flesh radius per segment

`contacts` runs the committed instrument's `athlete_skin.contacts` (deformed
skin of every digit against the actual equipment triangles and the analytic
cylinder proxy) on each chase record of an exploration capture. It skips
that tool's capture-manifest and silhouette checks, which belong to its own
capture tool; the joint matrices are Qt's either way.

`radius` measures, at rest, how far each finger segment's skin sits from its
bone axis (median and p90 over the vertices dominated by that bone), the
quantity a slimmer hand mesh would change.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
from contact_skin import Glb  # noqa: E402

DIGITS = ['Index', 'Middle', 'Ring', 'Pinky', 'Thumb']


def contacts(args):
    import athlete_skin
    np.seterr(all='ignore')
    glb = Glb(args.glb)
    contract = json.loads(args.glb.with_name('rowplay-athlete.contract.json').read_text())
    rigs = [Glb(ROOT / 'assets/replay/authored/rowing-shell.glb'), Glb(ROOT / 'assets/replay/rowplay-rigs-v3.glb')]
    rows = []
    for r in json.loads((args.capture / 'frames.json').read_text()):
        if not r['name'].endswith('-chase'):
            continue
        rows.append(athlete_skin.contacts(glb, contract, rigs[0 if r['sport'] == 0 else 1], r))
    (args.capture / 'hand-contacts.json').write_text(json.dumps(rows, indent=1) + '\n')
    for row in rows:
        for side, hand in row['hands'].items():
            cells = ' '.join(f"{d[:2]}:{hand['regions'][d]['actual_min_mm']:5.1f}/{hand['regions'][d]['proxy_min_signed_mm']:6.1f}"
                             for d in ['Palm'] + DIGITS)
            print(f"{row['name']:22s} {side:5s} {cells}")


def radius(args):
    np.seterr(all='ignore')
    glb = Glb(args.glb)
    j = glb.json
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    heads = {n: np.linalg.inv(inverse[k])[:3, 3] for k, n in enumerate(names)}
    pos, jo, we = [], [], []
    for p in j['meshes'][0]['primitives']:
        a = p['attributes']
        pos.append(glb.accessor(a['POSITION']).astype(float))
        jo.append(glb.accessor(a['JOINTS_0']).astype(int))
        we.append(glb.accessor(a['WEIGHTS_0']).astype(float))
    pos, jo, we = np.concatenate(pos), np.concatenate(jo), np.concatenate(we)
    dominant = jo[np.arange(len(we)), np.argmax(we, axis=1)]
    out = {}
    for side in ['Left', 'Right']:
        for digit in DIGITS:
            chain = ([f'v4{side}Thumb', f'v4{side}ThumbIntermediate', f'v4{side}ThumbDistal'] if digit == 'Thumb'
                     else [f'v4{side}{digit}{s}' for s in ('Proximal', 'Intermediate', 'Distal')])
            for k, bone in enumerate(chain):
                sel = dominant == names.index(bone)
                a = heads[bone]
                b = heads[chain[k + 1]] if k + 1 < len(chain) else None
                pts = pos[sel]
                if b is None:
                    # Distal: axis continues the intermediate segment's direction.
                    d = a - heads[chain[k - 1]]
                    b = a + d / np.linalg.norm(d) * 0.02
                ab = b - a
                t = np.clip(((pts - a) @ ab) / (ab @ ab), 0, 1)
                r = np.linalg.norm(pts - (a + t[:, None] * ab), axis=1)
                out[bone] = {'vertices': int(sel.sum()), 'medianRadiusMm': float(np.median(r) * 1000),
                             'p90RadiusMm': float(np.quantile(r, .9) * 1000),
                             'segmentLengthMm': float(np.linalg.norm(heads[chain[k + 1]] - a) * 1000)
                             if k + 1 < len(chain) else None}
    print(json.dumps(out, indent=1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='cmd', required=True)
    c = sub.add_parser('contacts')
    c.add_argument('capture', type=Path)
    c.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    r = sub.add_parser('radius')
    r.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    args = parser.parse_args()
    contacts(args) if args.cmd == 'contacts' else radius(args)


if __name__ == '__main__':
    main()
