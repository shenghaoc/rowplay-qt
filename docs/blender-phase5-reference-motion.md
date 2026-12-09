# Blender Phase 5: the reference motion and its IK layer

Status: **built, and drawn by the replay.** The SkiErg's athlete and ghost
are posed from four keyframed reference strokes and a stateless IK layer.
[ADR 0022's amendment](decisions/0022-athlete-posed-in-rust.md#amendment-accepted-2026-12-10-keyframed-reference-strokes-for-the-skierg)
is the decision; this document is the design, with every value and its
source.

## The design in short

- **The base motion is authored, not derived.** Four clips of one cycle of
  double poling, one for each of four glides, are keyed in Blender 5 from
  published kinematics and carried in the athlete's GLB as glTF animation.
- **Rust blends them.** A step blends the two clips on either side of the
  stroke's glide, at the step's position in the cycle. Qt never plays a
  clip.
- **An IK layer closes the contacts.** The feet stand on their targets, the
  pole's tip stays where it is planted, and each hand holds its pole. The
  arm is solved analytically (`ArmIk`), inside every joint's typed ISB
  range. An arm that cannot be placed is an explicit `Infeasible`, and no
  rule rescues it.
- **The hands stay closed.** The pole pivots in the closed hand, as it does
  on its strap, inside the range the closed digits allow.
- **Every step is a function of the step alone.** Nothing carries over from
  one step to the next.
- **Departures from the sources are reported, in standard deviations.** A
  departure beyond 2 SD is a warning in the report and the test output,
  not a failure.

## Why a keyframed reference

Two other ways to pose the stroke were measured first, and neither holds.

- **A pull derived from rules** (an arc timed by the rig's sweep, a planted
  tip, the hand chosen on the pole's sphere) released the pole at step 175
  of 2,000, long before the finish at step 580. The arc comes down faster
  than the glide lets the pole lean back. A rule to rescue it has no
  source.
- **A reference of sourced joint angles alone, with the IK layer closing
  the pole.** The sources give the trunk, the legs, the elbow and the
  pole. They do not give the hand's hold: the forearm's pronation, the
  humerus's axial rotation and the hand's turn about the shaft. With those
  left free, a path from the plant to pole-off inside every range exists
  only if the trunk and legs depart from their means by up to 2 SD, and a
  search for it took 189 s an arm a stroke. The pose budget is 1 ms a
  frame.

So the motion is authored once, offline, where a search costs nothing at
run time, and checked numerically against the sources and the ranges. At
run time Rust only blends and closes contacts.

## Sources

- **[S]** Stöggl T, Holmberg H-C. "Double-poling biomechanics of elite
  cross-country skiers: flat versus uphill terrain." *Medicine & Science
  in Sports & Exercise* 48(8):1580–1589, 2016,
  [doi:10.1249/MSS.0000000000000943](https://doi.org/10.1249/MSS.0000000000000943).
  The primary source for every joint it reports. Read on 2026-12-09 in the
  accepted manuscript on Mid Sweden University's archive (DiVA,
  diva2:1055185), from its text layer; values from Tables 1, 3 and 4.
  - 13 elite men (180 ± 5 cm, 75.3 ± 4.3 kg), roller skiing on a
    treadmill, flat (1°) at 24 and 28.5 km/h and uphill (7°) at 13 and
    15 km/h. Pole forces and 3D whole-body kinematics (Vicon, the
    Plug-In-Gait model, 39 markers).
  - The table takes the flat condition at **24 km/h** (6.7 m/s), the flat
    speed nearer the replay's: a SkiErg at 2:00 per 500 m is 4.2 m/s. At
    24 km/h: cycle 0.88 ± 0.13 Hz, poling 0.27 ± 0.02 s, swing
    0.89 ± 0.16 s; the poling share is 24 ± 3 % for the flat condition,
    "constant" across speed (its text).
  - Its definitions, quoted: the thorax "relative to the vertical (z)
    axis (0° fully upright, 90° parallel to the horizontal plane)"; the
    ankle "90° represented the neutral position, with angles < 90
    indicating dorsiflexion"; the shoulder "0° was when the arm was
    parallel to the body, with no abduction, respectively
    anteversion/retroversion"; elbow, hip and knee "maximal extension was
    defined as 180°".
  - What it does not define: the segments of its hip angle, and the axes
    and sequence of its two shoulder angles. Both are read below, as
    inferences. It reports no humeral rotation, no wrist or forearm, no
    scapula, and no joint value in the recovery. Its minima carry no
    time, and it reports the shoulder at the plant only.
  - It also gives the pole: the forward pole angle at the plant,
    81 ± 6° (24 km/h; 80 ± 6° pooled), and the tip 36.5 ± 12.7 cm in
    front of the binding's pivot at the plant and 165 ± 13 cm behind it at
    pole-off (Table 1); and the pole's angle at pole-off, 25 ± 1°.

The two below were read in full on 2026-12-09. Their values were read from
the tables, checked against the PDF's text layer where there was one, and
are not read off any figure.

- **[H]** Holmberg H-C, Lindinger S, Stöggl T, Eitzlmair E, Müller E.
  "Biomechanical analysis of double poling in elite cross-country skiers."
  *Medicine & Science in Sports & Exercise* 37(5):807–818, 2005,
  [doi:10.1249/01.MSS.0000162615.47763.C8](https://doi.org/10.1249/01.MSS.0000162615.47763.C8).
  It fills only what [S] lacks: the times of the minima, and the recovery
  maxima.
  - 11 elite men (179.1 ± 4.7 cm), on roller skis on a treadmill at 1°.
  - One condition: 85 % of each skier's maximal double-poling speed,
    6.8 ± 0.4 m/s.
  - Poles 151 ± 4 cm, 84 ± 0.5 % of stature; the athlete's is 83 %.
  - Electrogoniometers at the elbow, hip, knee and ankle, averaged over 5
    cycles. No trunk or shoulder angles.
  - The paper does not define its angles. The goniometers were calibrated
    at 90° and 180° (elbow, hip, knee) and at 110° (ankle), which reads as
    included angles with 180° straight. That reading is this document's,
    not the paper's.
- **[Z]** Zhu Y, Wang Z, Li R, Li Y, Bai P, Gao W, Zhong Y. "Skiing economy
  and kinematic during a field double poling roller skiing among novice
  and experienced cross-country skiers." *Scientific Reports* 14:7073,
  2024, [doi:10.1038/s41598-024-57719-2](https://doi.org/10.1038/s41598-024-57719-2).
  - 5 experienced men (national level) and 5 novices, field roller skiing
    at 16 km/h on a flat track. 2D video of the right side, sagittal plane.
  - Included angles, 180° straight (stated). No shoulder, trunk or ankle
    angles.
  - Numbers are printed only for the pole's angle at the plant, the hip at
    the plant, the recovery maxima of the hip and knee, and the elbow's
    flexion range. The other events are points on its Fig. 1, with no
    values.
  - Its supplementary data disagree with Table 4 for two novice values
    (hip maximum and elbow flexion velocity). Neither is used here.
- **[C2]** Concept2, [SkiErg technique](https://www.concept2.com/training/skierg-technique).
  The arms do not fully extend. Guidance, not a measurement: it is used
  only to agree with [H]'s elbow at pole-off as the recovery's least
  flexion.
- **The scapulohumeral rhythm**, 2:1: Inman, Saunders and Abbott 1944.
- **Not used:** Sasadai J et al. "Biomechanics of double poling in
  Paralympic cross-country skiing." *Medicina* 58(2):201, 2022,
  [doi:10.3390/medicina58020201](https://doi.org/10.3390/medicina58020201).
  It is the one study on a Concept2 SkiErg, whose handles hang from a cord
  above the athlete. At its top the hand is high and the forearm points
  up, so its arm cannot hold a pole that is planted near the feet: posed
  from it, the planted tip was 0.34 m out of the arm's reach. Its scapula
  was measured with the arm 45° further forward than [S]'s and could not
  be checked against [S], so the clavicle takes the rhythm above instead.

## The keypose table

These are the authoring guide of the clips
(`tools/blender/skierg_stroke.py`), not a table in Rust. Each joint is its
own channel with keys at the events where its value was published. Means
are used; the standard deviation is kept beside each one, because
departures are reported in it. [S] is the flat condition at 24 km/h; [H]
fills what [S] does not report.

The solver's convention: 0 at the anatomical position, flexion and
dorsiflexion positive. Elbow, hip and knee flexion = 180° − the included
angle; dorsiflexion = 90° − the ankle's angle.

| Channel | Plant | Its minimum in the poling phase | Pole-off | Its maximum in the recovery | Source |
| --- | ---: | ---: | ---: | ---: | --- |
| Elbow, included | 77 ± 8 | 57 ± 8 | 129 ± 9 | none | [S] Table 3 |
| Hip (thigh on pelvis, inferred), included | 126 ± 13 | 97 ± 8 | 98 ± 7 | 170 ± 8 | [S] Table 4; the maximum [H] Table 3 |
| Knee, included | 141 ± 8 | 125 ± 6 | 128 ± 7 | 167 ± 6 | [S] Table 4; the maximum [H] Table 3 |
| Ankle, 90 neutral | 70 ± 4 | 65 ± 3 | 76 ± 5 | 105 ± 8 | [S] Table 4; the maximum [H] Table 3 |
| Thorax from the vertical | 42 ± 5 | | 71 ± 5 | none | [S] Table 3 |
| Shoulder flexion | 47 ± 7 | | none | none | [S] Table 3 |
| Shoulder abduction | 79 ± 13 | | none | none | [S] Table 3 |

| The pole | Plant | Pole-off | Source |
| --- | ---: | ---: | --- |
| Its angle to the ground | 85.72 ± 2.08° | 25 ± 1° | [Z] at the plant; [S] at pole-off |
| The tip from the binding's pivot | 36.5 ± 12.7 cm ahead | 165 ± 13 cm behind | [S] Table 1 |

- **The legs, the pelvis and the thorax are keyed from the first table.**
  The elbow and the shoulder are not keyed: the arm is closed on the pole,
  and its angles are reported against the table
  ([Known departures](#known-departures)).
- **The pole's angle at the plant is [Z]'s.** [S]'s own, 81 ± 6°, is a
  check. Posed from [S]'s arm and [S]'s tip distance alone, the pole stood
  at 86.20°, within one SD of [Z]'s, without being made to.
- **The thorax's extreme.** [S] lists a "thorax angle minimum" of 73 ± 5
  at 24 km/h. On its own definition that is the greatest forward
  inclination; its text calls it "the maximal forward angle". It has no
  time, and it lies 2° beyond pole-off's, inside one SD, so it is left
  out.
- **The hip (an inference).** [S] does not name the segments of its hip
  angle. Its kinematic model is Plug-In-Gait, whose hip is the thigh on
  the pelvis, and its own values rule out the trunk on the thigh: from its
  ankle, knee and thorax, the trunk–thigh angle at pole-off would be 71°,
  27° (about 4 SD) from its hip of 98. Read as the thigh on the pelvis, the
  thorax on the pelvis comes out at 7° of flexion at the plant and 27° at
  pole-off. [H]'s recovery maximum (170) is read as the same angle: [H]'s
  pole-off value (102) agrees with [S]'s (98).
- **The shoulder (an inference).** [S] names its two angles and their
  zero, not their axes or sequence. They are read as a Cardan sequence:
  flexion about the thorax's lateral axis, then abduction about the
  humerus's turned forward axis. That puts the arm at a humerothoracic
  elevation of acos(cos 47° · cos 79°) = 82.5° in a plane of elevation of
  8.0°, nearly in the frontal plane, elbows out. Read instead as two
  projections on the sagittal and frontal planes, it is 79.2° in a plane
  of 11.7°. The two readings differ by less than one SD.
- **The binding's pivot.** [S]'s pivot is "where the cross-country skiing
  boot is fixed to the binding", the boot's toe. On the athlete it is the
  toe: the foot mesh's foremost point skinned to the foot bone, 0.228 m
  along the bone, 5.4 cm ahead of the sole landmark (an inference: the
  athlete wears no boot). [S] reports no lateral offset, so the tip lies
  in the plane of the arm's swing (an inference).

## The timing

[S] gives its minima without times, and no recovery values. The minima
are placed at [H]'s times for the same minima, and [H]'s recovery maxima
at its own times: [H]'s cycle is 1.13 ± 0.09 s, poling 0.30 ± 0.03 s,
26.9 ± 2.9 % of the cycle. Each event is placed as a fraction of its own
phase: the poling phase (plant to pole-off) or the recovery (pole-off to
the next plant). That a minimum falls at the same fraction of [S]'s
shorter poling phase (0.27 s) is an inference.

| Event | Time | Fraction of its phase |
| --- | --- | ---: |
| Plant | 0 | 0 % of poling |
| Elbow minimum | flexion time 0.09 ± 0.02 s | 30.0 % of poling |
| Hip minimum | flexion time 0.13 ± 0.03 s | 43.3 % of poling |
| Knee minimum | flexion time 0.15 ± 0.06 s | 50.0 % of poling |
| Pole-off | poling time 0.30 s | 100 % of poling |
| Hip maximum | minimum + extension time 0.69 ± 0.09 s | 62.6 % of recovery |
| Knee maximum | minimum + extension time 0.82 ± 0.16 s | 80.7 % of recovery |

The fractions are ratios of means, not means of ratios: the paper gives
neither. [H]'s text puts the recovery maxima in the last third of the
recovery, and the hip's 62.6 % falls just short of it. Stated, not
adjusted.

**The poling share.** The replay's SkiErg drive share is the sources'
poling share, `stroke_model::SKIERG_POLING_SHARE`: the participant-weighted
mean of [H]'s 26.9 ± 2.9 % (n = 11) and [Z]'s 26 ± 1 % (n = 5),
(11 × 26.9 + 5 × 26) / 16 = 26.61875 %, the same for every stroke. [S]
found flat double poling's share unchanged between 24 and 28.5 km/h
(24 ± 3 %), so no rate bias is kept. In a cycle of 2,000 steps the pole is
planted on steps 0 to 532. The clips' plant and pole-off fall where the
replay's drive starts and ends.

## Joints with no published value

None of these is filled with a chosen number without saying so.

| Joint | What is missing | What the clips do |
| --- | --- | --- |
| Elbow, recovery | Any value between pole-off (129) and the plant (77) | The grip's path is keyed, and the arm is closed on it. The elbow stays flexed by at least 20°: [H]'s elbow at pole-off, 160 ± 10° included, the straightest arm in the sources, with which [C2] agrees. |
| Shoulder, everywhere but the plant | [S] reports the plant only | Not keyed: it follows from the grip and the arm's keyed swivel. |
| Humerus's axial rotation | No source | Not keyed: it follows from the swivel and the hand's turn, inside its range. |
| Wrist (flexion, deviation) and forearm pronation | No double-poling study found | They follow from the hold: the hand's turn about the shaft, the pole's pivot in the hand and the arm's swivel, which are keyed inside every range ([the reference strokes](#the-reference-strokes)). |
| Thorax, recovery | [S] reports none | The spine's flexion (the thorax on the pelvis) runs from its value at pole-off (27°) to its value at the plant (7°), both from [S]'s keys, on one monotone curve. The thorax is the pelvis plus it, so the skier rises with [H]'s hip and knee. |
| Ankle, the timing of its keys | [S] and [H] give the minimum without its time | Poling minimum at 0.11 s of [H]'s 0.30 s, if [H]'s ankle extension time (0.19 s) ends at pole-off: an inference. Recovery maximum ([H]) at the knee's (80.7 %), "in the last third" as [H]'s text says. [H]'s recovery minimum (95 ± 14) is left out: its spread covers the ankle's whole range. |
| Ankle convention | [S] defines it: 90° neutral, under 90 dorsiflexion | [H]'s recovery maximum is read the same way (an inference): 15° of plantar flexion. The heel rises about the ball of the foot as far as the plantar flexion asks, and the foot stays flat while the ankle is dorsiflexed. [S] measured the heel's rise, 55 ± 34 mm at its highest, 54 ± 29 ms before the plant (24 km/h): a check, not an input. |
| The hands' top in the recovery | No source | 0.03 m above the eyes (an authoring choice). |
| Neck and head | None | The head counters 0.38 of the thorax's inclination (an inference). |
| Trunk side bend and rotation, hip abduction and rotation | No source | Zero, since the athlete is symmetric. Left and right are mirrored: every source measured one side. |
| Scapula | The athlete has a clavicle bone and no scapula | The clavicle rises by a third of the arm's elevation, the 2:1 rhythm. Protraction and tilt have no source and stay at rest. |
| The hand's opening at the release | None | None: the hand stays closed ([the strap hold](#the-strap-hold-the-hand-stays-closed)). |

## The reference strokes

`tools/blender/skierg_stroke.py` keys the clips on the athlete's rig when
`export_athlete.py` runs. The source `.blend` carries no animation and is
unchanged: the script's key table is the reviewed input (ADR 0016).

- **Four clips, by glide:** 5.7, 6.5, 8.0 and 9.4 m a stroke. Both of
  [S]'s tip distances are within 2 SD of their means from 5.64 to 9.50 m,
  and the clips cover that range to within a tenth of a metre.
- **What a clip is.** One glTF animation named `SkiErgStroke <meters> m`:
  121 samples over one cycle, a rotation on each of the 19 semantic joints
  and the hips' translation, on one `LINEAR` sampler. The sample times are
  the cycle position, 0 at the plant to 1 at the next plant, and the last
  sample repeats the first. Its extras are `rowplayStrokeMeters`, the
  glide it is authored for, and `rowplayPolePivot`, the pole's pivot in
  each closed hand at every sample.
- **How it is keyed.** The animator's controls are curves keyed only where
  a source gives a value or an authoring choice is stated, with Blender's
  automatic clamped handles on a cyclic curve: C¹, with no overshoot past a
  key at an extreme. At every frame the script reads the controls and sets
  the 19 bones in closed form.
- **In contact** the tip is on the snow and glides back at an even speed
  by `meters × 0.2661875`. The pole stands at its keyed angle, the grip is
  the pole's length up the pole from the tip, and the legs, pelvis and
  thorax are at their keys.
- **Out of contact** the grip follows keyed curves of height and forward
  distance (0.22, 0.40 and 0.48 m forward at 35, 80 and 92 % of the
  recovery, in the rig's frame), and the pole's angle rises to the
  plant's.
- **The arm** is closed on its grip analytically. The hand holds the pole
  along its thumb, turned about the shaft by a keyed turn. The pole pivots
  in the hand by a keyed pivot. The elbow sits on its circle at a keyed
  swivel. Out of contact these three keys come from an offline search: a
  dynamic program over a 5° grid of turn × swivel and five pivots, every 8
  steps, that minimizes `arm_ik::strain` with a change of at most 10°
  between grid steps, keyed every 64 steps.
- **What the script checks,** on the samples as the replay reads them and
  not on Blender's curves: out of contact the elbow is flexed by at least
  20° and the tip is above the snow.
- **What Rust checks when the solver is built:** each clip's own arm is
  inside every joint range at every sample, in contact and out of it, at
  its own swivel. A GLB whose clip is not is refused
  (`BodyError::StrokeRange`). Below 20° of elevation no shoulder rotation
  is read, so there the elbow hinge the upper arm carries is compared with
  the one its joint centres make.

Replay values that the script repeats (the sole targets, the snow, the
pole's length, the poling share) are the replay's own geometry. The Rust
checks read each clip back against the replay's values.

## The blend

`stroke_clip` reads the clips, and `body::stroke` blends them
(`BodySolver::pose_stroke`).

- **The blend key** is `SkiErgRigPose::blend_meters`: in contact the
  stroke's own distance, and through the recovery
  `stroke + (next − stroke) · smoothstep(recovery progress)`, from the
  timeline, with no state. `SkiErgRigPose::stroke_meters` keeps its
  meaning: the tip's glide uses the stroke's real distance. On a timeline
  of splits, with no strokes of its own, both are the distance of one
  cycle: the split's distance over the cycles in it.
- **Between two clips.** The key picks the two clips on either side of it.
  Their samples at the step's cycle position are interpolated by where the
  key lies between their glides: spherically for a rotation, linearly for
  the hips' translation, as within a clip.
- **Outside the covered glides** the nearest clip is used alone. Its glide
  is kept, and the planted tip slips on the snow by the difference
  (`StrokePosed::slip`). The slip is reported.
- **Out of contact the pole is blended by position, not by joint
  rotation.** Each clip's own tip and grip at each sample are measured once
  when the solver is built, and a step takes the weighted mean of the four
  samples around it. A mean of tips that are all clear of the snow is clear
  of it. A blend of joint rotations is not: the tip is at the end of a
  1.56 m lever.

## The IK layer

The blended clip is the base. The layer changes the legs and the arms
only, and only as far as a hard constraint asks.

**Hard constraints**

1. Each hand is closed on its grip (the grip closure).
2. The pole is rigid, 83 % of stature (`ski_equipment::POLE_LENGTH`).
3. In contact the tip stays at its planted point in the world. In the
   rig's frame it moves back with the distance travelled: a workout metre
   for a metre, not the length the course loop draws a metre at.
4. Out of contact the tip never goes under the snow.
5. Every joint stays inside its typed ISB range (`joint_angles`).
6. The pole's pivot in the hand stays inside the closed hand's range.
7. The feet stay on the platform.

**The trunk and the legs.** The trunk is posed by forward kinematics from
the blended clip. The legs close on their sole targets with the two-bone
solve, each foot at the clip's attitude.

**The pole's tip.** In contact the tip is planted where the blend plants
it (the clips' planted tips, interpolated by the same weight) and moves
back by the blend's glide. Out of contact the tip and the grip are the
blend's, by position.

**The arm on the pole, in both phases.**

1. The grip moves to the nearest point of the sphere of the pole's length
   about the tip: the radial projection, in closed form.
2. The pole pivots first. The hand turns by the least angle that lays the
   new pole in its palm's plane, and the pole takes the pivot that lies
   along it.
3. Only a pivot beyond the hand's range turns the hand further, about the
   palm's normal ([the strap hold](#the-strap-hold-the-hand-stays-closed)).
4. `ArmIk` solves the arm to that hand at the feasible swivel nearest the
   blended clip arm's (Tolani, Goswami and Badler 2000; Kallmann 2008's
   feasible intervals), in closed form.
5. If no swivel is feasible, the arm is `Infeasible`. It keeps the blended
   clip arm, and the outcome names the binding limit. No other freedom is
   searched.

The digits stay closed, and the hand does not slide on the grip. Each step
is closed form, so the solve has no state and no iteration on the pose.

## The strap hold: the hand stays closed

A skier's pole hangs from its strap and pivots in the hand. The athlete's
hand stays closed on the grip, and the pole pivots in it.

- **The pivot's range is measured on each hand's own closure**
  (`grip::ski_pole_pivot`): 0° to 22.2130° on the left hand and 0° to
  20.6993° on the right. At 0 the pole is square across the hand. The
  index finger binds the upper end on both hands.
- **The clips key one pivot curve for both hands,** up to 20.69°: the
  right hand's end, truncated inward.
- **The range is a hard limit.** `stroke_hold` clamps the pivot to it and
  turns the hand by the excess about the palm's normal, so the wrist takes
  the excess, inside its own range.
- **So the hand never has to open.** It stays closed all cycle, on every
  sport. There is no hand opening, no strap release and no frame channel
  for one: the frame is 225 floats.

**What the pole asks.** `StrokePosed::turns` is the pivot the pole asks of
the hand at a step, before the range holds it, and `StrokePosed::pivots`
is the pivot as posed. The two hands' turns agree to 0.001°, since the
clips are mirrored. Out of contact:

| Glide | Largest turn out of contact | Left hand (to 22.2130°) | Right hand (to 20.6993°) |
| --- | --- | --- | --- |
| 5.7 m (clip) | 20.7834° | 1.4296° inside | 0.0840° past, on 182 of 1,467 steps |
| 6.5 m (clip) | 20.7164° | 1.4966° inside | 0.0170° past, on 63 |
| 8.0 m (clip) | 20.7634° | 1.4496° inside | 0.0640° past, on 120 |
| 9.4 m (clip) | 20.7496° | 1.4633° inside | 0.0503° past, on 146 |
| The blend's largest, 7.3 m, step 1,983 | 21.4739° | 0.7391° inside | 0.7745° past, on 304 |

- The left hand's range holds the turn on every step of every glide.
- The right hand's range ends 1.51° sooner. The pole asks it for 0.7745°
  more at most out of contact, and 0.4676° more at most in contact.
- **The cause is the interpolation, not the motion.** On every step out of
  contact that falls on a clip's sample, the turn is the keyed 20.69° at
  most, inside both ranges. Between samples and between clips the pole is
  blended by position and the hand by rotation, and the turn passes the
  keyed one.
- For scale: at 0.7746° past its end the right index finger would be
  0.0259 mm deeper in the pole than the range's bound allows (an estimate,
  measured once and not built).

## The checks

The tests are in `crates/rowplay-viewmodel/tests/athlete_checks.rs`.
Figures are truncated. Steps are of 2,000 a cycle, and both arms give the
same figures, mirrored. "Every glide" is each clip's own glide, every
tenth of a metre from 5.7 to 9.4 m, and 2.2, 3.9, 5.0 and 12 m outside.

| Check | Test | Result |
| --- | --- | --- |
| No arm-step in contact is `Infeasible`, at every glide, and the contact phase is the same steps at every glide | `the_skierg_arms_hold_their_poles_at_every_glide` | none |
| No arm-step is `Infeasible`, in contact or out of it | `the_closed_hand_holds_the_pole_inside_its_pivot_range` | none |
| Every arm-step is inside every joint range, at every glide | `the_skierg_arms_stay_inside_their_ranges_at_every_glide` | none outside |
| Out of contact no tip is under the snow, to 0.1 mm | `a_planted_tip_slips_only_outside_the_covered_glides` | least clearance +0.0089 mm (9.4 m, step 533) |
| No bone's world rotation turns more than 4.9° in a step (test D, the 19 bones) | `nothing_turns_far_between_steps_at_any_glide` | 4.89° at most (7.2 m, the right upper arm, step 532, pole-off) |
| Nor, where the distance changes between strokes, more than 1.23° | `nothing_turns_far_where_the_distance_changes_between_strokes` | 1.22° at most, over a change from 2.2, 5.7, 9.4 or 12 m to any other of them |
| A planted tip slips only outside the covered glides | the same test | 0.9310 m at 2.2 m, 0.4788 m at 3.9 m, 0.0798 m at 5.4 m, 0.6916 m at 12 m |
| The pole's pivot as posed is inside the hand's range, and the arm is inside its ranges where the wrist takes an excess | `the_closed_hand_holds_the_pole_inside_its_pivot_range` | holds on every step; the wrist takes an excess on 21,767 right arm-steps of the sweep and no left one |
| The arms against [S], in SD | `the_reference_strokes_report_their_departures` | [Known departures](#known-departures) |
| Each clip's own arm is inside every range at every sample | the solver's build (`BodyError::StrokeRange`) | all four clips pass |
| The pose solve costs under 1 ms a frame, athlete and ghost, in release | `tests/pose_budget.rs` | 38.5 µs at 8 m (99th percentile 55.8 µs); 38.6 µs blended at 7.2 and 8.7 m (55.7 µs); Apple M5, 2026-12-10 |

Measured over the same sweep, not asserted: the least elbow flexion out
of contact is 27.62° (5.7 m, step 883).

**The clips, read back on their 121 samples:**

| Clip | Least elbow flexion out of contact | Least margin to full reach (0.5467 m) | Least tip clearance out of contact |
| --- | --- | --- | --- |
| 5.7 m | 27.61° (sample 53) | 15.7 mm (sample 53) | 0.000 mm (sample 32, pole-off) |
| 6.5 m | 43.27° (sample 53) | 38.4 mm (sample 53) | 0.000 mm (sample 32) |
| 8.0 m | 56.13° (sample 71) | 64.1 mm (sample 71) | 0.000 mm (sample 32) |
| 9.4 m | 46.81° (sample 65) | 44.8 mm (sample 65) | 0.000 mm (sample 32) |

**The demo workouts' real sequences** (the three SkiErg demos, every
stroke at 2,000 steps, through `stroke_pose_at` and `pose_stroke`):

| Workout | Strokes | Infeasible arm-steps | Test D, largest | At a stroke boundary | Slip, largest (its stroke's distance) |
| --- | ---: | ---: | --- | --- | --- |
| 1003 | 166 | 0 | 0.511° | 0.358° | 0.0798 m (5.40 m) |
| 1008 | 164 | 0 | 0.511° | 0.358° | 0.9310 m (2.20 m) |
| 1015 | 814 | 0 | 0.570° | 0.358° | 0.4788 m (3.90 m) |

**The arm's ISB angles over the dense sweep** (both arms, 2,001 steps of
the 8 m stroke), which the checks pin as records:

| Angle | Record | Outside its range |
| --- | --- | --- |
| Wrist: flexion, extension, radial and ulnar deviation, largest | 46.85°, 56.06°, 27.84°, 45.39° | no step |
| Forearm pronation | 3.46° to 91.37° | no step |
| Elbow carrying angle | 0°: a hinge | |
| Shoulder axial rotation | −79.67° to 16.87° | no step |

The shoulder's axial rotation is not read on 632 arm-steps, where the arm
is raised less than 20° and the plane of elevation has no meaning.

## Known departures

**Each clip's placed keys.** A clip's glide fixes how far its tip travels,
so the tip's places and some keys are placed off their means, each within
2 SD. The 8.0 m clip is nearest the means.

| Clip | Tip ahead of the toe at the plant ([S] 36.5 ± 12.7 cm) | Tip behind at pole-off ([S] 165 ± 13 cm) | Placed keys |
| --- | --- | --- | --- |
| 5.7 m | 12 cm, −1.92 SD | 139.7 cm, −1.94 SD | thorax 34° at the plant (−1.6 SD); knee 121° at pole-off (−1.0); pole 81.8° at the plant (−1.88), 23.2° at pole-off (−1.8) |
| 6.5 m | 20 cm, −1.29 SD | 152.9 cm, −0.93 SD | as 5.7 m |
| 8.0 m | 41.5 cm, +0.39 SD | 171.3 cm, +0.48 SD | knee 121° at pole-off (−1.0); thorax 76° at pole-off (+1.0); pole 26.9° at pole-off (+1.9) |
| 9.4 m | 60 cm, +1.85 SD | 190.1 cm, +1.93 SD | thorax 51° at the plant, 80° at pole-off (+1.8, +1.8); knee 116° (−1.71), hip 111° (+1.85), ankle 85° (+1.8) at pole-off; pole 89.8° at the plant (+1.96), 26.9° at pole-off (+1.9) |

**The arms against [S].** The arm is closed on the pole, so its angles are
an outcome. `the_reference_strokes_report_their_departures` prints them,
and a departure beyond 2 SD (bold) is a warning.

| Clip | Elbow, included: plant (77 ± 8), minimum (57 ± 8), pole-off (129 ± 9) | Shoulder at the plant: flexion (47 ± 7), abduction (79 ± 13) | Elevation, plane ([S]: 82.52°, 8.09°) |
| --- | --- | --- | --- |
| 5.7 m | 48.48 (**−3.57**), 50.83 (−0.77), 120.58 (−0.94) | −133.07 (**−25.72**), 76.35 (−0.20) | 99.27°, −10.06° |
| 6.5 m | 64.31 (−1.59), 55.92 (−0.14), 119.18 (−1.09) | 136.66 (**+12.81**), 74.89 (−0.32) | 100.93°, 10.50° |
| 8.0 m | 84.13 (+0.89), 70.97 (+1.75), 112.75 (−1.81) | 137.84 (**+12.98**), 61.15 (−1.37) | 110.96°, 20.30° |
| 9.4 m | 97.62 (**+2.58**), 82.52 (**+3.19**), 101.48 (**−3.06**) | 143.49 (**+13.78**), 51.57 (**−2.11**) | 119.97°, 25.27° |

- **The shoulder's flexion, every clip.** The pole stands at [Z]'s angle
  at the plant (81.8° to 89.8°), so the grip is 1.60 to 1.62 m up, above
  the shoulder (1.46 m): the arm is elevated 99° to 120°, against
  [S]'s 82.5°. Above the horizontal, the Cardan reading (flexion, then
  abduction) is ill-conditioned: a few degrees of elevation move its
  flexion past 90°, and at 5.7 m, where the arm is 10° behind the
  frontal plane, it wraps to −133°. The elevation, 16° to 37° above
  [S]'s, is the comparable figure. The cause is in the sources: [Z]'s
  steep pole with [S]'s tip distance asks for a higher grip than [S]'s
  shoulder angles give.
- **The elbow at 5.7 m, at the plant.** The tip is only 12 cm ahead of the
  toe and the pole 81.8° to the ground, so the grip is near the shoulder
  and the elbow bends to 48°.
- **The elbow at 9.4 m, through contact.** The tip is 60 cm ahead at the
  plant, so the arm reaches further (straighter at the plant and at the
  minimum), and 190 cm behind at pole-off, where the trunk's lean takes
  the shoulder forward and the elbow bends.

**Other departures.**

- **The jump at pole-off.** The arm leaves the planted tip for the free pole
  at the end of the drive share, and the two do not meet at every glide. At
  7.05 m a stroke the largest turn of a joint against its parent across
  that boundary is 5.2°, and each wrist moves 20.6 mm; the median step at
  that glide is 0.17° and 1.2 mm. Test D's bound holds it
  ([the checks](#the-checks)).

- **Outside the covered glides** (under 5.64 m or over 9.50 m a stroke)
  the planted tip slips, by the difference between the stroke's travel in
  contact and the nearest clip's glide. The demo workouts reach 0.9310 m
  of slip, at 2.2 m a stroke.
- **The conditions.** The primary source is roller skiing at 24 km/h. A
  SkiErg at 2:00 per 500 m is 4.2 m/s, and it has no snow: the replay
  draws the stroke as skiing.
- **The glide.** At 8 m a stroke the tip travels 2.12 m in contact. [H]'s
  skiers travel 6.8 × 0.30 = 2.04 m, and [S]'s tips travel 205 ± 17 cm on
  the flat, pooled.
- **The right hand's pivot.** The blend asks up to 0.7745° more than the
  right hand's range, and the wrist takes it
  ([the strap hold](#the-strap-hold-the-hand-stays-closed)).
- **The inferences** are named where they are made: the hip's segments,
  the shoulder's sequence, the ankle's timing and convention, the toe as
  the binding's pivot, the tip in the arm's plane of swing, and the
  head's counter-tilt.

## What the replay draws

The replay poses the SkiErg's athlete and ghost with
`BodySolver::pose_stroke` (`backend::replay::pose_participant`).
`BodySolver::pose` hands the SkiErg to it, so every caller gets the same
pose. The poles drawn are the posed hands' poles. Their grip leaves roll
with the posed trunk's lean (`StrokePosed::torso_lean`, the hips-to-neck
line), and the close-up camera aims at the posed hips. The feet stand on
`geometry::SKI_FOOT`.

## What it replaced

On the SkiErg only. None of this is in the tree any more:

- **The body channels of `motion_graph::sample_skier`** (the arm, hip and
  knee pulses, the pole sweep, plant and flight, and their landmarks).
  It keeps the surge and the rebound, which feed the course's cues
  (`course::AccentCues`), and `SKI_POLE_OFF_CYCLE` for them.
- **The SkiErg's part of `rig_pose` and of `sport_kinematics`**: the
  posture, the preferred hand, the planted tip and the pole's flight.
  `SkiErgRigPose` keeps the cycle position, the stroke's distance and the
  blend key, and `pose::rig_targets` is none for the SkiErg.
- **The SkiErg closure in `body.rs`** (ADR 0022 item 6): its passes, the
  reach floor after the release, the spin and tilt reliefs,
  `ski_grip_reach`, and the wrist's keep-cap and the shoulder's share of
  the pronation (`wrist.rs`).
- **The pull of the Layer C design**: its arc, its derived tip and its
  push. Its decision 3, the pole's length, stays. Layer C's estimate that
  the clavicle takes about one third of the arm's swing is, on the SkiErg,
  the 2:1 rhythm.
- **The drive share of 0.34**, moved by rate, power and duration and
  clamped to 0.28–0.46: a rule with no source, at its cap on every demo
  SkiErg stroke.

It keeps the replay's state and timing, the 225-float frame, the grip
closure, `ArmIk`, the legs' IK, the pole's length, stateless posing, and
the GLB as the athlete.

## RowErg and BikeErg, later

The same scheme fits both. Their sources are found and checked when that
work starts, and none is cited here.

- **RowErg.** Keys at the catch, mid-drive, the finish and mid-recovery,
  from published ergometer-rowing kinematics, for the knee, hip, trunk,
  elbow and shoulder. The hard constraints: the hands on the handle, the
  feet on the stretcher, the seat on its rail. The handle's path then
  follows from the reference with the IK layer, instead of the `armDraw`
  schedule and the fixed elbow pole of ADR 0022 item 4. The oar's yaw
  stays solved with the arm.
- **BikeErg.** The pedals and the saddle fix the legs almost entirely. The
  reference adds the ankle's pattern over the crank's turn, from published
  pedalling kinematics, and the elbow on the hoods. The torso keeps its
  sourced 40° (ADR 0022 item 7). `ArmIk` closes the hands on the hoods
  with the reference's swivel as preferred. The forearm-squaring rule of
  item 7 goes if the reference elbow keeps the wrist inside its range.

Their first step is the move to `ArmIk`, which starts as a new stack after
this one.
