# SPDX-License-Identifier: GPL-3.0-or-later
"""Derive the athlete's corrective shapes from its skin weights (ADR 0025).

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python tools/blender/athlete_correctives.py -- [--keys KEYS.json] [--output OUT.blend]

Linear blend skinning thins a bent joint: a vertex between two bones ends up
nearer its bone than it rests. Each shape holds, for one joint, the offsets
that put the skin back at its rest distance when the joint is at the shape's
key pose. Rust weighs the shape by how near the joint is to that pose
(`crates/rowplay-viewmodel/src/replay/body/deformation.rs`).

A key is the rotation, relative to its parent, of the joint a shape corrects
(the forearm for an elbow, the lower leg for a knee, the hand for a wrist,
the upper arm for a shoulder), quaternion x, y, z, w. It is the bone's
`rowplayCorrectiveKey` property; `--keys` sets the properties first, from a
JSON object of shape name to quaternion. The exporter writes the keys beside
the shapes.

The shapes depend on the weights, so run this again after the weights
change. It replaces the eight shape keys, saves the source (or `--output`),
and prints the new file's SHA-256. The same source gives the same shapes.

For each shape, with only its joint turned to the key (and a shoulder's
helper half of the way, as Rust turns it):

1. Each vertex's own bone is the upper one when it holds at least half of
   the pair's weight, else the lower one. Its target keeps its direction
   from the bone's axis and moves out toward its rest distance: by at most
   1.6 times, and by the whole of that only on the outside of the bend,
   falling to a quarter on the inside, where the skin has to fold.
2. The offset is scaled by the pair's share of the vertex's weight (0 at a
   half, 1 at nine tenths) and by distance from the joint (0 at 13 cm),
   then smoothed over the mesh's edges (4 rounds at 0.5).
3. It is carried back through the vertex's blended skin matrix, so that
   skinning the shaped rest mesh lands on the target.

The method is the exploration's (`explore/athlete`, D4), written again.
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Quaternion

BODY = 'rowplayAthlete'
RIG = 'rowplay-athlete-root'
KEY_PROPERTY = 'rowplayCorrectiveKey'

# The frame's order (`frame::CORRECTIVE_NAMES`): the shape's joint, then the
# bone above it and the one below, and the shoulder's helper between.
JOINTS = (('Elbow', 'UpperArm', 'Forearm'), ('Knee', 'UpperLeg', 'LowerLeg'),
          ('Wrist', 'Forearm', 'Hand'), ('Shoulder', 'Clavicle', 'UpperArm'))
SHAPES = tuple((f'corrective{side}{joint}', f'athlete{side}{upper}', f'athlete{side}{lower}',
                f'athlete{side}ShoulderHalf' if joint == 'Shoulder' else None)
               for joint, upper, lower in JOINTS for side in ('Left', 'Right'))

MOST_RATIO = 1.6
INSIDE_SHARE = 0.25
RADIUS = 0.13
SMOOTH_ROUNDS = 4
SMOOTH_STEP = 0.5
# The exporter's bound on a shape's offsets, metres.
MORPH_LIMIT = 0.03


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def segment_closest(points, a, b):
    """The closest point of segment `a`–`b` to each point."""
    along = b - a
    t = np.clip((points - a) @ along / (along @ along), 0.0, 1.0)
    return a + t[:, None] * along


def unit(v):
    return v / np.linalg.norm(v)


def gltf_quaternion(q):
    return [q.x, q.y, q.z, q.w]


def rest_local(bone):
    return (bone.parent.matrix_local.inverted() @ bone.matrix_local).to_quaternion()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--keys')
    parser.add_argument('--output')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    require(bpy.app.version[0] == 5, 'the pipeline targets Blender 5')

    body, rig = bpy.data.objects[BODY], bpy.data.objects[RIG]
    mesh, bones = body.data, rig.data.bones
    if args.keys:
        for shape, key in json.loads(Path(args.keys).read_text()).items():
            lower = next(lower for name, _, lower, _ in SHAPES if name == shape)
            bones[lower][KEY_PROPERTY] = [float(v) for v in key]

    count = len(mesh.vertices)
    rest = np.empty(count * 3)
    mesh.vertices.foreach_get('co', rest)
    # Work in the rig's space, where the bones are.
    to_rig = np.array(rig.matrix_world.inverted() @ body.matrix_world)
    rest = rest.reshape(-1, 3) @ to_rig[:3, :3].T + to_rig[:3, 3]

    groups = [group.name for group in body.vertex_groups]
    weights = np.zeros((count, len(groups)))
    for vertex in mesh.vertices:
        for group in vertex.groups:
            weights[vertex.index, group.group] = group.weight
    weights /= weights.sum(axis=1, keepdims=True)

    edges = np.empty(len(mesh.edges) * 2, dtype=np.int64)
    mesh.edges.foreach_get('vertices', edges)
    edges = edges.reshape(-1, 2)
    degree = np.bincount(edges.ravel(), minlength=count).astype(float)

    # Vertices at one place (a seam between two surfaces) move as one.
    places = {}
    for index, at in enumerate(np.round(rest, 6)):
        places.setdefault(tuple(at), []).append(index)
    seams = [np.array(ids) for ids in places.values() if len(ids) > 1]

    deltas = {}
    for shape, upper, lower, helper in SHAPES:
        require(KEY_PROPERTY in bones[lower], f'{lower} has no {KEY_PROPERTY}')
        x, y, z, w = bones[lower][KEY_PROPERTY]
        key = Quaternion((w, x, y, z))
        for pose_bone in rig.pose.bones:
            pose_bone.rotation_mode = 'QUATERNION'
            pose_bone.rotation_quaternion = Quaternion()
            pose_bone.location = (0, 0, 0)
            pose_bone.scale = (1, 1, 1)
        local = rest_local(bones[lower])
        rig.pose.bones[lower].rotation_quaternion = local.inverted() @ key
        if helper:
            rig.pose.bones[helper].rotation_quaternion = local.inverted() @ local.slerp(key, 0.5)
        bpy.context.view_layer.update()

        skin = np.zeros((len(groups), 4, 4))
        for index, name in enumerate(groups):
            if name in bones:
                skin[index] = np.array(rig.pose.bones[name].matrix @ bones[name].matrix_local.inverted())
        blend = np.einsum('vg,gij->vij', weights, skin)
        posed = np.einsum('vij,vj->vi', blend[:, :3, :3], rest) + blend[:, :3, 3]

        # The pair's weights; a shoulder's helper counts half for each bone.
        between = weights[:, groups.index(helper)] / 2 if helper else 0.0
        above = weights[:, groups.index(upper)] + between
        below = weights[:, groups.index(lower)] + between
        own_upper = above >= below

        a, b, c = (np.array(v) for v in (bones[upper].head_local, bones[lower].head_local,
                                         bones[lower].tail_local))
        moved = np.array(rig.pose.bones[lower].matrix @ bones[lower].matrix_local.inverted())
        c_posed = moved[:3, :3] @ c + moved[:3, 3]

        rest_on = np.where(own_upper[:, None], segment_closest(rest, a, b), segment_closest(rest, b, c))
        posed_on = np.where(own_upper[:, None], segment_closest(posed, a, b),
                            segment_closest(posed, b, c_posed))
        rest_distance = np.linalg.norm(rest - rest_on, axis=1)
        radial = posed - posed_on
        posed_distance = np.maximum(np.linalg.norm(radial, axis=1), 1e-6)
        ratio = np.clip(rest_distance / posed_distance, 1.0, MOST_RATIO)

        outward = -unit(unit(a - b) + unit(c_posed - b))
        facing = np.clip(((radial / posed_distance[:, None]) @ outward + 0.3) / 0.8, 0.0, 1.0)
        side = INSIDE_SHARE + (1 - INSIDE_SHARE) * facing * facing * (3 - 2 * facing)

        reach = np.linalg.norm(rest - b, axis=1) / RADIUS
        mask = np.clip((above + below - 0.5) / 0.4, 0.0, 1.0) * np.clip(1 - reach * reach, 0.0, 1.0) ** 2
        offset = radial * ((ratio - 1) * side * mask)[:, None]

        for _ in range(SMOOTH_ROUNDS):
            total = np.zeros_like(offset)
            np.add.at(total, edges[:, 0], offset[edges[:, 1]])
            np.add.at(total, edges[:, 1], offset[edges[:, 0]])
            mean = total / np.maximum(degree, 1.0)[:, None]
            offset = offset + SMOOTH_STEP * (mean - offset)
            for ids in seams:
                offset[ids] = offset[ids].mean(axis=0)

        delta = np.linalg.solve(blend[:, :3, :3], offset[:, :, None])[:, :, 0]
        size = np.linalg.norm(delta, axis=1)
        delta[size < 1e-5] = 0.0
        require(size.max() <= MORPH_LIMIT, f'{shape} moves a vertex {size.max():.4f} m')
        deltas[shape] = delta @ np.linalg.inv(to_rig[:3, :3]).T
        print(f'CORRECTIVE {shape}: {int((size >= 1e-5).sum())} vertices, at most {size.max() * 1000:.1f} mm')

    for pose_bone in rig.pose.bones:
        pose_bone.rotation_quaternion = Quaternion()
    bpy.context.view_layer.update()

    if mesh.shape_keys:
        for block in list(mesh.shape_keys.key_blocks)[::-1]:
            body.shape_key_remove(block)
    basis = body.shape_key_add(name='Basis', from_mix=False)
    base = np.empty(count * 3)
    basis.data.foreach_get('co', base)
    for shape, *_ in SHAPES:
        block = body.shape_key_add(name=shape, from_mix=False)
        block.value = 0.0
        block.data.foreach_set('co', base + deltas[shape].ravel())
    mesh.shape_keys.use_relative = True
    body.active_shape_key_index = 0
    mesh.update()

    if args.output:
        bpy.ops.wm.save_as_mainfile(filepath=args.output, compress=True, copy=True)
        saved = Path(args.output)
    else:
        bpy.ops.wm.save_mainfile(compress=True)
        saved = Path(bpy.data.filepath)
    print('CORRECTIVES', hashlib.sha256(saved.read_bytes()).hexdigest())


main()
