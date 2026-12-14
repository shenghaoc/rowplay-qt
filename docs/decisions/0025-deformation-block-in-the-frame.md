# ADR 0025 — The athlete's contract carries deformation: corrective shapes and shoulder helpers

Status: accepted.

## Context

The skin of the athlete follows 19 semantic bones and 32 hand helpers.
Where a joint folds far from its rest pose, linear skinning loses volume:
at the elbows, the knees, the wrists and the shoulders.

- A corrective shape is a morph target that restores the volume at a key
  pose. It must have a weight on each frame.
- A half-angle helper joint turns part of the angle of a bone. It must
  have a rotation on each frame.

QML assigns values and computes nothing, thus Rust supplies the two values
in the frame.

## Decision

1. **The frame has a deformation block after the equipment block.** The
   frame is 255 floats: 28 of header, 19 joints of 7, 78 of equipment and
   16 of deformation. The equipment block ends with one slot of 7 floats
   for each pedal of the bicycle (`pedalLeft`, `pedalRight`): a position
   and a rotation. No sport uses a slot of a different sport. The athlete and the ghost each have a frame of this
   layout.

   | Offset | Floats | Contents |
   | --- | --- | --- |
   | 239 | 8 | corrective shape weights, 0 to 1, in the order below |
   | 247 | 4 | rotation of the left shoulder helper, `x, y, z, w` |
   | 251 | 4 | rotation of the right shoulder helper, `x, y, z, w` |

   [The athlete](../athlete.md) gives the open design of the forearm twist
   joints, which extend the frame.
2. **Eight corrective shapes, in this order:** `correctiveLeftElbow`,
   `correctiveRightElbow`, `correctiveLeftKnee`, `correctiveRightKnee`,
   `correctiveLeftWrist`, `correctiveRightWrist`, `correctiveLeftShoulder`,
   `correctiveRightShoulder`. The order is `frame::CORRECTIVE_NAMES`. The
   reader and `build.rs` compare the asset with it. The exporter compares
   the asset with its own `CORRECTIVES` tuple
   (`tools/blender/export_athlete.py`), which must have the same order.
3. **Two shoulder helper joints:** `athleteLeftShoulderHalf` and
   `athleteRightShoulderHalf`. Each is a child of the clavicle of its side
   and has the rest translation, rotation and scale of its upper arm. Its
   frame entry is its rotation relative to the clavicle. The frame holds
   no translation for it.
4. **A shape moves positions only.** It has no normal target and no
   tangent target, and no vertex moves more than 30 mm. The exporter
   writes each shape as a sparse accessor. The reader accepts sparse
   accessors for morph targets only. Sparse storage adds 78 kB, and dense
   storage adds 2.58 MB.
5. **The parts are optional as a set.** An athlete has all eight shapes or
   none, and the two helpers or none. The reader accepts 51 or 53 joints.
   The committed athlete has 53 joints and the eight shapes. Without
   shapes, Rust writes each weight as 0.
6. **Each value is a function of the posed bones only** (ADR 0022). The
   laws are in `body/deformation.rs`:
   - The rotation of a helper is the middle, on the shorter arc, between
     the rest rotation and the posed rotation of its upper arm.
   - Each shape has a key: the rotation of its joint, relative to the
     parent, at the pose of the shape. The keys are
     `extras.correctiveKeys` of the mesh: eight quaternions in the order
     of the shapes.
   - A weight is 0 at the rest pose and 1 at the key, and linear in the
     angle between them. An elbow or a knee uses the included angle of its
     two bones. A wrist or a shoulder uses the direction of its bone.
7. **Each primitive of the skin has all eight shapes.** The skin has
   sixteen primitives: one for each material role, then the eight outfit
   regions of [ADR 0026](0026-an-outfit-per-sport-on-one-mesh.md). balsam
   writes 128 `MorphTarget` entries. Qt Quick 3D reads only the first
   eight, and entry *i* moves shape *i* on each primitive. `build.rs`
   keeps the first eight and removes the other 120. It makes sure that each
   kept entry has the correct name and moves positions only. It lists them
   as `correctives`.
8. **Eight shapes is the maximum.** Direct3D 11 ignores a ninth entry and
   Metal applies it. A ninth shape must use a different mechanism.

## Consequences

- `frame::LENGTH` is 255. The layout that the scene reads has
  `correctives`, `correctiveCount`, `shoulderHalfLeft` and
  `shoulderHalfRight`.
- The reader refuses an athlete that does not obey items 2 to 6. It also
  refuses shapes that are not at weight 0, a key that is not a unit
  quaternion, a delta that is not finite and storage that goes past its
  data. Sparse indices must strictly increase.
- Item 7 depends on Qt behaviour that the Qt documentation does not
  promise. The gate walk makes the capture `replay-ski-shapes` with the
  two shoulder weights forced to 10. It must differ from the SkiErg
  capture in 120 or more pixels in the region of those shapes. It must
  differ in 20 or fewer pixels in all other regions.

## Alternatives

| Alternative | Why not |
| --- | --- |
| QML derives the weights and the rotations from the joints | Arithmetic on each frame in QML, which the architecture prohibits. |
| The helpers in the joint block, 7 floats each | Each equipment offset moves, to send six constants. |
| One skin primitive | One material for eight roles. |
| A normal target for each shape | It is larger than the position target. |
| A weight for each shape on each primitive | 128 assignments a frame for each of the athlete and the ghost. Qt ignores 120 of them. |
