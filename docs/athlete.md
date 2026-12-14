# The athlete

The decisions are in
[ADR 0017](decisions/0017-athlete-contact-truth-and-hero-fit.md) (contact),
[ADR 0021](decisions/0021-reviewed-cc0-athlete-source.md) (source),
[ADR 0022](decisions/0022-athlete-posed-in-rust.md) (pose) and
[ADR 0025](decisions/0025-deformation-block-in-the-frame.md) (deformation).
[ASSET_PROVENANCE.md](../ASSET_PROVENANCE.md) gives each file, its licence
and its hash.

## Source

ADR 0021 gives the anatomical base and the licence. The repository keeps
the reviewed snapshot as
`assets/replay/authored/sources/rowplay-human-base-male-v1.4.1.blend`.

`assets/replay/authored/rowplay-athlete.blend` is the source file. It is a
saved model, and no script can make it again. It contains these
modifications of the base:

- A uniform scale of 1.1064884850315604. The stature is 1.876 m with the
  hair (`ski_equipment::ATHLETE_STATURE`).
- A jersey, shorts, cuffs, short hair and closed shoes.
- The rig, the hand helpers, the skin weights and the corrective shapes.

The parent hierarchy of the bones and the body-part words in their names
come from the athlete contract of rowplay (MIT). No other data does.

The athlete has 48,632 triangles and 27,644 exported vertices. ADR 0021
gives the triangle budget.

## Export

`tools/blender/export_athlete.py` exports
`assets/replay/authored/rowplay-athlete.glb` from the source file. The
exporter makes no geometry. It does these steps:

1. It compares the SHA-256 of the source file with the reviewed value and
   examines the source file. A difference stops the export.
2. It keys the SkiErg reference strokes on the rig (`skierg_stroke.py`).
3. It multiplies the baked look into the vertex colours
   (`athlete_look.py`).
4. It measures the hand constants, the sole contacts and the digit flesh.
5. It writes the GLB and examines the result.

`tools/blender/athlete_correctives.py` calculates the eight corrective
shapes from the weights and saves them in the source file. If you change a
weight, run this script and then export the athlete with the new SHA-256.
[tools/blender/README.md](../tools/blender/README.md) gives the commands.

## Skeleton and contract

The GLB is the only description of the athlete. `replay::athlete` in
`rowplay-viewmodel` reads it, also when `rowplay-app` builds. Each fault
is a named `AthleteError`.

The skin has 53 joints. The name of a joint is `athlete` and then its part
(`athleteLeftHand`). The name is also the role of the joint.

- **19 semantic bones** make the pose. The frame sequence is hips, spine,
  chest, neck, head, then for each side the clavicle, upper arm, forearm
  and hand, then for each side the upper leg, lower leg and foot.
- **32 hand helpers.** Each hand has one finger carrier
  (`athleteLeftFingers`) and three segments for each of the five digits
  (`athleteLeftIndexDistal`).
- **2 shoulder helpers**, `athleteLeftShoulderHalf` and
  `athleteRightShoulderHalf`. Each is a child of its clavicle and moves the
  skin only.

The GLB contains this data:

- One skinned mesh of sixteen material primitives: the eight roles (skin,
  fabric, shorts, footwear, hair, trim, eye and face detail), then the
  eight outfit regions of
  [ADR 0026](decisions/0026-an-outfit-per-sport-on-one-mesh.md).
- The rest transforms and the inverse bind matrices.
- A maximum of four normalised joint influences for each vertex.
- Eight corrective shapes as sparse morph targets that move positions
  only. The `extras` of the mesh give `targetNames` and `correctiveKeys`.
- Four animations, `SkiErgStroke 5.7 m`, `6.5 m`, `8.0 m` and `9.4 m`,
  each with `rowplayStrokeMeters` and `rowplayPolePivot` in its `extras`.
- In the `extras` of each hand joint: `palmContact`, `palmNormal`,
  `longAxis`, `curlAxis`, `tipLengths` and `digitFlesh`.
- In the `extras` of each foot joint: `soleContact`.

The reader applies these limits:

- 75,000 triangles maximum.
- Each inverse bind agrees with the rest transforms in 1e-4.
- A fingertip is 0.1 m or less after its last joint.
- The digit flesh is from 2 mm to 30 mm.
- A corrective shape moves a vertex 30 mm at most.

## Pose solver

ADR 0022 gives the rules of the pose solver. `replay::body` in
`rowplay-viewmodel` contains the solver (`BodySolver`).

### RowErg and BikeErg

The rig pose of the step (`rowplay_core::replay::rig_pose`) gives the
targets for the pelvis, the hands and the feet, and the attitude of each
trunk segment. The solver does these steps:

1. **The trunk.** Each trunk bone turns from its rest orientation by the
   attitude of its segment. The hips go to the pelvis target.
2. **The legs and the arms.** A two-bone solve (`solve_limb`) puts each
   hand and foot on its target. The elbow flexes from 0° to 150° and the
   knee from 0° to 135°. Each limb stays 2 mm inside its full reach. A pole
   vector sets the direction of the elbow or the knee.
3. **The hands.** Each hand takes the frame of its grip channel and the
   wrist refinements of the sport. The solver alternates the hand
   orientation and the arm solve until the orientation changes by less
   than 1e-10 rad. The wrist budgets are 75° of twist, 150° of flexion
   and 150° of deviation (`rowplay_core::replay::wrist`).

ADR 0022 gives the elbow pole `ARM_POLE` and the special laws of the
RowErg and the BikeErg. The RowErg reach eases onto the nearest grip
position with `ROW_TANGENCY_EASE`.

### SkiErg

The SkiErg pose comes from the four reference strokes in the GLB. For each
step, Rust blends the two strokes that are adjacent to the stroke distance.
Then an inverse-kinematics layer closes the contacts. The hands stay closed
on the grips, and the pole pivots in the closed hand.
[The athlete's motion](athlete-motion.md) gives the design.

The pole length from the tip to the strap attachment is 85 % of the
stature. The FIS limit for classical technique is 83 % between the same
points, thus the pole is a training pole. The solver measures the pole
from the tip to the centre of the grip channel, which is 30 mm less. Thus
`ski_equipment::POLE_LENGTH` is 1.5646 m, the length of the reference
strokes. The basket is 26 mm above the tip. The feet and the skis are
0.22 m apart, on the two tracks.

ADR 0025 gives the layout of the frame (`replay::frame`).
[docs/ci-and-releases.md](ci-and-releases.md) gives the pose budget.

## Contact truth

ADR 0017 gives the rules. These are also not corrections: a larger grip
radius, a larger finger limit without evidence, and a skin weight that is
set to get a count.

### Seat and feet

The seat carriage and the pelvis move with the same group.

- The carriage is at `ROW_SEAT_CARRIAGE` plus `[0, seat_y, seat_z]`. The
  top of the seat pad is at `row_equipment::SEAT_TOP`, 0.1155 m above the
  water at rest.
- The hips target is 0.110 m above the top of the seat pad
  (`ROW_PELVIS_OVER_SEAT`).
- `seat_z` is 0.26 m minus 0.44 m times the pelvis travel.

Each sole has a target: the footboard on the RowErg (`geometry::ROW_FOOT`),
the platform on the SkiErg (`geometry::SKI_FOOT`) and the pedal on the
BikeErg. The `soleContact` of each foot joint goes to the target.

The BikeErg targets are the marker nodes of `bike.glb`
(`bike::BikeFit`): the saddle, the two grips in the hooks of the handlebar
and the two pedal axles. The hips target is 0.110 m above the saddle
marker. The pitch of each shoe is the pedal angle of Kautz et al. (1991)
at the crank angle (`bike_equipment::shoe_pitch`), and the pedal has the
same pitch.

`cargo xtask hero-fit` measures the seat, the feet and the cockpit against
the skinned athlete. [The hero fit](hero-fit.md) gives the rows.

### Tolerances

The hand target is the centre of the grip channel on the equipment. The
dense sweep is steps 0 to 2,000 of one stroke at 30 strokes for each
minute.

| Quantity | Limit | Check |
| --- | --- | --- |
| Hand off its grip | less than 0.5 mm | `the_hands_close_on_every_step` |
| Sole off its target | less than 0.5 mm | `the_soles_reach_their_targets_on_every_step` |
| Movement of a wrist, grip or shoulder in one step | less than 28 mm | `nothing_jumps_between_steps` |
| Turn of a SkiErg joint in one step | 4.9° maximum | `nothing_turns_far_between_steps_at_any_glide` |
| The same turn where the stroke distance changes | 1.23° maximum | `nothing_turns_far_where_the_distance_changes_between_strokes` |
| BikeErg torso above the horizontal | 22° minimum | `the_bike_hinge_keeps_the_torso_inside_its_bound` |
| A step after a seek | bit-identical | `a_step_does_not_depend_on_the_steps_before_it` |
| Drawn pole against the solver pole | 1 µm | `the_skierg_pole_is_83_percent_of_stature` |
| Digit counted as seated | 4 mm band | `the_grip_seats_the_recorded_digits` |
| Grip surface model against the drawn triangles | 2 mm | `a_digit_seated_on_the_model_touches_the_drawn_grip` |

The last check is in `replay::grip_surface`. The other checks are in
`tests/athlete_body.rs` and `tests/athlete_checks.rs`.

### Ranges of motion

`tests/athlete_checks.rs` measures the posed joints in the ISB convention
during the dense sweep. The ranges are in
`rowplay_core::replay::joint_angles`. Where a study gives a mean and a
standard deviation, the limit is the mean plus two standard deviations.

- Elbow flexion: 0° to 150°. Knee flexion: 0° to 135°.
- Wrist flexion: 92° of extension to 79° of flexion.
- Wrist deviation: 39° radial to 51° ulnar.
- Forearm pronation: 2° to 182°.
- Shoulder axial rotation: 130° external to 70° internal, read only when
  the arm elevation is between 20° and 160°.
- Sideways bend of the elbow: 15° maximum.
- Hip flexion: 20° of extension to 136.9° of flexion.
- Hip adduction: 52.8° of abduction to 45.1° of adduction.
- Hip rotation: 47.2° external to 49.0° internal.
- Ankle dorsiflexion: 54.7° plantar to 26.9° dorsal.
- Foot inversion: 36.8° of eversion to 41.5° of inversion.

The module cites the source of each limit.

The `current` module of the test pins each measured extreme. A value that
is outside its range is a known defect, and the pin prevents an increase
that no test shows. These values are outside their ranges:

- RowErg wrist ulnar deviation: 54.82° on 23 steps after the finish.
- RowErg shoulder internal rotation: 79.92° on steps 799 to 854.

All other pinned angles are in their ranges.

### Commands

Run these commands from the repository root:

```sh
cargo test -p rowplay-viewmodel
cargo test -p rowplay-viewmodel --test athlete_checks -- --ignored --nocapture print_the_measurements
cargo run -p rowplay-viewmodel --example contact_probe -- --dense
cargo run -p rowplay-viewmodel --example grip_surfaces
```

`contact_probe` prints the grip closure, the hand targets, the residuals
and the joint transforms as JSON. The gate walk
([CONTRIBUTING.md](../CONTRIBUTING.md)) examines the line
`replay grip <sport>: N/M digit contacts` in the log.

### Skin evidence

No tool in the tree measures the drawn skin against the drawn equipment.
Use these 11 phases and criteria for that check in native captures:

- RowErg: catch 0, mid-drive 380, finish 760, half slide 1,380.
- SkiErg: approach 1,900, plant 0, pull 300, release 540, recovery 1,100.
- BikeErg: top 0, quarter crank 500.
- A digit is seated when its skin is 2 mm or less from the drawn surface.
  It floats at more than 3 mm.
- An intersection of more than 5 mm is a gross defect.

## Hand grip

`rowplay_core::replay::hand_grip` solves the grip closure one time for each
sport and each hand. The result is a table of rotations for the finger
helpers (`GripTable` in `replay::grip`). The scene applies the table, and
then the hand moves as one unit.

The centre of the grip channel is the palm contact plus the seat flesh plus
the seat radius (`HandFrame::channel_centre`). The stage limits are 1.57,
1.92 and 1.40 rad for a finger and 1.0, 1.25 and 1.35 rad for the thumb.

### Digit flesh

The grip closure holds each bone point of a digit at the surface plus the
flesh at that point. Thus the modelled skin of a seated digit is on the
surface, not the bone.

The exporter measures the flesh on the mesh, from the bone axis along the
palm side to the skin of the digit. Each value is a ray cast in the rest
pose against the face set of the digit. The stations are the head of the
intermediate bone, the head of the distal bone and the pad. The pad value
is the largest of 65 points along the distal bone.

The values are from 6.97 mm (right little finger, distal joint) to
12.91 mm (left thumb, pad). The grip closure adds no compression
allowance.

### Grip surfaces

The grip closure holds each hand on the surface of the drawn equipment.
`replay::grip_surface` measures each surface from the GLB that the scene
draws. `build.rs` of `rowplay-app` does the measurement and embeds the
result. If the measurement cannot use a mesh, the build fails and gives the
sport and the node.

The measurement cuts the mesh across the closure axis at stations that are
1 mm or less apart, and reads each outline along 360 rays.

- A surface that is round in 2 mm at each station is a surface of
  revolution with caps at its ends.
- The RowErg handle is round with one radius in 2 mm. Thus it is a
  cylinder. Its end is the stop that the thumb pushes, 0.04 m thumb-ward of
  the channel centre.
- A surface that is not round is the drawn sections. Only the BikeErg can
  use sections, because its hand keeps one roll about the drop.

| | RowErg handle | SkiErg grip | BikeErg drop |
| --- | --- | --- | --- |
| Node | `equipment:row:oar-rig:grip` | `equipment:ski:pole-grip` | `bike:frame:bar-tape` |
| File | `authored/rowing-shell.glb` | `authored/ski-pole.glb` | `authored/bike.glb` |
| Shape | cylinder | revolution, 115 stations | sections, 181 stations |
| Radius | 21.41 to 23.30 mm | 6.75 to 17.24 mm | not applicable |
| Held length from the channel centre | -280.00 to 39.99 mm | -80.63 to 32.99 mm | -110.20 to 69.00 mm |
| Seat radius | 22.35 mm | 15.34 mm | 13.00 mm |

`the_measured_grips_are_pinned` pins these values. If a drawn grip changes,
the test fails. Then run the `grip_surfaces` example, examine the hands
again and pin the new values.

### Thumbs

No thumb angle is fitted. The grip closure calculates the RowErg and SkiErg
oppositions from the hand of the athlete.

- **RowErg.** The thumb pushes the flat end of the handle. The opposition
  starts at 0.3 rad and turns 1° at a time in each direction, for a quarter
  turn at most. The first opposition that puts the pad on the end face is
  used (`grip::row_thumb_on_the_end_face`). The hand does not move.
- **SkiErg.** The thumb points along the pole toward the top of the grip.
  The opposition starts parallel to the pole and turns 1° at a time until
  the pad is on a shaft of the seat radius
  (`grip::ski_thumb_toward_the_grip_top`). The thumb stays straight. The
  cosine of its angle to the grip top must be more than 0.97.
- **BikeErg.** The thumb hooks around the drop at an opposition of 1.56 rad.
  The grip closure holds only its pad.

The grip closure seats these digits, and the gate walk expects these
counts:

- RowErg: 10 of 10.
- SkiErg: 8 of 10. The drawn grip ends 32.99 mm above the channel centre,
  and the straight thumbs go farther than that.
- BikeErg: 8 of 10. The pads of the thumbs do not touch the drawn drop.

The drawn top of the SkiErg grip is correct, because a real pole grip ends
a few centimetres above the fist.

### Known limits of the grip

- One grip closure applies to all steps of a sport, but the equipment
  moves in the hand during the stroke. Thus a little finger or an index
  finger can be 2 mm to 4 mm off the grip at one phase.
- The flesh is measured in the rest pose. The posed skin above a flexed
  distal joint is 1.8 mm to 2.5 mm thinner. Thus the skin of a seated
  finger can be more than 2 mm off the surface.
- The end of the RowErg handle is a plane in the grip closure, not the disc
  of the handle.

## Deformation

Qt Quick 3D uses linear blend skinning with four joint influences for each
vertex. Three parts of the design decrease the loss of volume at a joint.

- **Weights.** A heat solve made the weights. At each shoulder, the share
  of the arm is a harmonic field. The reach of the thigh up the back is
  removed. At the elbows, knees and wrists, the share between the two bones
  moves away from one half by a gain of 1.5. This change decreases to zero
  at 12 cm from the joint.
- **Shoulder helpers and corrective shapes.** ADR 0025 gives the two
  parts and the laws of their values.

The key poses are SkiErg step 310 for the elbow, RowErg step 0 for the
knee, BikeErg steps 700 (left) and 1,300 (right) for the wrist, and RowErg
step 760 for the shoulder. At the wrist key, the hand is in the hook of the
drop of the track handlebar.

`tests/athlete_deformation.rs` skins the athlete on the CPU with the frame
values at the 11 phases of "Skin evidence". It measures the skin that is
8 cm or less from a joint:

- *Thin*: the share of vertices at less than 0.8 of their rest distance to
  the bone.
- *Stretched*: the share of rest area with a principal stretch of more than
  2.
- *Folded*: the share of area that is turned over.

`the_skin_holds_its_shape_at_every_phase` permits these maximum values,
and `print_the_deformation_table` prints the measured values:

- Elbow: thin 13.5 %, stretched 7.5 %, folded 6.5 %.
- Knee: thin 14.5 %, stretched 8.0 %, folded 10.0 %.
- Shoulder: thin 14.0 %, stretched 1.5 %, folded 3.5 %.
- Wrist: thin 8.5 %, stretched 5.5 %, folded 3.5 %.

### Known limits of the skin

- The narrower weights give less thin skin and more stretched skin.
- The crease on the inner side of a flexed elbow or knee counts as folded
  skin. No part of the design removes it.
- At the RowErg finish the shoulder shape has only 0.41 of its full
  weight, because the shape was keyed at a different arm position.
- The knee shape was keyed with the feet apart, but the shoes hold the
  feet 13 cm apart. Thus the knee limit for thin skin is 14.5 %.
- The hips have no corrective shape. A hip that is flexed more than 100°
  has a crease at its front.
- The forearm has one joint. Thus the skin becomes thin where the forearm
  turns: at the elbow on the SkiErg and at the wrist on the other sports.
- At the SkiErg pull, the stretched skin of the forearm adjacent to the
  elbow crease shows a faceted highlight. No shape has normal targets.
- The shapes add approximately 0.9 ms to 1.3 ms to a frame at the High and
  Ultra tiers on Intel UHD Graphics 630.

## Open work

All items are tracked in #259.

### Forearm twist joints

The design is decided. It is not built.

**Cause.** Pronation and supination occur along the forearm. With one
forearm joint, two adjacent joints differ by the full turn Δ about the
forearm axis. Linear blend skinning puts a vertex with equal weights at
`r × cos(Δ / 2)` from the axis, where `r` is its rest distance. For a turn
of 100°, the vertex keeps 64 % of its radius.

**Joints.** Each forearm gets two twist joints. They are leaves of the
forearm joint, on the forearm axis, with the rest rotation of the forearm.
The skeleton then has 57 joints.

| Joint | Parent | Turn | Skin |
| --- | --- | --- | --- |
| `athleteLeftForearm` | upper arm | none, the hinge only | the elbow end |
| `athleteLeftForearmTwist1` | forearm | θ / 2 | the middle |
| `athleteLeftForearmTwist2` | forearm | θ | the wrist end |
| `athleteLeftHand` | forearm | the swing and θ | no change |

- θ is the turn of the hand about the forearm axis, from the swing-twist
  split of the hand against the forearm.
- Twist joint *k* of *n* takes *k*/*n* of θ.
- The hand stays the child of the forearm joint. Thus no joint changes its
  parent or its world position, and the world rotation of the hand does not
  change.
- Rust calculates the twist joints for each step. The reference strokes
  get no new channels.
- With two joints, adjacent joints differ by θ / 2. For a turn of 100°, a
  vertex keeps 91 % of its radius. Three joints keep 96 %, for two more
  joints and 8 more floats.

**Weight split.** Qt Quick 3D permits four joint influences for each
vertex, and the exporter and the reader refuse more. The split adds no
fifth influence. Let *s* be the position along the forearm axis, 0 at the
elbow centre and 1 at the wrist centre.

- *s* less than 0.30: no change.
- *s* from 0.30 to 0.80: the forearm weight is divided between two
  adjacent joints by position. These are the forearm joint and twist
  joint 1 up to the middle, then twist joints 1 and 2.
- *s* more than 0.80: the full forearm weight moves to twist joint 2.

Each forearm has 1,896 weighted vertices. The 626 vertices in the middle
band have one influence and get two. The count of vertices with four
influences stays 3,076. With the twist joints at rest, each vertex stays in
its position.

**Frame growth.** The frame gets a block of 16 floats after the deformation
block: one quaternion for each of the four twist joints. The frame then has
257 floats, and no offset moves. A twist joint keeps its rest translation
from the asset. QML assigns four more rotations for the athlete and four
for the ghost. ADR 0022 and the rule for the frame size change when this is
built.

**Sequence.** Build the asset first, then the pose. Do this work after the
RowErg and the BikeErg use `ArmIk`, because the wrist twist budget of 75°
has no function when the wrist has no twist.

**Acceptance.**

- On the dense sweep of each sport, the world position of each joint and
  the world rotation of the hand do not change.
- The twist of the forearm joint from rest is 0 on all steps.
- The deformation, the pose budget and the hand contact are measured again.

The upper arm can get twist joints by the same design, for 16 more floats.

### Other items

- **RowErg and BikeErg motion.** Pose the two sports from reference strokes
  and `ArmIk`, as the SkiErg. This item includes the RowErg wrist and
  shoulder values that are outside their ranges.
- **Clavicle share.** The clavicle takes one third of the arm elevation in
  the SkiErg reference strokes. On the RowErg and the BikeErg it follows
  the trunk only. The same share there changes the law of ADR 0022.
- **SkiErg thumb seat.** With the thumb along the pole, no pose in the
  thumb limits puts the pad on the drawn grip.
- **BikeErg thumb seat.** A real hand puts the thumb around the inner side
  of the drop.
- **Grip limits.** Measure the digit flesh on the flexed skin, and correct
  the end digits that are off the grip at one phase.
- **Skin limits.** Key the shoulder shape and the knee shape again, then
  decrease the knee limit to 13 %. Correct the hip crease.
- **Pelvis height.** The hips target is a constant 0.110 m above the seat.
  At the catch the pelvis pitches forward and the skin is 4.5 mm above the
  seat. The pelvis law must follow the pitch.
- **Toe joint.** The foot is one rigid segment. At the RowErg catch the
  toe is 1.4 mm below the plane of the sole.
- **Pole length.** A pole at the FIS limit of 83 % is 37.5 mm shorter. It
  needs new reference strokes.
- **Final check.** Measure the drawn skin against the drawn equipment in
  native captures.
