# ADR 0025 — The athlete's contract carries deformation: corrective shapes and shoulder helpers

Status: accepted (2026-12-10, owner-directed). The contract is built; the
shapes, the helper joints and their drivers are not. **Supersedes
[ADR 0023](0023-frame-grows-for-pose-driven-channels.md)**, the draft that
proposed the same growth, corrective shape weights, with four floats.

## Context

The athlete's skin follows 19 semantic bones and 32 hand helpers. Where a
joint folds far from its rest pose, linear skinning loses volume: the
elbows, the knees, the wrists and the shoulders. Two standard remedies need
more than the bones:

- **A corrective shape** is a morph target that restores the volume at a
  key pose. It needs a weight on each frame.
- **A half-angle helper joint** turns part of the way with a bone, so the
  skin around the joint blends between three rotations instead of two. It
  needs a rotation on each frame.

Both values follow from the posed bones. QML assigns what Rust computes and
computes nothing itself, so both come from Rust, in the frame. The frame
was 225 floats and all of them were spoken for, and the repository's guide
asks for a decision before the frame changes. ADR 0023 proposed four
weights and was never accepted. This ADR is that decision, for the shapes
and helpers the next step builds and for nothing else.

## Decision

1. **The frame gains a deformation block after the equipment block.** No
   existing offset moves. The frame is 241 floats: 28 of header, 19 joints
   of 7, 64 of equipment and 16 of deformation. The athlete and the ghost
   each have a frame of this layout.

   | Offset | Floats | Contents |
   | --- | --- | --- |
   | 225 | 8 | corrective shape weights, 0 to 1, in the order below |
   | 233 | 4 | left shoulder helper's rotation, `x, y, z, w` |
   | 237 | 4 | right shoulder helper's rotation, `x, y, z, w` |

   **Reserved, not added:** the forearm twist joints
   ([design](../blender-phase5-forearm-twist-joints.md#the-frames-growth),
   decided on 2026-12-10 and not built) take the 16 floats after this
   block when they are built: four rotations at offsets 241, 245, 249 and
   253, for a frame of 257. Until then the frame ends at 241 and nothing
   reads past it.

2. **Eight corrective shapes, in this order:** `correctiveLeftElbow`,
   `correctiveRightElbow`, `correctiveLeftKnee`, `correctiveRightKnee`,
   `correctiveLeftWrist`, `correctiveRightWrist`, `correctiveLeftShoulder`,
   `correctiveRightShoulder`. The order is `frame::CORRECTIVE_NAMES`, and
   the exporter, the reader and `build.rs` each check the asset against it.
   The shoulder pair is there because the shoulder may need a shape on top
   of its helper. If it does not, the two floats stay 0 and the asset
   still carries the two shapes, empty; removing them is a later decision.
3. **Two shoulder helper joints:** `athleteLeftShoulderHalf` and
   `athleteRightShoulderHalf`. Each is a child of its side's clavicle and
   rests exactly on its upper arm: the same rest translation, rotation and
   scale. Its frame entry is its rotation relative to the clavicle, like
   every joint rotation in the frame. Its translation is its rest
   translation, which the node has from the asset, so the frame carries no
   translation for it.
4. **A shape moves positions only.** It has no normal and no tangent
   target, and no vertex moves more than 30 mm. The normals are the rest
   pose's. The exporter writes each shape as a sparse accessor, and the
   canonicaliser and the reader accept sparse accessors for morph targets
   and nowhere else.
5. **The parts are optional as a whole.** An athlete has all eight shapes
   or none, and both helpers or neither. The committed athlete has none of
   them. Rust then writes the block's rest values (every weight 0, each
   helper at its upper arm's rest rotation) and QML assigns nothing.
6. **Every value is a function of the posed bones alone,** like the pose
   itself (ADR 0022): a weight from a joint's angle between its rest and
   its key pose, a helper's rotation from its upper arm's. The drivers are
   built with the shapes.
7. **The skin stays eight primitives, and one weight drives a shape on all
   of them.** `build.rs` keeps the first eight entries of the generated
   model's `morphTargets` and exposes them as `correctives`
   ([below](#one-weight-per-shape)).

## What was measured

Measured with Blender 5.3.0 and Qt 6.11.2 (balsam) on Windows 11, D3D11,
on a probe: the committed athlete with eight 20 mm test shapes and the two
helper joints. The probe is not in the repository.

### GLB size

| Athlete | Bytes |
| --- | --- |
| The committed athlete | 2,132,784 |
| with the two helper joints | 2,133,448 |
| with the helpers and eight shapes, sparse, positions only | 2,211,756 |
| the same, sparse, positions and normals | 2,907,012 |
| the same, dense, positions only | 4,800,036 |
| the same, dense, positions and normals | 7,463,284 |

- Forcing dense accessors costs 2.58 MB for eight shapes that move a few
  hundred vertices each. Sparse costs 78 kB.
- A normal target costs more than the position target it goes with.
  Blender finds a rounding-sized change of normal on thousands of vertices
  that a shape does not move, and each one becomes a sparse entry.
- A primitive that a shape does not touch still gets a target for it: a
  sparse accessor of one entry.
- The real shapes' size depends on how many vertices they move. The next
  step reports it.

### One weight per shape

The skin has eight primitives, one for each material. glTF puts morph
targets on a primitive, so balsam writes one `MorphTarget` for each shape
on each primitive: 64, all listed in the one model's `morphTargets`.

Qt Quick 3D reads only the first of that list, as many entries as the mesh
has shapes, and entry *i* moves shape *i* on every primitive:

- Weights of 1 on the first 8 targets and on all 64 drew the same pixels
  (0 pixels differ).
- Weights of 1 on targets 9 to 64 alone drew the same pixels as no weight.
- With the first 8 at 1, the shirt and the skin both moved, and they are
  different primitives.

So one weight for each shape is enough, and merging the skin into one
primitive is not needed. It would also harm the materials. The eight
primitives are the eight roles, each with its own material: colours bound
to the theme, each role's own roughness and metalness, and the ghost's
translucent shorts and trim. One primitive has one material.

`build.rs` therefore keeps the first eight targets, checks each one's name
and that it moves positions only, removes the other 56 and lists the kept
ones as the component's `correctives`.

**Eight shapes is the ceiling.** On a probe with nine shapes, a weight on
the eighth entry of the list moved its shape (2,093 pixels) and a weight
on the ninth or the tenth moved nothing (0 pixels). Qt 6.11 draws a
mesh's first eight shapes and no more, so the frame's eight weights use
all of them. A ninth shape needs another mechanism or a shape given up.

**This rests on how Qt 6.11.2 reads the list, which its documentation
does not promise.** The gate checks it once the athlete has shapes: with
the shoulder shapes forced, a capture must change where the shirt covers
the shoulder, and the shirt is not the first primitive. It must be
verified again on Qt 6.12, when this stack is rebased after the
surroundings stack: the two pixel probes above and the gate's check.

### In the app

With the probe athlete in place of the committed one and every weight
forced to 1, the app loaded it, the `captures` walk passed, and the
athlete and the ghost drew the test shapes. The committed athlete and
zero weights were restored afterwards.

## Consequences

- `frame::LENGTH` is 241. The layout the scene reads gains `correctives`,
  `correctiveCount`, `shoulderHalfLeft` and `shoulderHalfRight`.
- The reader accepts 51 joints or 53, and no shapes or the eight. It
  refuses a helper without its pair, under another parent or off its upper
  arm's rest, and shapes that are partial, renamed, reordered, not at
  weight 0 or not position-only. It also refuses a name list with an entry
  that is not a string, and a shape whose dense or sparse storage reaches
  past its data (sparse indices must strictly increase) or whose delta is
  not finite or moves a vertex over 30 mm.
- The repository's guide now names the 241-float frame.
- The forearm twist joints
  ([design](../blender-phase5-forearm-twist-joints.md#the-frames-growth),
  accepted 2026-12-10, not built) add 16 floats after this block when they
  are built: 257.
- Until the shapes exist, the pose solve writes 16 constants more a frame.

## Alternatives

| Alternative | Why not |
| --- | --- |
| ADR 0023's four weights | It sized the block for elbows and knees only, with no helper rotation. |
| QML derives the weights and the helper rotations from the joints it already assigns | Arithmetic on each frame in QML, which the guide forbids. |
| The helpers in the joint block, 7 floats each | Every equipment offset moves, to send six constants. |
| One skin primitive | One material for eight roles; not needed, as measured. |
| Dense morph accessors | 2.58 MB for eight shapes. |
| A weight for each shape on each primitive | 64 assignments a frame for the athlete and 64 for the ghost, 56 of which Qt ignores. |
