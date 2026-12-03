#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Like-for-like deformation table: every variant, joint and captured phase.

Exploration tool, numpy only. It skins each variant on the CPU with the joint
matrices Qt reported for every chase record of one capture (the skeleton is
the same for every variant; only weights and shapes differ), applies the
corrective shapes with the weights their drivers give at that frame
(`drivers.py`, the arithmetic the QML probe runs), and measures, per joint:

- thin: the share of the joint's skin below 0.8 of its rest thickness
  (distance to the vertex's own bone segment, posed over rest);
- stretched: the share of the same skin's area whose largest principal
  stretch exceeds 2;
- folded: the share of the same skin's area whose posed triangle faces away
  from where its skinning would turn it (the rest normal carried by the
  triangle's mean blended skin matrix): skin turned over itself in a crease.

The skin set of a joint is fixed by the baseline's weights (within 8 cm of the
joint, mostly the joint's two bones), so every variant is measured on the
same vertices and triangles.

`--helpers` adds CPU-only shoulder prototypes on a scratch copy of the
baseline skin (nothing is exported): a half-angle helper joint, a twist split
(twist-free shoulder frame plus a mid-humerus twist joint) and both together.
Their joint matrices derive from Qt's clavicle and upper-arm matrices. The
twist split first ran on the whole upper-arm group (`helper-twist-all`,
`helper-both-all`); that group also covers lat and armpit skin up to 20 cm from
the arm axis, which it twisted and swelled, so the kept prototypes split only
the arm's own skin (within 5-7 cm of the rest arm axis, smoothly).

`collateral` counts what the near-joint sets cannot see: over every triangle
of the shoulder, upper-arm, chest and torso regions (both sides), the area
share stretched over 2x, and expanded over 2x or compressed below half in area.

    python3 likeforlike.py --capture CAP --variant baseline=GLB_OR_BUILD_DIR \
        [--variant NAME=DIR ...] [--helpers] [--log NAME=GATE_LOG ...] \
        [--heat DIR --heat-names ski-pull,...] --out JSON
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
from audit_athlete import stretch, triangle_metrics  # noqa: E402
from deform_metrics import HINGES, morph_weights, rest_joint, segment_distance  # noqa: E402
import drivers  # noqa: E402
from joint_rotations import PAIRS, bind_matrices, swing_twist  # noqa: E402

JOINTS = ['LeftElbow', 'LeftKnee', 'LeftShoulder', 'LeftWrist',
          'RightElbow', 'RightKnee', 'RightShoulder', 'RightWrist']
GREY = np.array([0.80, 0.80, 0.80])


class Skin:
    """One variant: concatenated rest mesh, skin weights and morph deltas."""

    def __init__(self, path):
        path = Path(path)
        glb_path = path / 'rowplay-athlete.glb' if path.is_dir() else path
        corrective = path / 'correctives.json' if path.is_dir() else None
        self.glb = Glb(glb_path)
        j = self.glb.json
        self.names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
        ibm = self.glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.ibm = ibm
        pos, jn, wt, tri, deltas = [], [], [], [], []
        offset = 0
        prims = j['meshes'][0]['primitives']
        targets = len(prims[0].get('targets', []))
        for p in prims:
            a = p['attributes']
            x = self.glb.accessor(a['POSITION']).astype(float)
            pos.append(x)
            jn.append(self.glb.accessor(a['JOINTS_0']).astype(int))
            wt.append(self.glb.accessor(a['WEIGHTS_0']).astype(float))
            tri.append(self.glb.accessor(p['indices']).reshape(-1, 3) + offset)
            if len(p.get('targets', [])) != targets:
                raise ValueError('primitives disagree on their morph targets')
            deltas.append([self.glb.accessor(t['POSITION']).astype(float) for t in p.get('targets', [])])
            offset += len(x)
        self.rest = np.concatenate(pos)
        self.joints = np.concatenate(jn)
        self.weights = np.concatenate(wt)
        self.tri = np.concatenate(tri)
        self.deltas = [np.concatenate([d[k] for d in deltas]) for k in range(targets)]
        self.shapes, self.drivers = [], []
        if targets:
            spec = json.loads(corrective.read_text())['shapes']
            names = j['meshes'][0].get('extras', {}).get('targetNames') or sorted(spec)
            if sorted(names) != sorted(spec) or len(names) != targets:
                raise ValueError('morph targets do not match correctives.json')
            self.shapes = list(names)
            self.drivers = [spec[n]['driver'] for n in names]
        self.sha256 = self.glb.sha256

    def palette(self, record):
        inv_rig = np.linalg.inv(matrix(record['rig']))
        return np.array([inv_rig @ matrix(record['nodes'][n]) for n in self.names]) @ self.ibm

    def morph_weights(self, record):
        return [drivers.weight(d, record) for d in self.drivers]


def lbs(rest, joints, weights, palette):
    hom = np.column_stack((rest, np.ones(len(rest))))
    posed = np.zeros((len(rest), 4))
    for k in range(joints.shape[1]):
        posed += weights[:, k, None] * np.einsum('nij,nj->ni', palette[joints[:, k]], hom)
    return posed[:, :3]


def joint_sets(base):
    """Per joint: the baseline's near vertices, own segment, rest distance, triangles."""
    sets = {}
    for joint in JOINTS:
        a, b, c = HINGES[joint]
        ia, ib = base.names.index(a), base.names.index(b)
        wa = (base.weights * (base.joints == ia)).sum(1)
        wb = (base.weights * (base.joints == ib)).sum(1)
        ra, rb, rc = (rest_joint(base.glb, n) for n in (a, b, c))
        near = (wa + wb > 0.5) & (np.linalg.norm(base.rest - rb, axis=1) < 0.08)
        idx = np.flatnonzero(near)
        own_a = (wa >= wb)[idx]
        d_rest = np.where(own_a, segment_distance(base.rest[idx], ra, rb), segment_distance(base.rest[idx], rb, rc))
        tri = base.tri[near[base.tri].all(1)]
        sets[joint] = {'idx': idx, 'own_a': own_a, 'd_rest': np.maximum(d_rest, 1e-4), 'tri': tri,
                       'area': triangle_metrics(base.rest, tri)[0], 'bones': (a, b, c)}
    return sets


COLLATERAL = ('shoulders', 'upper_arms', 'chest', 'torso')


def collateral_set(base):
    from audit_athlete import region
    dominant = base.joints[np.arange(len(base.weights)), np.argmax(base.weights, axis=1)]
    labels = np.array([region(base.names[i]) for i in dominant])
    inside = np.isin(labels, COLLATERAL)
    tri = base.tri[inside[base.tri].all(1)]
    return {'tri': tri, 'area': triangle_metrics(base.rest, tri)[0]}


def collateral(cset, rest, posed):
    small, large, valid = stretch(rest, posed, cset['tri'])
    area = cset['area'] * valid
    ratio = small * large
    total = area.sum()
    return {'stretched': float(area[large > 2].sum() / total),
            'expanded': float(area[ratio > 2].sum() / total),
            'compressed': float(area[ratio < .5].sum() / total)}


def blended_linear(joints, weights, palette):
    """Per vertex: the 3x3 part of its blended skin matrix."""
    lin = palette[:, :3, :3]
    out = np.zeros((len(joints), 3, 3))
    for k in range(joints.shape[1]):
        out += weights[:, k, None, None] * lin[joints[:, k]]
    return out


def folded(tri, rest_in, posed, blend):
    """Area share (rest area) of triangles turned over against their skinning."""
    def normal(x):
        return np.cross(x[tri[:, 1]] - x[tri[:, 0]], x[tri[:, 2]] - x[tri[:, 0]])
    b = blend[tri].mean(1)
    cof = np.linalg.det(b)[:, None, None] * np.linalg.inv(b).transpose(0, 2, 1)
    n_rest = normal(rest_in)
    expected = np.einsum('nij,nj->ni', cof, n_rest)
    area = np.linalg.norm(n_rest, axis=1)
    return float(area[(normal(posed) * expected).sum(1) < 0].sum() / area.sum())


def measure(sets, rest, posed, record, rest_in=None, blend=None):
    inv_rig = np.linalg.inv(matrix(record['rig']))
    out, ratios = {}, {}
    for joint, s in sets.items():
        a, b, c = s['bones']
        pa, pb, pc = (transform(matrix(record['nodes'][n])[:3, 3][None], inv_rig)[0] for n in (a, b, c))
        p = posed[s['idx']]
        d = np.where(s['own_a'], segment_distance(p, pa, pb), segment_distance(p, pb, pc))
        ratio = d / s['d_rest']
        small, large, valid = stretch(rest, posed, s['tri'])
        area = s['area'] * valid
        out[joint] = {'thin': float((ratio < .8).mean()), 'p05': float(np.percentile(ratio, 5)),
                      'stretched': float(area[large > 2].sum() / area.sum()),
                      'vertices': int(len(ratio)), 'triangles': int(len(s['tri']))}
        if blend is not None:
            out[joint]['folded'] = folded(s['tri'], rest if rest_in is None else rest_in, posed, blend)
        ratios[joint] = ratio
    return out, ratios


# ------------------------------------------------------------ shoulder prototypes

def quat(r):
    w = np.sqrt(max(0.0, 1 + np.trace(r))) / 2
    v = np.array([np.copysign(np.sqrt(max(0.0, 1 + r[0, 0] - r[1, 1] - r[2, 2])) / 2, r[2, 1] - r[1, 2]),
                  np.copysign(np.sqrt(max(0.0, 1 - r[0, 0] + r[1, 1] - r[2, 2])) / 2, r[0, 2] - r[2, 0]),
                  np.copysign(np.sqrt(max(0.0, 1 - r[0, 0] - r[1, 1] + r[2, 2])) / 2, r[1, 0] - r[0, 1])])
    return w, v


def axis_angle(axis, angle):
    axis = axis / max(np.linalg.norm(axis), 1e-12)
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def fraction(r, f):
    """The rotation r scaled to fraction f of its angle (slerp from identity)."""
    w, v = quat(r)
    angle = 2 * np.arctan2(np.linalg.norm(v), w)
    return axis_angle(v, angle * f) if np.linalg.norm(v) > 1e-12 else np.eye(3)


def swing_twist_split(r, axis):
    w, v = quat(r)
    p = (v @ axis) * axis
    n = np.hypot(w, np.linalg.norm(p))
    twist_angle = 2 * np.arctan2(v @ axis, w) if n > 1e-12 else 0.0
    twist = axis_angle(axis, twist_angle)
    return r @ twist.T, twist  # r = swing @ twist


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


class Helpers:
    """CPU-only shoulder rigs on a copy of the baseline skin (6 virtual joints)."""

    MODES = ('helper-half', 'helper-twist', 'helper-both', 'helper-twist-all', 'helper-both-all')

    def __init__(self, base, mode):
        self.base, self.mode = base, mode
        whole_group = mode.endswith('-all')
        mode = mode.removesuffix('-all')
        self.kind = mode
        self.bind = bind_matrices(base.glb)
        n = len(base.rest)
        extra = []  # (side, kind) of each virtual joint, appended after the skin's joints
        cols = [[] for _ in range(n)]
        for v in range(n):
            cols[v] = {int(j): float(w) for j, w in zip(base.joints[v], base.weights[v]) if w > 0}
        self.sides = {}
        for side in ('Left', 'Right'):
            p, u, f = f'v4{side}Clavicle', f'v4{side}UpperArm', f'v4{side}Forearm'
            ip, iu = base.names.index(p), base.names.index(u)
            base_index = len(base.names) + len(extra)
            ih, iu0, iuh = base_index, base_index + 1, base_index + 2
            extra += [(side, 'helper'), (side, 'twistFree'), (side, 'halfTwist')]
            head, tip = self.bind[u][:3, 3], self.bind[f][:3, 3]
            length = np.linalg.norm(tip - head)
            axis_model = (tip - head) / length
            # The arm's own skin: near the rest arm axis (or the whole group).
            arm = np.ones(n) if whole_group else 1 - smoothstep(0.05, 0.07, segment_distance(base.rest, head, tip))
            self.sides[side] = {'p': p, 'u': u, 'f': f, 'iu': iu, 'ih': ih, 'iu0': iu0, 'iuh': iuh,
                                'axis': drivers.orthonormal(self.bind[u]).T @ axis_model}
            for v in range(n):
                w = cols[v]
                wp, wu = w.get(ip, 0.0), w.get(iu, 0.0)
                if mode in ('helper-half', 'helper-both') and wp > 0 and wu > 0:
                    pair, s = wp + wu, wu / (wp + wu)
                    w.pop(ip, None)
                    w.pop(iu, None)
                    if s <= 0.5:
                        w[ip], w[ih] = pair * (1 - 2 * s), pair * 2 * s
                    else:
                        w[ih], w[iu] = pair * (2 - 2 * s), pair * (2 * s - 1)
                    wu = w.get(iu, 0.0)
                if mode in ('helper-twist', 'helper-both') and wu > 0 and arm[v] > 0:
                    t = float((base.rest[v] - head) @ axis_model / length)
                    g = float(smoothstep(0.1, 0.9, t))
                    split, keep = wu * arm[v], wu * (1 - arm[v])
                    w.pop(iu)
                    if g <= 0.5:
                        w[iu0], w[iuh], w[iu] = split * (1 - 2 * g), split * 2 * g, keep
                    else:
                        w[iuh], w[iu] = split * (2 - 2 * g), split * (2 * g - 1) + keep
                cols[v] = {j: x for j, x in w.items() if x > 1e-7}
        self.extra = extra
        k = max(len(c) for c in cols)
        self.joints = np.zeros((n, k), dtype=int)
        self.weights = np.zeros((n, k))
        for v, c in enumerate(cols):
            for slot, (j, x) in enumerate(sorted(c.items(), key=lambda e: -e[1])):
                self.joints[v, slot], self.weights[v, slot] = j, x
        self.max_influences = int((self.weights > 0).sum(1).max())
        self.over_four = int(((self.weights > 0).sum(1) > 4).sum())
        if not np.allclose(self.weights.sum(1), base.weights.sum(1), atol=1e-5):
            raise ValueError('the split changed a vertex total')

    def palette(self, record):
        base = self.base.palette(record)
        inv_rig = np.linalg.inv(matrix(record['rig']))
        extra = []
        self.check = 0.0
        for side, kind in self.extra:
            s = self.sides[side]
            mp, mu = matrix(record['nodes'][s['p']]), matrix(record['nodes'][s['u']])
            l_bind = np.linalg.inv(self.bind[s['p']]) @ self.bind[s['u']]
            delta = np.linalg.inv(l_bind) @ (np.linalg.inv(mp) @ mu)
            r = drivers.orthonormal(delta)
            swing, twist = swing_twist_split(r, s['axis'])
            if kind == 'helper':
                rv = fraction(r if self.kind == 'helper-half' else swing, 0.5)
            elif kind == 'twistFree':
                rv = swing
            else:
                rv = swing @ fraction(twist, 0.5)
            d = np.eye(4)
            d[:3, :3], d[:3, 3] = rv, delta[:3, 3]
            full = np.eye(4)
            full[:3, :3], full[:3, 3] = r, delta[:3, 3]
            # Self-check: the full rotation rebuilds Qt's own upper-arm matrix.
            self.check = max(self.check, float(np.abs(mp @ l_bind @ full - mu).max()))
            extra.append(inv_rig @ mp @ l_bind @ d @ self.base.ibm[s['iu']])
        return np.concatenate([base, np.array(extra)])


# ------------------------------------------------------------ heat meshes

def heat_colours(sets, n, ratios):
    value = np.zeros(n)
    for joint, s in sets.items():
        v = np.clip(np.log2(ratios[joint]) / np.log2(1.5), -1, 1)
        cur = value[s['idx']]
        value[s['idx']] = np.where(np.abs(v) > np.abs(cur), v, cur)
    col = np.tile(GREY, (n, 1))
    blue, red = np.array([0.10, 0.25, 0.95]), np.array([0.95, 0.15, 0.10])
    neg, pos = value < 0, value > 0
    col[neg] = GREY + (-value[neg])[:, None] * (blue - GREY)
    col[pos] = GREY + value[pos][:, None] * (red - GREY)
    return col


def main():
    np.seterr(all='ignore')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--capture', type=Path, required=True)
    parser.add_argument('--variant', action='append', required=True, help='NAME=GLB or build dir')
    parser.add_argument('--helpers', action='store_true')
    parser.add_argument('--log', action='append', default=[], help='NAME=gate.log: compare driver weights')
    parser.add_argument('--heat', type=Path, help='write heat-map meshes (heat_sheet.py format) here')
    parser.add_argument('--heat-names', default='')
    parser.add_argument('--heat-focus', default='v4LeftUpperArm', help='joint the heat tiles centre on')
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    records = [r for r in json.loads((args.capture / 'frames.json').read_text()) if r['name'].endswith('-chase')]
    variants = [v.split('=', 1) for v in args.variant]
    skins = {name: Skin(path) for name, path in variants}
    base = skins[variants[0][0]]
    for name, skin in skins.items():
        if skin.rest.shape != base.rest.shape or not np.array_equal(skin.rest, base.rest) \
                or not np.array_equal(skin.tri, base.tri):
            raise ValueError(f'{name}: rest mesh differs from the baseline (vertex order or topology)')
    sets = joint_sets(base)
    cset = collateral_set(base)
    rigs = {name: skin for name, skin in skins.items()}
    if args.helpers:
        rigs.update({mode: Helpers(base, mode) for mode in Helpers.MODES})
    logs = {}
    for item in args.log:
        name, path = item.split('=', 1)
        logs[name] = morph_weights(Path(path).read_text())
    bind = bind_matrices(base.glb)
    heat = set(filter(None, args.heat_names.split(',')))
    result = {'schema': 'rowplay.explore.likeforlike.v1', 'capture': args.capture.name,
              'variants': {}, 'phases': [], 'driverCheck': {}}
    for name, rig in rigs.items():
        info = {'kind': 'helper' if isinstance(rig, Helpers) else 'glb'}
        if isinstance(rig, Skin):
            info.update({'glbSha256': rig.sha256, 'shapes': rig.shapes})
        else:
            info.update({'maxInfluences': rig.max_influences, 'verticesOverFour': rig.over_four})
        result['variants'][name] = info
    for record in records:
        phase = record['name'].removesuffix('-chase')
        row = {'phase': phase, 'angles': {}, 'rotations': {}, 'variants': {}}
        for joint in JOINTS:
            row['angles'][joint] = drivers.included_angle_deg(record, *HINGES[joint])
        for label, p, c, t in PAIRS:
            row['rotations'][label] = swing_twist(bind, record, p, c, t)
        for name, rig in rigs.items():
            if isinstance(rig, Helpers):
                palette = rig.palette(record)
                rest = base.rest
                posed = lbs(rest, rig.joints, rig.weights, palette)
                entry = {'selfCheck': rig.check}
            else:
                mw = rig.morph_weights(record)
                rest = rig.rest + sum((w * d for w, d in zip(mw, rig.deltas)), np.zeros_like(rig.rest))
                palette = rig.palette(record)
                posed = lbs(rest, rig.joints, rig.weights, palette)
                entry = {'morphWeights': dict(zip(rig.shapes, mw))}
                if name in logs and record['name'] in logs[name]:
                    native = logs[name][record['name']]
                    err = float(np.abs(np.array(native) - np.array(mw)).max())
                    result['driverCheck'].setdefault(name, []).append(err)
            if not np.isfinite(posed).all():
                raise ValueError(f'{name} {phase}: non-finite skinned positions')
            blend = blended_linear(rig.joints, rig.weights, palette)
            entry['joints'], ratios = measure(sets, base.rest, posed, record, rest, blend)
            entry['collateral'] = collateral(cset, base.rest, posed)
            row['variants'][name] = entry
            if args.heat and phase in heat:
                out = args.heat / name
                out.mkdir(parents=True, exist_ok=True)
                blender = np.column_stack((posed[:, 0], -posed[:, 2], posed[:, 1]))
                inv_rig = np.linalg.inv(matrix(record['rig']))
                f = transform(matrix(record['nodes'][args.heat_focus])[:3, 3][None], inv_rig)[0]
                np.savez_compressed(out / f'{phase}.npz', verts=blender.astype(np.float32),
                                    faces=base.tri.astype(np.int32),
                                    colours=heat_colours(sets, len(posed), ratios).astype(np.float32),
                                    focus=np.array([f[0], -f[2], f[1]], dtype=np.float32))
        result['phases'].append(row)
    for name, errors in result['driverCheck'].items():
        result['driverCheck'][name] = {'frames': len(errors), 'maxAbsDifference': max(errors)}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=1) + '\n')
    names = list(rigs)
    for joint in JOINTS[:4]:
        print(f'\n{joint}: thin <0.8 % / stretched >2x % / folded %')
        print('phase'.ljust(15) + 'angle'.rjust(6) + ''.join(n[:14].rjust(15) for n in names))
        for row in result['phases']:
            cells = [f"{row['variants'][n]['joints'][joint]['thin']*100:4.1f}/{row['variants'][n]['joints'][joint]['stretched']*100:4.1f}/{row['variants'][n]['joints'][joint]['folded']*100:3.1f}"
                     for n in names]
            print(row['phase'].ljust(15) + f"{row['angles'][joint]:6.0f}" + ''.join(c.rjust(15) for c in cells))
    print('\ncollateral (shoulder, upper-arm, chest, torso area): stretched >2x / expanded >2x / compressed <0.5, %')
    print('phase'.ljust(15) + ''.join(n[:15].rjust(16) for n in names))
    for row in result['phases']:
        cells = [f"{row['variants'][n]['collateral']['stretched']*100:4.1f}/{row['variants'][n]['collateral']['expanded']*100:4.1f}/{row['variants'][n]['collateral']['compressed']*100:4.1f}"
                 for n in names]
        print(row['phase'].ljust(15) + ''.join(c.rjust(16) for c in cells))
    for name, check in result['driverCheck'].items():
        print('driver check', name, check)
    for name, info in result['variants'].items():
        if info['kind'] == 'helper':
            print(name, 'max influences', info['maxInfluences'], 'vertices over four', info['verticesOverFour'])


if __name__ == '__main__':
    main()
