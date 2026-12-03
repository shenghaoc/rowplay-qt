# SPDX-License-Identifier: GPL-3.0-or-later
"""Bake deterministic look data into the athlete's `Albedo` vertex colours.

Exploration tool; it writes a scratch .blend and never touches the
committed source. Run with Blender 5.3.0::

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete/tools/bake_vertex_look.py -- \
        --output scratch/NAME.blend --report build/NAME/bake.json [--ao] [--features ...]

`--regions` only prints face-set centroids (rest pose, Blender axes).

Ambient occlusion is short-range and computed in the rest pose with a fixed,
cosine-weighted Fibonacci hemisphere and a BVH ray cast, so it is
reproducible to the bit and has no sampling noise between runs. Tints are
smooth procedural fields around rig landmarks and face-set regions. No
image, texture, scan or generated data is involved: the result is still the
single reviewed vertex-colour attribute the exporter accepts.
"""
import argparse
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

GOLDEN = math.pi * (3 - math.sqrt(5))


def args_after_dashes():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path)
    parser.add_argument('--report', type=Path)
    parser.add_argument('--regions', action='store_true')
    parser.add_argument('--ao', action='store_true')
    parser.add_argument('--ao-distance', type=float, default=0.05)
    parser.add_argument('--ao-strength', type=float, default=0.75)
    parser.add_argument('--ao-floor', type=float, default=0.45)
    parser.add_argument('--rays', type=int, default=96)
    parser.add_argument('--features', default='',
                        help='comma list: redness,lips,brows,hairline,iris')
    parser.add_argument('--profile', choices=sorted(PROFILES), default='v1',
                        help='brow and lip shape: v1 (the first report), v2 (tuned) or v3 (v2, lip hue)')
    return parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])


def face_sets(mesh):
    fs = mesh.attributes['.sculpt_face_set']
    return [fs.data[p.index].value for p in mesh.polygons]


def vertex_regions(mesh, sets):
    counts = defaultdict(lambda: defaultdict(int))
    for p, s in zip(mesh.polygons, sets):
        for v in p.vertices:
            counts[v][s] += 1
    return [max(counts[i].items(), key=lambda kv: (kv[1], -kv[0]))[0] for i in range(len(mesh.vertices))]


def hemisphere(n):
    out = []
    for i in range(n):
        u = (i + 0.5) / n
        r = math.sqrt(u)
        phi = i * GOLDEN
        out.append((r * math.cos(phi), r * math.sin(phi), math.sqrt(max(0.0, 1 - u))))
    return out


def frame(normal):
    helper = Vector((0, 0, 1)) if abs(normal.z) < 0.9 else Vector((1, 0, 0))
    t = normal.cross(helper).normalized()
    return t, normal.cross(t)


def bake_ao(mesh, distance, rays):
    verts = [v.co.copy() for v in mesh.vertices]
    tree = BVHTree.FromPolygons(verts, [tuple(p.vertices) for p in mesh.polygons], all_triangles=False)
    pattern = hemisphere(rays)
    ao = []
    for v in mesh.vertices:
        n = v.normal.normalized()
        t, b = frame(n)
        # A per-vertex rotation of the pattern (deterministic, from the index)
        # breaks up banding between neighbours without random numbers.
        a = (v.index * 0.618034) % 1.0 * 2 * math.pi
        ca, sa = math.cos(a), math.sin(a)
        origin = v.co + n * 2e-4
        open_weight = 0.0
        for x, y, z in pattern:
            xr, yr = ca * x - sa * y, sa * x + ca * y
            d = (t * xr + b * yr + n * z).normalized()
            hit = tree.ray_cast(origin, d, distance)
            if hit[0] is None:
                open_weight += 1.0
            else:
                # Near hits occlude fully; far ones fade out (no hard edge).
                open_weight += min(1.0, hit[3] / distance) ** 2
        ao.append(open_weight / rays)
    return ao


def smooth(mesh, values, rounds=2):
    neighbours = defaultdict(set)
    for e in mesh.edges:
        a, b = e.vertices
        neighbours[a].add(b)
        neighbours[b].add(a)
    for _ in range(rounds):
        values = [0.5 * values[i] + 0.5 * sum(values[j] for j in neighbours[i]) / max(1, len(neighbours[i]))
                  for i in range(len(values))]
    return values


def bell(d, radius):
    x = max(0.0, 1.0 - (d / radius) ** 2)
    return x * x


def landmarks(rig):
    bones = rig.data.bones
    head = lambda name: bones[name].head_local.copy()
    tail = lambda name: bones[name].tail_local.copy()
    marks = {}
    for side in ('Left', 'Right'):
        marks[side + 'Knee'] = head('v4' + side + 'LowerLeg')
        marks[side + 'Elbow'] = head('v4' + side + 'Forearm')
        marks[side + 'Knuckles'] = [head('v4' + side + d + 'Proximal') for d in ('Index', 'Middle', 'Ring', 'Pinky')]
    marks['Head'] = head('v4Head')
    marks['HeadTail'] = tail('v4Head')
    return marks


def srgb_to_linear(hex_colour):
    c = [int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]


# Light-scheme palette (qml/RowPlay/Theme.qml at the snapshot). Vertex colours
# multiply the material's linear base colour, so a target colour on a skin
# vertex is the ratio of the linear colours. This couples the bake to the
# palette; the dark scheme's colours keep the same ratios within a few %.
SKIN, HAIR, EYE = srgb_to_linear('#d99a72'), srgb_to_linear('#4a372c'), srgb_to_linear('#f4f7f9')
BROW = [h / s for h, s in zip(HAIR, SKIN)]
LIP = [0.80, 0.52, 0.52]          # a rosier, slightly darker vermilion
IRIS = [x / e for x, e in zip(srgb_to_linear('#6b4a2f'), EYE)]  # hazel-brown

# Brow and lip shapes. v1 is the first report's bake, kept reproducible.
# v2 answers its critique: the brow edge is softer than the face's edge length
# (a linear-interpolated edge narrower than a triangle steps along the mesh),
# the brow is lighter, keeps its width and fades out along the tail instead of
# thinning to a line the mesh cannot resolve, and the distance to the brow arc
# is exact (polyline) rather than to the nearest of 25 samples. The lip tint
# is weaker and smaller, with a softer edge.
# v3 keeps v2's brows and lip shape and changes only the lip ratio. It was
# solved in linear light from the v1 and v2 face captures (lip_contrast.py),
# aimed at lips about 4 L* darker, 7 a* redder and 1 b* less yellow than the
# nearby skin in the light scheme. The v3 capture measured 2.7 L* darker,
# 5.0 a* redder and 1.9 b* more yellow (notes/lip-contrast.json): short of the
# aim, with less than half of v2's yellow cast (+4.6). v1 and v2 left the lips
# more yellow than the skin because they cut green and blue alike; v3 cuts
# blue less.
PROFILES = {
    'v1': {'browStrength': 0.88, 'browSoft': 0.0028, 'browTaper': 0.45, 'browTailFade': 0.0,
           'browArc': 'samples', 'lipRatio': LIP, 'lipHeight': 0.0115, 'lipWidth': 1.02, 'lipSoft': 0.35},
    'v2': {'browStrength': 0.62, 'browSoft': 0.0065, 'browTaper': 0.15, 'browTailFade': 0.35,
           'browArc': 'polyline', 'lipRatio': [0.90, 0.74, 0.72], 'lipHeight': 0.0095, 'lipWidth': 0.96,
           'lipSoft': 0.65},
    'v3': {'browStrength': 0.62, 'browSoft': 0.0065, 'browTaper': 0.15, 'browTailFade': 0.35,
           'browArc': 'polyline', 'lipRatio': [0.78, 0.62, 0.71], 'lipHeight': 0.0095, 'lipWidth': 0.96,
           'lipSoft': 0.65},
}


def brow_arc(e, sign, k):
    u = k / 24
    x = e.x + sign * (-0.019 + 0.046 * u)
    z = e.z + 0.0165 + 0.0055 * math.sin(math.pi * min(1.0, u * 1.15)) - 0.004 * u * u
    return x, z, u


def brow_distance(p, e, sign, mode):
    """(distance in the x-z plane, position along the arc 0..1) to one brow arc."""
    pts = [brow_arc(e, sign, k) for k in range(25)]
    if mode == 'samples':
        return min((math.hypot(p.x - x, p.z - z), u) for x, z, u in pts)
    best = (1e9, 0.0)
    for (x0, z0, u0), (x1, z1, u1) in zip(pts, pts[1:]):
        dx, dz = x1 - x0, z1 - z0
        t = min(1.0, max(0.0, ((p.x - x0) * dx + (p.z - z0) * dz) / (dx * dx + dz * dz)))
        d = math.hypot(p.x - (x0 + t * dx), p.z - (z0 + t * dz))
        if d < best[0]:
            best = (d, u0 + t * (u1 - u0))
    return best


def brow_edge(best, along, prof):
    """The brow's edge profile, 1 inside, 0 outside (opacity apart)."""
    half = 0.0042 * (1 - prof['browTaper'] * along)
    return 1 - smoothstep(half, half + prof['browSoft'], best)


def brow_opacity(along, prof):
    fade = prof['browTailFade']
    return prof['browStrength'] * (1 - smoothstep(1 - fade, 1.0, along) if fade > 0 else 1.0)


def smoothstep(e0, e1, x):
    t = min(1.0, max(0.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return [x + (y - x) * t for x, y in zip(a, b)]


def tint_field(mesh, regions, rig, features, prof):
    """Multiplicative RGB per vertex: redness, lips, brows, hairline, iris."""
    from mathutils.kdtree import KDTree
    marks = landmarks(rig)
    names = [m.name for m in mesh.materials]
    by_material = defaultdict(set)
    for p in mesh.polygons:
        by_material[names[p.material_index]].update(p.vertices)
    skin = by_material['athlete-skin']
    hair = by_material['athlete-hair']
    eye = by_material['athlete-eye']
    co = [v.co.copy() for v in mesh.vertices]
    centre = {s: sum((co[i] for i in range(len(co)) if regions[i] == k and i in eye), Vector()) /
              max(1, sum(1 for i in range(len(co)) if regions[i] == k and i in eye))
              for s, k in (('Left', 104), ('Right', 105))}
    ears = {s: sum((co[i] for i in range(len(co)) if regions[i] == k), Vector()) /
            sum(1 for i in range(len(co)) if regions[i] == k) for s, k in (('Left', 4), ('Right', 5))}
    detail = by_material['athlete-face-detail']
    front = min(co[i].y for i in detail)
    rim = [co[i] for i in detail if co[i].y < front + 0.006]
    mouth = sum(rim, Vector()) / len(rim)
    half_width = (max(v.x for v in rim) - min(v.x for v in rim)) / 2
    eye_z = (centre['Left'].z + centre['Right'].z) / 2
    # The nose tip: the front-most skin point between the mouth and the eyes.
    nose = min((co[i] for i in skin if abs(co[i].x) < 0.02 and mouth.z + 0.018 < co[i].z < eye_z - 0.01),
               key=lambda v: v.y)
    tree = KDTree(len(hair))
    for i in hair:
        tree.insert(co[i], i)
    tree.balance()
    # Eye: the dark disc (base colour) is the iris; its radius from the eye axis.
    tints = []
    stats = defaultdict(int)
    brow = {}  # vertex -> (edge profile, opacity, side, best, along)
    for i, p in enumerate(co):
        t = [1.0, 1.0, 1.0]
        v = mesh.vertices[i]
        if i in skin and 'redness' in features:
            red = 0.9 * bell((p - nose).length, 0.022)
            for s in ('Left', 'Right'):
                cheek = nose + Vector((0.035 if s == 'Left' else -0.035, 0.018, -0.012))
                red += 0.55 * bell((p - cheek).length, 0.03) + 0.8 * bell((p - ears[s]).length, 0.03)
                knee = marks[s + 'Knee']
                if p.y < knee.y:
                    red += 0.6 * bell((p - knee).length, 0.07)
                red += 0.45 * bell((p - marks[s + 'Elbow']).length, 0.05)
                red += sum(0.7 * bell((p - k).length, 0.016) for k in marks[s + 'Knuckles'])
            red = min(1.0, red)
            t = [t[0], t[1] * (1 - 0.10 * red), t[2] * (1 - 0.12 * red)]
            if regions[i] not in (9, 10):
                t = [x * 0.97 for x in t]
        if i in skin and 'lips' in features and p.y < mouth.y + 0.016:
            dx = (p.x - mouth.x) / (half_width * prof['lipWidth'])
            dz = (p.z - mouth.z) / prof['lipHeight']
            lip = smoothstep(0.0, prof['lipSoft'], 1.0 - dx * dx - dz * dz)
            if lip > 0:
                stats['lipVertices'] += 1
                t = [a * b for a, b in zip(t, mix([1, 1, 1], prof['lipRatio'], lip))]
        if i in skin and 'brows' in features and v.normal.y < -0.2:
            for s, sign in (('Left', 1), ('Right', -1)):
                e = centre[s]
                # Brow arc over the eye, inner end to outer end (Blender axes:
                # +x is the athlete's left, -y is forward, +z up).
                best, along = brow_distance(p, e, sign, prof['browArc'])
                if abs(p.x - e.x) < 0.04 and p.y < e.y + 0.02:
                    edge = brow_edge(best, along, prof)
                    w = brow_opacity(along, prof) * edge
                    brow[i] = (edge, brow_opacity(along, prof), s, best, along)
                    if w > 0:
                        stats['browVertices'] += 1
                        t = [a * b for a, b in zip(t, mix([1, 1, 1], BROW, w))]
        if i in skin and 'hairline' in features and i not in hair:
            _, _, d = tree.find(p)
            if d < 0.014:
                w = 0.6 * (1 - d / 0.014) ** 1.5
                stats['hairlineVertices'] += 1
                t = [a * b for a, b in zip(t, mix([1, 1, 1], BROW, w))]
        tints.append(t)
    record = {'mouth': list(mouth), 'mouthHalfWidth': half_width, 'nose': list(nose),
              'eyes': {k: list(v) for k, v in centre.items()}, 'ears': {k: list(v) for k, v in ears.items()},
              'browRatio': BROW, 'lipRatio': prof['lipRatio'], 'irisRatio': IRIS, 'counts': dict(stats),
              'profile': prof}
    if brow:
        record['browEdge'] = brow_staircase(mesh, co, brow, centre, prof)
    return tints, record


def brow_staircase(mesh, co, brow, centre, prof):
    """How far the drawn brow edge strays from the brow's own edge curve.

    Qt interpolates vertex colours linearly across each triangle, so the drawn
    edge is the 0.5 iso-line of the per-vertex edge profile, piecewise linear
    on the mesh. Its distance from the analytic edge (where the profile is
    0.5) is the staircase. Measured where the brow is drawn (opacity > 20 %
    of its strength), in millimetres, with the skin edge length beside it.
    """
    mesh.calc_loop_triangles()
    errors, edges = [], []
    seen = set()
    for tri in mesh.loop_triangles:
        vs = list(tri.vertices)
        if not all(i in brow for i in vs) or len({brow[i][2] for i in vs}) != 1:
            continue
        side = brow[vs[0]][2]
        for a, b in ((vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])):
            key = (min(a, b), max(a, b))
            if key not in seen:
                seen.add(key)
                edges.append((co[a] - co[b]).length)
            ea, eb = brow[a][0] - 0.5, brow[b][0] - 0.5
            if ea * eb >= 0:
                continue
            q = co[a].lerp(co[b], ea / (ea - eb))
            best, along = brow_distance(q, centre[side], 1 if side == 'Left' else -1, prof['browArc'])
            if brow_opacity(along, prof) < 0.2 * prof['browStrength']:
                continue
            half = 0.0042 * (1 - prof['browTaper'] * along)
            errors.append(abs(best - (half + prof['browSoft'] / 2)) * 1000)
    errors.sort()
    edges.sort()
    pick = lambda xs, q: xs[min(len(xs) - 1, int(q * len(xs)))] if xs else None
    return {'isoPoints': len(errors), 'errorMm': {'p50': pick(errors, .5), 'p90': pick(errors, .9),
                                                   'max': errors[-1] if errors else None},
            'edgeLengthMm': {'p50': pick(edges, .5) * 1000, 'p90': pick(edges, .9) * 1000}}


def iris_colours(mesh, base_loops, features):
    """Recolour the eye's dark disc: a brown iris with a dark pupil and rim."""
    if 'iris' not in features:
        return base_loops, None
    names = [m.name for m in mesh.materials]
    out = list(base_loops)
    eye_loops = [li for p in mesh.polygons if names[p.material_index] == 'athlete-eye' for li in p.loop_indices]
    dark = [li for li in eye_loops if max(base_loops[li][:3]) < 0.2]
    if not dark:
        return out, {'darkLoops': 0}
    groups = defaultdict(list)
    for li in dark:
        groups['Left' if mesh.vertices[mesh.loops[li].vertex_index].co.x > 0 else 'Right'].append(li)
    record = {}
    for side, loops in groups.items():
        pts = [mesh.vertices[mesh.loops[li].vertex_index].co for li in loops]
        c = sum(pts, Vector()) / len(pts)
        radius = max(math.hypot(q.x - c.x, q.z - c.z) for q in pts)
        record[side] = {'darkLoops': len(loops), 'discRadiusM': radius}
        for li, q in zip(loops, pts):
            r = math.hypot(q.x - c.x, q.z - c.z) / max(radius, 1e-6)
            pupil = 1 - smoothstep(0.32, 0.45, r)
            limbus = smoothstep(0.75, 1.0, r)
            colour = mix(IRIS, list(base_loops[li][:3]), max(pupil, 0.6 * limbus))
            out[li] = (*colour, base_loops[li][3])
    return out, record


def main():
    args = args_after_dashes()
    body = bpy.data.objects['rowplayAthlete']
    rig = bpy.data.objects['rowplay-athlete-root']
    # Mesh data and `head_local` are rest-pose data whatever pose the rig
    # shows, so the saved grip actions are left alone.
    mesh = body.data
    sets = face_sets(mesh)
    regions = vertex_regions(mesh, sets)
    if args.regions:
        acc = defaultdict(lambda: [Vector(), 0, set()])
        for p, s in zip(mesh.polygons, sets):
            acc[s][0] += p.center
            acc[s][1] += 1
            acc[s][2].add(mesh.materials[p.material_index].name)
        rows = {s: {'centre': [round(x, 4) for x in (c / n)], 'faces': n, 'materials': sorted(m)}
                for s, (c, n, m) in sorted(acc.items())}
        attr = mesh.color_attributes['Albedo']
        print('BAKE_REGIONS ' + json.dumps({'vertices': len(mesh.vertices), 'faces': len(mesh.polygons),
                                             'albedo': [attr.domain, attr.data_type], 'sets': rows}))
        return
    attr = mesh.color_attributes['Albedo']
    if attr.domain != 'CORNER':
        raise ValueError('expected the reviewed per-corner albedo')
    base_loops = [tuple(d.color) for d in attr.data]
    factor = [(1.0, 1.0, 1.0)] * len(mesh.vertices)
    features = set(args.features.split(',')) if args.features else set()
    record = {'ao': None, 'tint': None, 'iris': None, 'features': sorted(features), 'profile': args.profile}
    if args.ao:
        ao = smooth(mesh, bake_ao(mesh, args.ao_distance, args.rays))
        mult = [max(args.ao_floor, 1.0 - args.ao_strength * (1.0 - a)) for a in ao]
        factor = [(f[0] * m, f[1] * m, f[2] * m) for f, m in zip(factor, mult)]
        q = sorted(mult)
        record['ao'] = {'distance': args.ao_distance, 'rays': args.rays, 'strength': args.ao_strength,
                        'floor': args.ao_floor, 'smoothRounds': 2,
                        'multiplierQuantiles': {str(k): q[min(len(q) - 1, int(k * len(q)))]
                                                for k in (0, .01, .05, .25, .5, .75, 1)}}
    if features - {'iris'}:
        tint, marks = tint_field(mesh, regions, rig, features, PROFILES[args.profile])
        factor = [(f[0] * t[0], f[1] * t[1], f[2] * t[2]) for f, t in zip(factor, tint)]
        record['tint'] = marks
    base_loops, record['iris'] = iris_colours(mesh, base_loops, features)
    for loop, d in zip(mesh.loops, attr.data):
        b, f = base_loops[loop.index], factor[loop.vertex_index]
        d.color = (min(1.0, b[0] * f[0]), min(1.0, b[1] * f[1]), min(1.0, b[2] * f[2]), b[3])
    mesh.update()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(args.output.resolve()), compress=False, copy=True)
    digest = hashlib.sha256(args.output.read_bytes()).hexdigest()
    record.update({'output': args.output.name, 'sha256': digest, 'vertices': len(mesh.vertices),
                   'albedo': [attr.domain, attr.data_type]})
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(record, indent=2) + '\n')
    print('BAKE_RESULT ' + json.dumps(record))


main()
