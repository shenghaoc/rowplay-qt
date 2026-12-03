#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Deformation metrics for a variant capture, morph targets included.

Exploration tool. It reuses the CPU linear-blend-skinning instrument of
`tools/blender/athlete_skin.py` (Qt's own joint matrices, recorded by the
capture) and adds:

- morph targets: positions = base + sum(weight_k * delta_k) before skinning,
  with the weights the capture logged for that frame (`EXPLORE_MORPH`);
- a joint-local thickness ratio: for skin near a hinge joint, the distance to
  the bone polyline after skinning over the distance at rest. LBS collapse
  shows below 1 on the flexion side, the bulge above 1 on the other.

    python3 deform_metrics.py CAPTURE_DIR [--glb G --contract C] [--all]
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
from contact_skin import Glb, matrix, transform  # noqa: E402
from audit_athlete import stretch, triangle_metrics, stats, region  # noqa: E402

HINGES = {
    'LeftElbow': ('v4LeftUpperArm', 'v4LeftForearm', 'v4LeftHand'),
    'RightElbow': ('v4RightUpperArm', 'v4RightForearm', 'v4RightHand'),
    'LeftKnee': ('v4LeftUpperLeg', 'v4LeftLowerLeg', 'v4LeftFoot'),
    'RightKnee': ('v4RightUpperLeg', 'v4RightLowerLeg', 'v4RightFoot'),
    'LeftShoulder': ('v4LeftClavicle', 'v4LeftUpperArm', 'v4LeftForearm'),
    'RightShoulder': ('v4RightClavicle', 'v4RightUpperArm', 'v4RightForearm'),
    'LeftHip': ('v4Hips', 'v4LeftUpperLeg', 'v4LeftLowerLeg'),
    'RightHip': ('v4Hips', 'v4RightUpperLeg', 'v4RightLowerLeg'),
    'LeftWrist': ('v4LeftForearm', 'v4LeftHand', 'v4LeftFingers'),
    'RightWrist': ('v4RightForearm', 'v4RightHand', 'v4RightFingers'),
}


class MorphedGlb(Glb):
    """A GLB whose POSITION accessors return base + weighted target deltas."""

    def __init__(self, glb, weights):
        self.__dict__.update(glb.__dict__)
        self.weights = weights
        self.morph = {}
        for p in self.json['meshes'][0]['primitives']:
            for k, target in enumerate(p.get('targets', [])):
                if 'POSITION' in target and k < len(weights) and weights[k]:
                    self.morph.setdefault(p['attributes']['POSITION'], []).append((target['POSITION'], weights[k]))

    def accessor(self, index):
        base = Glb.accessor(self, index)
        for delta, w in self.morph.get(index, []):
            base = base + w * Glb.accessor(self, delta)
        return base


def skin_primitive(glb, primitive, record):
    a = primitive['attributes']
    j = glb.json
    positions = glb.accessor(a['POSITION']).astype(float)
    joints = glb.accessor(a['JOINTS_0']).astype(int)
    weights = glb.accessor(a['WEIGHTS_0']).astype(float)
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    palette = np.array([matrix(record['nodes'][name]) for name in names]) @ inverse
    hom = np.column_stack((positions, np.ones(len(positions))))
    posed = np.zeros((len(positions), 4))
    for k in range(4):
        posed += weights[:, k, None] * np.einsum('nij,nj->ni', palette[joints[:, k]], hom)
    return posed[:, :3], positions, joints, weights


def skin_all(glb, record):
    parts, rests, tris, joints, weights = [], [], [], [], []
    offset = 0
    for index, primitive in enumerate(glb.json['meshes'][0]['primitives']):
        posed, _, jn, w = skin_primitive(glb, primitive, record)
        # The unmorphed base positions of the same file are the rest shape.
        rest = Glb.accessor(glb, primitive['attributes']['POSITION']).astype(float)
        t = Glb.accessor(glb, primitive['indices']).reshape(-1, 3)
        parts.append(posed); rests.append(rest); tris.append(t + offset); joints.append(jn); weights.append(w)
        offset += len(posed)
    return (np.concatenate(parts), np.concatenate(rests), np.concatenate(tris),
            np.concatenate(joints), np.concatenate(weights))


def segment_distance(points, a, b):
    ab = b - a
    t = np.clip(((points - a) @ ab) / max(ab @ ab, 1e-30), 0, 1)
    return np.linalg.norm(points - (a + t[:, None] * ab), axis=1)


def rest_joint(glb, name):
    j = glb.json
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    return np.linalg.inv(inverse[names.index(name)])[:3, 3]


def metrics(glb, record):
    world, rest, t, joints, w = skin_all(glb, record)
    inv_rig = np.linalg.inv(matrix(record['rig']))
    posed = transform(world, inv_rig)
    if not np.isfinite(posed).all():
        raise ValueError('non-finite skinned positions: ' + record['name'])
    small, large, valid = stretch(rest, posed, t)
    area, _, _ = triangle_metrics(rest, t)
    names = [glb.json['nodes'][i]['name'] for i in glb.json['skins'][0]['joints']]
    labels = np.array([region(names[i]) for i in joints[np.arange(len(w)), np.argmax(w, axis=1)]])
    tl = labels[t]
    tri_labels = np.where((tl[:, 0] == tl[:, 1]) | (tl[:, 0] == tl[:, 2]), tl[:, 0],
                          np.where(tl[:, 1] == tl[:, 2], tl[:, 1], tl[:, 0]))
    out = {'name': record['name'], 'regions': {}, 'joints': {}}
    for label in sorted(set(tri_labels)):
        q = (tri_labels == label) & valid
        out['regions'][label] = {
            'compressedBelowHalf': float(area[q & (small * large < .5)].sum() / area[q].sum()),
            'stretchedOverTwo': float(area[q & (large > 2)].sum() / area[q].sum()),
            'areaRatio': stats((small * large)[q])}
    # Joint-local thickness against the bone polyline (rest vs posed).
    for joint, (a, b, c) in HINGES.items():
        ia, ib, ic = names.index(a), names.index(b), names.index(c)
        wa = np.zeros(len(w))
        wb = np.zeros(len(w))
        for k in range(4):
            wa += w[:, k] * (joints[:, k] == ia)
            wb += w[:, k] * (joints[:, k] == ib)
        ra, rb, rc = (rest_joint(glb, n) for n in (a, b, c))
        near = (wa + wb > 0.5) & (np.linalg.norm(rest - rb, axis=1) < 0.08)
        if not near.any():
            continue
        pa, pb, pc = (transform(matrix(record['nodes'][n])[:3, 3][None], inv_rig)[0] for n in (a, b, c))
        # Distance to the vertex's own (dominant) bone segment, so that skin
        # touching the other segment in deep flexion is not read as collapse.
        own_a = (wa >= wb)[near]
        d_rest = np.where(own_a, segment_distance(rest[near], ra, rb), segment_distance(rest[near], rb, rc))
        d_posed = np.where(own_a, segment_distance(posed[near], pa, pb), segment_distance(posed[near], pb, pc))
        ratio = d_posed / np.maximum(d_rest, 1e-4)
        u, v = pa - pb, pc - pb
        angle = float(np.degrees(np.arccos(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1))))
        out['joints'][joint] = {'includedAngleDeg': angle, 'vertices': int(near.sum()),
                                'thicknessRatio': stats(ratio),
                                'fractionThinnerThan80': float((ratio < .8).mean()),
                                'fractionThickerThan120': float((ratio > 1.2).mean())}
    return out


def morph_weights(log_text):
    weights = {}
    for line in log_text.splitlines():
        if 'EXPLORE_MORPH ' in line:
            row = json.loads(line.split('EXPLORE_MORPH ', 1)[1])
            weights[row['name']] = row['weights']
    return weights


def main():
    # Apple's Accelerate matmul raises spurious FP warnings; results are checked finite.
    np.seterr(all='ignore')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    parser.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    parser.add_argument('--all', action='store_true', help='every capture, not only the chase views')
    args = parser.parse_args()
    records = json.loads((args.capture / 'frames.json').read_text())
    log = (args.capture / 'gate.log').read_text() if (args.capture / 'gate.log').exists() else ''
    weights = morph_weights(log)
    base = Glb(args.glb)
    rows = []
    for r in records:
        if not args.all and not r['name'].endswith('-chase'):
            continue
        glb = MorphedGlb(base, weights.get(r['name'], [])) if weights else base
        row = metrics(glb, r)
        row['morphWeights'] = weights.get(r['name'])
        rows.append(row)
    (args.capture / 'deform-metrics.json').write_text(json.dumps(rows, indent=1) + '\n')
    for row in rows:
        worst = sorted(((v['compressedBelowHalf'], k) for k, v in row['regions'].items()), reverse=True)[:4]
        joints = ' '.join(f"{k}:{v['includedAngleDeg']:.0f}deg p05={v['thicknessRatio']['p05']:.2f}"
                          for k, v in row['joints'].items() if 'Elbow' in k or 'Knee' in k)
        print(row['name'], ' '.join(f'{k}={v*100:.1f}%' for v, k in worst), '|', joints)


if __name__ == '__main__':
    main()
