# ADR 0022 — The athlete is posed in Rust from its own proportions

Status: accepted (2026-12-07, explicit owner direction for Blender Phase 5.4).
It folds in the contract's adaptation to the athlete, which the owner
accepted on 2026-12-02 and which earlier drafts of this stack recorded as a
separate ADR that never merged. The SkiErg closure in item 6 is the owner's
direction of 2026-12-07.

Two amendments were decided by the owner on 2026-12-08 (the
[Layer C design](../blender-phase5-layer-c-design.md)). The SkiErg pull is
built (2026-12-09) and amends item 6: the hand's arc with a derived tip
replaces the web's planted tip. The clavicle's share of about one third of
the arm's swing is not built; until it lands, item 3 describes the solver
as built.

This ADR decides how the athlete of ADR 0021 is posed. It does not accept
the athlete: Phase 5.4 is not complete, Layer C has taken only its first
steps (the digits' measured flesh, the grip surfaces measured on the drawn
equipment, the RowErg thumb, the BikeErg forearm and the SkiErg pull) and
the final contact calibration has not started. There are no athlete versions (owner decision,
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
2. **The GLB is the skeleton; the contract keeps meaning only.** Joints,
   rest transforms and inverse binds are read from the GLB at build time.
   The contract (schema `rowplay.replay.athlete`, no version) keeps the
   bone roles, the helper roles, the hand and sole constants measured on
   the source's bones, the digits' flesh measured on its skin and the GLB
   pin (length and SHA-256). Generated JSON
   that stays in the repository is written compactly, one record per line.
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
     on every step (16.77° at worst). On the SkiErg the arc places the
     elbow instead (item 6).
   - The SkiErg arc's values are chosen within the owner's decided top and
     finish (item 6), and disclosed: the top 0.02 m above the eyes (at
     0.04 m the forearm met the pole at up to 140.4°, past the decided
     135°), the finish 0.03 m behind the hip joint with the elbow at 20°,
     the grip 0.03 m outside the shoulder, the elbow hints `[1.0, 1.6,
     0.3]` at the top and `[1.0, −0.3, −1.0]` at the finish (out, up,
     forward in the chest's frame), and the tip's clearance of 0.25 m off
     the snow. The top's hint was found by trial against the forearm-to-pole
     window and the head: lower hints put the forearm past 135° from the
     pole, higher ones the elbow behind the head.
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
6. **SkiErg.** The pull follows the hand's arc, and the pole follows the
   hand (amended 2026-12-09, owner decision of 2026-12-08; the
   [Layer C design](../blender-phase5-layer-c-design.md#as-built)). It
   replaces the web's closure (`placePoleArms`): its planted tip, the grip
   solved onto the pole's sphere about it, the reach passes and the floor
   after the release.
   - **The arc.** The grip (the fist's channel centre) is carried in the
     chest's frame about the posed shoulder, on one arc driven by the rig's
     `pole_sweep`, so the recovery retraces the drive and the chord never
     winds. The elbow is bent 90° at the top, held to 60 % of the sweep,
     and eases to 20° at the finish. The grip's distance from the shoulder
     is solved against the closed elbow, so those are the elbow's own
     flexions, whatever the channel's offset from the forearm. The top is
     0.02 m above the eyes and the finish 0.03 m behind the hip joint,
     both measured on the posed athlete in the chest's frame. The elbow's
     bend hint turns from out and up to out, down and back.
   - **The pole.** The tip is derived: the pole hangs from the grip, its
     tip straight behind the hand in the plane of the arm's swing, on the
     snow, which the recovery lifts by 0.25 m times the rig's
     `pole_flight`. The tip is not held in place; its slip is measured, not
     tuned.
   - **The fist channel.** The arm closes on the athlete's measured offset
     from the wrist to the grip channel (81.5 mm, with the channel on the
     seat radius measured on the drawn grip since Layer C step A2; the
     hero's hand has 42.7 mm).
   - Every value is a function of the step alone, and no frame joint turns
     more than 25° between neighbouring steps (`athlete_body.rs`).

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
   `.blend`, and the contract's copy of the skeleton. Raw evidence dumps are
   not kept in the repository: summaries and small CSVs are, and the capture
   tools regenerate the rest.

## What is preserved

The replay state and timing, the 225-float frame, the 19 semantic bones and
32 helpers, the pelvis targets and the corrected Phase 5.0 seat/pelvis
reference, every equipment constant, and the meaning of each contact. Of the
earlier drafts' solver the reach adaptation, the BikeErg hinge, the wrist
continuity and the thumb are kept. The SkiErg converged closure was kept
until Layer C's pull replaced it (item 6).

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
