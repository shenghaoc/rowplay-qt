# SPDX-License-Identifier: GPL-3.0-or-later
"""The owner's SkiErg grip poses: seed them, export them, check them.

The athlete's `.blend` carries two pose actions and a pole reference per
hand and pose. The owner poses the grip in them by hand. This tool models
nothing and poses nothing by itself beyond the seed.

Run with Blender 5.3.0::

    # Export the poses to JSON (after posing; the usual command).
    blender -b --python tools/blender/ski_grip_pose.py -- export

    # Fail if the JSON is not what the .blend holds.
    blender -b --python tools/blender/ski_grip_pose.py -- check

    # Maintainer only: write the solver's pose into the .blend again. This
    # overwrites the owner's poses and changes the .blend's hash.
    blender -b --python tools/blender/ski_grip_pose.py -- seed --source-sha256 SHA

The seed is `tools/blender/ski_grip_seed.json`, the solver's pose at the
plant (step 0) and the release (step 651). The athlete tests write it and
pin it (`the_ski_grip_seed_is_the_solvers_pose`).

The export is `assets/replay/authored/sources/rowplay-athlete-ski-grip.json`.
The solver does not read it.

Spaces. The seed and the export are in the athlete's root space: metres,
+Y up, facing +Z, quaternions x, y, z, w. Blender is +Z up, so a point
(x, y, z) there is (x, -z, y) here. A pole's frame has its origin at the
pole's grip point, +Y up the shaft, +X the athlete's +X made square to the
shaft, and +Z = X cross Y. A round pole has no spin of its own, so the
frame takes it from the athlete.
"""

import argparse
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'assets/replay/authored/rowplay-athlete.blend'
SEED = Path(__file__).with_name('ski_grip_seed.json')
OUTPUT = ROOT / 'assets/replay/authored/sources/rowplay-athlete-ski-grip.json'
RIG = 'rowplay-athlete-root'
POSES = ('plant', 'release')
SIDES = ('left', 'right')
FRAME = 1
ARROWS = 0.15
# Written to the export: enough for a float32 pose, and stable across runs.
DIGITS = 6


def action_name(pose):
    return f'rowplay-ski-grip-{pose}'


def empty_name(pose, side):
    return f'rowplay-ski-pole-{pose}-{side}'


ACTIONS = tuple(action_name(pose) for pose in POSES)
EMPTIES = tuple(empty_name(pose, side) for pose in POSES for side in SIDES)


def hand_bone(side):
    return f'v4{side.capitalize()}Hand'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(condition, message):
    if not condition:
        raise SystemExit(f'ski_grip_pose: {message}')


def to_blender():
    """The athlete's root space to Blender's: (x, y, z) to (x, -z, y)."""
    from mathutils import Matrix
    return Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def transform_matrix(values):
    """A seed transform (tx, ty, tz, qx, qy, qz, qw) as a matrix."""
    from mathutils import Quaternion, Vector
    matrix = Quaternion((values[6], values[3], values[4], values[5])).to_matrix().to_4x4()
    matrix.translation = Vector(values[:3])
    return matrix


def pole_matrix(grip, up):
    """A pole's frame in the athlete's root space (module docstring)."""
    from mathutils import Matrix, Vector
    y = Vector(up).normalized()
    x = Vector((1, 0, 0))
    x = (x - y * x.dot(y)).normalized()
    z = x.cross(y)
    matrix = Matrix.Identity(4)
    for row in range(3):
        matrix[row][0], matrix[row][1], matrix[row][2] = x[row], y[row], z[row]
        matrix[row][3] = grip[row]
    return matrix


def seed_worlds(seed, locals_):
    """Every joint's matrix in the athlete's root space."""
    out = []
    for index, parent in enumerate(seed['parents']):
        local = transform_matrix(locals_[index])
        require(parent is None or parent < index, 'seed joints are not in hierarchy order')
        out.append(local if parent is None else out[parent] @ local)
    return out


def reset_pose(rig):
    from mathutils import Matrix
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)


def apply_seed_pose(rig, seed, pose):
    """Put the rig in the seed's pose. Returns nothing; sets pose bones."""
    convert = to_blender()
    worlds = seed_worlds(seed, seed['poses'][pose]['locals'])
    for index, name in enumerate(seed['joints']):
        bone = rig.data.bones[name]
        parent = seed['parents'][index]
        if parent is None:
            rest, posed = bone.matrix_local, convert @ worlds[index]
        else:
            rest = bone.parent.matrix_local.inverted() @ bone.matrix_local
            posed = worlds[parent].inverted() @ worlds[index]
        basis = rest.inverted() @ posed
        location, rotation, _ = basis.decompose()
        pose_bone = rig.pose.bones[name]
        pose_bone.location = location
        pose_bone.rotation_quaternion = rotation
        pose_bone.scale = (1, 1, 1)


def key_pose(rig, action):
    """Key every bone's location and rotation at the pose's one frame."""
    import bpy
    rig.animation_data_create().action = action
    for bone in rig.pose.bones:
        bone.keyframe_insert('location', frame=FRAME)
        bone.keyframe_insert('rotation_quaternion', frame=FRAME)
    bpy.context.view_layer.update()


def show_action(rig, action):
    """Evaluate one pose action on the rig, in memory."""
    import bpy
    reset_pose(rig)
    data = rig.animation_data_create()
    data.action = action
    if hasattr(data, 'action_slot') and data.action_slot is None and len(action.slots):
        data.action_slot = action.slots[0]
    bpy.context.scene.frame_set(FRAME)
    bpy.context.view_layer.update()


def pose_record(rig, poles):
    """What the export holds for the pose the rig is in.

    `poles` maps a side to that pole's matrix in the athlete's root space.
    """
    back = to_blender().inverted()
    record = {}
    for side in SIDES:
        bone = rig.pose.bones[hand_bone(side)]
        hand = back @ bone.matrix
        relative = poles[side].inverted() @ hand
        rotation = relative.to_quaternion().normalized()
        if rotation.w < 0:
            rotation.negate()
        digits = {}
        for child in bone.children_recursive:
            local = (child.parent.matrix.inverted() @ child.matrix).to_quaternion().normalized()
            if local.w < 0:
                local.negate()
            digits[child.name] = [round(v, DIGITS) for v in (local.x, local.y, local.z, local.w)]
        record[side] = {
            'handInPole': [round(v, DIGITS) for v in (rotation.x, rotation.y, rotation.z, rotation.w)],
            'wristInPole': [round(v, DIGITS) for v in relative.translation],
            'digits': dict(sorted(digits.items())),
        }
    return record


def empty_poles(pose):
    """The pose's pole frames, read from the .blend's reference empties."""
    import bpy
    back = to_blender().inverted()
    poles = {}
    for side in SIDES:
        empty = bpy.data.objects.get(empty_name(pose, side))
        require(empty is not None and empty.type == 'EMPTY', f'{empty_name(pose, side)} is missing')
        poles[side] = back @ empty.matrix_world
    return poles


def fixed_parts_moved(rig, seed, pose):
    """What must stay where the solver put it, and has moved: names.

    The poles are the web's and the shoulders are the motion's. A pose that
    moves either is not a grip pose. Tolerance: 1 mm, and 0.1 degrees for
    a pole's direction.
    """
    from mathutils import Vector
    back = to_blender().inverted()
    worlds = seed_worlds(seed, seed['poses'][pose]['locals'])
    moved = []
    for side in SIDES:
        name = f'v4{side.capitalize()}UpperArm'
        want = worlds[seed['joints'].index(name)].translation
        have = (back @ rig.pose.bones[name].matrix).translation
        if (have - want).length > 1e-3:
            moved.append(name)
        pole = seed['poses'][pose]['poles'][side]
        want = pole_matrix(pole['grip'], pole['up'])
        have = empty_poles(pose)[side]
        up = Vector((have[0][1], have[1][1], have[2][1]))
        if ((have.translation - want.translation).length > 1e-3
                or up.angle(Vector(pole['up'])) > 0.1 * 3.141592653589793 / 180):
            moved.append(empty_name(pose, side))
    return moved


def export_document(rig, seed):
    import bpy
    poses = {}
    for pose in POSES:
        action = bpy.data.actions.get(action_name(pose))
        require(action is not None, f'{action_name(pose)} is missing')
        show_action(rig, action)
        moved = fixed_parts_moved(rig, seed, pose)
        require(not moved, f'{pose}: moved from the solver\'s place: {", ".join(moved)}. '
                           'Keep the poles and the shoulders fixed.')
        poses[pose] = {'step': seed['poses'][pose]['step'], 'hands': pose_record(rig, empty_poles(pose))}
    return {
        'about': 'The SkiErg grip as posed by hand in rowplay-athlete.blend. '
                 'Written by tools/blender/ski_grip_pose.py; never edited by hand. '
                 'The solver does not read this file.',
        'space': 'handInPole is the hand joint\'s rotation in its pole\'s frame and wristInPole its '
                 'position there (metres). The pole\'s frame: origin at the grip point, +Y up the '
                 'shaft, +X the athlete\'s +X made square to the shaft, +Z = X cross Y. digits are '
                 'each hand joint\'s rotation in its parent joint. Quaternions x, y, z, w.',
        'source': SOURCE.name,
        'poses': poses,
    }


def write_document(document):
    OUTPUT.write_text(json.dumps(document, indent=2, allow_nan=False) + '\n')


def open_source():
    import bpy
    bpy.ops.wm.open_mainfile(filepath=str(SOURCE))
    rig = bpy.data.objects.get(RIG)
    require(rig is not None and rig.type == 'ARMATURE', f'{RIG} is missing')
    return rig


def seed_source(rig, seed):
    """Write the seed's poses and pole references into the open .blend."""
    import bpy
    convert = to_blender()
    for name in ACTIONS:
        if name in bpy.data.actions:
            bpy.data.actions.remove(bpy.data.actions[name])
    for name in EMPTIES:
        if name in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[name])
    for pose in POSES:
        apply_seed_pose(rig, seed, pose)
        action = bpy.data.actions.new(action_name(pose))
        action.use_fake_user = True
        key_pose(rig, action)
        for side in SIDES:
            pole = seed['poses'][pose]['poles'][side]
            empty = bpy.data.objects.new(empty_name(pose, side), None)
            empty.empty_display_type = 'ARROWS'
            empty.empty_display_size = ARROWS
            empty.matrix_world = convert @ pole_matrix(pole['grip'], pole['up'])
            bpy.context.scene.collection.objects.link(empty)
    # The source keeps no action on the rig: the exporter of the athlete
    # reads the rest pose, and the poses are picked in the Action editor.
    rig.animation_data_clear()
    reset_pose(rig)
    bpy.context.view_layer.update()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument('mode', choices=('export', 'check', 'seed'))
    parser.add_argument('--source-sha256', help='seed only: the .blend\'s reviewed SHA-256')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    seed = json.loads(SEED.read_text())
    if args.mode == 'seed':
        require(args.source_sha256 and sha(SOURCE) == args.source_sha256,
                'pass the .blend\'s reviewed SHA-256 with --source-sha256')
        import bpy
        rig = open_source()
        seed_source(rig, seed)
        # Compressed like the reviewed source, and with no .blend1 beside it.
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_mainfile(filepath=str(SOURCE), compress=True, relative_remap=False)
        print(json.dumps({'source': str(SOURCE), 'sha256': sha(SOURCE), 'bytes': SOURCE.stat().st_size}))
        return
    before = sha(SOURCE)
    document = export_document(open_source(), seed)
    require(sha(SOURCE) == before, 'the export changed the .blend')
    if args.mode == 'export':
        write_document(document)
        print(json.dumps({'output': str(OUTPUT), 'sha256': sha(OUTPUT)}))
    else:
        require(OUTPUT.exists() and json.loads(OUTPUT.read_text()) == document,
                f'{OUTPUT.name} is not what the .blend holds; run the export')
        print('ski_grip_pose: the export is current')


if __name__ == '__main__':
    main()
