# ADR 0022 — The athlete is posed in Rust from its own proportions

Status: accepted (2026-12-07, explicit owner direction for Blender Phase 5.4).
The motion's adaptation to the athlete was accepted by the owner on
2026-12-02, and the SkiErg closure in item 6 is the owner's direction of
2026-12-07.

Two amendments were decided by the owner on 2026-12-08, for the
[Layer C design](../blender-phase5-layer-c-design.md): the SkiErg pull
leaves item 6's planted tip for the hand's arc with a derived tip, and the
clavicle takes about one third of the arm's swing. The first was not
built: the SkiErg is posed from
[keyframed reference strokes](#amendment-accepted-2026-12-10-keyframed-reference-strokes-for-the-skierg)
instead, which are built and drawn. The second is not built.
Until an amendment lands, this text describes the solver as built.

This ADR decides how the athlete of ADR 0021 is posed. It does not accept
the athlete: Phase 5.4 is not complete, Layer C has taken only its first
two steps (the digits' measured flesh, and the grip surfaces measured on
the drawn equipment) and the final contact calibration has not started. There are no athlete versions (owner decision,
2026-12-02): there is one athlete, the modelled one, and it replaces the old
athlete vendored from the web.

## Context

The web poses its hero athlete from three authored cycle clips, one per
sport, and then bends each sampled clip with IK passes until the hands and
feet meet their equipment. Earlier drafts of this stack copied that design
onto the modelled athlete:

- the web's clips carried over to the new rest bases
  (`rowplay-athlete-motion.json`, 7,191 lines) and a loader for them;
- a contract that repeated the GLB's skeleton, rest transforms and inverse
  binds (8,007 lines);
- a SkiErg grip posed by hand in Blender, with posing actions, pole empties,
  a seed file and a script to capture it;
- a test skeleton made from the web's hero (`web-reference-rig`) and its
  generator, so that the solver could prove it kept the web's motion.

The clips are sized for the web's hero, and its arm is not a person's.
Against Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel:
Methods and Summary Statistics* (ANSUR II), NATICK/TR-15/007, males,
n = 4,082 (sleeve outseam 593.1 mm, standard deviation 30.8 mm, at a mean
stature of 1756.2 mm):

| | The old athlete | The athlete | Survey mean at that athlete's stature |
| --- | ---: | ---: | ---: |
| Stature | 1894.8 mm | 1875.9 mm | |
| Skin over the shoulder to the wrist joint | 760.4 mm | 597.1 mm | 639.9 mm (the old athlete), 633.5 mm (the athlete) |
| Distance from that mean | +3.6 standard deviations | −1.1 standard deviations | |
| Wrist joint to fingertip | 102.2 mm | 209.5 mm | 208.6 mm, 206.5 mm |
| Reach: shoulder joint to the grip channel centre | 808 mm | 629 mm | |

The old athlete reaches that far with a hand of half length. With the web's
targets unchanged, the athlete's hands miss them by 161.5 mm on the BikeErg
and by up to 230.3 mm on the SkiErg; scale alone would need a 2.34 m and a
3.06 m athlete.

A clip bent onto a body it was not made for is where the defects of the
earlier drafts came from: the SkiErg hand had two solutions to switch
between, its wrist jumped 102.1 mm in one step where a relief angle wrapped,
and the RowErg hand closed on a target the web had moved by up to 80 mm. A
contract that repeats the GLB can disagree with it. AGENTS.md says that if a
contract encodes the defect, record an architectural decision rather than
compensate elsewhere. This is that decision.

## Decision

1. **No clips.** The body is posed in Rust every frame from the step's rig
   pose alone (`rowplay-viewmodel`'s `replay::body`). The rig pose
   (`rowplay-core`'s `replay::rig_pose`) gives the contacts (pelvis, hands,
   feet) and the attitudes of the pelvis, torso, shoulder girdle, neck and
   head (`BodyPose`), from the web's own procedural channels, read for
   intent.
   - **The trunk** is mapped onto the athlete's skeleton through its bone
     roles. Each trunk bone keeps its rest orientation, turned by its
     segment's attitude. The spine takes half the way from the pelvis to
     the torso, so the trunk bends over both spine joints instead of
     folding at one. The hips land on the pelvis target.
   - **The arms and legs** close with analytic two-bone IK. The elbow and
     knee flex about their own hinge, read from the rest skeleton, inside
     their normal range (elbow 0 to 150°, knee 0 to 135°: American Academy
     of Orthopaedic Surgeons, *Joint Motion*, 1965). A pole direction says
     which way each joint points. The hand or foot keeps the orientation
     its contact asks for, so the solve closes the contact exactly whenever
     it is in reach.
   - **The hands** take the grip channel's frame and the sport's wrist
     refinements under the wrist budgets, alternating with the arm's solve
     until the two agree. The fingers are closed by the existing grip
     closure (`handGrip.ts`'s law), solved once per sport and hand.
   - **Stateless.** Every step is a function of the step alone: the same
     step gives the same pose, bit for bit, however the replay got there.
2. **The GLB is the athlete.** Joints, rest transforms and inverse binds
   are read from the GLB, which the app embeds and reads at first use
   (ADR 0024). A joint's role is its name: the bone roles, and each
   helper's hand, digit and segment. The hand and sole constants measured
   on the source's bones, and the digits' flesh measured on its skin, are
   the glTF `extras` of the hand and foot joints. Nothing beside the GLB
   repeats it, and the asset tests pin its bytes. Generated JSON that stays
   in the repository is written compactly, one record per line.
3. **The motion adapts to the athlete.** The targets derive from the
   athlete's own measured proportions. This is a deliberate departure from
   the web's motion.
4. **Derive, do not fit.** An adjustment is a function of the athlete's
   measured reach and a reference measured on the web's hero. No constant
   is tuned for one athlete until a gate passes; a gap the derived value
   leaves is recorded as open. The reference is the hero's reach per sport:
   upper arm plus forearm at rest plus the offset the web's arm closes on
   (RowErg 0.8019 m, SkiErg 0.8078 m, BikeErg 0.8067 m), and the most of
   it the hero uses on the BikeErg bar (0.9785). Both were measured on the
   vendored old athlete, which is the hero's skeleton. The test that
   measured them left with that athlete at the switch; git history keeps
   it, and the constants keep its figures.
   - One value is chosen rather than derived, and it is disclosed: the
     elbow pole `[0.80, −0.10, −0.60]` (`ARM_POLE` in `replay::body`). It
     is Studio's anatomical bend plane `[0.65, −0.22, −0.70]` turned by
     12.4°: 10.3° further out (from 42.9° to 53.1° out of straight back)
     and 7.3° less far down (from 13.0° to 5.7° below the horizontal). It
     was found by trial. With Studio's plane the athlete's RowErg wrist
     deviated radially past the 20° normal range on 85 of the dense
     sweep's 2,001 steps (24.45° at worst); with this one it stays inside
     on every step (16.77° at worst). On the SkiErg each step takes the
     grip closure's elbow instead.
   - Per-step poles derived from the athlete's own geometry (shoulder,
     hand target, handle direction, limb lengths) were measured over the
     same sweep, and none did as well. The rule tried first places the
     elbow where the wrist is nearest neutral, each angle measured against
     its normal range: the AAOS ranges (1965) as Schoenmarklin and Marras
     tabulate them (1993, Table 8), which `athlete_checks.rs` holds the
     wrist to.
     - Alone, it kept the RowErg wrist inside its range, but it rolled the
       forearm past its 80° on both machines, and the elbow jumped up to
       0.37 m between neighbouring steps.
     - With the forearm's roll counted as well, the RowErg wrist and roll
       stayed inside their ranges, but the cost has two shallow minima
       about 90° apart that trade places between neighbouring steps, so
       the elbow jumped 0.28 to 0.31 m at three steps.
     - Unweighted, in closed form, it was continuous (an elbow step of
       17.7 mm at most), but the RowErg wrist deviated radially 21.5°, past
       the range on 26 steps, and the forearm turned through ±180°.
     - The rest pose's own elbow plane, held in the rig's frame or carried
       by the clavicle, took the RowErg wrist 48 to 53° radially, past the
       range on 134 to 137 steps.

     Three of these kept the BikeErg wrist inside its range, which the fixed
     pole does not (44.1° of extension and 33.0° of ulnar deviation, on
     every step), each by rolling the forearm past its range. A pole that
     is a function of the step alone but jumps between steps breaks the
     stateless continuity of rule 1, so the fixed value stays until a
     derived rule does as well. On the BikeErg, item 7 turns it toward
     the hood.
5. **RowErg.** The web's arm authority is kept on the athlete's own bones.
   - The `armDraw` channel schedules the wrist's reach from the shoulder
     for this athlete's upper arm and forearm (`rower_requested_wrist_reach`).
   - The oar's yaw is solved with the arm, on the sphere of that reach about
     the reach origin, the shoulder plus the hand's channel offset (the
     web's `reachOrigins`). The solve uses the grip's own lever, the inboard
     and the 0.04 m drop below the shaft. The web's yaw solve leaves out the
     drop, and on this athlete that left the hands up to 12.7 mm open.
   - Where the scheduled reach is shorter than the nearest the oar can bring
     the grip, the reach eases onto that tangency (a C¹ ramp over a squared
     margin of 4 × 10⁻³ m²) instead of pinning to it. Pinned, the grip
     stepped 53 mm at the finish.
   - The tilt relief takes the SkiErg's guard (item 6). The flat-wrist roll
     is the web's, with its own wrap guard.
   - The feet miss the stretcher with the legs straight; they and the oar
     fit are Phase 6's.
6. **SkiErg.** The closure is the web's (`placePoleArms`). Four things in it
   follow the athlete, and none is fitted:
   - **The arc.** The rig authors the preferred grip for the hero's arm. A
     shorter arm carries it on the same arc about its own shoulder, scaled
     by its reach over the reference (0.777 for this athlete). The scale
     applies only below 1.
   - **The fist channel.** The closure reaches with the channel the arm
     closes on: the athlete's measured offset from the wrist to the grip
     channel (81.5 mm, with the channel on the seat radius measured on the
     drawn grip since Layer C step A2; the hero's hand has 42.7 mm).
   - **The passes.** The web runs four passes of grip, wrist frame, grip. A
     longer channel turns a change of the frame into a larger change of the
     grip, so the closure runs the web's four and carries on only while the
     hand is more than 0.01 mm outside its reach interval. The count is a
     function of the step alone.
   - **After the release.** The web holds the hand out on a floor of reach
     after the release. The floor eases onto the arm (over 20 mm of reach)
     instead of switching on, and where it binds, the grip moves out along
     its line from the shoulder and the pole is carried with the hand: a
     free tip is placed again from the moved grip. Each pole keeps its
     length, and a planted tip stays where the web puts it.

   The wrist reliefs read their angles on the hand's own side. The spin
   relief reads the forearm up to a quarter turn past opposite and fades to
   zero on both sides of the moved wrap, over the web's own guard window
   (`placeArms`: 0.15 to 0.6 rad). The tilt relief fades with the same
   guard, and also where the forearm lies so near the palm's normal that its
   share in the palm's plane (under 0.15, full above 0.45) no longer defines
   a tilt. The clamps and weights are the web's. A pole that pivots in the
   palm and an oblique closed grip were tried for the SkiErg wrist and
   withdrawn (owner decision, 2026-12-03): a correct fist with an over-bent
   wrist is a smaller error than a hand turned along the pole.
7. **BikeErg.** The athlete hinges forward at the hip until its arms have the
   extension the hero's have on the same bar. The pelvis, saddle, bar and
   pedals do not move. The torso, hip joint centre to shoulder joint centre,
   stays at or above 40° from the horizontal: the lower edge of the
   "fitness cyclists" range (40° to 50°, hands on the hoods) in Holliday and
   Swart, "Anthropometrics, flexibility and training history as determinants
   for bicycle configuration", *Sports Medicine and Health Science*
   3(2):93–100, 2021, doi:10.1016/j.smhs.2021.02.007, Table 2 (after Pruitt
   and Matheny 2006). Concept2 publishes no torso angle for the BikeErg.
   - The forearm is squared from the hood's contact axis (owner decision,
     2026-12-08). The elbow's pole turns about the line from the shoulder to
     the wrist, from item 4's toward that axis, until the forearm is within
     the wrist joint's published normal range of ulnar deviation (30°, the
     same AAOS range) of square to it. A step already within it keeps item
     4's pole. The hand, the wrist and the trunk do not move with the elbow.
     The ulnar deviation is 30.00° at most
     ([Layer C design](../blender-phase5-layer-c-design.md#bikeerg-the-hood-and-the-forearm)).
8. **The residual is honest.** A hand's residual is always against the real
   grip. The web forgives a shortfall of up to 80 mm by moving the target;
   the athlete's solve does not.
9. **What goes.** The clips and their loader, the clip bending in the pose
   solver, the web reference rig with its generator and the tests that need
   it (a test that still needs a skeleton uses the athlete's), the SkiErg
   grip-pose scaffolding with its posing actions and pole empties in the
   `.blend`, and any copy of the skeleton beside the GLB. Raw evidence dumps are
   not kept in the repository: summaries and small CSVs are, and the capture
   tools regenerate the rest.

## What is preserved

The replay state and timing, the 225-float frame, the 19 semantic bones and
32 helpers, the pelvis targets and the corrected Phase 5.0 seat/pelvis
reference, every equipment constant, and the meaning of each contact. Of the
earlier drafts' solver the SkiErg converged closure, the reach adaptation,
the BikeErg hinge, the wrist continuity and the thumb are kept.

## Consequences

- The athlete's hand paths and its BikeErg trunk differ from the web's. That
  is intended, and no web fixture asserts them. Tests pin the results
  (`crates/rowplay-viewmodel/tests/athlete_body.rs`); the derivation's test
  left with the old athlete (item 4).
- The bar: both hands closed to under 0.5 mm on every step of the dense
  2,000-step sweep in every sport, and the wrists, grips and shoulders
  moving less than 28 mm a step. The figures are in
  [the rebuild document](../blender-phase5-athlete-rebuild.md).
- The wrists and forearms are measured against the normal range in every
  sport (`athlete_checks.rs`). A figure worse than the old athlete's record
  is carried to Layer C, not accepted.
- Skin contact is a separate measurement (Layer B). A closed solver contact
  does not prove it.
- The old athlete stayed drawn until the switch, and its clip solver
  (`replay::v4` and the clip parts of `replay::pose`) left with it: the
  app draws the athlete, and the old athlete's GLB and contract are
  removed. The reference constants stay, with their derivation in the
  history.
- Changing the reference, a bound, a pole or the form of a law is a new
  decision.

## Amendment (accepted, 2026-12-10): keyframed reference strokes for the SkiErg

Status: accepted by the owner on 2026-12-10. Built and tested in
`rowplay-viewmodel`, and the backend draws the SkiErg's athlete and ghost
from it. The design, with every value and its source, is
[the reference motion](../blender-phase5-reference-motion.md).

**The SkiErg is posed from a reference clip that Rust samples, with IK for
the contacts. Qt never plays a clip.**

- **The base motion is a set of clips, keyed by the glide.**
  `tools/blender/skierg_stroke.py` keys one cycle of double poling for
  each glide on the athlete's rig when the GLB is exported, from published
  double-poling kinematics, with every placement off a published mean
  stated in standard deviations. The source `.blend` carries no animation.
  The clips are at 5.7, 6.5, 8.0 and 9.4 m a stroke, the range where both
  of the sources' tip distances are within 2 SD.
- **Carried in the GLB.** One glTF animation for each clip, named
  `SkiErgStroke <meters> m`, with the extras `rowplayStrokeMeters` and
  `rowplayPolePivot`, 121 samples over one cycle. The replay reads them
  with gltf-rs.
- **Blended in Rust, statelessly.** A step blends the two clips on either
  side of its blend key (`SkiErgRigPose::blend_meters`: the stroke's own
  distance in contact, easing to the next stroke's through the recovery)
  at its cycle position, so rule 1's statelessness holds. Out of contact
  the pole is blended by position, from each clip's tip and grip measured
  when the solver is built.
- **An IK layer moves that pose by the least the hard constraints need.**
  The constraints: the hands closed on their grips, the pole rigid, the
  tip held where it is planted, nothing under the snow, the feet on their
  platform, the pole's pivot inside the closed hand's range, and every
  joint inside its typed ISB range (`joint_angles`). The grip is moved
  onto the pole's sphere about the tip, the pole pivots in the hand, and
  `arm_ik` solves the arm at the feasible swivel nearest the blended clip
  arm's (Tolani 2000 with Kallmann 2008's intervals). The legs keep their
  two-bone IK. Each correction is closed form. An arm the layer cannot
  place is an explicit `Infeasible`, reported, and not rescued by a rule.
  Outside the clips' range the planted tip slips by the difference, and
  the slip is reported.
- **Each clip is held to the ranges.** At every sample, in contact and out
  of it, each clip's own arm is inside every range at its own swivel; the
  solver refuses a GLB whose clip is not (`BodyError::StrokeRange`). Out
  of contact the elbow is flexed by at least 20° (Holmberg et al. 2005's
  elbow at pole-off) and the tip is above the snow; the authoring script
  checks both on the samples as the replay reads them.
- **The hands stay closed.** The closed hand's pivot range is a hard
  limit, and the wrist takes what the pole asks beyond it, inside its own
  range. There is no hand opening and no frame channel for one.
- **Departures from the sources are reported** per joint in standard
  deviations. One beyond 2 SD is a warning, not a failure.

Why the motion is authored and not derived: a pull derived from rules
released the pole long before the finish, and a reference of sourced joint
angles alone leaves the hand's hold open, which only a per-stroke search
could close, at 189 s an arm a stroke
([the design](../blender-phase5-reference-motion.md#why-a-keyframed-reference)).

What it changes, for the SkiErg:

- Item 1's "no clips" does not hold for the SkiErg: its pose comes from the
  clips and the IK layer, not from the rig's procedural channels. The
  RowErg and the BikeErg are unchanged.
- Item 2: the GLB carries the SkiErg's clips as well as the athlete. It is
  still the only description of the athlete; the clips are motion, not a
  second skeleton.
- Item 4: on the SkiErg the fixed elbow pole is not used. The blended clip
  arm's swivel is the preferred one.
- Item 6 is gone for the SkiErg: the closure with a planted tip, the
  passes, the reach floor and the reliefs.
- Layer C's estimate that the clavicle takes about one third of the arm's
  swing is, in the SkiErg's clips, the 2:1 scapulohumeral rhythm.

Items 3, 5 and 7 to 9 stand. So do the replay's state and timing, the
225-float frame and the grip closure. The RowErg and the BikeErg move to
`arm_ik` later, each by its own change, with sources found when that work
starts. Until then items 5 and 7 describe them.
