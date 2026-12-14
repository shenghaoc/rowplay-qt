# ADR 0022 — The athlete is posed in Rust from its own proportions

Status: accepted.

## Context

The web bends one authored clip for each sport onto the equipment with IK.
The clips fit the arm of the web hero, which is 3.6 standard deviations
longer than the survey mean (ANSUR II, males). With the web targets, the
hands of the athlete of ADR 0021 are 161.5 mm from the BikeErg bar and up
to 230.3 mm from the SkiErg grips. A clip bent onto a different body gives
jumps (ADR 0017).

## Decision

1. **Rust poses the athlete on each step** (`replay::body` in
   `rowplay-viewmodel`). The pose is a function of the rig pose of the
   step only (`replay::rig_pose` in `rowplay-core`). The same step gives
   the same pose, bit for bit. Qt does not play a clip.
2. **The GLB is the athlete.** Rust reads the joints, the rest transforms
   and the inverse binds from the embedded GLB (ADR 0024).
   - The name of a joint gives its role.
   - The glTF `extras` of the hand and foot joints hold the hand and sole
     constants and the measured flesh of the digits.
   - No other file repeats the skeleton. The asset tests pin the bytes.
3. **Derive, do not fit.** The targets come from the measured proportions
   of the athlete and a reference measured on the web hero. This is an
   intended divergence from the web.
   - The reference reach is 0.8019 m for the RowErg and 0.8067 m for the
     BikeErg. The hero uses 0.9785 of it on the BikeErg bar.
   - Do not tune a constant to pass a gate. Record a remaining gap as
     open.
   - One value is chosen: the elbow pole `ARM_POLE`,
     `[0.80, −0.10, −0.60]`. It is the bend plane of Studio,
     `[0.65, −0.22, −0.70]`, turned by 12.4°. It keeps the RowErg wrist in
     its range. Derived per-step poles jumped between steps or rolled the
     forearm out of its range.
4. **The RowErg and the BikeErg use the procedural channels of the rig
   pose.**
   - The spine takes half of the turn from pelvis to torso, thus the
     trunk bends at two joints.
   - Analytic two-bone IK closes the arms and legs. The elbow flexes 0° to
     150° and the knee 0° to 135° (American Academy of Orthopaedic
     Surgeons, *Joint Motion*, 1965).
   - The grip closure closes the fingers.
5. **RowErg.** The `armDraw` channel schedules the wrist reach
   (`rower_requested_wrist_reach`).
   - The oar yaw is solved with the arm. The grip lever is the inboard and
     the 0.04 m drop below the shaft.
   - Where the oar cannot bring the grip to the scheduled reach, the reach
     eases onto the tangency across a squared margin of 4 × 10⁻³ m². A
     hard limit made the grip jump at the finish.
6. **BikeErg.** The athlete rides a track bicycle with its hands in the
   hooks of the drops. It hinges forward at the hip until the length from
   each shoulder to its wrist is 0.96 of the straight arm. The neck takes
   half of the hinge and the head takes none. The pelvis, saddle, bar and
   pedals do not move. The marker nodes of `bike.glb` give their positions.
   - The torso, from hip joint centre to shoulder joint centre, stays 22°
     or more above the horizontal. The value is an owner decision for the
     drops. Holliday and Swart, *Sports Medicine and Health Science*
     3(2):93–100, 2021, doi:10.1016/j.smhs.2021.02.007, Table 2, give 40°
     as the lower end for fitness cyclists on the hoods of a road
     handlebar.
   - The pitch of each shoe and of its pedal is the pedal angle of Kautz
     et al., *International Journal of Sport Biomechanics* 7:29–53, 1991,
     at the crank angle.
   - The elbow pole turns toward the contact axis of the drop until the
     forearm is 51° or less from square to it. 51° is the ulnar end of
     `WRIST_DEVIATION`. The hand, wrist and trunk do not move with it.
7. **SkiErg.** Rust samples keyframed reference strokes and corrects the
   contacts with IK ([the athlete motion](../athlete-motion.md)).
   - `tools/blender/skierg_stroke.py` keys one cycle of double poling for
     glides of 5.7, 6.5, 8.0 and 9.4 m a stroke, from published
     kinematics, when the GLB is exported. The `.blend` holds no
     animation.
   - Each clip is one glTF animation, `SkiErgStroke <meters> m`, with the
     extras `rowplayStrokeMeters` and `rowplayPolePivot` and 121 samples.
   - A step blends the two adjacent clips at its cycle position, by
     `SkiErgRigPose::blend_meters`.
   - The IK layer moves the blended pose the minimum that the hard
     constraints make necessary. The hands stay closed on the grips. The
     pole is rigid and a planted tip does not move. Nothing is below the
     snow and the feet are on the platform. The pole pivot is in the range
     of the closed hand. Each joint is in its ISB range (`joint_angles`).
   - `arm_ik` solves the arm at the feasible swivel nearest to that of the
     clip (Tolani 2000, Kallmann 2008). An arm with no solution is
     `Infeasible` and is reported.
   - The solver refuses a GLB whose clip is out of a range
     (`BodyError::StrokeRange`). Out of contact, the elbow flexes 20° or
     more.
   - The motion is authored because a pull derived from rules released the
     pole before the finish.
8. **The residual of a hand is against the real grip.** The web moves the
   target by up to 80 mm. The solver does not.

## Consequences

- No web fixture asserts the hand paths or the BikeErg trunk.
- `crates/rowplay-viewmodel/tests/athlete_body.rs` pins the results on a
  sweep of 2,000 steps for each sport. The hands close to less than
  0.5 mm. The wrists, grips and shoulders move less than 28 mm a step.
- `athlete_checks.rs` holds the wrists and forearms to their ranges.
- A closed solver contact does not show skin contact
  ([the athlete](../athlete.md)).
- A change to the reference, a bound, a pole or the form of a law is a
  new decision.
