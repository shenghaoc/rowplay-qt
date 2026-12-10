# ADR 0023 — The replay frame grows for pose-driven channels (draft)

Status: **superseded by
[ADR 0025](0025-deformation-block-in-the-frame.md) (2026-12-10). It was a
draft and was never accepted.** ADR 0025 decides the frame's growth for
corrective shapes, with other numbers: eight weights and two helper
rotations. What follows is the draft as it stood.

The owner's decisions of 2026-12-08 on the
[Layer C design](../blender-phase5-layer-c-design.md) narrowed it and set
when it is decided:

- The hand opening and the SkiErg strap release are dropped, so the two
  floats this draft asked for them are gone. The only growth left is the
  corrective shapes' four.
- The clavicle's share of the arm's swing was accepted on its own. It needs
  no growth, so it is not this ADR's to decide
  ([below](#decided-separately-the-clavicle-share)).
- This ADR is decided after the SkiErg pull and the clavicle share are
  built, on the compression that remains.
- The forearm twist joints' 16 floats are not this ADR's to decide. The
  owner accepted that growth on 2026-12-10, to take effect when the twist
  joints are built
  ([design](../blender-phase5-forearm-twist-joints.md#the-frames-growth)).

It is the "separate decision" that the repository's rule on the 225-float
frame asks for.

**Accepted for the hand opening on 2026-12-09, and returned to proposed on
2026-12-10.** The owner reinstated the hand opening on 2026-12-09, so that
the SkiErg hand could open off the snow, and accepted this ADR for it.
The channel was built on that: two floats after the equipment block (one
per hand, 0 the closure's grip and 1 the finger helpers' rest pose), an
open finger-helper table beside the closed one, and a Qt Quick Timeline
per hand on the finger helpers. It was 0 on every step of every sport.
Then the SkiErg's reference strokes were measured: the closed hand's
pivot range holds the pole through the whole cycle, and the wrist takes
what the blend asks beyond it, under 1°, inside its own range
([the measurement](../blender-phase5-reference-motion.md#the-strap-hold-the-hand-stays-closed)).
The hand stays closed on every sport, so no sport uses the channel, and
it was removed before it merged. The frame is 225 floats. This ADR is a
proposal again, and what it proposes is the corrective shapes' weights
only.

## Context

The replay frame is 225 floats: 28 of header, 19 semantic joints of 7, and
64 of equipment (`crates/rowplay-viewmodel/src/replay/frame.rs`). Every
slot is used. Rust writes it once per tick and QML reads it in one
`applyFrame`.

Blender Phase 5 has met one need that is neither a joint nor a piece of
equipment: **how much of a corrective shape to apply.** Skin weights cannot
hold the shoulder of an arm raised past 100° or the front of a hip flexed
past 100° (the rebuild record's Deformation section). A corrective shape
can, and its weight is a single number that follows from the joint's angle.

What is known:

- **Shape keys reach Qt Quick 3D with weights from Rust.** A spike, kept
  out of the tree, took two shape keys from the `.blend` through glTF and
  balsam, with weights computed in Rust and carried in a frame grown by
  two floats. balsam writes one `MorphTarget` per primitive and key. Qt
  Quick 3D reads only the first *n* entries of `Model.morphTargets`, where
  *n* is the mesh's target count, and entry *i* drives key *i* on every
  primitive. Two keys added about 198 kB to the GLB and left the triangle
  count alone. The median frame time with both driven was 18.89 and
  19.00 ms against 18.19 and 18.91 ms without (RowErg, High tier, Direct3D
  11 on integrated graphics): inside the run-to-run spread.
- **The compression today.** The shoulders' compressed share is 16.92 % at
  worst (SkiErg pull) and the hips' 14.73 % (RowErg catch).
- **What comes first changes the shoulders' figure.** The SkiErg pull is
  to follow the hand's arc, which removes the twist past 90° that wrings
  the SkiErg shoulder. The clavicle is to take about one third of the
  arm's swing, which on the captured poses brings the shoulders'
  compressed share from 11.09 % to 8.17 % on average and from 16.92 % to
  13.68 % at worst. Neither is built, so what is left for a shoulder shape
  is not known.
- **Nothing that comes first touches the hips.** Their crease is at the
  RowErg catch, which the pull and the clavicle do not change.

## Decision (proposed)

1. **The frame gains a channel block after the equipment block.** No
   existing offset moves. `LENGTH` is 225 plus the channels in use, the
   ghost's frame has the same layout, and QML reads each offset by name
   from the frame layout.
2. **A channel is a scalar that Rust computes and Qt applies.** It is a
   function of the step alone, continuous in the cycle with a continuous
   rate, and lies in 0 to 1. `applyFrame` assigns it to one Qt property
   (`MorphTarget.weight`) and does no arithmetic on it. A value that needs
   logic in QML to be used is not a channel.
3. **Corrective shape weights: up to four floats** (each shoulder by the
   arm's swing off rest, each hip by its flexion), added when the shapes
   are authored and not before, and only for the joints that still need
   one. `build.rs` binds `weight` on the first *n* morph targets of the
   athlete's model, the export validator pins the keys' names and order,
   and the asset's provenance is re-pinned.
4. **Nothing else about the frame changes**: the replay's state and
   timing, the 19 joints and their meaning, the equipment block, and one
   frame per tick over the one bridge property.

With all four in use the frame is 229 floats.

## Decided separately: the clavicle share

The owner accepted it on 2026-12-08: the clavicle takes about one third of
the arm's swing, as the body's scapulohumeral rhythm does (roughly 2:1). It
amends ADR 0022's solver law and does not touch the frame. It comes after
the SkiErg pull and before any shoulder corrective, because it changes the
pose a corrective is sculpted on. It is recorded in the
[Layer C design](../blender-phase5-layer-c-design.md#5-the-shoulders-and-hips-f),
and ADR 0022 is amended when it lands.

## Options considered

What each costs is known. What each leaves at the shoulders is not, until
the pull and the clavicle share are built and the deformation is captured
again.

| Option | What it leaves |
| --- | --- |
| Keep 225 floats | No corrective shape. The hips keep their crease (14.73 % at worst), which nothing else addresses. The shoulders keep whatever the pull and the clavicle share leave: 13.68 % at worst by the clavicle share's estimate on today's poses, and not yet measured with the new pull. This is the choice if that remainder is acceptable, or if the owner rejects the growth. |
| Grow by four: both shoulders and both hips | Shapes for all four joints. It pays for shoulder shapes that the pull and the clavicle share may have made unnecessary. |
| Grow by two: the hips only | Shapes where nothing else helps. It is the smallest growth if the shoulders come out acceptable. |
| Weights computed in QML from the joints | Logic in QML, per frame. The architecture puts it in Rust. |
| A separate bridge property per channel | More bridge crossings per frame for values that belong to the frame. |
| Corrective bones in place of shapes | More bones for the solver to place and more joints in the frame. A shape needs one float. |

## Consequences

If accepted:

- `frame.rs` (the block and `LENGTH`), the frame layout QML reads, the
  body solver (the values), `ReplayScene.qml` (one assignment per channel),
  `export_athlete.py`, the canonical pack check, `athlete.rs`, `build.rs`
  and their tests change.
- The repository's guide says to preserve the 225-float frame unless
  separately decided. On acceptance that line names this ADR.
- The gate walk gains no capture. A channel's range is checked from the
  walk's logged lines.

Whatever is decided:

- The sequence is the Layer C design's: the digit flesh, the thumbs, the
  SkiErg pull and the clavicle share need none of this and come first.
- It does not buy the SkiErg arm's roll or the SkiErg wrist figures. Those
  are the pull's, and no channel reaches them.

## Asked of the owner, after the pull and the clavicle share are built

- Whether the compression that remains needs a shape, at the shoulders and
  at the hips.
- If it does: accept or reject the channel block (items 1 and 2) and the
  weights (item 3), for the joints that need them.
