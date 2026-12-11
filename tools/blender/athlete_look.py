# SPDX-License-Identifier: GPL-3.0-or-later
"""The athlete's baked look: shading and face features in its vertex colours.

`export_athlete.py` calls `bake` on the opened source before it exports, so
the reviewed .blend keeps its plain albedo and the GLB carries the look in
the one colour attribute it already had (`COLOR_0`). Nothing here adds a
triangle, a material, an image or a shader.

Qt multiplies a vertex colour into the material's base colour, in linear
light, so a bake can only darken a role. Each feature is therefore a ratio
below one:

- **Shading.** Short-range ambient occlusion in the rest pose: a fixed
  cosine-weighted Fibonacci hemisphere of `AO_RAYS` rays, each cast
  `AO_DISTANCE` far against the athlete's own faces, turned about the normal
  by an angle that follows from the vertex's index. It has no random number,
  so two exports give the same bytes.
- **Skin tone.** A little less green and blue around the nose, cheeks,
  ears, knees, elbows and knuckles, and 3 % off the rest of the skin so the
  palms read lighter.
- **Brows.** A band along an arc over each eye, the hair's colour over the
  skin's at `BROW_STRENGTH`. Its edge is `BROW_SOFT` wide, which is wider
  than the face's edges are long: Qt interpolates a vertex colour linearly
  across a triangle, so a narrower edge would step along the mesh. `bake`
  measures how far the drawn edge strays from the band's own
  (`brow_edge_error`) and refuses more than `BROW_EDGE_P90_MM` at the 90th
  percentile.
- **Hairline.** The skin within `HAIRLINE_REACH` of the hair darkens toward
  it, so the hair's edge is not a cut line.
- **Lips.** An ellipse about the mouth, tinted by `LIP_RATIO`.
- **Irises.** The dark disc of each eye becomes a brown iris with a pupil
  and a darker rim.

The brow, hairline and iris ratios are taken against the light scheme's
skin, hair and eye colours (`PALETTE`, `Theme.qml`'s `replaySkin`,
`replayHair` and `replayEye`), which the scene supplies as the materials'
base colours. MANIFEST.json's `athlete.look` records them, and an asset test
compares that record with `Theme.qml`: when it fails, set `PALETTE`, export
the athlete again and look at the face in both schemes. The dark scheme
multiplies the same ratios into its own colours.
"""

from collections import defaultdict
import math

GOLDEN = math.pi * (3 - math.sqrt(5))

# The light scheme's athlete colours (qml/RowPlay/Theme.qml).
PALETTE = {'skin': '#d99a72', 'hair': '#4a372c', 'eye': '#f4f7f9'}
# The iris's own colour, a hazel brown.
IRIS_COLOUR = '#6b4a2f'

AO_RAYS = 96
AO_DISTANCE = 0.05
AO_STRENGTH = 0.75
AO_FLOOR = 0.45
AO_SMOOTH_ROUNDS = 2

BROW_STRENGTH = 0.62
BROW_HALF_WIDTH = 0.0042
BROW_SOFT = 0.0065
BROW_TAPER = 0.15
BROW_TAIL_FADE = 0.35
BROW_EDGE_P90_MM = 1.0

HAIRLINE_REACH = 0.014
HAIRLINE_STRENGTH = 0.6

# Linear-light ratios of the lips to the skin: less green than blue, so the
# tint reads rose and not orange.
LIP_RATIO = (0.78, 0.62, 0.71)
LIP_HEIGHT = 0.0095
LIP_WIDTH = 0.96
LIP_SOFT = 0.65

# The reviewed source's face sets (`.sculpt_face_set`): the two eyeballs,
# the two ears and the two palms. Which eye is which only pairs an eye with
# the brow over it.
EYE_SETS = (104, 105)
EAR_SETS = (4, 5)
PALM_SETS = (9, 10)


def linear(hex_colour):
    """An sRGB `#rrggbb` in linear light."""
    channels = [int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]


def ratio(over, under):
    return [a / b for a, b in zip(linear(over), linear(under))]


def smoothstep(e0, e1, x):
    t = min(1.0, max(0.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return [x + (y - x) * t for x, y in zip(a, b)]


def bell(distance, radius):
    x = max(0.0, 1.0 - (distance / radius) ** 2)
    return x * x


def hemisphere(count):
    """`count` cosine-weighted directions about +Z."""
    rows = []
    for i in range(count):
        u = (i + 0.5) / count
        r = math.sqrt(u)
        rows.append((r * math.cos(i * GOLDEN), r * math.sin(i * GOLDEN), math.sqrt(max(0.0, 1 - u))))
    return rows


def occlusion(mesh):
    """Each vertex's open share of its hemisphere, 1 unoccluded."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    tree = BVHTree.FromPolygons([v.co.copy() for v in mesh.vertices],
                                [tuple(p.vertices) for p in mesh.polygons], all_triangles=False)
    pattern = hemisphere(AO_RAYS)
    values = []
    for v in mesh.vertices:
        n = v.normal.normalized()
        helper = Vector((0, 0, 1)) if abs(n.z) < 0.9 else Vector((1, 0, 0))
        t = n.cross(helper).normalized()
        b = n.cross(t)
        # Turning the pattern by the vertex's index breaks up banding
        # between neighbours without a random number.
        turn = (v.index * 0.618034) % 1.0 * 2 * math.pi
        cos, sin = math.cos(turn), math.sin(turn)
        origin = v.co + n * 2e-4
        total = 0.0
        for x, y, z in pattern:
            direction = (t * (cos * x - sin * y) + b * (sin * x + cos * y) + n * z).normalized()
            hit = tree.ray_cast(origin, direction, AO_DISTANCE)
            # A near hit occludes fully; a far one fades out.
            total += 1.0 if hit[0] is None else min(1.0, hit[3] / AO_DISTANCE) ** 2
        values.append(total / AO_RAYS)
    neighbours = defaultdict(set)
    for e in mesh.edges:
        a, b = e.vertices
        neighbours[a].add(b)
        neighbours[b].add(a)
    for _ in range(AO_SMOOTH_ROUNDS):
        values = [0.5 * values[i] + 0.5 * sum(values[j] for j in sorted(neighbours[i])) / max(1, len(neighbours[i]))
                  for i in range(len(values))]
    return [max(AO_FLOOR, 1.0 - AO_STRENGTH * (1.0 - a)) for a in values]


def brow_arc(eye, sign):
    """The brow's centre line over an eye, inner end first: (x, z, along)."""
    points = []
    for k in range(25):
        u = k / 24
        points.append((eye.x + sign * (-0.019 + 0.046 * u),
                       eye.z + 0.0165 + 0.0055 * math.sin(math.pi * min(1.0, u * 1.15)) - 0.004 * u * u, u))
    return points


def brow_distance(p, arc):
    """A point's distance to the arc in the face's plane, and where along it."""
    best = (math.inf, 0.0)
    for (x0, z0, u0), (x1, z1, u1) in zip(arc, arc[1:]):
        dx, dz = x1 - x0, z1 - z0
        t = min(1.0, max(0.0, ((p.x - x0) * dx + (p.z - z0) * dz) / (dx * dx + dz * dz)))
        d = math.hypot(p.x - (x0 + t * dx), p.z - (z0 + t * dz))
        if d < best[0]:
            best = (d, u0 + t * (u1 - u0))
    return best


def brow_half_width(along):
    return BROW_HALF_WIDTH * (1 - BROW_TAPER * along)


def brow_opacity(along):
    return BROW_STRENGTH * (1 - smoothstep(1 - BROW_TAIL_FADE, 1.0, along))


def brow_edge_error(mesh, brow, arcs):
    """How far the drawn brow edge strays from the band's own, millimetres.

    The drawn edge is the 0.5 iso-line of the per-vertex edge profile,
    piecewise linear on the mesh. Its distance from the band's edge is taken
    where the brow has over a fifth of its strength.
    """
    mesh.calc_loop_triangles()
    errors = []
    for triangle in mesh.loop_triangles:
        corners = list(triangle.vertices)
        if not all(i in brow for i in corners) or len({brow[i][1] for i in corners}) != 1:
            continue
        side = brow[corners[0]][1]
        for a, b in ((corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[0])):
            ea, eb = brow[a][0] - 0.5, brow[b][0] - 0.5
            if ea * eb >= 0:
                continue
            crossing = mesh.vertices[a].co.lerp(mesh.vertices[b].co, ea / (ea - eb))
            distance, along = brow_distance(crossing, arcs[side])
            if brow_opacity(along) >= 0.2 * BROW_STRENGTH:
                errors.append(abs(distance - (brow_half_width(along) + BROW_SOFT / 2)) * 1000)
    errors.sort()
    return {'points': len(errors), 'p50': errors[len(errors) // 2],
            'p90': errors[min(len(errors) - 1, int(0.9 * len(errors)))], 'max': errors[-1]}


def tints(mesh, rig, joint_name):
    """The face and skin-tone ratio of every vertex, and what was measured."""
    from mathutils import Vector
    from mathutils.kdtree import KDTree
    face_sets = mesh.attributes['.sculpt_face_set']
    # An outfit region (ADR 0026) is tinted as what it is on the body: the
    # headband's part on the hair as hair, and every other region as skin.
    roles = [m.name if not m.name.startswith('athlete-region-') else
             'athlete-hair' if m.name == 'athlete-region-headband-hair' else
             'athlete-trim' if m.name == 'athlete-region-thigh-hem' else 'athlete-skin'
             for m in mesh.materials]
    of_role = defaultdict(set)
    sets_of = defaultdict(lambda: defaultdict(int))
    for p in mesh.polygons:
        of_role[roles[p.material_index]].update(p.vertices)
        for v in p.vertices:
            sets_of[v][face_sets.data[p.index].value] += 1
    region = [max(sets_of[i].items(), key=lambda kv: (kv[1], -kv[0]))[0] for i in range(len(mesh.vertices))]
    skin, hair, eye = of_role['athlete-skin'], of_role['athlete-hair'], of_role['athlete-eye']
    co = [v.co.copy() for v in mesh.vertices]

    def centre(members):
        members = sorted(members)
        return sum((co[i] for i in members), Vector()) / len(members)

    eyes = [centre(i for i in eye if region[i] == face_set) for face_set in EYE_SETS]
    ears = [centre(i for i in range(len(co)) if region[i] == face_set) for face_set in EAR_SETS]
    # The mouth is the front rim of the inner-mouth role.
    detail = sorted(of_role['athlete-face-detail'])
    front = min(co[i].y for i in detail)
    rim = [co[i] for i in detail if co[i].y < front + 0.006]
    mouth = sum(rim, Vector()) / len(rim)
    half_width = (max(v.x for v in rim) - min(v.x for v in rim)) / 2
    eye_z = (eyes[0].z + eyes[1].z) / 2
    # The nose tip: the front-most skin between the mouth and the eyes.
    nose = min((co[i] for i in sorted(skin) if abs(co[i].x) < 0.02 and mouth.z + 0.018 < co[i].z < eye_z - 0.01),
               key=lambda v: v.y)
    bones = rig.data.bones
    knees = [bones[joint_name(s + 'LowerLeg')].head_local.copy() for s in ('left', 'right')]
    elbows = [bones[joint_name(s + 'Forearm')].head_local.copy() for s in ('left', 'right')]
    knuckles = [bones[joint_name(s + d + 'Proximal')].head_local.copy()
                for s in ('left', 'right') for d in ('Index', 'Middle', 'Ring', 'Pinky')]
    cheeks = [nose + Vector((x, 0.018, -0.012)) for x in (0.035, -0.035)]
    hair_tree = KDTree(len(hair))
    for i in sorted(hair):
        hair_tree.insert(co[i], i)
    hair_tree.balance()
    brow_ratio = ratio(PALETTE['hair'], PALETTE['skin'])
    arcs = [brow_arc(e, 1 if e.x > 0 else -1) for e in eyes]
    out = []
    brow = {}
    counts = defaultdict(int)
    for i, p in enumerate(co):
        t = [1.0, 1.0, 1.0]
        if i not in skin:
            out.append(t)
            continue
        red = 0.9 * bell((p - nose).length, 0.022)
        red += sum(0.55 * bell((p - c).length, 0.03) for c in cheeks)
        red += sum(0.8 * bell((p - e).length, 0.03) for e in ears)
        red += sum(0.6 * bell((p - k).length, 0.07) for k in knees if p.y < k.y)
        red += sum(0.45 * bell((p - e).length, 0.05) for e in elbows)
        red += sum(0.7 * bell((p - k).length, 0.016) for k in knuckles)
        red = min(1.0, red)
        t = [1.0, 1 - 0.10 * red, 1 - 0.12 * red]
        if region[i] not in PALM_SETS:
            t = [x * 0.97 for x in t]
        if p.y < mouth.y + 0.016:
            dx = (p.x - mouth.x) / (half_width * LIP_WIDTH)
            dz = (p.z - mouth.z) / LIP_HEIGHT
            lip = smoothstep(0.0, LIP_SOFT, 1.0 - dx * dx - dz * dz)
            if lip > 0:
                counts['lipVertices'] += 1
                t = [a * b for a, b in zip(t, mix([1, 1, 1], LIP_RATIO, lip))]
        if mesh.vertices[i].normal.y < -0.2:
            for side, (e, arc) in enumerate(zip(eyes, arcs)):
                if abs(p.x - e.x) < 0.04 and p.y < e.y + 0.02:
                    distance, along = brow_distance(p, arc)
                    half = brow_half_width(along)
                    edge = 1 - smoothstep(half, half + BROW_SOFT, distance)
                    brow[i] = (edge, side)
                    weight = brow_opacity(along) * edge
                    if weight > 0:
                        counts['browVertices'] += 1
                        t = [a * b for a, b in zip(t, mix([1, 1, 1], brow_ratio, weight))]
        if i not in hair:
            distance = hair_tree.find(p)[2]
            if distance < HAIRLINE_REACH:
                counts['hairlineVertices'] += 1
                weight = HAIRLINE_STRENGTH * (1 - distance / HAIRLINE_REACH) ** 1.5
                t = [a * b for a, b in zip(t, mix([1, 1, 1], brow_ratio, weight))]
        out.append(t)
    return out, dict(counts), brow_edge_error(mesh, brow, arcs)


def irises(mesh, colours):
    """Recolour each eye's dark disc as an iris; returns the loops changed."""
    from mathutils import Vector
    iris = ratio(IRIS_COLOUR, PALETTE['eye'])
    roles = [m.name for m in mesh.materials]
    dark = defaultdict(list)
    for p in mesh.polygons:
        if roles[p.material_index] != 'athlete-eye':
            continue
        for loop in p.loop_indices:
            if max(colours[loop][:3]) < 0.2:
                dark[mesh.vertices[mesh.loops[loop].vertex_index].co.x > 0].append(loop)
    for loops in dark.values():
        points = [mesh.vertices[mesh.loops[loop].vertex_index].co for loop in loops]
        centre = sum(points, Vector()) / len(points)
        radius = max(math.hypot(q.x - centre.x, q.z - centre.z) for q in points)
        for loop, q in zip(loops, points):
            r = math.hypot(q.x - centre.x, q.z - centre.z) / radius
            pupil = 1 - smoothstep(0.32, 0.45, r)
            rim = smoothstep(0.75, 1.0, r)
            colours[loop] = (*mix(iris, list(colours[loop][:3]), max(pupil, 0.6 * rim)), colours[loop][3])
    return sum(len(loops) for loops in dark.values())


def bake(body, rig, joint_name):
    """Multiply the look into `body`'s `Albedo`, in memory; returns its record.

    `joint_name` names a joint from its part (`export_athlete.joint_name`).
    """
    mesh = body.data
    attribute = mesh.color_attributes['Albedo']
    if attribute.domain != 'CORNER':
        raise ValueError('the look bake expects the per-corner albedo')
    colours = [tuple(d.color) for d in attribute.data]
    shade = occlusion(mesh)
    tint, counts, edge = tints(mesh, rig, joint_name)
    if len(counts) != 3 or edge['p90'] > BROW_EDGE_P90_MM:
        raise ValueError(f'the look bake missed a feature or steps the brow edge: {counts}, {edge}')
    iris_loops = irises(mesh, colours)
    if not iris_loops:
        raise ValueError('the look bake found no iris disc')
    for loop, d in zip(mesh.loops, attribute.data):
        base, s, t = colours[loop.index], shade[loop.vertex_index], tint[loop.vertex_index]
        d.color = (min(1.0, base[0] * s * t[0]), min(1.0, base[1] * s * t[1]),
                   min(1.0, base[2] * s * t[2]), base[3])
    mesh.update()
    ordered = sorted(shade)
    return {'palette': PALETTE, **counts, 'irisCorners': iris_loops,
            'browEdgeErrorMm': edge,
            'shadeQuantiles': {str(q): ordered[min(len(ordered) - 1, int(q * len(ordered)))]
                               for q in (0, 0.05, 0.25, 0.5, 1)}}
