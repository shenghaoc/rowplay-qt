# SPDX-License-Identifier: GPL-3.0-or-later
"""Make a scratch athlete .blend with silhouette-level changes (exploration).

    blender -b --factory-startup --python-exit-code 1 assets/replay/authored/rowplay-athlete.blend \
        --python explore/athlete-silhouette/tools/variant.py -- OUT.blend --steps build,suit,hair,shoes

The committed source is opened and never saved. The skeleton, the weights'
groups, the eight roles and the rest pose are kept; the shape keys are
cleared (run tools/blender/athlete_correctives.py on OUT.blend afterwards,
which derives them again from the weights). Each step prints what it did.

Steps (see REPORT.md for why each exists):
  build   soft-tissue volume on the fixed skeleton: displacement along the
          normal from anatomical fields placed on the rest bones
  suit    the kit as a garment: the fabric surface offset and smoothed
          over the body (it bridges hollows), and rolled hems at its edges
  hair    hair with volume, thinning to a clean edge at the hairline
  shoes   a sole lip and a raised lace panel on the existing shoes

This is a prototype of a modelling edit, not a generator: an adopted change
is made by hand in the reviewed .blend (tools/blender/README.md).
"""
import json
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
OUT = Path(argv[0])
STEPS = [s for s in argv[argv.index('--steps') + 1].split(',') if s] if '--steps' in argv else []
RACERBACK = '--racerback' in argv  # ragged at the back: its borders follow mesh edges
SCALE = float(argv[argv.index('--scale') + 1]) if '--scale' in argv else 1.0

body = bpy.data.objects['rowplayAthlete']
rig = bpy.data.objects['rowplay-athlete-root']
me = body.data
ROLES = [m.name for m in me.materials]
FS = '.sculpt_face_set'
HANDS = {9, 10, *range(64, 104)}
HEAD = {2, 3, 4, 5, 7, 8, 17}
FEET = {13, 14, 119, 121}
EYES = {104, 105}
report = {'steps': STEPS}

if me.shape_keys:
    body.shape_key_clear()


def arrays():
    me.update()
    p = np.array([v.co[:] for v in me.vertices])
    n = np.array([v.normal[:] for v in me.vertices])
    e = np.array([ed.vertices[:] for ed in me.edges])
    return p, n, e


def vertex_face_sets():
    """Each vertex's face sets and roles (a vertex on a border has two)."""
    fs = me.attributes[FS].data
    vsets = [set() for _ in me.vertices]
    vroles = [set() for _ in me.vertices]
    for f in me.polygons:
        for v in f.vertices:
            vsets[v].add(fs[f.index].value)
            vroles[v].add(ROLES[f.material_index])
    return vsets, vroles


def smooth_scalar(a, edges, rounds, step=0.5, fixed=None):
    count = len(a)
    deg = np.bincount(edges.ravel(), minlength=count).astype(float)
    for _ in range(rounds):
        tot = np.zeros(count)
        np.add.at(tot, edges[:, 0], a[edges[:, 1]])
        np.add.at(tot, edges[:, 1], a[edges[:, 0]])
        new = a + step * (tot / np.maximum(deg, 1) - a)
        if fixed is not None:
            new[fixed] = a[fixed]
        a = new
    return a


def colocated(p):
    places = {}
    for i, at in enumerate(np.round(p, 6)):
        places.setdefault(tuple(at), []).append(i)
    return [np.array(ids) for ids in places.values() if len(ids) > 1]


def smoothstep(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def apply_normal_offsets(amount, p, n, label):
    for ids in colocated(p):
        amount[ids] = amount[ids].mean()
    new = p + n * amount[:, None]
    for i, v in enumerate(me.vertices):
        v.co = new[i]
    me.update()
    moved = np.abs(amount)
    report[label] = {'verticesMoved': int((moved > 1e-4).sum()), 'maxMm': round(float(moved.max()) * 1000, 2),
                     'meanMovedMm': round(float(moved[moved > 1e-4].mean()) * 1000, 2) if (moved > 1e-4).any() else 0}
    print(label, report[label])


# --- build: anatomical fields ------------------------------------------------
# (name, owner, centre (x for the left side; mirrored), radii, amplitude mm,
# facing). A field moves only skin whose dominant bone is its owner's.
# Rest pose, metres, Blender axes: -y is the front, +y the back, z up. The
# left upper arm's head is at (-0.22, 0.017, 1.481), the left thigh runs
# (-0.103, 0.02, 0.976) to (-0.154, 0.022, 0.504), the lower leg to
# (-0.19, 0.064, 0.08). Facing weights a vertex by how far its normal turns
# toward the given direction (none: every direction).
FIELDS = [
    # Back width: the lats flare below the armpit (the chase camera sees the back).
    ('latissimus', 'torso', (-0.150, 0.065, 1.29), (0.06, 0.07, 0.12), 11, (-0.75, 0.65, 0)),
    ('teresMajor', 'torso', (-0.175, 0.070, 1.37), (0.04, 0.05, 0.05), 6, (-0.6, 0.8, 0)),
    # Neck to shoulder slope: upper and middle trapezius.
    ('trapeziusUpper', 'torso', (-0.095, 0.035, 1.565), (0.06, 0.05, 0.035), 9, (0, 0.35, 1)),
    ('trapeziusMiddle', 'torso', (-0.075, 0.100, 1.46), (0.05, 0.04, 0.07), 5, (0, 1, 0.2)),
    # Rounder shoulder caps.
    ('deltoidLateral', 'shoulder', (-0.250, 0.020, 1.445), (0.035, 0.05, 0.06), 6, (-1, 0, 0.3)),
    ('deltoidPosterior', 'shoulder', (-0.215, 0.080, 1.45), (0.04, 0.035, 0.06), 5, (-0.3, 1, 0)),
    # Two ridges either side of the spine's groove.
    ('erectorSpinae', 'torso', (-0.040, 0.105, 1.16), (0.025, 0.04, 0.13), 5, (0, 1, 0)),
    # Thighs: a rower's quadriceps and hamstrings; no glutes (rowers' hips
    # are proportionally small: Kerr et al. 2007, Z hip girth -0.81).
    ('vastusLateralis', 'leg', (-0.170, 0.015, 0.73), (0.04, 0.05, 0.12), 6, (-1, -0.3, 0)),
    ('vastusMedialis', 'leg', (-0.095, -0.030, 0.585), (0.035, 0.035, 0.05), 6, (1, -0.8, 0)),
    ('rectusFemoris', 'leg', (-0.135, -0.050, 0.76), (0.04, 0.04, 0.12), 4, (0, -1, 0)),
    ('hamstrings', 'leg', (-0.130, 0.080, 0.72), (0.05, 0.04, 0.12), 3, (0, 1, 0)),
    # Calves: the gastrocnemius high and full, the ankle slimmer.
    ('gastrocnemius', 'leg', (-0.165, 0.075, 0.38), (0.045, 0.04, 0.07), 7, (0, 1, 0)),
    ('ankle', 'leg', (-0.185, 0.060, 0.15), (0.04, 0.04, 0.05), -3, None),
    # Forearm: the brachioradialis below the elbow.
    ('brachioradialis', 'arm', (-0.345, -0.015, 1.16), (0.03, 0.03, 0.05), 4, (-0.7, -0.7, 0)),
    # Neck: thicker at its base.
    ('neckBase', 'neck', (-0.045, 0.020, 1.60), (0.03, 0.04, 0.04), 4, (-1, 0.3, 0)),
]


# lean: toward the rower reference where the base is above it (Kerr et al.
# 2007, scaled to 187.6 cm): upper arm 39.1 -> ~34 cm (ref. 32.5), hip
# girth 105.4 -> ~101 (ref. 99.4), chest 115 (ref. 105.5) by a flatter
# front, waist 88.4 (ref. 85.0) by a flatter belly.
LEAN_FIELDS = [
    ('upperArm', 'upperArm', (-0.272, 0.009, 1.35), (0.07, 0.07, 0.11), -8, None),
    ('hip', 'hip', (-0.125, 0.050, 0.93), (0.08, 0.08, 0.07), -6, (-0.6, 0.8, 0)),
    ('chestFront', 'torso', (-0.075, -0.100, 1.37), (0.08, 0.05, 0.08), -5, (0, -1, 0)),
    ('belly', 'torso', (-0.000, -0.110, 1.10), (0.11, 0.05, 0.10), -5, (0, -1, 0)),
]

OWNERS = {
    'upperArm': {'LeftUpperArm', 'RightUpperArm'},
    'hip': {'Hips', 'LeftUpperLeg', 'RightUpperLeg'},
    'torso': {'Hips', 'Spine', 'Chest', 'LeftClavicle', 'RightClavicle'},
    'shoulder': {'LeftClavicle', 'RightClavicle', 'LeftShoulderHalf', 'RightShoulderHalf',
                 'LeftUpperArm', 'RightUpperArm', 'Chest'},
    'arm': {'LeftForearm', 'RightForearm', 'LeftUpperArm', 'RightUpperArm'},
    'leg': {'LeftUpperLeg', 'RightUpperLeg', 'LeftLowerLeg', 'RightLowerLeg', 'Hips'},
    'neck': {'Neck', 'Chest', 'LeftClavicle', 'RightClavicle'},
}


def dominant():
    names = {g.index: g.name for g in body.vertex_groups}
    return np.array([names[max(v.groups, key=lambda g: g.weight).group][len('athlete'):] for v in me.vertices])


def step_build(fields=None, label='build'):
    fields = FIELDS if fields is None else fields
    p, n, e = arrays()
    vsets, _ = vertex_face_sets()
    frozen = np.array([bool(s & (HANDS | HEAD | FEET | EYES)) for s in vsets])
    dom = dominant()
    amount = np.zeros(len(p))
    for name, owner, c, r, amp, facing in fields:
        for side in (1, -1):
            centre = np.array(c) * (side, 1, 1)
            q = (p - centre) / np.array(r)
            w = np.exp(-0.5 * np.sum(q * q, axis=1))
            if facing is not None:
                f = np.array(facing, float) * (side, 1, 1)
                f /= np.linalg.norm(f)
                w *= smoothstep(n @ f, -0.1, 0.7)
            w *= np.isin(dom, list(OWNERS[owner]))
            amount += w * amp / 1000 * SCALE
    amount[frozen] = 0
    amount = smooth_scalar(amount, e, 6, 0.5, fixed=np.where(frozen)[0])
    apply_normal_offsets(amount, p, n, label)


# --- suit: the kit as a garment ----------------------------------------------
GARMENT = {'athlete-fabric', 'athlete-shorts', 'athlete-trim'}
BULK = 0.0035   # fabric over the body, metres
HEM = 0.0015    # a hem's roll above the fabric


def safe_inset(bm, faces, thickness):
    """inset_region, then any new vertex that flew off (inset spikes at
    the sharp corners of a border) is put back at the mean of its old
    neighbours. Returns the new faces and how many were put back."""
    old = set(bm.verts)
    r = bmesh.ops.inset_region(bm, faces=faces, thickness=thickness, depth=0, use_boundary=True,
                               use_even_offset=False, use_outset=False)
    fixed = 0
    for v in set(bm.verts) - old:
        olds = [e.other_vert(v) for e in v.link_edges if e.other_vert(v) in old]
        if olds and min((o.co - v.co).length for o in olds) > 3 * thickness:
            v.co = sum((o.co for o in olds), Vector()) / len(olds)
            fixed += 1
    return set(r['faces']), fixed


def garment_faces(bm):
    return [f for f in bm.faces if ROLES[f.material_index] in GARMENT
            and f[bm.faces.layers.int[FS]] not in FEET]


def step_suit():
    bm = bmesh.new()
    bm.from_mesh(me)
    fsl = bm.faces.layers.int[FS]
    faces = garment_faces(bm)
    face_ids = {f.index for f in faces}
    # The garment's edge: edges between a garment face and a skin face.
    border = [ed for ed in bm.edges if len(ed.link_faces) == 2
              and (ed.link_faces[0].index in face_ids) != (ed.link_faces[1].index in face_ids)]
    report['suitBorderEdges'] = len(border)
    # Two insets inside the garment along its edge: a 1 mm wall, then a
    # 5 mm hem band. The inset keeps the mesh closed; new faces take the
    # material and face set of the face they came from.
    before = len(bm.faces)
    wall, fixed1 = safe_inset(bm, faces, 0.001)
    faces2 = [f for f in bm.faces if ROLES[f.material_index] in GARMENT and f[fsl] not in FEET and f not in wall]
    hem, fixed2 = safe_inset(bm, faces2, 0.005)
    report['suitInsetFixed'] = fixed1 + fixed2
    report['suitFacesAdded'] = len(bm.faces) - before
    bm.verts.index_update()
    bm.faces.index_update()
    # Vertex classes: skin-side edge (on the border, stays), wall top, hem, body.
    garment_all = [f for f in bm.faces if ROLES[f.material_index] in GARMENT and f[fsl] not in FEET]
    gverts = {v for f in garment_all for v in f.verts}
    edge_verts = {v for v in gverts if any(ROLES[f.material_index] not in GARMENT or f[fsl] in FEET
                                           for f in v.link_faces)}
    wall_verts = {v for f in wall for v in f.verts} - edge_verts
    hem_verts = {v for f in hem for v in f.verts} - edge_verts - wall_verts
    gverts, edge_verts, wall_verts, hem_verts = (
        {v.index for v in group} for group in (gverts, edge_verts, wall_verts, hem_verts))
    bm.to_mesh(me)
    bm.free()
    me.update()
    transfer_weights_to_new(before_vertices)
    p, n, e = arrays()
    count = len(p)
    target = np.zeros(count)
    idx = lambda s: np.array(sorted(s), dtype=int)
    g = idx(gverts)
    target[g] = BULK
    target[idx(wall_verts)] = BULK + HEM
    target[idx(hem_verts)] = BULK + HEM
    target[idx(edge_verts)] = 0.0
    # The fabric bridges hollows: offset, then smooth the offset positions
    # over the garment (not the edge), never closer to the skin than 1.5 mm.
    off = p + n * target[:, None]
    gmask = np.zeros(count, bool)
    gmask[g] = True
    gmask[idx(edge_verts)] = False
    gmask[idx(wall_verts)] = False
    deg = np.bincount(e.ravel(), minlength=count).astype(float)
    for _ in range(8):
        tot = np.zeros_like(off)
        np.add.at(tot, e[:, 0], off[e[:, 1]])
        np.add.at(tot, e[:, 1], off[e[:, 0]])
        mean = tot / np.maximum(deg, 1)[:, None]
        cand = off + 0.5 * (mean - off)
        h = np.einsum('ij,ij->i', cand - p, n)
        ok = gmask & (h >= 0.0015)
        off[ok] = cand[ok]
    for ids in colocated(p):
        off[ids] = off[ids].mean(axis=0)
    for i, v in enumerate(me.vertices):
        v.co = off[i]
    me.update()
    h = np.einsum('ij,ij->i', off - p, n)
    report['suit'] = {'garmentVertices': int(len(g)), 'hemVertices': len(hem_verts), 'wallVertices': len(wall_verts),
                      'offsetMm': [round(float(h[gmask].min()) * 1000, 2), round(float(h[gmask].max()) * 1000, 2)]}
    print('suit', report['suit'], report['suitFacesAdded'])


before_vertices = None


def transfer_weights_to_new(old_count):
    """Give every vertex added by an inset the weights of the nearest old
    vertices (inverse distance over the 3 nearest), four at most, normalized."""
    from mathutils.kdtree import KDTree
    old = old_count
    if old is None or old >= len(me.vertices):
        return
    kd = KDTree(old)
    for v in me.vertices[:old]:
        kd.insert(v.co, v.index)
    kd.balance()
    groups = body.vertex_groups
    weights = []
    for v in me.vertices[:old]:
        weights.append({g.group: g.weight for g in v.groups})
    for v in me.vertices[old:]:
        acc = {}
        near = kd.find_n(v.co, 3)
        total = 0
        for co, i, d in near:
            w = 1 / max(d, 1e-5)
            total += w
            for gi, gw in weights[i].items():
                acc[gi] = acc.get(gi, 0) + gw * w
        for g in list(v.groups):
            groups[g.group].remove([v.index])
        top = sorted(acc.items(), key=lambda kv: -kv[1])[:4]
        s = sum(w for _, w in top)
        for gi, w in top:
            groups[gi].add([v.index], w / s, 'REPLACE')


# --- straps: a sleeveless unisuit ------------------------------------------
def step_straps():
    """The top loses its sleeves and its armholes open over the shoulders,
    leaving straps over the trapezius and a scooped back: the sleeve's and
    the shoulder's faces take the skin role. Face roles only (the borders
    follow the mesh's edges); run `suit` after it for the hems."""
    skin = ROLES.index('athlete-skin')
    fs = me.attributes[FS].data
    arm_heads = [np.array(rig.data.bones[f'athlete{s}UpperArm'].head_local[:]) for s in ('Left', 'Right')]
    changed = 0
    for f in me.polygons:
        role = ROLES[f.material_index]
        if role not in ('athlete-fabric', 'athlete-trim'):
            continue
        c = np.array(f.center[:])
        sleeve = fs[f.index].value in (20, 21)
        # Armhole: within 12 cm of the shoulder joint and outside the strap
        # (|x| > 0.115 m), or the upper back's sides below the strap
        # (racerback: |x| > 0.09 m behind the body's mid-plane, above 1.36 m).
        near = min(np.linalg.norm(c - h) for h in arm_heads) < 0.12
        armhole = near and abs(c[0]) > 0.115
        racer = RACERBACK and c[1] > 0.06 and abs(c[0]) > 0.09 and c[2] > 1.33 and fs[f.index].value == 1
        if sleeve or armhole or racer:
            f.material_index = skin
            changed += 1
    me.update()
    report['straps'] = {'facesToSkin': changed}
    print('straps', report['straps'])


# --- hair --------------------------------------------------------------------
HAIR_CROWN = 0.013   # metres on top
HAIR_SIDE = 0.004    # over the ears and at the nape (a short, faded cut)


def relax_hairline():
    """Straighten the stepped hairline: the vertices of the border between
    hair and skin slide along the border's own line (1D smoothing, 12
    rounds), projected back onto the head's surface, at most 6 mm each."""
    from mathutils.bvhtree import BVHTree
    bm = bmesh.new()
    bm.from_mesh(me)
    tree = BVHTree.FromBMesh(bm)
    border = [e for e in bm.edges if len(e.link_faces) == 2 and
              (ROLES[e.link_faces[0].material_index] == 'athlete-hair') !=
              (ROLES[e.link_faces[1].material_index] == 'athlete-hair')]
    nbr = {}
    for e in border:
        a, b = e.verts
        nbr.setdefault(a, []).append(b)
        nbr.setdefault(b, []).append(a)
    start = {v: v.co.copy() for v in nbr}
    for _ in range(12):
        new = {}
        for v, ns in nbr.items():
            if len(ns) == 2:
                new[v] = v.co * 0.5 + (ns[0].co + ns[1].co) * 0.25
        for v, co in new.items():
            hit = tree.find_nearest(co)[0]
            if hit is not None and (hit - start[v]).length < 0.006:
                v.co = hit
    moved = max((v.co - start[v]).length for v in nbr)
    bm.to_mesh(me)
    bm.free()
    me.update()
    report['hairlineVertices'] = len(nbr)
    report['hairlineMaxMoveMm'] = round(moved * 1000, 2)


def step_hair():
    relax_hairline()
    bm = bmesh.new()
    bm.from_mesh(me)
    hair = [f for f in bm.faces if ROLES[f.material_index] == 'athlete-hair']
    before = len(bm.verts)
    _, report['hairInsetFixed'] = safe_inset(bm, hair, 0.004)
    bm.verts.index_update()
    hverts = {v for f in bm.faces if ROLES[f.material_index] == 'athlete-hair' for v in f.verts}
    edge = {v for v in hverts if any(ROLES[f.material_index] != 'athlete-hair' for f in v.link_faces)}
    hverts, edge = {v.index for v in hverts}, {v.index for v in edge}
    bm.to_mesh(me)
    bm.free()
    me.update()
    transfer_weights_to_new(before)
    p, n, e = arrays()
    count = len(p)
    hv = np.array(sorted(hverts))
    ev = np.array(sorted(edge))
    # Distance from the hairline over the scalp's edges.
    dist = np.full(count, np.inf)
    dist[ev] = 0
    inside = np.zeros(count, bool)
    inside[hv] = True
    a, b = e[:, 0], e[:, 1]
    length = np.linalg.norm(p[a] - p[b], axis=1)
    for _ in range(80):
        np.minimum.at(dist, a, np.where(inside[a], dist[b] + length, np.inf))
        np.minimum.at(dist, b, np.where(inside[b], dist[a] + length, np.inf))
    head = rig.data.bones['athleteHead']
    top = np.array(head.tail_local[:])
    # Volume rises from nothing at the hairline over 3 cm; full on top
    # (normals facing up), faded over the ears and the nape.
    rise = smoothstep(dist, 0.0, 0.03)
    up = smoothstep(n[:, 2], 0.15, 0.85)
    amount = np.zeros(count)
    amount[hv] = rise[hv] * (HAIR_SIDE + (HAIR_CROWN - HAIR_SIDE) * up[hv])
    # A little irregularity on top, so the outline is not a dome.
    rng = np.random.default_rng(20261211)
    dirs = rng.normal(size=(10, 3))
    dirs /= np.linalg.norm(dirs, axis=1)[:, None]
    tuft = sum(np.cos(((p - top) @ d) * 110 + rng.uniform(0, 6.3)) for d in dirs) / 10
    amount[hv] *= 1 + 0.18 * tuft[hv] * up[hv]
    amount[ev] = 0
    amount = smooth_scalar(amount, e, 2, 0.5, fixed=np.concatenate([ev, np.where(~inside)[0]]))
    apply_normal_offsets(amount, p, n, 'hair')


# --- shoes -------------------------------------------------------------------
def step_shoes():
    """A sole lip (welt) round the shoe a little above its bottom, and the
    instep raised into a lace panel. Nothing goes below the shoe's lowest
    point, so the sole contact on the footplate is unchanged."""
    p, n, e = arrays()
    vsets, vroles = vertex_face_sets()
    shoe = np.array([bool(s & {119, 121}) for s in vsets])
    amount = np.zeros(len(p))
    lowest = p[shoe, 2].min()
    zrel = p[:, 2] - lowest
    side = np.abs(n[:, 2]) < 0.6
    # Welt: a 2.5 mm lip in a band 8-16 mm above the bottom, facing out.
    welt = smoothstep(zrel, 0.006, 0.010) * (1 - smoothstep(zrel, 0.014, 0.018))
    amount += np.where(shoe & side, 0.0025 * welt, 0)
    # Lace panel: the top of the shoe's front half, raised 2 mm.
    for sx in (-1, 1):
        foot = rig.data.bones['athleteLeftFoot' if sx < 0 else 'athleteRightFoot']
        h, t = np.array(foot.head_local[:]), np.array(foot.tail_local[:])
        axis = t - h
        along = ((p - h) @ axis) / (axis @ axis)
        lace = shoe & (n[:, 2] > 0.5) & (along > 0.15) & (along < 0.75) & (np.sign(p[:, 0]) == sx)
        amount += np.where(lace, 0.002, 0)
    report['shoesLowestZ'] = float(lowest)
    apply_normal_offsets(amount, p, n, 'shoes')
    p2 = np.array([v.co[:] for v in me.vertices])
    report['shoesLowestZAfter'] = float(p2[shoe, 2].min())


for step in STEPS:
    before_vertices = len(me.vertices)
    {'build': step_build, 'lean': lambda: step_build(LEAN_FIELDS, 'lean'), 'suit': step_suit, 'hair': step_hair, 'straps': step_straps, 'shoes': step_shoes}[step]()

me.calc_loop_triangles()
report['vertices'] = len(me.vertices)
report['triangles'] = len(me.loop_triangles)
OUT.parent.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=str(OUT), compress=True, copy=True)
Path(str(OUT) + '.json').write_text(json.dumps(report, indent=1))
print('VARIANT', json.dumps({k: report[k] for k in ('steps', 'vertices', 'triangles')}))
