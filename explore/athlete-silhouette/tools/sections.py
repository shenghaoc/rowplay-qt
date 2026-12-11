# SPDX-License-Identifier: GPL-3.0-or-later
"""Girths of the athlete in its rest pose, measured as an anthropometrist
would: a plane cuts the mesh, the closed loop of the cut that surrounds the
landmark is kept, and the girth is the perimeter of that loop's convex hull
(a tape laid over the skin, which bridges concavities).

Imported by the other tools inside Blender:
- `mesh_arrays(body, coords=None)`: positions, triangles, dominant bone.
- `girths(body, rig, coords=None)`: dict of metres (and a torso profile).
"""
import numpy as np



def mesh_arrays(body, coords=None):
    me = body.data
    me.calc_loop_triangles()
    p = coords if coords is not None else np.array([v.co[:] for v in me.vertices])
    t = np.array([lt.vertices[:] for lt in me.loop_triangles])
    names = {g.index: g.name for g in body.vertex_groups}
    dom = np.array([names[max(v.groups, key=lambda g: g.weight).group] for v in me.vertices])
    return p, t, dom


def plane_basis(normal):
    n = np.asarray(normal, float)
    n = n / np.linalg.norm(n)
    a = np.array([1.0, 0, 0]) if abs(n[0]) < 0.9 else np.array([0, 1.0, 0])
    u = np.cross(n, a)
    u /= np.linalg.norm(u)
    return n, u, np.cross(n, u)


def hull_perimeter(q):
    pts = np.unique(np.round(q, 7), axis=0)
    if len(pts) < 3:
        return 0.0
    pts = pts[np.lexsort((pts[:, 1], pts[:, 0]))]

    def half(seq):
        h = []
        for r in seq:
            while len(h) >= 2 and (h[-1][0] - h[-2][0]) * (r[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (r[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(r)
        return h
    hull = np.array(half(pts)[:-1] + half(pts[::-1])[:-1])
    return float(np.sum(np.linalg.norm(hull - np.roll(hull, -1, axis=0), axis=1)))


def loops(p, t, origin, normal, keep=None):
    """The cut's loops: a list of (points[N,3]) per connected component."""
    n, _, _ = plane_basis(normal)
    d = (p - origin) @ n
    tt = t if keep is None else t[keep]
    sd = np.sign(d[tt])
    crossing = ~((sd > 0).all(1) | (sd < 0).all(1)) & (np.abs(sd).sum(1) == 3)
    tt = tt[crossing]
    parent = {}

    def find(x):
        while parent.setdefault(x, x) != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    point = {}
    for tri in tt:
        es = []
        for a, b in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])):
            if d[a] * d[b] < 0:
                e = (min(a, b), max(a, b))
                if e not in point:
                    s = d[e[0]] / (d[e[0]] - d[e[1]])
                    point[e] = p[e[0]] + (p[e[1]] - p[e[0]]) * s
                es.append(e)
        for e in es[1:]:
            parent[find(es[0])] = find(e)
    groups = {}
    for e, q in point.items():
        groups.setdefault(find(e), []).append(q)
    return [np.array(g) for g in groups.values() if len(g) >= 3]


def girth_at(p, t, origin, normal, keep=None, pick='nearest'):
    """Girth of the loop around `origin` (nearest centroid in the plane)."""
    n, u, v = plane_basis(normal)
    best = None
    for g in loops(p, t, origin, normal, keep):
        q = np.stack(((g - origin) @ u, (g - origin) @ v), axis=1)
        dist = np.linalg.norm(q.mean(0))
        if best is None or dist < best[0]:
            best = (dist, q)
    return (hull_perimeter(best[1]), best[0]) if best else (0.0, None)


def girths(body, rig, coords=None):
    p, t, dom = mesh_arrays(body, coords)
    bone = {b.name: (np.array(b.head_local[:]), np.array(b.tail_local[:])) for b in rig.data.bones}
    out = {}

    def limb(name, part, frac):
        for side in ('Left', 'Right'):
            h, tl = bone[f'athlete{side}{part}']
            out[f'{name}{side}'] = girth_at(p, t, h + (tl - h) * frac, tl - h)[0]

    nh, nt = bone['athleteNeck']
    out['neck'] = girth_at(p, t, nh + (nt - nh) * 0.5, nt - nh)[0]
    # Torso: horizontal cuts. Below the armpit the arms are loops of their
    # own in the A pose, so the loop nearest the body's axis is the torso.
    hips = bone['athleteHips'][0]
    rows, dims = [], {}
    for zz in np.arange(hips[2] - 0.15, 1.36, 0.01):
        o = np.array([0, hips[1], zz])
        best = None
        for g in loops(p, t, o, (0, 0, 1)):
            c = np.linalg.norm(g[:, :2].mean(0) - o[:2])
            if best is None or c < best[0]:
                best = (c, g)
        g = best[1]
        rows.append((round(float(zz), 3), hull_perimeter(g[:, :2])))
        dims[round(float(zz), 3)] = (float(np.ptp(g[:, 0])), float(np.ptp(g[:, 1])))
    out['torsoProfile'] = rows
    H = float(p[:, 2].max())

    def at(frac):
        zz = min(rows, key=lambda r: abs(r[0] - frac * H))[0]
        return zz, dict(rows)[zz], dims[zz]

    def pick(lo, hi, f):
        sel = [r for r in rows if lo * H <= r[0] <= hi * H]
        return f(sel, key=lambda r: r[1])[0]
    # ISAK sites as fractions of stature: mesosternale ~0.72 H (the arm
    # loops separate from the chest up to the armpit, 1.36 m here); the
    # narrowest waist between 0.58 and 0.65 H; gluteal the widest at 0.49-0.545 H.
    zc, out['chest'], (out['chestWidth'], out['chestDepth']) = at(0.72)
    zw = pick(0.58, 0.65, min)
    out['waist'] = dict(rows)[zw]
    out['waistWidth'], out['waistDepth'] = dims[zw]
    zh = pick(0.49, 0.545, max)
    out['hipsGluteal'] = dict(rows)[zh]
    out['hipWidth'], out['hipDepth'] = dims[zh]
    out['levels'] = {'chest': zc, 'waist': zw, 'hips': zh}
    arm = bone['athleteLeftUpperArm'][0]
    limb('upperArmMid', 'UpperArm', 0.5)
    limb('forearmMax', 'Forearm', 0.22)
    limb('thighMid', 'UpperLeg', 0.5)
    limb('calfMax', 'LowerLeg', 0.3)
    out['biacromialJoints'] = float(np.linalg.norm(bone['athleteLeftUpperArm'][0] - bone['athleteRightUpperArm'][0]))
    # Widest breadth across the deltoids, front view, in a band round the
    # shoulder joints (the arms hang out in A pose, so stop at the armpit).
    band = (p[:, 2] > arm[2] - 0.06) & (p[:, 2] < arm[2] + 0.06)
    out['bideltoidRest'] = float(p[band, 0].max() - p[band, 0].min())
    out['stature'] = H
    return out
