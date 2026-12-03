#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Derive pose-space corrective shapes for hinge joints from a native pose.

Exploration tool, numpy only. For each requested joint it takes one native
Qt pose (a capture record: Qt's own joint matrices), skins the athlete on the
CPU (linear blend skinning, as Qt draws it), builds a delta-mush target for
that pose (smooth the posed mesh, then restore the rest mesh's smoothed-away
detail in the posed local frames), and converts target - LBS back into rest
space through the blended skin matrix:

    d_rest(v) = (sum_i w_i (M_i B_i^-1))^-1 [3x3] . (target(v) - LBS(v))

so that Qt's morph-before-skin order reproduces the target exactly at that
pose. The delta is kept only near the joint (its two bones' weights, with a
smooth radial falloff); elsewhere the shape is zero. The result is written
per source (.blend) vertex, matched by exact exported position, in Blender
axes, for `apply_shape_keys.py`.

    python3 make_correctives.py --capture CAP --pose row-finish-chase:LeftElbow,RightElbow \
        --pose row-catch-chase:LeftKnee,RightKnee --output build/correctives.json

Each shape records its driver (`drivers.py`): the included angle for an
elbow or a knee, the rotation from the key pose for a shoulder or a wrist.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from contact_skin import Glb, matrix, transform  # noqa: E402
from deform_metrics import HINGES, rest_joint  # noqa: E402
import drivers  # noqa: E402
from joint_rotations import bind_matrices  # noqa: E402


def welded(glb):
    """All primitives as one welded mesh (exact positions), with the maps back."""
    positions, joints, weights, tris, owner = [], [], [], [], []
    offset = 0
    for index, p in enumerate(glb.json['meshes'][0]['primitives']):
        a = p['attributes']
        pos = glb.accessor(a['POSITION']).astype(float)
        positions.append(pos)
        joints.append(glb.accessor(a['JOINTS_0']).astype(int))
        weights.append(glb.accessor(a['WEIGHTS_0']).astype(float))
        tris.append(glb.accessor(p['indices']).reshape(-1, 3) + offset)
        owner.append(np.full(len(pos), index))
        offset += len(pos)
    pos = np.concatenate(positions)
    unique, inverse = np.unique(pos, axis=0, return_inverse=True)
    inverse = inverse.ravel()
    tri = inverse[np.concatenate(tris)]
    tri = tri[(tri[:, 0] != tri[:, 1]) & (tri[:, 1] != tri[:, 2]) & (tri[:, 0] != tri[:, 2])]
    return {'pos': pos, 'joints': np.concatenate(joints), 'weights': np.concatenate(weights),
            'unique': unique, 'inverse': inverse, 'tri': tri}


def neighbours(n, tri):
    edges = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    edges = np.unique(np.sort(edges, axis=1), axis=0)
    rows = np.concatenate([edges[:, 0], edges[:, 1]])
    cols = np.concatenate([edges[:, 1], edges[:, 0]])
    order = np.argsort(rows, kind='stable')
    rows, cols = rows[order], cols[order]
    starts = np.searchsorted(rows, np.arange(n))
    ends = np.searchsorted(rows, np.arange(n), side='right')
    return rows, cols, starts, ends


def laplacian_smooth(x, nb, iterations, lam=0.5):
    rows, cols, starts, ends = nb
    counts = np.maximum(ends - starts, 1)[:, None]
    for _ in range(iterations):
        avg = np.zeros_like(x)
        np.add.at(avg, rows, x[cols])
        x = x + lam * (avg / counts - x)
    return x


def vertex_frames(x, tri, nb):
    n = np.zeros_like(x)
    face = np.cross(x[tri[:, 1]] - x[tri[:, 0]], x[tri[:, 2]] - x[tri[:, 0]])
    for k in range(3):
        np.add.at(n, tri[:, k], face)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-20)
    rows, cols, starts, ends = nb
    first = cols[np.minimum(starts, len(cols) - 1)]
    e = x[first] - x
    t = e - np.sum(e * n, axis=1, keepdims=True) * n
    t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-20)
    return t, np.cross(n, t), n


def skin_matrices(glb, record, joints, weights):
    j = glb.json
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
    inv_rig = np.linalg.inv(matrix(record['rig']))
    palette = np.array([inv_rig @ matrix(record['nodes'][name]) for name in names]) @ inverse
    blended = np.einsum('vk,vkij->vij', weights, palette[joints])
    return blended, names


def corrective(glb, mesh, record, joint, iterations, radius, kind):
    a, b, c = HINGES[joint]
    blended, names = skin_matrices(glb, record, mesh['joints'], mesh['weights'])
    hom = np.column_stack((mesh['pos'], np.ones(len(mesh['pos']))))
    lbs = np.einsum('vij,vj->vi', blended, hom)[:, :3]
    inv = mesh['inverse']
    n = len(mesh['unique'])
    # Per welded vertex: average the (identical) split copies.
    def weld(values):
        out = np.zeros((n, values.shape[1]))
        np.add.at(out, inv, values)
        return out / np.bincount(inv, minlength=n)[:, None]
    rest_w, lbs_w = mesh['unique'], weld(lbs)
    nb = neighbours(n, mesh['tri'])
    s_rest = laplacian_smooth(rest_w, nb, iterations)
    s_pose = laplacian_smooth(lbs_w, nb, iterations)
    t0, b0, n0 = vertex_frames(s_rest, mesh['tri'], nb)
    t1, b1, n1 = vertex_frames(s_pose, mesh['tri'], nb)
    ia, ib = names.index(a), names.index(b)
    share = np.zeros(len(mesh['pos']))
    wa = np.zeros(len(mesh['pos']))
    for k in range(4):
        share += mesh['weights'][:, k] * np.isin(mesh['joints'][:, k], [ia, ib])
        wa += mesh['weights'][:, k] * (mesh['joints'][:, k] == ia)
    share = weld(share[:, None])[:, 0]
    own_a = weld(wa[:, None])[:, 0] >= share / 2
    if kind == 'deltamush':
        delta = rest_w - s_rest
        coeff = np.stack([np.sum(delta * t0, 1), np.sum(delta * b0, 1), np.sum(delta * n0, 1)], 1)
        target = s_pose + coeff[:, :1] * t1 + coeff[:, 1:2] * b1 + coeff[:, 2:] * n1
    else:
        # Volume restoring: scale each vertex's offset from its own bone
        # segment back towards its rest length; fully on the outer side of
        # the bend, a quarter in the crease where tissue meets tissue.
        inv_rig = np.linalg.inv(matrix(record['rig']))
        pa, pb, pc = (transform(matrix(record['nodes'][n])[:3, 3][None], inv_rig)[0] for n in (a, b, c))
        ra, rb, rc = (rest_joint(glb, n) for n in (a, b, c))
        def closest(x, s0, s1):
            d = s1 - s0
            t = np.clip(((x - s0) @ d) / (d @ d), 0, 1)
            return s0 + t[:, None] * d
        q = np.where(own_a[:, None], closest(lbs_w, pa, pb), closest(lbs_w, pb, pc))
        qr = np.where(own_a[:, None], closest(rest_w, ra, rb), closest(rest_w, rb, rc))
        d_pose = np.linalg.norm(lbs_w - q, axis=1)
        d_rest = np.linalg.norm(rest_w - qr, axis=1)
        ratio = np.clip(d_rest / np.maximum(d_pose, 1e-4), 1.0, 1.6)
        u, v = (pa - pb) / np.linalg.norm(pa - pb), (pc - pb) / np.linalg.norm(pc - pb)
        outward = -(u + v) / max(np.linalg.norm(u + v), 1e-6)
        e = (lbs_w - q) / np.maximum(d_pose, 1e-6)[:, None]
        x = np.clip((e @ outward + 0.3) / 0.8, 0, 1)
        side = 0.25 + 0.75 * x * x * (3 - 2 * x)
        target = q + (lbs_w - q) * (1 + (ratio - 1) * side)[:, None]
    world_delta = target - lbs_w
    centre = rest_joint(glb, b)
    r = np.linalg.norm(rest_w - centre, axis=1) / radius
    falloff = np.clip(1 - r * r, 0, 1) ** 2
    mask = np.clip((share - 0.5) / 0.4, 0, 1) * falloff
    world_delta *= mask[:, None]
    if kind != 'deltamush':
        world_delta = laplacian_smooth(world_delta, nb, 4)
    # Back to rest space through each split copy's blended skin matrix.
    m3 = blended[:, :3, :3]
    rest_delta = np.linalg.solve(m3, world_delta[inv][:, :, None])[:, :, 0]
    return {'restDelta': rest_delta, 'worldDelta': world_delta, 'mask': mask, 'lbs': lbs_w,
            'target': target}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--capture', type=Path, required=True)
    parser.add_argument('--pose', action='append', required=True,
                        help='RECORD:Joint[,Joint] (one native pose per joint set)')
    parser.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    parser.add_argument('--iterations', type=int, default=12)
    parser.add_argument('--radius', type=float, default=0.13)
    parser.add_argument('--target', choices=['deltamush', 'radial'], default='radial')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    np.seterr(all='ignore')
    glb = Glb(args.glb)
    mesh = welded(glb)
    bind = bind_matrices(glb)
    records = {r['name']: r for r in json.loads((args.capture / 'frames.json').read_text())}
    # Exported positions are the source's, converted (x, y, z)_blender -> (x, z, -y).
    out = {'schema': 'rowplay.explore.correctives.v1', 'glbSha256': glb.sha256, 'target': args.target,
           'iterations': args.iterations,
           'radius': args.radius, 'shapes': {}}
    for spec in args.pose:
        name, joints = spec.split(':')
        record = records[name]
        for joint in joints.split(','):
            result = corrective(glb, mesh, record, joint, args.iterations, args.radius, args.target)
            d = result['restDelta']
            moved = np.linalg.norm(d, axis=1) > 1e-6
            rows = {}
            for p, delta in zip(mesh['pos'][moved], d[moved]):
                key = '%.9g,%.9g,%.9g' % (p[0], -p[2], p[1])
                rows[key] = [float(delta[0]), float(-delta[2]), float(delta[1])]
            a, b, c = HINGES[joint]
            inv_rig = np.linalg.inv(matrix(record['rig']))
            pa, pb, pc = (transform(matrix(record['nodes'][n])[:3, 3][None], inv_rig)[0] for n in (a, b, c))
            u, v = pa - pb, pc - pb
            angle = float(np.degrees(np.arccos(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1))))
            out['shapes']['corrective_' + joint] = {
                'joint': joint, 'pose': name, 'includedAngleDeg': angle, 'bones': [a, b, c],
                'movedSourceVertices': len(rows),
                'maxRestDeltaM': float(np.linalg.norm(d, axis=1).max()),
                'maxWorldDeltaM': float(np.linalg.norm(result['worldDelta'], axis=1).max()),
                'driver': drivers.spec(joint, (a, b, c), record, bind),
                'deltasByBlenderPosition': rows}
            print(joint, name, f'angle {angle:.1f} deg, moved {len(rows)} source vertices, '
                  f'max delta {np.linalg.norm(d, axis=1).max()*1000:.1f} mm')
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(out) + '\n')


if __name__ == '__main__':
    main()
