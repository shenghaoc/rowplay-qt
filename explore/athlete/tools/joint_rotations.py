#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Swing and twist of each limb joint, per captured phase, from Qt's matrices.

Exploration tool. For a child joint under its parent it takes the rotation
from the bind pose (child frame, from the GLB's inverse bind matrices) to the
posed local transform (from the capture's `frames.json`, Qt's own world
matrices), then splits it into swing (how far the bone's axis turns) and
twist (the rotation about the bone's own axis, swing-twist decomposition).

LBS blends two joints' matrices linearly. A vertex weighted w/1-w between two
frames that differ by an angle theta about one axis lands at |cos(theta/2)|
of its distance from that axis at w = 0.5, whatever the axis is: flexion and
twist thin the blend zone alike. The table tells which of the two a joint
carries in each phase, and so which helper (half-angle or twist) would apply.

    python3 joint_rotations.py CAPTURE_DIR [--glb G] [--all] [--out JSON]
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
from contact_skin import Glb, matrix  # noqa: E402

# (label, parent, child, the child's own child that gives the bone axis)
PAIRS = [
    ('LeftClavicle/Chest', 'v4Chest', 'v4LeftClavicle', 'v4LeftUpperArm'),
    ('LeftShoulder', 'v4LeftClavicle', 'v4LeftUpperArm', 'v4LeftForearm'),
    ('LeftUpperArm/Chest', 'v4Chest', 'v4LeftUpperArm', 'v4LeftForearm'),
    ('LeftElbow', 'v4LeftUpperArm', 'v4LeftForearm', 'v4LeftHand'),
    ('LeftWrist', 'v4LeftForearm', 'v4LeftHand', 'v4LeftMiddleProximal'),
    ('LeftHip', 'v4Hips', 'v4LeftUpperLeg', 'v4LeftLowerLeg'),
    ('LeftKnee', 'v4LeftUpperLeg', 'v4LeftLowerLeg', 'v4LeftFoot'),
    ('RightShoulder', 'v4RightClavicle', 'v4RightUpperArm', 'v4RightForearm'),
    ('RightElbow', 'v4RightUpperArm', 'v4RightForearm', 'v4RightHand'),
    ('RightWrist', 'v4RightForearm', 'v4RightHand', 'v4RightMiddleProximal'),
    ('RightKnee', 'v4RightUpperLeg', 'v4RightLowerLeg', 'v4RightFoot'),
]


def orthonormal(m):
    u, _, vt = np.linalg.svd(m[:3, :3])
    r = u @ vt
    if np.linalg.det(r) < 0:
        u[:, -1] *= -1
        r = u @ vt
    return r


def quaternion(r):
    w = np.sqrt(max(0.0, 1 + r[0, 0] + r[1, 1] + r[2, 2])) / 2
    x = np.copysign(np.sqrt(max(0.0, 1 + r[0, 0] - r[1, 1] - r[2, 2])) / 2, r[2, 1] - r[1, 2])
    y = np.copysign(np.sqrt(max(0.0, 1 - r[0, 0] + r[1, 1] - r[2, 2])) / 2, r[0, 2] - r[2, 0])
    z = np.copysign(np.sqrt(max(0.0, 1 - r[0, 0] - r[1, 1] + r[2, 2])) / 2, r[1, 0] - r[0, 1])
    return w, np.array([x, y, z])


def bind_matrices(glb):
    j = glb.json
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    return {n: np.linalg.inv(m) for n, m in zip(names, inverse)}


def swing_twist(bind, record, parent, child, tip):
    local_bind = np.linalg.inv(bind[parent]) @ bind[child]
    m = {n: matrix(record['nodes'][n]) for n in (parent, child)}
    local_pose = np.linalg.inv(m[parent]) @ m[child]
    delta = orthonormal(local_bind).T @ orthonormal(local_pose)
    axis = orthonormal(bind[child]).T @ (bind[tip][:3, 3] - bind[child][:3, 3])
    axis /= np.linalg.norm(axis)
    swing = float(np.degrees(np.arccos(np.clip(axis @ (delta @ axis), -1, 1))))
    w, v = quaternion(delta)
    twist = float(np.degrees(2 * np.arctan2(v @ axis, w)))
    twist = (twist + 180) % 360 - 180
    total = float(np.degrees(2 * np.arccos(np.clip(abs(w), 0, 1))))
    return {'swingDeg': swing, 'twistDeg': twist, 'totalDeg': total}


def main():
    np.seterr(all='ignore')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    parser.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    parser.add_argument('--all', action='store_true', help='every capture, not only the chase views')
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    bind = bind_matrices(Glb(args.glb))
    rows = []
    for r in json.loads((args.capture / 'frames.json').read_text()):
        if not args.all and not r['name'].endswith('-chase'):
            continue
        rows.append({'name': r['name'],
                     'joints': {label: swing_twist(bind, r, p, c, t) for label, p, c, t in PAIRS}})
    if args.out:
        args.out.write_text(json.dumps(rows, indent=1) + '\n')
    labels = [p[0] for p in PAIRS if p[0].startswith('Left')]
    print('phase'.ljust(22) + ''.join(label.replace('Left', '')[:15].rjust(16) for label in labels))
    for row in rows:
        cells = [f"{row['joints'][label]['swingDeg']:6.0f}/{row['joints'][label]['twistDeg']:+5.0f}" for label in labels]
        print(row['name'].replace('-chase', '').ljust(22) + ''.join(c.rjust(16) for c in cells))
    print('(swing deg / twist deg about the bone axis, from the bind pose)')


if __name__ == '__main__':
    main()
