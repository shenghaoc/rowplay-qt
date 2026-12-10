# Blender Phase 5: forearm twist joints

Status: **decided by the owner (2026-12-10). Nothing here is built.** This
is the design of forearm twist joints as a step of its own: the joints
added, the weight split, Qt Quick 3D's limit of four joint influences, and
the frame's growth. It changes no code, no asset and no pose.

The owner's decisions (2026-12-10):

- **The step is built with two twist joints on each forearm**
  ([the design](#the-design)).
- **The frame grows by 16 floats when the step is built**
  ([below](#the-frames-growth)). This is the separate decision the
  repository's guide asks for on the frame. It was taken when the frame
  was 225 floats, for 241. The frame has since become 241 floats for the
  deformation block
  ([ADR 0025](decisions/0025-deformation-block-in-the-frame.md)), so the
  step makes it 257. Until it is built, the guide's rule stands.
- **The build comes after the RowErg and the BikeErg move to `ArmIk`, in a
  later stack.** That move is a stack of its own.

The build amends [ADR 0022](decisions/0022-athlete-posed-in-rust.md) with
the law that spreads the twist and with the frame's new size.

## Why

Pronation and supination happen along the forearm. The radius turns about
the ulna, so the skin at the elbow does not turn and the skin at the wrist
turns with the hand. The joint at the elbow is a hinge, and the joint
between the forearm and the hand swings but hardly turns. The checks
already read the arm this way: the ISB elbow's third angle is the whole
turn (Wu et al. 2005, section 3.4.1), and the wrist's own rotation reads zero
(`athlete_checks.rs`).

The rig has one joint for the forearm. So the solver must put the whole
turn at one end of it, and each end is wrong:

| Sport | Where the turn sits today | The turn from the rest pose | Radius kept at equal weights, at the largest turn |
| --- | --- | --- | --- |
| SkiErg (the reference strokes) | at the elbow: the forearm joint turns about its own axis | from 4.87° toward pronation (step 583) to 102.79° toward supination (step 1,616) | 62.39 % |
| RowErg | at the wrist: the hand turns on the forearm | from 16.46° toward supination (step 1,963) to 68.54° toward pronation (step 880) | 82.63 % |
| BikeErg | at the wrist | 50.43° to 51.55° toward supination | 90.04 % |

- **Measured** on the checks' dense sweep (2,001 steps, both arms). The
  two arms mirror each other to 0.01°, and the larger figure is given.
  Each joint's local rotation is taken against its rest, and split into a
  swing and a twist about the forearm's axis, the rest direction from the
  elbow to the wrist. The sense of each turn is read from the same
  sweep's ISB pronation against the rest pose's. A scratch test printed
  the figures; it is not in the tree.
- **Radius kept** is hand arithmetic, not a measurement. Qt Quick 3D moves
  a vertex by the weighted sum of its joints' movements
  ([Vertex Skinning, read at Qt 6.11](https://doc.qt.io/qt-6/quick3d-vertex-skinning.html)).
  Take a vertex at distance *r* from the axis, weighted ½ to each of two
  joints that differ by a turn Δ about that axis. It lands at
  *r*·|½ + ½·e^(iΔ)| = *r*·cos(Δ/2). At Δ = 102.79° that is 0.6239 *r*.
  This is the collapse that rigging calls the candy wrapper.
- The rest pose reads 85.66° of ISB pronation, with the elbow flexed
  12.46°.

Earlier work met this. The BikeErg forearm was not squared further because
the wrist's turn creased the skin
([Layer C design, § 3](blender-phase5-layer-c-design.md#bikeerg-the-hood-and-the-forearm)),
and the rebuild record lists the wrists' compressed share at 9.78 % at
worst and the elbows' at 8.80 %
([Deformation](blender-phase5-athlete-rebuild.md#deformation), measured on
2026-12-08, before the SkiErg's reference strokes).

## What production rigs do

They add joints along the segment that carry a share of the turn, so that
no two neighbouring joints differ by the whole of it.

- Unity's Animation Rigging has a Twist Correction constraint, which
  redistributes "a percentage of the source rotation over a leaf bone"
  ([manual](https://docs.unity3d.com/Packages/com.unity.animation.rigging@1.0/manual/constraints/TwistCorrection.html)).
- Cascadeur gives each twist joint a strength, "how much of the base
  rotation is transferred to the twist", and can compute it from the
  joint's place between the two ends: a joint in the middle takes 0.5
  ([manual](https://cascadeur.com/help/rig/advanced_rigging/advanced_rigging_techniques/twist_bones)).
- Unreal's UE5 mannequin carries two twist joints on each limb segment, as
  leaves of the segment's joint and not as a chain, driven by a procedural
  rig after the animation. This is from third-party descriptions
  ([Reallusion's tracker](https://www.reallusion.com/FeedBackTracker/Issue/Inconsistent-twist-bone-hierarchy-in-Unreal-Engine-skeletons));
  Epic's own page for the Control Rig's Twist Bones unit did not load when
  this was written, so nothing here rests on its detail.

## The design

**Two twist joints on each forearm, as leaves of the forearm joint.** The
forearm joint stops turning about its own axis. The far twist joint takes
the whole turn, and the middle one half of it.

| Joint | Parent | Its turn | Its skin |
| --- | --- | --- | --- |
| `athleteLeftForearm` (as now) | upper arm | none: the hinge only | the elbow's end of the forearm |
| `athleteLeftForearmTwist1` (new) | forearm | ½ θ | the middle |
| `athleteLeftForearmTwist2` (new) | forearm | θ | the wrist's end, and the forearm's share of the heel of the hand |
| `athleteLeftHand` (as now) | forearm | as now: the swing and θ | as now |

The right arm mirrors it. The skeleton goes from 51 joints to 55.

- **θ is the hand's turn about the forearm's axis:** the twist of the
  swing–twist split of the hand against the forearm, from their rest
  relation. `stroke_place_arm` already computes it
  (`body/stroke.rs`), and gives it to the forearm joint. The step gives it
  to the twist joints.
- **The shares follow from the count, not from a constant:** twist joint
  *k* of *n* takes *k*/*n*. The role is in the joint's name, as ADR 0024
  asks, and the ordinal is in the role.
- **The hand stays the forearm joint's child.** So no existing joint
  changes its parent or its world position, and the hand's world rotation
  does not change; the forearm's does, since θ leaves it. Only two frame
  entries change their numbers, on the SkiErg: the forearm's local rotation
  loses θ and the hand's gains it.
- **The twist joints lie on the forearm's axis,** with the forearm's own
  rest rotation. A turn about an axis is the same from any point on it, so
  their place along the axis is free; the middle of each one's skin is the
  natural place.
- **Nothing is keyed.** The SkiErg clips keep their 20 channels. The twist
  joints are derived in Rust at every step, from the step alone.

### Why two

With *n* twist joints the largest turn between neighbours is θ/*n*:

| Twist joints on a forearm | Neighbours differ by | Radius kept: SkiErg (102.79°) | RowErg (68.54°) | BikeErg (51.55°) |
| --- | --- | --- | --- | --- |
| None (today) | θ | 62.39 % | 82.63 % | 90.04 % |
| 1, at the wrist's end, taking θ | θ | 62.39 % | 82.63 % | 90.04 % |
| 1, in the middle, taking ½ θ | ½ θ | 90.10 % | 95.56 % | 97.48 % |
| **2: ½ θ and θ** | ½ θ | 90.10 % | 95.56 % | 97.48 % |
| 3: ⅓ θ, ⅔ θ and θ | ⅓ θ | 95.56 % | 98.01 % | 98.87 % |

- One joint taking the whole turn only moves the collapse to the middle of
  the forearm.
- One joint taking half keeps the other half at the wrist, between that
  joint and the hand. The wrist's blend is the narrow one (below), and the
  anatomy puts no turn there.
- Two is the least count that leaves no turn at the elbow and none at the
  wrist.
- Three keeps 5.46 points more of the radius on the SkiErg's worst step,
  for two more joints and 8 more floats. It is the next step if the
  captures of two still show the forearm thin, and nothing else in this
  design changes for it.

## The weight split and the four-influence limit

Qt Quick 3D reads four joint indices and four weights for a vertex: "a
maximum of 4 joints can influence one vertex"
([Vertex Skinning](https://doc.qt.io/qt-6/quick3d-vertex-skinning.html)).
The exporter writes four (`export_influence_nb=4`), its validation requires
normalised weights of at most four influences, and the Rust reader refuses
anything else (`export_athlete.py`, `athlete.rs`).

Measured on the committed GLB, with *s* the place along the forearm's axis
(0 at the elbow's centre, 1 at the wrist's):

| | Left arm | Right arm |
| --- | --- | --- |
| Vertices with a forearm weight | 1,897 | 1,896 |
| The upper arm shares them up to | *s* = 0.2886 | 0.2885 |
| The forearm alone | 717, from *s* = 0.2430 to 0.8412 | 718, from 0.2423 to 0.8424 |
| The hand's side shares them from | *s* = 0.8384 | 0.8384 |
| With three influences | 234, from *s* = 0.8900 | 237, from 0.8902 |
| With four influences | 93, from *s* = 1.0601 | 91, from 1.0597 |
| In the band *s* = 0.30 to 0.80 | 626, each with one influence | 626, each with one |

The whole athlete has 27,644 exported vertices, 3,076 of them with four
influences.

So the split fits without a fifth influence anywhere:

- **Up to *s* = 0.30** nothing changes: the forearm joint and the upper
  arm, as now.
- **From *s* = 0.30 to 0.80** a vertex's forearm weight is divided between
  two neighbours, by its place: the forearm joint and twist joint 1 up to
  the middle, twist joints 1 and 2 after it. These 626 vertices an arm have
  one influence today and get two.
- **From *s* = 0.80 on** the forearm's weight goes to twist joint 2 whole.
  That is a change of joint, not of count: the 93 and 91 vertices that
  already have four keep four.

The weights stay a partition of what the forearm joint holds today, so with
the twist joints at rest every vertex lands where it does now. The count of
four-influence vertices stays 3,076, and the triangle count stays 48,632.

The split is a function of each vertex's own weights and place, so a
reviewed script can apply it to the `.blend`, as one did for the shoulders
on 2026-12-08, with its record in `ASSET_PROVENANCE.md`. The band's ends
(0.30 and 0.80) are read from the table above: inside what the forearm
holds alone, with a margin from each neighbour's reach.

## The frame's growth

The frame was 225 floats when this was decided: 28 of header, 19 semantic
joints of 7, and 64 of equipment. The table's sizes are from then. ADR
0025 has since added 16 for the deformation block, so each size below is
16 more today, and the twist block goes after that one. QML assigns each joint's position and rotation from it and
computes nothing. The twist joints' rotations are derived from the pose,
so by the same rule they come from Rust. The athlete and the ghost each
have a frame of the same layout, so each grows.

| Option | What is added | Growth | Frame | What QML does |
| --- | --- | --- | --- | --- |
| A | 4 joints of 7 in the joint block | +28 | 253 | the loop it has, four more times; every equipment offset moves by 28 |
| **B** | **a block after the equipment block: a quaternion for each twist joint** | **+16** | **241** | **four more rotation assignments; no offset moves** |
| C | a block of one angle for each twist joint | +4 | 229 | assigns one Euler component, so the joint's axis is named in QML and Qt builds the rotation |
| D | none: QML derives the turn from the hand's rotation | 0 | 225 | arithmetic on each frame, which the guide forbids |

- **B is accepted (owner, 2026-12-10).** A twist joint's translation is
  its rest translation, which the node has from the asset, so sending it
  (A) sends twelve constants. Every rotation in the frame is a quaternion that QML assigns
  as it is (`frame.rs`); B keeps that, and C breaks it to save 12 floats.
- With three twist joints an arm, B is +24 (249).
- The corrective shapes were a separate decision, since taken:
  [ADR 0025](decisions/0025-deformation-block-in-the-frame.md)'s block of
  16 floats is after the equipment block, and the twist joints' 16 follow
  it: 257 with both.
- The cost for each tick is two axis–angle rotations an arm in Rust, on a
  θ that is already computed, and eight more assignments in QML (four for
  the athlete, four for the ghost). The pose solve takes 38.5 µs a frame
  on the SkiErg against its 1 ms budget.

## What the step changes

It is two changes, and the first can be checked alone.

1. **The asset.** The four joints in the `.blend`, the weight split by a
   reviewed script, the export and its validation (55 joints), the reader's
   twist-joint roles, and the asset's hash and provenance. Until Rust turns
   them, the twist joints ride the forearm joint, so the drawn athlete does
   not change.
2. **The pose.** `place_arm` leaves the forearm joint on its hinge and
   turns the twist joints; the frame grows; QML binds four more nodes for
   the athlete and four for the ghost, and assigns them. ADR 0022 is
   amended with the law and the frame's new size, and the guide's rule on
   the frame's size is updated with it.

What does not change: the IK, the hand's world rotation, every existing
joint's world position, the contacts, the grip closure, the clips, and
every ISB reading, since the goniometers read the joint centres and the
hand.

What does change on screen: the forearm's skin on every sport; the elbow's
band on the SkiErg; and the wrist's band and the heel of the hand on the
RowErg and the BikeErg, where the forearm's side of the blend now turns
with the hand.

### Acceptance, when it is built

Each expectation comes from a route other than the code:

- **Nothing rigid moves.** Over the dense sweep of each sport, every
  existing joint's world position and the hand's world rotation equal the
  values before the step, and every pinned ISB record stands.
- **The hinge is a hinge.** The forearm joint's own twist from rest is 0 on
  every step, and the hand has no twist against twist joint 2.
- **The shares.** Twist joint 1 turns half of twist joint 2, by the same
  swing–twist split.
- **The turn is single-valued.** θ's largest size is reported with its
  margin to the half turn (77.2° today, from 102.79°), and its largest
  change in one step is reported.
- **The asset.** Normalised weights of at most four influences; 3,076
  vertices with four; 48,632 triangles; each twist joint a leaf on the
  forearm's axis with the forearm's rest rotation. Skinned in Rust with
  the twist joints at rest, every vertex is where the old weights put it.
- **The skin.** The compressed share of the elbows, the wrists and the
  forearms is captured again by the rebuild record's measure, and the
  native captures are looked at. The hand's contact figures on the RowErg
  and the BikeErg are measured again, since the heel of the hand moves.
- **Cost.** The pose budget test.

## Limits, and what is not in the step

- **Linear blending still loses radius:** about a tenth of it at the
  middle of each blend on the SkiErg's worst step (90.10 % kept). Twist
  joints divide the loss; they do not remove it.
- **The even spread is a rigging convention, not a sourced measurement.**
  No source for how the forearm's skin shares its turn along its length is
  cited here. If one is found, the shares become its figures, with the
  source.
- **The legacy wrist budget.** On the RowErg and the BikeErg the turn is
  still placed by the legacy solve's wrist budget of 75° of twist, which
  never binds (68.54° at most). With twist joints the wrist carries no
  twist, so that budget has nothing to hold. So the step is built after
  those two sports are on `ArmIk`, when one law places every arm.
- **The upper arm is not in this step.** The shoulder's axial rotation
  wrings the upper arm in the same way, and production rigs carry twist
  joints there too. The Layer C design gives the shoulders to the
  clavicle's share first. If upper-arm twist joints are wanted after it,
  the same roles, block and split serve them: 16 more floats with B.
- **No per-frame work moves to QML,** and no C++ is added.
