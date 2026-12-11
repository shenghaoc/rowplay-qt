# ADR 0025 — The athlete's contract carries deformation: corrective shapes and shoulder helpers

Status: accepted (2026-12-10, owner-directed). The contract, the shapes,
the helper joints and their drivers are built. **Supersedes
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
   The shoulder pair is there because the shoulder needs a shape on top
   of its helper where the arm is drawn back.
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
   or none, and both helpers or neither. The committed athlete has all of
   them. For an athlete without shapes Rust writes every weight 0, and QML
   assigns only what the athlete has.
6. **Every value is a function of the posed bones alone,** like the pose
   itself (ADR 0022). The laws are `body/deformation.rs`'s:
   - A helper's rotation is midway, on the shorter arc, between its upper
     arm's rest rotation and its posed one.
   - Each shape has a **key**: the rotation, relative to its parent, of the
     joint it corrects at the pose the shape was derived at. The keys
     travel with the shapes, as the mesh's `extras.correctiveKeys`, eight
     quaternions in the shapes' order; shapes and keys come together.
   - An elbow's or a knee's weight follows the included angle between its
     two bones: 0 at the rest pose's angle, 1 at the key's, linear between.
   - A wrist's or a shoulder's weight follows the angle between where its
     bone points and where it points at the key: 1 at the key, falling
     linearly to 0 at the rest pose's angle from the key.
7. **The skin stays eight primitives, and one weight drives a shape on all
   of them.** (Sixteen since [ADR 0026](0026-an-outfit-per-sport-on-one-mesh.md),
   2026-12-12: the eight roles and eight outfit regions.) `build.rs` keeps the first eight entries of the generated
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
- The committed athlete, with its real shapes, is 2,212,064 bytes: 79,280
  more than it was without the shapes and helpers.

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
on the ninth or the tenth moved nothing (0 pixels), on Direct3D 11 with
Qt 6.11.2. On Metal a weight on the ninth entry did move its shape, with
Qt 6.11.2 (164 pixels) and with Qt 6.12.1 (158 pixels), and the tenth
moved nothing. The backends do not agree past eight, so eight is the
most the app can rely on, and the frame's eight weights use all of them.
A ninth shape needs another mechanism or a shape given up.

**This rests on how Qt reads the list, which its documentation does not
promise.** The gate checks part of it, on a full walk with
`QSG_RHI_BACKEND` and `ROWPLAY_SMOKE_SCREENSHOT_DIR` set: after the
SkiErg's capture it takes the same frame again with the two shoulder
shapes' weights forced to 10 (`replay-ski-shapes`), and the pair must
differ in at least 120 pixels where those shapes' vertices are on screen,
with at most 20 anywhere else. (376 pixels differed over the whole frame
on Windows, D3D11, before the region requirement.) The scene
skins the vertices with the joint nodes and inverse bind poses Qt skins
them with, at rest and forced, and projects them with `mapFrom3DScene`.
On Metal (2026-12-10) 1,425 pixels differed there and none elsewhere.
With the weights assigned in reverse order 6,017 differed, all of them
elsewhere: a count alone passed that. The shoulder
shapes are the seventh and eighth of the list and move only the shirt,
which is not the first primitive
(`the_shoulder_shapes_move_the_shirt_and_not_the_skin`), so a pair that
does not differ means those two entries no longer reach the shirt. The
check covers nothing else: not the other six shapes, and not that every
shape moves on every primitive.

**Amended 2026-12-12, the outfit regions (ADR 0026).** The skin is sixteen
primitives: the eight roles, then eight outfit regions. balsam lists 128
targets, and `build.rs` keeps the first eight as before. The shoulder
shapes now move only the upper sleeves' region, the ninth primitive
(`the_shoulder_shapes_move_the_upper_sleeves_and_no_role`), so the gate's
check shows what it showed: the list's seventh and eighth entries moving
their shapes on a primitive past the first. All eight shapes now move
region primitives only, the ninth to the fourteenth, and none of the first
eight. The frame, the shapes, their names and order and the ceiling are
unchanged. With the athlete's levels of detail, on Metal with Qt 6.12.1,
the check passes with 1,670 pixels in the region and none elsewhere in
the light scheme, 1,719 and none in the dark one.

**Verified again on Qt 6.12.1** (Metal, macOS, 2026-12-11), with the
athlete as balsam 6.12.1 writes it. balsam lists the same 64 targets in
the same order as 6.11.2. Weights of 10 on the first 8 entries and on all
64 drew the same pixels (0 differ), and weights on entries 9 to 64 alone
drew none. The first 8 moved the skin and the shirt, and the shoulder
entries, the seventh and eighth, moved only the shirt. The gate's
`replay-ski-shapes` check passed in both schemes: 1,425 pixels in the
region and none elsewhere in the light scheme, 1,492 and none in the dark
one.

### In the app

With the probe athlete in place of the committed one and every weight
forced to 1, the app loaded it, the `captures` walk passed, and the
athlete and the ghost drew the test shapes. The committed athlete and
zero weights were restored afterwards.

## Consequences

- `frame::LENGTH` is 241. The layout the scene reads gains `correctives`,
  `correctiveCount`, `shoulderHalfLeft` and `shoulderHalfRight`.
- The reader accepts 51 joints or 53, and no shapes or the eight (the
  committed athlete has 53 and the eight). It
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
- The reader takes the shapes' keys with them and refuses shapes without
  keys, keys without shapes, and a key that is not a unit quaternion.

## Alternatives

| Alternative | Why not |
| --- | --- |
| ADR 0023's four weights | It sized the block for elbows and knees only, with no helper rotation. |
| QML derives the weights and the helper rotations from the joints it already assigns | Arithmetic on each frame in QML, which the guide forbids. |
| The helpers in the joint block, 7 floats each | Every equipment offset moves, to send six constants. |
| One skin primitive | One material for eight roles; not needed, as measured. |
| Dense morph accessors | 2.58 MB for eight shapes. |
| A weight for each shape on each primitive | 64 assignments a frame for the athlete and 64 for the ghost, 56 of which Qt ignores. |
