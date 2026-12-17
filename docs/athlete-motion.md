# Athlete motion: the SkiErg reference strokes and the IK layer

The replay poses the SkiErg athlete and the ghost from four keyframed
reference strokes and a stateless IK layer.
[ADR 0022](decisions/0022-athlete-posed-in-rust.md) is the decision.

## Design

- `tools/blender/skierg_stroke.py` keys four clips in Blender. Each clip is
  one cycle of double poling for one glide. The athlete GLB carries the
  clips as glTF animation.
- Rust blends the two clips on each side of the glide of the stroke. Qt
  does not play a clip.
- An IK layer closes the contacts. The feet stay on their targets, the
  planted tip stays at its point, and each hand holds its pole.
- `ArmIk` solves each arm in closed form, in the typed ISB range of each
  joint. An arm with no solution is `Infeasible`. No rule changes that
  result.
- The hands stay closed. The pole pivots in the closed hand, in the range
  that the closed digits give.
- Each step is a function of that step only. No state goes from one step
  to the next step.
- The checks report each departure from the sources in standard deviations
  (SD). A departure of more than 2 SD is a warning, not a failure.

The sources do not give the hold of the hand. A search for the hold at run
time is too slow for the pose budget of 1 ms for each frame. Thus the
script does the search offline, and Rust only blends the clips and closes
the contacts.

## Sources

- **[S]** Stöggl T, Holmberg H-C. "Double-poling biomechanics of elite
  cross-country skiers: flat versus uphill terrain." *Medicine & Science
  in Sports & Exercise* 48(8):1580–1589, 2016,
  [doi:10.1249/MSS.0000000000000943](https://doi.org/10.1249/MSS.0000000000000943).
  The values are from Tables 1, 3 and 4 of the accepted manuscript (DiVA,
  diva2:1055185). [S] is the primary source for each joint that it reports.
  - 13 elite men (180 ± 5 cm, 75.3 ± 4.3 kg) on roller skis on a treadmill.
    Pole forces and 3D kinematics (Vicon, Plug-In-Gait, 39 markers).
  - The keys use the flat condition (1°) at 24 km/h (6.7 m/s). There, the
    cycle is 0.88 ± 0.13 Hz, poling 0.27 ± 0.02 s and swing 0.89 ± 0.16 s.
    The poling share is 24 ± 3 %, constant across speed.
  - Definitions: thorax from the vertical (0° upright); ankle 90° neutral,
    less than 90° is dorsiflexion; shoulder 0° with the arm parallel to the
    body; elbow, hip and knee 180° at full extension.
  - [S] does not define the segments of its hip angle or the axes and
    sequence of its two shoulder angles. It reports no humeral rotation,
    wrist, forearm or scapula, and no joint value in the recovery. Its
    minima have no time. It reports the shoulder at the plant only.
  - The pole: angle at the plant 81 ± 6° (24 km/h), angle at pole-off
    25 ± 1°, tip 36.5 ± 12.7 cm ahead of the pivot of the binding at the
    plant and 165 ± 13 cm behind it at pole-off (Table 1).
- **[H]** Holmberg H-C, Lindinger S, Stöggl T, Eitzlmair E, Müller E.
  "Biomechanical analysis of double poling in elite cross-country skiers."
  *Medicine & Science in Sports & Exercise* 37(5):807–818, 2005,
  [doi:10.1249/01.MSS.0000162615.47763.C8](https://doi.org/10.1249/01.MSS.0000162615.47763.C8).
  It supplies only the times of the minima and the recovery maxima.
  - 11 elite men (179.1 ± 4.7 cm) on roller skis on a treadmill at 1°, at
    85 % of maximal speed, 6.8 ± 0.4 m/s. Poles 151 ± 4 cm, 84 ± 0.5 % of
    stature.
  - Electrogoniometers at the elbow, hip, knee and ankle. No trunk or
    shoulder angles. Cycle 1.13 ± 0.09 s, poling 0.30 ± 0.03 s,
    26.9 ± 2.9 % of the cycle.
  - The paper does not define its angles. This project reads them as
    included angles with 180° straight, from the calibration at 90°, 180°
    and 110° (ankle).
- **[Z]** Zhu Y, Wang Z, Li R, Li Y, Bai P, Gao W, Zhong Y. "Skiing economy
  and kinematic during a field double poling roller skiing among novice
  and experienced cross-country skiers." *Scientific Reports* 14:7073,
  2024, [doi:10.1038/s41598-024-57719-2](https://doi.org/10.1038/s41598-024-57719-2).
  Five experienced men and five novices at 16 km/h, 2D video in the
  sagittal plane, included angles with 180° straight. Poling share
  26 ± 1 %.
- **[C2]** Concept2,
  [SkiErg technique](https://www.concept2.com/training/skierg-technique).
  The arms do not fully extend. This is guidance, not a measurement.
- **Scapulohumeral rhythm**, 2:1: Inman, Saunders and Abbott 1944.
- **`ArmIk`**: Tolani, Goswami and Badler 2000, with the feasible intervals
  of Kallmann 2008.

Sasadai et al. 2022
([doi:10.3390/medicina58020201](https://doi.org/10.3390/medicina58020201))
is not a source. Its handles hang from a cord above the athlete, and its
arm cannot hold a pole that is planted near the feet.

## Keys

The keys are in `tools/blender/skierg_stroke.py`. Rust has no key table.
Each value is the mean ± SD of its source, in the convention of the source.
The solver uses flexion = 180° − included angle and dorsiflexion = 90° −
ankle angle.

| Channel | Plant | Minimum in poling | Pole-off | Maximum in recovery | Source |
| --- | ---: | ---: | ---: | ---: | --- |
| Elbow, included | 77 ± 8 | 57 ± 8 | 129 ± 9 | none | [S] Table 3 |
| Hip (thigh on pelvis), included | 126 ± 13 | 97 ± 8 | 98 ± 7 | 170 ± 8 | [S] Table 4; maximum [H] Table 3 |
| Knee, included | 141 ± 8 | 125 ± 6 | 128 ± 7 | 167 ± 6 | [S] Table 4; maximum [H] Table 3 |
| Ankle, 90 neutral | 70 ± 4 | 65 ± 3 | 76 ± 5 | 105 ± 8 | [S] Table 4; maximum [H] Table 3 |
| Thorax from the vertical | 42 ± 5 | | 71 ± 5 | none | [S] Table 3 |
| Shoulder flexion | 47 ± 7 | | none | none | [S] Table 3 |
| Shoulder abduction | 79 ± 13 | | none | none | [S] Table 3 |

| Pole | Plant | Pole-off | Source |
| --- | ---: | ---: | --- |
| Angle to the ground | 85.72 ± 2.08° | 25 ± 1° | [Z] at the plant; [S] at pole-off |
| Tip from the pivot of the binding | 36.5 ± 12.7 cm ahead | 165 ± 13 cm behind | [S] Table 1 |

- The script keys the legs, the pelvis and the thorax from the first table.
  It does not key the elbow and the shoulder. The arm closes on the pole,
  and the checks report its angles against the table.
- The hip is an inference. Plug-In-Gait measures the thigh on the pelvis,
  and the other values of [S] do not agree with a trunk-on-thigh angle. The
  recovery maximum of [H] is the same angle.
- The shoulder is an inference. The two angles are a Cardan sequence:
  flexion, then abduction. That gives an elevation of
  acos(cos 47° · cos 79°) = 82.5° in a plane of elevation of 8.0°.
- The pivot of the binding is the toe of the athlete: the most forward
  point of the foot mesh, 0.228 m along the foot bone. This is an
  inference. The tip is in the plane of the arm swing, also an inference.

### Timing

The script puts each event at a fraction of its phase. The poling phase is
plant to pole-off. The recovery is pole-off to the next plant. The times
are those of [H]. Their use on the shorter poling phase of [S] is an
inference.

| Event | Time in [H] | Fraction of its phase |
| --- | --- | ---: |
| Plant | 0 | 0 % of poling |
| Elbow minimum | flexion time 0.09 ± 0.02 s | 30.0 % of poling |
| Ankle minimum | 0.11 s (0.30 s − extension time 0.19 s, an inference) | 36.7 % of poling |
| Hip minimum | flexion time 0.13 ± 0.03 s | 43.3 % of poling |
| Knee minimum | flexion time 0.15 ± 0.06 s | 50.0 % of poling |
| Pole-off | poling time 0.30 s | 100 % of poling |
| Hip maximum | minimum + extension time 0.69 ± 0.09 s | 62.6 % of recovery |
| Knee maximum | minimum + extension time 0.82 ± 0.16 s | 80.7 % of recovery |
| Ankle maximum | no time in the sources; that of the knee maximum | 80.7 % of recovery |

The poling share is `stroke_model::SKIERG_POLING_SHARE`:
(11 × 26.9 + 5 × 26) / 16 = 26.61875 %, the mean of [H] and [Z] weighted
by their participants. It is the same for each stroke. In a cycle of 2,000
steps, the pole is planted on steps 0 to 532.

### Values with no source

| Joint | What the clips do |
| --- | --- |
| Elbow in the recovery | The arm closes on the keyed grip path. The elbow stays flexed by 20° or more: the elbow of [H] at pole-off, 160 ± 10° included. [C2] agrees. |
| Shoulder, humeral rotation, wrist, forearm pronation | Not keyed. They follow from the grip and the three arm keys (turn, pivot, swivel). |
| Thorax in the recovery | The spine flexion goes from 27° at pole-off to 7° at the plant on one monotone curve. Both values follow from the keys of [S]. |
| Ankle | The maximum of [H] is 15° of plantar flexion in the convention of [S]. The heel rises about the ball of the foot by the plantar flexion. |
| Top of the hands in the recovery | 0.03 m above the eyes, at 80 % of the recovery (an authoring choice). |
| Head | It counters 0.38 of the thorax inclination (an inference). |
| Trunk side bend and rotation, hip abduction and rotation | Zero. Left and right are mirror images. |
| Clavicle | It rises by one third of the arm elevation (the 2:1 rhythm). The athlete has no scapula bone. |

## Reference strokes

`export_athlete.py` calls `skierg_stroke.author`. The source `.blend`
carries no animation. The key table of the script is the reviewed input
(ADR 0016).

- **Clips.** Four glides: 5.7, 6.5, 8.0 and 9.4 m for each stroke. Both tip
  distances of [S] are within 2 SD of their means from 5.64 to 9.50 m.
- **Format.** One glTF animation `SkiErgStroke <meters> m` has 20 `LINEAR`
  samplers of 121 samples: a rotation for each of the 19 semantic joints
  and the translation of the hips. The sample time is the cycle
  position, 0 at the plant and 1 at the next plant. The extras are
  `rowplayStrokeMeters` and `rowplayPolePivot`.
- **Controls.** The controls are cyclic curves with automatic clamped
  handles. The script reads them at each frame and sets the 19 bones in
  closed form.
- **In contact.** The tip is on the snow and moves back at a constant speed
  by `meters × 0.2661875`. The pole is at its keyed angle. The grip is one
  pole length up from the tip.
- **Out of contact.** The grip follows keyed curves: 0.22, 0.40 and 0.48 m
  forward at 35, 80 and 92 % of the recovery, in the rig frame. The pole
  angle rises to that of the plant.
- **Arm.** The fist holds the pole with its thumb side up, and the thumb
  wraps the grip. Three keys set the arm: the turn of the hand about the
  shaft, the pivot of the pole in the hand, and the swivel of the elbow. The keys are the path of least
  `arm_ik::strain` in every range, with a change of 10° or less between
  points 8 steps apart.
- **Script checks.** Out of contact, the elbow flexion is 20° or more and
  the tip is not under the snow by more than 0.1 mm. Each placed key and
  each tip distance is within 2 SD of its mean.
- **Rust check.** `BodySolver::new` refuses a GLB
  (`BodyError::StrokeRange`) if the arm of a clip is outside a joint range
  at a sample. Below 20° of elevation, the check compares the elbow hinge
  as an alternative to the shoulder rotation.

The script repeats four replay values: the sole targets, the snow height,
the pole length and the poling share.

## Blend

`stroke_clip` reads the clips. `BodySolver::pose_stroke`
(`crates/rowplay-viewmodel/src/replay/body/stroke.rs`) blends them.

- **Blend key.** `SkiErgRigPose::blend_meters` is the distance of the
  stroke in contact. In the recovery it is
  `stroke + (next − stroke) · smoothstep(recovery progress)`.
  `stroke_meters` stays the real distance of the stroke, for the tip glide.
  On a timeline of splits, both are the distance of one cycle.
- **Two clips.** The solver interpolates the samples of the two adjacent
  clips at the cycle position: spherically for a rotation, linearly for the
  hips translation.
- **Outside 5.7 to 9.4 m.** The solver uses the nearest clip and its glide.
  The planted tip slips on the snow by the difference
  (`StrokePosed::slip`).
- **Out of contact.** The solver blends the tip and the grip by position,
  as the weighted mean of four samples. A mean of tips above the snow is
  above the snow. A blend of joint rotations does not give that, because
  the tip is at the end of a 1.56 m lever.

## IK layer

The blended clip is the base. The layer changes only the legs and the arms.

Hard constraints:

1. Each hand is closed on its grip.
2. The pole is rigid. Its length as FIS measures it is 85 % of stature
   (`ski_equipment::POLE_LENGTH`).
3. In contact, the tip stays at its planted point in the world. This
   applies from 5.7 to 9.4 m of glide.
4. Out of contact, the tip is not under the snow.
5. Each joint stays in its typed ISB range (`joint_angles`).
6. The pivot of the pole stays in the range of the closed hand.
7. The feet stay on `geometry::SKI_FOOT`.

Forward kinematics poses the trunk from the blended clip. The two-bone
solve closes each leg on its sole target. The arm solve has these steps:

1. Move the grip to the nearest point of the sphere of one pole length
   about the tip.
2. Turn the hand by the smallest angle that puts the pole in the plane of
   the palm. Give the pole the pivot along that plane.
3. If the pivot is outside the range of the hand, clamp it. Turn the hand
   by the excess about the palm normal (`stroke_hold`). The wrist takes the
   excess in its range.
4. Solve the arm with `ArmIk` at the feasible swivel nearest to that of the
   blended clip.
5. If no swivel is feasible, keep the blended clip arm. The result is
   `Infeasible` and names the limit.

`grip::ski_pole_pivot` measures the pivot range on the closure of each
hand: 0° to 22.2130° on the left hand and 0° to 20.6993° on the right hand.
At 0°, the pole is square across the hand. The index finger sets the upper
limit. The clips key one pivot curve for the two hands, up to 20.69°.

`StrokePosed::turns` is the pivot that the pole asks for.
`StrokePosed::pivots` is the pivot as posed. Between samples and between
clips, the turn exceeds the right-hand range by 0.7745° at most out of
contact and 0.4676° in contact. The cause is the interpolation: position
for the pole, rotation for the hand. The left-hand range holds the turn on
each step.

`backend::replay::pose_participant` draws the result. The grip leaves of
the poles roll with `StrokePosed::torso_lean`.

## Tests

The tests are in `crates/rowplay-viewmodel/tests/athlete_checks.rs`. A
cycle has 2,000 steps. The sweep uses each tenth of a metre from 5.7 to
9.4 m, and 2.2, 3.9, 5.0 and 12 m.

| Test | What it holds |
| --- | --- |
| `the_skierg_arms_hold_their_poles_at_every_glide` | No arm step in contact is `Infeasible`. The contact steps are the same at each glide. |
| `the_skierg_arms_stay_inside_their_ranges_at_every_glide` | Each arm step is in each joint range. |
| `a_planted_tip_slips_only_outside_the_covered_glides` | The slip is zero from 5.7 to 9.4 m, 0.931 m at 2.2 m and 0.6916 m at 12 m. Out of contact, no tip is under the snow, to 0.1 mm. |
| `a_split_only_timeline_plants_without_slipping` | A timeline of splits has no slip. |
| `nothing_turns_far_between_steps_at_any_glide` | No bone turns more than 4.9° in one step. |
| `nothing_turns_far_where_the_distance_changes_between_strokes` | No bone turns more than 1.23° in one step where the distance changes. |
| `the_closed_hand_holds_the_pole_inside_its_pivot_range` | No arm step is `Infeasible`. The posed pivot is in the range of the hand. The largest turns are pinned: 20.78°, 20.71°, 20.76° and 20.74° for the clips, 21.47° at 7.3 m. |
| `a_clips_stored_free_keys_turn_the_pole_inside_the_hands_ranges` | The stored pivots of each clip are in the two ranges. |
| `the_reference_strokes_report_their_departures` | It prints the arm angles against [S] in SD. |
| `tests/pose_budget.rs` | The pose of athlete and ghost costs less than 1 ms for each frame in a release build. |

## Known departures

Each clip puts some keys away from their means, within 2 SD, because its
glide sets the travel of the tip.

| Clip | Tip ahead at the plant ([S] 36.5 ± 12.7 cm) | Tip behind at pole-off ([S] 165 ± 13 cm) | Placed keys |
| --- | --- | --- | --- |
| 5.7 m | 12 cm, −1.92 SD | 139.7 cm, −1.94 SD | thorax 34° at the plant (−1.6 SD); knee 121° at pole-off (−1.0); pole 81.8° at the plant (−1.88), 23.2° at pole-off (−1.8) |
| 6.5 m | 20 cm, −1.29 SD | 152.9 cm, −0.93 SD | as 5.7 m |
| 8.0 m | 41.5 cm, +0.39 SD | 171.3 cm, +0.48 SD | knee 121° at pole-off (−1.0); thorax 76° at pole-off (+1.0); pole 26.9° at pole-off (+1.9) |
| 9.4 m | 60 cm, +1.85 SD | 190.1 cm, +1.93 SD | thorax 51° at the plant, 80° at pole-off (+1.8, +1.8); knee 116° (−1.71), hip 111° (+1.85), ankle 85° (+1.8) at pole-off; pole 89.8° at the plant (+1.96), 26.9° at pole-off (+1.9) |

The arm angles are a result of the closure on the pole. Bold values are
more than 2 SD from [S].

| Clip | Elbow, included: plant (77 ± 8), minimum (57 ± 8), pole-off (129 ± 9) | Shoulder at the plant: flexion (47 ± 7), abduction (79 ± 13) | Elevation, plane ([S]: 82.52°, 8.09°) |
| --- | --- | --- | --- |
| 5.7 m | 48.48 (**−3.57**), 50.83 (−0.77), 120.58 (−0.94) | −133.07 (**−25.72**), 76.35 (−0.20) | 99.27°, −10.06° |
| 6.5 m | 64.31 (−1.59), 55.92 (−0.14), 119.18 (−1.09) | 136.66 (**+12.81**), 74.89 (−0.32) | 100.93°, 10.50° |
| 8.0 m | 84.13 (+0.89), 70.97 (+1.75), 112.75 (−1.81) | 137.84 (**+12.98**), 61.15 (−1.37) | 110.96°, 20.30° |
| 9.4 m | 97.62 (**+2.58**), 82.52 (**+3.19**), 101.48 (**−3.06**) | 143.49 (**+13.78**), 51.57 (**−2.11**) | 119.97°, 25.27° |

- **Shoulder flexion.** The pole angle of [Z] with the tip distance of [S]
  puts the grip above the shoulder. The arm elevation is 99° to 120°,
  against 82.5° in [S]. Above the horizontal, the Cardan flexion is
  ill-conditioned. Compare the elevation.
- **Elbow at 5.7 m.** The tip is 12 cm ahead of the toe at the plant. The
  grip is near the shoulder, and the elbow bends to 48°.
- **Elbow at 9.4 m.** The tip is 60 cm ahead at the plant and 190 cm behind
  at pole-off. The arm is straighter at the plant and more bent at
  pole-off.
- **Pole-off.** The arm goes from the planted tip to the free pole at step
  532. The two poses are not the same at each glide. The limit of 4.9° for
  each step holds the difference.
- **Glides outside the clips.** The planted tip slips.
- **Conditions.** The primary source is roller skiing at 24 km/h. A SkiErg
  at 2:00 for each 500 m is 4.2 m/s and has no snow. The replay draws the
  stroke as skiing.
