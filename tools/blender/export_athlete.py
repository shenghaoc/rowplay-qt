# SPDX-License-Identifier: GPL-3.0-or-later
"""Validate and export the reviewed athlete .blend; this tool models nothing.

Run with Blender, for example::

    blender -b --python tools/blender/export_athlete.py -- --source-sha256 SHA

The `athlete` record of MANIFEST.json names the Blender release the
committed GLB was exported with; another release may write other bytes,
which the asset pins then refuse.

The saved source owns geometry, UVs, material regions, bone placement and
weights. The exporter rejects drift before exporting. The source carries no
animation. The GLB carries the rest pose, its skin and the SkiErg's
reference strokes, which `skierg_stroke.py` keys on the rig at export time,
one glTF animation per glide (ADR 0022's amendment of 2026-12-10). Its
vertex colours are the source's albedo with the baked look multiplied in
(`athlete_look.py`: shading, skin tone, brows, hairline, lips and irises),
also at export time. No Blender executable is needed by an application
build.

The roles of the 19 semantic bones and the 32 hand helpers are their names
(`SEMANTIC`, `helper_rows`), which the viewmodel's `replay::athlete` holds
too. The measured hand and sole constants are written into the GLB as the
glTF `extras` of each hand and foot joint (`measured`). Each hand's
constants include its digit flesh: the distance from each digit's bone to
its palm-side skin at the stations the grip closure holds, measured on the
mesh (`digit_flesh`). Joints, rest transforms and inverse binds are read
from the GLB at build time.
"""

import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'assets/replay/authored/rowplay-athlete.blend'
BASE = ROOT / 'assets/replay/authored/sources/rowplay-human-base-male-v1.4.1.blend'
BASE_SHA = '1defdfb22b53ce3bd779acfa96278ccfdff17f0e1178fa94967d600a9e27c457'
ROLES = tuple('athlete-' + r for r in
              ('skin', 'fabric', 'shorts', 'footwear', 'hair', 'trim', 'eye', 'face-detail'))
# The outfit regions (ADR 0026): one material slot each after the roles, in
# the order of `OUTFIT_REGIONS` (`crates/rowplay-viewmodel/src/replay/outfit.rs`),
# which also holds the role each is drawn with in each sport.
REGIONS = tuple('athlete-region-' + r for r in
                ('upper-sleeve', 'lower-sleeve', 'hand', 'thigh-hem', 'thigh', 'lower-leg',
                 'headband-brow', 'headband-hair'))
SLOTS = ROLES + REGIONS
TARGET, CEILING = 60_000, 75_000
SIDES = ('left', 'right')

# Every joint is named `athlete` and then its part, in camel case:
# `athleteHips`, `athleteLeftHand`, `athleteLeftThumbProximal`.
PREFIX = 'athlete'


def joint_name(part):
    """Joint name of a part: `joint_name('leftHand')` is `athleteLeftHand`."""
    return PREFIX + part[0].upper() + part[1:]


# The 19 semantic bones in frame order: (role, joint, parent joint). The
# 225-float frame packs them in this order; `BoneRole` in the viewmodel's
# `replay::athlete` holds the same order. Each joint is named after its role.
SEMANTIC = tuple((role, joint_name(role), parent and joint_name(parent)) for role, parent in (
    ('hips', None),
    ('spine', 'hips'),
    ('chest', 'spine'),
    ('neck', 'chest'),
    ('head', 'neck'),
    ('leftClavicle', 'chest'),
    ('leftUpperArm', 'leftClavicle'),
    ('leftForearm', 'leftUpperArm'),
    ('leftHand', 'leftForearm'),
    ('rightClavicle', 'chest'),
    ('rightUpperArm', 'rightClavicle'),
    ('rightForearm', 'rightUpperArm'),
    ('rightHand', 'rightForearm'),
    ('leftUpperLeg', 'hips'),
    ('leftLowerLeg', 'leftUpperLeg'),
    ('leftFoot', 'leftLowerLeg'),
    ('rightUpperLeg', 'hips'),
    ('rightLowerLeg', 'rightUpperLeg'),
    ('rightFoot', 'rightLowerLeg'),
))
DIGITS = ('index', 'middle', 'pinky', 'ring', 'thumb')
SEGMENTS = ('proximal', 'intermediate', 'distal')

# The reviewed source's face sets of each hand region: each hand's palm and
# five digits. The digit flesh below is measured on each digit's own.
HAND_REGIONS = {'LeftPalm': [10], 'RightPalm': [9],
                'LeftIndex': list(range(88, 92)), 'RightIndex': list(range(76, 80)),
                'LeftMiddle': list(range(92, 96)), 'RightMiddle': list(range(72, 76)),
                'LeftRing': list(range(96, 100)), 'RightRing': list(range(68, 72)),
                'LeftPinky': list(range(100, 104)), 'RightPinky': list(range(64, 68)),
                'LeftThumb': list(range(84, 88)), 'RightThumb': list(range(80, 84))}

# The stations at which the grip closure holds a digit off the held surface:
# the joints at the heads of its intermediate and distal bones, and its pad
# (the closure holds the fingertip there). The proximal bone's head is the
# chain's pivot and never moves onto a grip, so it is not a station.
FLESH_STATIONS = ('intermediate', 'distal', 'pad')
# Intervals along the distal bone, from its joint to the fingertip, over
# which the pad's fullest point is found: under 0.4 mm each on this hand.
PAD_INTERVALS = 64
# The flesh between a digit's bone and its palm-side skin, metres, that a
# measurement may report: outside it a ray has missed the digit.
FLESH_RANGE = (0.002, 0.03)


def helper_joint(side, digit, segment):
    """Joint name of a hand helper, such as `athleteLeftIndexDistal`."""
    return joint_name(side + digit.title() + segment.title())


def helper_rows():
    """The 32 helpers in skin order: (joint, parent, side, digit, segment).

    Each hand has a finger carrier under the hand, three segments per finger
    under the carrier and three thumb segments under the hand.
    """
    rows = []
    for side in SIDES:
        hand = joint_name(side + 'Hand')
        carrier = joint_name(side + 'Fingers')
        rows.append((carrier, hand, side, None, 'carrier'))
        for digit in DIGITS:
            parent = hand if digit == 'thumb' else carrier
            for segment in SEGMENTS:
                joint = helper_joint(side, digit, segment)
                rows.append((joint, parent, side, digit, segment))
                parent = joint
    return rows


# The shoulder half-angle helpers in skin order: (joint, parent joint). Each
# sits on its side's upper-arm joint, under the clavicle, and Rust turns it
# by half the upper arm's rotation (ADR 0025).
SHOULDER_HALVES = tuple((joint_name(side + 'ShoulderHalf'), joint_name(side + 'Clavicle'))
                        for side in SIDES)

# The corrective shapes: the source's shape keys after `Basis`, the GLB's
# morph targets and the frame's weights, all in this order (ADR 0025).
CORRECTIVES = tuple('corrective' + side.title() + joint
                    for joint in ('Elbow', 'Knee', 'Wrist', 'Shoulder') for side in SIDES)


def deformation_helpers(names):
    """The shoulder helpers among `names`: all of them or none."""
    present = [joint for joint, _ in SHOULDER_HALVES if joint in names]
    require(len(present) in (0, len(SHOULDER_HALVES)), 'the shoulder helpers come as a pair')
    return SHOULDER_HALVES if present else ()


# A corrective shape moves positions only, and no vertex by more than this,
# metres. Its normals are the rest pose's: the shapes restore a few
# millimetres of volume, and a normal target would cost more bytes than the
# position target it goes with (Blender finds a rounding-sized normal change
# on thousands of vertices a shape does not move).
MORPH_LIMIT = 0.03
# Each shape's key: the rotation, relative to its parent, of the joint the
# shape corrects at the pose the shape is whole at (x, y, z, w). It is a
# property of that joint's bone, which `athlete_correctives.py` derives the
# shape from, and Rust weighs the shape by it.
CORRECTIVE_KEY = 'rowplayCorrectiveKey'
CORRECTIVE_JOINTS = {'Elbow': 'Forearm', 'Knee': 'LowerLeg', 'Wrist': 'Hand', 'Shoulder': 'UpperArm'}


def corrective_keys(rig):
    """The corrective shapes' keys in `CORRECTIVES` order, normalised."""
    keys = []
    for shape in CORRECTIVES:
        side = 'Left' if 'Left' in shape else 'Right'
        bone = rig.data.bones[joint_name(side + CORRECTIVE_JOINTS[shape.split(side)[1]])]
        require(CORRECTIVE_KEY in bone, f'{bone.name} has no {CORRECTIVE_KEY}')
        key = [float(v) for v in bone[CORRECTIVE_KEY]]
        norm = sum(v * v for v in key) ** 0.5
        require(len(key) == 4 and abs(norm - 1) < 1e-6, f"{bone.name}'s key is not a unit quaternion")
        keys.append([v / norm for v in key])
    return keys


class ContractError(ValueError):
    """A source or output differs from the reviewed export contract."""


def require(condition, message):
    if not condition:
        raise ContractError(message)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_glb(path):
    data = path.read_bytes()
    require(len(data) >= 28, 'truncated GLB')
    magic, version, length, size, kind = struct.unpack_from('<5I', data)
    require((magic, version, length, kind) == (0x46546C67, 2, len(data), 0x4E4F534A),
            'invalid GLB header')
    binary_size, binary_kind = struct.unpack_from('<2I', data, 20 + size)
    require(binary_kind == 0x004E4942 and 28 + size + binary_size == len(data), 'invalid binary chunk')
    return json.loads(data[20:20 + size]), bytearray(data[28 + size:])


def accessor(doc, binary, index, sparse=False):
    """An accessor's rows. Only a morph target may be sparse (`sparse`)."""
    a = doc['accessors'][index]
    width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[a['type']]
    codes = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}

    def read(view_index, relative, code, count):
        v = doc['bufferViews'][view_index]
        require('byteStride' not in v, 'expected tightly packed accessors')
        return struct.unpack_from('<' + code * count, binary, v.get('byteOffset', 0) + relative)
    require(sparse or 'sparse' not in a, 'expected dense accessors')
    if 'bufferView' in a:
        values = list(read(a['bufferView'], a.get('byteOffset', 0), codes[a['componentType']], a['count'] * width))
    else:
        require('sparse' in a, 'an accessor without a buffer view must be sparse')
        values = [0.0] * (a['count'] * width)
    if 'sparse' in a:
        s = a['sparse']
        require(0 < s['count'] <= a['count'], 'invalid sparse count')
        rows = read(s['indices']['bufferView'], s['indices'].get('byteOffset', 0),
                    codes[s['indices']['componentType']], s['count'])
        require(all(x < y for x, y in zip(rows, rows[1:])) and rows[-1] < a['count'], 'invalid sparse indices')
        moved = read(s['values']['bufferView'], s['values'].get('byteOffset', 0),
                     codes[a['componentType']], s['count'] * width)
        for k, row in enumerate(rows):
            values[row * width:(row + 1) * width] = moved[k * width:(k + 1) * width]
    return [tuple(values[i:i + width]) for i in range(0, len(values), width)]


def parents(doc):
    return {child: i for i, n in enumerate(doc['nodes']) for child in n.get('children', [])}


def validate_output(doc, binary):
    import numpy as np
    require(not doc.get('extensionsUsed') and not doc.get('extensionsRequired'), 'unsupported glTF extension')
    require(not any(doc.get(k) for k in ('images', 'textures', 'cameras')), 'unapproved external/render dependency')
    encoded = json.dumps(doc)
    require(not any(s in encoded for s in ('/home/', '/tmp/', 'file:', ':\\')), 'source path leakage')
    require(len(doc.get('meshes', [])) == len(doc.get('skins', [])) == 1, 'expected one mesh and skin')
    require(set(m['name'] for m in doc['materials']) == set(SLOTS) and len(doc['materials']) == len(SLOTS),
            'material role and outfit region completeness/uniqueness')
    primitives = doc['meshes'][0]['primitives']
    require(len(primitives) == len(SLOTS) and len({p['material'] for p in primitives}) == len(SLOTS),
            'one primitive per role and outfit region')
    skin = doc['skins'][0]
    joint_ids = set(skin['joints'])
    names = [doc['nodes'][i]['name'] for i in skin['joints']]
    halves = deformation_helpers(names)
    joints = 51 + len(halves)
    require(len(joint_ids) == len(names) == joints, f'expected {joints} skin joints')
    mesh = doc['meshes'][0]
    shapes = (mesh.get('extras') or {}).get('targetNames', [])
    require(shapes in ([], list(CORRECTIVES)), 'the morph targets are the corrective shapes, in order')
    keys = (mesh.get('extras') or {}).get('correctiveKeys', [])
    require(len(keys) == len(shapes)
            and all(len(k) == 4 and abs(sum(v * v for v in k) - 1) < 1e-9 for k in keys),
            'each corrective shape has its key, a unit quaternion')
    require(all(w == 0 for w in mesh.get('weights', [])) and len(mesh.get('weights', [])) in (0, len(shapes)),
            'the corrective shapes rest at zero')
    pmap = parents(doc)
    matrices = {}
    from mathutils import Matrix, Quaternion, Vector
    def matrix(i):
        if i not in matrices:
            node = doc['nodes'][i]
            require('matrix' not in node, 'expected decomposed node transforms')
            t = Vector(node.get('translation', [0, 0, 0]))
            x, y, z, w = node.get('rotation', [0, 0, 0, 1])
            q = Quaternion((w, x, y, z))
            s = Vector(node.get('scale', [1, 1, 1]))
            require(abs(sum(v*v for v in q) - 1) < 1e-5 and max(abs(v-1) for v in s) < 1e-5, 'non-rigid joint transform')
            local = Matrix.LocRotScale(t, q, s)
            matrices[i] = matrix(pmap[i]) @ local if i in pmap else local
        return matrices[i]
    for i in range(len(doc['nodes'])):
        m = matrix(i)
        require(all(math.isfinite(v) for row in m for v in row), 'non-finite node matrix')
        if i not in joint_ids:
            require(max(abs(m[r][c] - (r == c)) for r in range(4) for c in range(4)) < 1e-5,
                    'nonidentity mesh/root transform')
    inverse = np.array(accessor(doc, binary, skin['inverseBindMatrices'])).reshape(-1, 4, 4).transpose(0, 2, 1)
    for k, i in enumerate(skin['joints']):
        require(np.max(np.abs(np.array(matrix(i)) @ inverse[k] - np.eye(4))) < 2e-5,
                'inverse bind differs from authored rest transform')
    triangles = 0
    counts = {}
    for p in primitives:
        require(p.get('mode', 4) == 4 and len(p.get('targets', [])) == len(shapes),
                'only triangles; every primitive carries every corrective shape and nothing else')
        require(set(p['attributes']) == {'POSITION', 'NORMAL', 'TEXCOORD_0', 'COLOR_0', 'JOINTS_0', 'WEIGHTS_0'},
                'unexpected/missing vertex attributes')
        a = {k: np.array(accessor(doc, binary, v)) for k, v in p['attributes'].items()}
        require(all(np.isfinite(v).all() for v in a.values()), 'non-finite vertex attributes')
        require(np.max(np.abs(np.linalg.norm(a['NORMAL'], axis=1)-1)) < 1e-4, 'nonunit normals')
        w, j = a['WEIGHTS_0'], a['JOINTS_0']
        require(w.shape[1] == 4 and w.min() >= 0 and np.max(np.abs(w.sum(axis=1)-1)) < 1e-5,
                'skin weights must be normalized, nonnegative, at most four influences')
        require(j.min() >= 0 and j.max() < joints, 'invalid skin joint index')
        for target in p.get('targets', []):
            require(set(target) == {'POSITION'}, 'a corrective shape moves positions only')
            delta = np.array(accessor(doc, binary, target['POSITION'], sparse=True))
            require(delta.shape == a['POSITION'].shape and np.isfinite(delta).all()
                    and np.linalg.norm(delta, axis=1).max() <= MORPH_LIMIT,
                    'a corrective shape is malformed or moves too far')
        indices = np.array(accessor(doc, binary, p['indices'])).reshape(-1)
        require(len(indices) % 3 == 0 and indices.min() >= 0 and indices.max() < len(w), 'invalid indices')
        count = len(indices) // 3
        triangles += count
        counts[doc['materials'][p['material']]['name']] = count
    require(triangles <= CEILING, f'{triangles} triangles exceeds the {CEILING} hard ceiling')
    return {'triangles': triangles, 'target': TARGET, 'ceiling': CEILING,
            'targetAchieved': triangles <= TARGET, 'materialTriangles': counts,
            'joints': joints, 'correctiveShapes': len(shapes)}


def inspect_source():
    import bpy
    import bmesh
    import numpy as np
    scene = bpy.context.scene
    require(scene.unit_settings.system == 'METRIC' and scene.unit_settings.scale_length == 1, 'source must use metres')
    require(scene.get('rowplaySourceSha256') == BASE_SHA, 'source snapshot identity differs')
    require({o.name for o in scene.objects} == {'rowplayAthlete', 'rowplay-athlete-root'},
            'unexpected source objects')
    body = bpy.data.objects['rowplayAthlete']
    rig = bpy.data.objects['rowplay-athlete-root']
    objects = [body, rig]
    require(body.type == 'MESH' and rig.type == 'ARMATURE' and body.parent == rig, 'source object contract')
    for o in objects:
        require(all(abs(o.matrix_world[r][c]-(r == c)) < 1e-7 for r in range(4) for c in range(4)), 'source root transform')
    require(body.animation_data is None and rig.animation_data is None,
            'source may not carry animation; Rust poses the body')
    require(all(b.matrix_basis == b.matrix_basis.Identity(4) for b in rig.pose.bones),
            'source must be saved in its rest pose')
    require(len(body.modifiers) == 1 and body.modifiers[0].type == 'ARMATURE'
            and body.modifiers[0].object == rig and not body.modifiers[0].use_deform_preserve_volume,
            'only runtime-compatible linear skinning is allowed')
    # Blender's built-in Render Result is a transient VIEWER, not an image
    # dependency and never exported. File and generated images are forbidden.
    require(not any(i.source != 'VIEWER' for i in bpy.data.images)
            and not bpy.data.actions and not bpy.data.texts,
            'unapproved images, actions or embedded scripts')
    # Corrective shapes: none, or every one of `CORRECTIVES` in order, each
    # relative to the basis, at rest and undriven. Rust sets their weights.
    keys = body.data.shape_keys
    if keys:
        blocks = list(keys.key_blocks)
        require(keys.use_relative and keys.animation_data is None
                and [k.name for k in blocks] == ['Basis', *CORRECTIVES]
                and all(k.relative_key == blocks[0] and k.value == 0 and not k.mute
                        and (k.slider_min, k.slider_max) == (0, 1) and not k.vertex_group for k in blocks[1:])
                and all(a.co == v.co for a, v in zip(blocks[0].data, body.data.vertices)),
                'the shape keys are the corrective shapes, in order, at rest')
        corrective_keys(rig)
    expected = {joint: parent for _, joint, parent in SEMANTIC}
    expected.update({joint: parent for joint, parent, *_ in helper_rows()})
    halves = deformation_helpers({b.name for b in rig.data.bones})
    expected.update(dict(halves))
    for joint, _ in halves:
        # A helper rests on its side's upper arm, turned as it is, so half
        # the upper arm's rotation is a rotation from the same rest.
        helper = rig.data.bones[joint]
        arm = rig.data.bones[joint.replace('ShoulderHalf', 'UpperArm')]
        require((helper.head_local - arm.head_local).length < 1e-7
                and max(abs(helper.matrix_local[r][c] - arm.matrix_local[r][c])
                        for r in range(3) for c in range(3)) < 1e-6,
                'a shoulder helper rests on its upper arm')
    require({b.name: b.parent.name if b.parent else None for b in rig.data.bones} == expected,
            'semantic/helper names or hierarchy changed')
    require([m.name for m in body.data.materials] == list(SLOTS), 'source material slots/order changed')
    require(set(p.material_index for p in body.data.polygons) == set(range(len(SLOTS))),
            'unused material role or outfit region')
    require(len(body.data.uv_layers) == 1 and all(math.isfinite(x) for v in body.data.uv_layers[0].data for x in v.uv),
            'one finite UV set required')
    require(len(body.data.color_attributes) == 1 and body.data.color_attributes[0].name == 'Albedo',
            'only the reviewed albedo attribute is allowed')
    require(all(math.isfinite(x) and 0 <= x <= 1 for v in body.data.color_attributes[0].data for x in v.color),
            'albedo must be finite and bounded')
    require(all(m.use_nodes and all(n.type != 'TEX_IMAGE' for n in m.node_tree.nodes) for m in body.data.materials),
            'no image dependencies permitted')
    names = {g.index: g.name for g in body.vertex_groups}
    require(set(names.values()) == set(expected), 'weight group inventory changed')
    distribution = Counter()
    for v in body.data.vertices:
        require(all(math.isfinite(x) for x in v.co), 'non-finite source position')
        weights = [g.weight for g in v.groups if g.weight > 0]
        require(1 <= len(weights) <= 4 and all(math.isfinite(w) and w >= 0 for w in weights)
                and abs(sum(weights)-1) < 1e-5, 'invalid source weights')
        distribution[len(weights)] += 1
    bm = bmesh.new()
    bm.from_mesh(body.data)
    require(all(e.is_manifold for e in bm.edges) and all(v.link_faces for v in bm.verts),
            'nonmanifold/open/loose source topology')
    bm.free()
    body.data.calc_loop_triangles()
    p = np.array([v.co[:] for v in body.data.vertices])
    t = np.array([t.vertices[:] for t in body.data.loop_triangles])
    a, b, c = [p[t[:, k]] for k in range(3)]
    area = np.linalg.norm(np.cross(b-a, c-a), axis=1)/2
    require(area.min() > 1e-10, 'degenerate source triangles')
    require(len({tuple(sorted(row)) for row in t}) == len(t), 'duplicate source triangles')
    edges = np.stack((np.linalg.norm(b-a, axis=1), np.linalg.norm(c-b, axis=1), np.linalg.norm(a-c, axis=1)), axis=1)
    quality = 4*np.sqrt(3)*area / np.sum(edges*edges, axis=1)
    require(quality.min() > .002, 'extreme source sliver')
    return body, rig, {'sourceVertices': len(p), 'sourceTriangles': len(t),
                       'weightInfluences': dict(sorted(distribution.items())),
                       'singleInfluencePercent': distribution[1]/len(p)*100,
                       'minimumTriangleAreaM2': float(area.min()),
                       'triangleQualityQuantiles': np.quantile(quality, [0, .01, .5, 1]).tolist(),
                       'openEdges': 0, 'nonmanifoldEdges': 0, 'degenerateTriangles': 0,
                       'duplicateTriangles': 0, 'looseVertices': 0}


def regional_triangles(body):
    """Triangles per anatomical region, from the source's face sets.

    Printed with the other measurements for the source review record; the
    GLB does not carry them.
    """
    fs = body.data.attributes['.sculpt_face_set']
    hands = {9, 10, *range(64, 104)}
    regions = {'hands': hands, 'arms': {11, 12, 20, 21}, 'legs': {15, 16, 18, 23, 24},
               # Blender preserves distinct face sets when joining objects:
               # 104/105 are the eyes; 119/121 the authored shoe envelopes.
               'feet': {13, 14, 119, 121, *range(25, 64)}, 'headNeck': {2, 3, 4, 5, 7, 8, 17, 22},
               'torso': {1, 19}}
    allocation = Counter()
    for f in body.data.polygons:
        region = fs.data[f.index].value
        role = body.data.materials[f.material_index].name
        group = ('eyes' if region in {104, 105} else 'hair' if role in ('athlete-hair', 'athlete-region-headband-hair') else
                 next(k for k, ids in regions.items() if region in ids))
        allocation[group] += len(f.vertices) - 2
    return dict(sorted(allocation.items()))


def first_exit(origin, direction, points, triangles):
    """Distance along a ray to the first of `triangles` it crosses, or None.

    The crossing must leave the surface (the triangle's outward normal along
    the ray), so the origin is inside the closed skin; a ray that enters
    first started outside it. Möller–Trumbore, in float64.
    """
    import numpy as np
    a, b, c = (points[triangles[:, k]] for k in range(3))
    e1, e2 = b - a, c - a
    h = np.cross(direction, e2)
    det = (e1 * h).sum(axis=1)
    usable = np.abs(det) > 1e-18
    inverse = np.divide(1.0, det, out=np.zeros_like(det), where=usable)
    s = origin - a
    u = inverse * (s * h).sum(axis=1)
    q = np.cross(s, e1)
    v = inverse * (q * direction).sum(axis=1)
    t = inverse * (e2 * q).sum(axis=1)
    crossed = usable & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)
    if not crossed.any():
        return None
    first = int(np.argmin(np.where(crossed, t, np.inf)))
    leaves = float((np.cross(e1[first], e2[first]) * direction).sum()) > 0
    return float(t[first]) if leaves else None


def truncate_to_micrometres(metres):
    return math.floor(metres * 1e6) / 1e6


def digit_flesh(body, rig):
    """Each digit's flesh at its stations (`FLESH_STATIONS`), per hand.

    Measured on the saved mesh in the rest pose, on the digit's own faces
    (`HAND_REGIONS`), along the bone's palm side: its local -Z, the side the
    grip closure flexes it toward (a stage turns the bone about its local X,
    carrying its tip toward -Z). The flesh at a joint is the distance from
    the joint, on the bone's axis, to the skin. The pad's is the fullest
    point of the distal bone's palm side, sampled from its joint to the
    fingertip the closure holds (`rowplayTerminalLength`): where a surface
    that the last phalanx lies along meets it. Values are in metres,
    truncated to the micrometre.

    Returns the flesh, `{side: {digit: {station: metres}}}`, and where along
    the distal bone each pad was found, as a fraction of the tip's length.
    """
    import numpy as np
    mesh = body.data
    mesh.calc_loop_triangles()
    points = np.array([v.co[:] for v in mesh.vertices], dtype=np.float64)
    face_sets = mesh.attributes['.sculpt_face_set']
    triangles = np.array([t.vertices[:] for t in mesh.loop_triangles])
    triangle_sets = np.array([face_sets.data[t.polygon_index].value for t in mesh.loop_triangles])
    flesh, pads = {}, {}
    for side in SIDES:
        flesh[side], pads[side] = {}, {}
        for digit in DIGITS:
            region = side.title() + digit.title()
            own = triangles[np.isin(triangle_sets, HAND_REGIONS[region])]
            require(len(own) > 0, f'no faces in the {region} region')

            def depth(segment, along):
                m = np.array(rig.data.bones[helper_joint(side, digit, segment)].matrix_local,
                             dtype=np.float64)
                palm_side = -m[:3, 2] / np.linalg.norm(m[:3, 2])
                axis = m[:3, 1] / np.linalg.norm(m[:3, 1])
                return first_exit(m[:3, 3] + along * axis, palm_side, points, own)

            stations = {}
            for segment in ('intermediate', 'distal'):
                stations[segment] = depth(segment, 0.0)
                require(stations[segment] is not None,
                        f'{side} {digit} {segment} joint is not inside its own skin')
            tip = float(rig.data.bones[helper_joint(side, digit, 'distal')]['rowplayTerminalLength'])
            samples = [(k, depth('distal', tip * k / PAD_INTERVALS)) for k in range(PAD_INTERVALS + 1)]
            samples = [(k, d) for k, d in samples if d is not None]
            require(samples, f'{side} {digit} pad: no point of the distal bone inside its skin')
            at, stations['pad'] = max(samples, key=lambda sample: sample[1])
            flesh[side][digit] = {station: truncate_to_micrometres(stations[station])
                                  for station in FLESH_STATIONS}
            pads[side][digit] = at / PAD_INTERVALS
    validate_flesh(flesh)
    return flesh, pads


def validate_flesh(flesh):
    """Refuse digit flesh that is not one finite value in `FLESH_RANGE` per
    hand, digit and station."""
    require(isinstance(flesh, dict) and tuple(flesh) == SIDES, 'digit flesh: expected both hands')
    low, high = FLESH_RANGE
    for side, digits in flesh.items():
        require(isinstance(digits, dict) and tuple(digits) == DIGITS,
                f'digit flesh: {side} hand: expected the five digits')
        for digit, stations in digits.items():
            require(isinstance(stations, dict) and tuple(stations) == FLESH_STATIONS,
                    f'digit flesh: {side} {digit}: expected the stations {FLESH_STATIONS}')
            for station, value in stations.items():
                require(isinstance(value, float) and math.isfinite(value) and low <= value <= high,
                        f'digit flesh: {side} {digit} {station} is {value!r} m, outside {FLESH_RANGE}')


def measured(doc, rig, flesh):
    """The measured constants, as the `extras` of the joints they belong to.

    The skin must hold exactly the semantic bones and the helpers (checked
    by name, as `inspect_source` checked the source). The hand and sole
    constants are the custom properties the source review measured on the
    hand and foot bones, and each hand's digit flesh is what `digit_flesh`
    measured on its mesh.
    """
    skin = [doc['nodes'][i]['name'] for i in doc['skins'][0]['joints']]
    semantic = [joint for _, joint, _ in SEMANTIC]
    helpers = [joint for joint, *_ in helper_rows()]
    helpers += [joint for joint, _ in deformation_helpers(skin)]
    require(len(skin) == len(set(skin)) and set(skin) == set(semantic + helpers),
            'skin joints differ from the semantic bones and helpers')
    extras = {}
    for side in SIDES:
        name = joint_name(side + 'Hand')
        bone = rig.data.bones[name]
        hand = {key: [float(v) for v in bone['rowplay' + field]] for key, field in [
            ('palmContact', 'PalmContact'), ('palmNormal', 'PalmNormal'),
            ('longAxis', 'LongAxis'), ('curlAxis', 'CurlAxis')]}
        hand['tipLengths'] = {
            digit: float(rig.data.bones[helper_joint(side, digit, 'distal')]['rowplayTerminalLength'])
            for digit in DIGITS}
        hand['digitFlesh'] = flesh[side]
        extras[name] = hand
        name = joint_name(side + 'Foot')
        foot = rig.data.bones[name]
        require('rowplaySoleContact' in foot, 'authored sole landmark missing')
        extras[name] = {'soleContact': [float(v) for v in foot['rowplaySoleContact']]}
    return extras


def main():
    import bpy
    require(bpy.app.version[0] == 5,
            'Blender 5 is required (any 5.x release); this is ' + bpy.app.version_string)
    # Blender's --python does not put the script's folder on sys.path.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from canonical import canonicalize_pack, bound_attributes, set_extras
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-sha256', required=True)
    # Never the tracked GLB: the export is written before it is validated.
    parser.add_argument('--output', type=Path,
                        default=ROOT / 'build/athlete-export' / SOURCE.with_suffix('.glb').name)
    args = parser.parse_args(sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else [])
    require(sha(SOURCE) == args.source_sha256, 'reviewed source .blend SHA differs')
    require(sha(BASE) == BASE_SHA, 'approved CC0 snapshot SHA differs')
    bpy.ops.wm.open_mainfile(filepath=str(SOURCE))
    body, rig, stats = inspect_source()
    from skierg_stroke import author
    strokes = author(rig, body)
    from athlete_look import bake
    stats['look'] = bake(body, rig, joint_name)
    bpy.context.scene.frame_set(0)
    bpy.ops.object.select_all(action='DESELECT')
    body.select_set(True)
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    out = args.output.resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format='GLB', use_selection=True, export_yup=True,
        export_materials='EXPORT', export_texcoords=True, export_normals=True, export_tangents=False,
        export_vertex_color='NAME', export_vertex_color_name='Albedo', export_all_vertex_colors=False, export_extras=False,
        export_apply=False, export_cameras=False, export_lights=False,
        export_animations=True, export_animation_mode='ACTIONS', export_frame_range=True,
        export_force_sampling=True, export_frame_step=1, export_sampling_interpolation_fallback='LINEAR',
        export_optimize_animation_size=False, export_optimize_animation_keep_anim_armature=False,
        export_anim_slide_to_zero=False, export_bake_animation=False, export_reset_pose_bones=True,
        export_anim_single_armature=True, export_current_frame=False, export_pointer_animation=False,
        export_def_bones=False, export_leaf_bone=False, export_armature_object_remove=False,
        export_skins=True, export_influence_nb=4, export_all_influences=False,
        export_morph=True, export_morph_normal=False, export_morph_tangent=False,
        export_try_sparse_sk=True, export_try_omit_sparse_sk=False,
        export_rest_position_armature=True, export_draco_mesh_compression_enable=False,
        export_meshopt_compression_enable=False, export_use_gltfpack=False)
    canonicalize_pack(out, morph_targets=True)
    bound_attributes(out)
    flesh, pads = digit_flesh(body, rig)
    stats['digitFleshPadAt'] = pads
    doc = read_glb(out)[0]
    meshes = {}
    if body.data.shape_keys:
        # Blender names the shapes in the mesh's extras; their keys go beside.
        meshes[doc['meshes'][0]['name']] = {**doc['meshes'][0]['extras'],
                                            'correctiveKeys': corrective_keys(rig)}
    set_extras(out, nodes=measured(doc, rig, flesh), meshes=meshes, animations=strokes)
    doc, binary = read_glb(out)
    stats.update(validate_output(doc, binary))
    stats['regionalTriangles'] = regional_triangles(body)
    import numpy as np
    verts = np.array([v.co[:] for v in body.data.vertices])
    stats['heightM'] = float(verts[:, 2].max() - verts[:, 2].min())
    arms = [rig.data.bones[joint_name(s + 'UpperArm')].head_local for s in SIDES]
    stats['shoulderJointBreadthM'] = float((arms[0] - arms[1]).length)
    require(sha(SOURCE) == args.source_sha256, 'export mutated the source')
    print(json.dumps({'output': str(out), 'sha256': sha(out), 'measurements': stats}, indent=2))


if __name__ == '__main__':
    main()
