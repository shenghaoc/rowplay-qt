# ADR 0020 — The motion and contact contract adapts to the athlete's measured proportions

Status: accepted (2026-12-02, explicit owner decision for Blender Phase 5.4).

Revised the same day for the owner's second decision: there are no athlete
versions. There is one athlete, the modelled one. The old athlete, vendored
from the web, was removed, and git history is the archive. The adaptation
therefore applies to the athlete with no Cargo feature. This ADR accepts the
contract's adaptation. It does not accept the athlete: Phase 5.4 is not
complete.

## Context

The web's motion and contact targets are sized for the web's hero athlete.
The app drew a vendored copy of it, the old athlete, until 2026-12-02. Its
shoulder-to-wrist length is not a person's.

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
| Solver reach: shoulder joint to the grip channel centre | 808 mm | 629 mm | |

The old athlete reaches that far with a hand of half length. The web's SkiErg rig
assumes a 0.96 m arm for a standing height of 1.64 m. The full measurement
is the Part 3 memo in
[the rebuild document](../blender-phase5-athlete-rebuild.md).

With the contract unchanged, the athlete's hands miss their targets by
161.5 mm on the BikeErg and by up to 230.3 mm on the SkiErg. No plausible
body closes those gaps: scale alone needs a 2.34 m athlete for the BikeErg
and a 3.06 m athlete for the SkiErg.

AGENTS.md says: if a contract encodes the defect, stop and record an
architectural decision rather than compensate elsewhere. This is that
decision.

## Decision

1. **The contract adapts to the athlete.** The motion and the contact
   targets derive from the athlete's own measured proportions. This is a
   deliberate departure from the web's motion.
2. **The web reference rig takes no adaptation.** The web reference rig is
   the web's hero athlete without its mesh
   (`tests/fixtures/web-reference-rig.glb`, test-only). On it the solver
   moves no target and hinges nothing, so it keeps the web's motion exactly.
   The web's fixtures stay the solver's parity assertions, unchanged, and
   `the_web_reference_rig_takes_no_reach_adaptation` pins this.
3. **Derive, do not fit.** An adjustment is a function of the athlete's
   measured reach and a reference measured from the web reference rig. No
   constant is tuned for one athlete until a gate passes. A gap that the
   derived value leaves is recorded as open.
4. **The reference is the web reference rig's measured reach.** Per sport:
   upper arm plus forearm plus the distance from the wrist to the grip
   channel centre, at rest (RowErg 0.8019 m, SkiErg 0.8078 m, BikeErg
   0.8067 m). `the_reference_reach_is_the_web_rigs_measured_reach` derives
   these from the rig.
5. **SkiErg.** The hand arc scales toward the athlete's own shoulder by
   reach over reference reach. The hand then goes back on the rigid pole:
   the nearest point at pole length from the tip that the arm reaches. The
   pole tips, plants and baskets stay where the web puts them.
   The reach in that solve is the closed hand's own (revised 2026-12-03).
   The arm's length counts the wrist-to-grip offset in line with the arm,
   and a hand closed across a pole is not in line. So the solve shrinks
   its reach, by bisection, to the largest one at which the solver's own
   first arm solve closes. No constant is fitted. Before this the grip
   sat up to 11.9 mm past the hand late in the pull, and the hinge below
   took the difference inside five steps.
   The trunk also turns about the hip bone, per frame, by the smallest
   angle that brings both arms inside their reach of the grips (added
   2026-12-02, after the arc scale alone left up to 94.3 mm open). The
   demand is the solver's own first arm solve with the refined grip
   orientation, and the limit is the limb solve's own reach, so no
   constant is fitted. The pelvis, poles and feet do not move. The
   plausibility bound is the hip angle (shoulder midpoint, hip joint
   midpoint, knee midpoint), 92° to 148°: the smallest mean minimum during
   the poling phase and the largest mean angle at its start in Lindinger,
   Holmberg, Stöggl and Müller, "Different technical strategies and
   biomechanical aspects of double poling in elite cross-country skiing",
   ISBS 2005 (Beijing), pp. 206–209, Table 1 (eleven elite skiers, roller
   skis, 85 % of maximal velocity, goniometer). It measures double poling,
   not a SkiErg; Concept2's technique pages give no angle. The web's own
   motion is already under that range for part of the cycle (the reference
   rig: 58.6° to 101.3°), so the bound is one-sided: the hinge flexes the
   trunk only while the hip angle stays at or over 92°, and extends it
   only while the angle stays at or under 148°. It never moves the angle
   away from the range.
6. **BikeErg.** The athlete hinges forward at the hip until its arms have
   the extension the web reference rig's have on the same bar (at most
   0.9785 of reach). The
   pelvis, saddle, bar and pedals do not move. The hinge has a plausibility
   bound: the torso angle from the horizontal, hip joint centre to shoulder
   joint centre, stays at or above 40°. That is the lower edge of the
   "fitness cyclists" range (40° to 50°, hands on the hoods; casual 50° to
   60°, racing 30° to 45°) in Holliday and Swart, "Anthropometrics,
   flexibility and training history as determinants for bicycle
   configuration", *Sports Medicine and Health Science* 3(2):93–100, 2021,
   doi:10.1016/j.smhs.2021.02.007, Table 2 (after Pruitt and Matheny 2006).
   The review defines the angle between those two joint centres. Concept2
   publishes no torso angle for the BikeErg; its bar adjusts in height and
   reach.
7. **RowErg feet and oar are Phase 6's.** The athlete's feet miss the
   stretcher by 92.4 mm with the legs straight (the web reference rig's by
   31.2 mm), and the oar yaw follows
   the athlete's arm. Neither is adapted in Phase 5. The oar needs a
   web-derived hero-athlete fixture first
   ([#163](https://github.com/shenghaoc/rowplay-qt/issues/163)).
8. **The athlete's wrist laws are continuous, and its residual is
   honest** (added 2026-12-02). The athlete's hand residual is always
   against the real grip: the web's forgiven shortfall moves the target,
   and its switch moved the hand 83 mm in one step. The solver's later
   passes aimed at the moved target, so this changes the pose in every
   sport, not only the figure: RowErg hands moved by up to 26.3 mm toward
   the handle, and BikeErg hands 34.5 to 35.8 mm onto the hoods.

   **Reverted on 2026-12-03 by owner decision: the rest of this item's
   SkiErg text is history.** The pole's pivot turned the hand along the
   pole (the thumb toward the tip on 694 of 2001 steps), and the owner
   ruled that a correct fist with an over-bent wrist is the smaller error.
   The pivot, the turn to the arm's side and the oblique closed grip are
   out. The SkiErg hand keeps the web's spin and tilt reliefs, and its
   wrist is outside the range on 1729 of 2001 steps (extension 139.8°,
   radial 82.3°, ulnar 76.5°), recorded as open. The owner will pose the
   grip by hand. The rebuild document has the measurements.

   The SkiErg hand takes its pole's own freedom in place of the web's spin
   and tilt reliefs (revised 2026-12-02, later the same day; the first
   revision kept the web's clamps and weights and left the wrist at 139.8°
   of extension). The replay's SkiErg athlete holds ski poles. The hand
   turns about the round shaft to the arm's side, read on the hand's own
   side and cut a quarter turn past opposite: halfway between opposite,
   which the athlete's arm reaches, and the square grip a full turn on. The
   pole pivots in the palm for wrist deviation past the normal range, by at
   most the share of a quarter turn that its strap carries it: one minus
   the web's pole contact channel. A closed hand lets it pivot by nothing.
   The hand turns further about the shaft only for flexion or extension
   still past the range. The range is the AAOS's (flexion 80°, extension
   70°, radial 20°, ulnar 30°; Schoenmarklin and Marras 1993, Table 8). The
   strap's pivot at the top of the grip is from US 7,014,210 (Exel) and
   US 5,092,629 (Salomon). Nothing is tuned to a gate.

   The closed hand holds the pole obliquely, not square (revised
   2026-12-03). A firmly held handle lies along the knuckle line: Pheasant,
   *Bodyspace* (2nd ed., 1996), Fig. 5.7, gives 100° to 110° between a
   firmly held cylindrical handle and the forearm, and Young, *Journal of
   Anatomy* 202(1) (2003) 165–174, after Marzke, has the handle "lying
   diagonally across the palm". Napier's 1956 paper was not available
   and nothing is attributed to it. The angle is the athlete's own: the
   line from its index knuckle to its little finger's, 10.85° from square
   (`Athlete::closed_grip_obliquity`). The strap's pivot is counted from
   that angle, and the SkiErg finger closure closes around the pole at it.
   It is derived from the hand, not fitted to the wrist: the wrist result
   below is what that angle gives.

   The owner decided (2026-12-02) to bound the pivot this way and to leave
   the result visible: in the plant, the pull and the approach the closed
   hand's wrist is past the range in ulnar deviation, by up to 50.8°, on
   429 of 2001 steps (with the oblique grip: by up to 39.9°, on 385). A
   per-frame hand-opening channel is Layer C's, for the open phases, and
   changes the frame only by a separate decision. It cannot bring the
   plant or the pull inside the range: the hand is closed there, and with
   the hand closed the web's forearm-to-pole angle sweeps the deviation
   over 67.9°, against a 50° range. No fixed grip angle holds that. The
   remedy is in the motion (the elbow or the pole's angle at the plant)
   and is a new decision. RowErg and BikeErg wrists are measured against the same
   range and not changed: their handles cannot turn in the hand.
   The hip-angle bound of item 5's SkiErg hinge comes from roller-ski
   double poling, not from a SkiErg, and is one-sided for that reason.
9. **Scope.** The adaptation runs for an athlete whose contract carries a
   hand calibration. The athlete's contract does, so the adaptation applies
   to it unconditionally: there is no Cargo feature. The web reference rig's
   contract carries none, which is how item 2 holds.

## What is preserved

The replay state and timing, the 225-float frame, the 19 semantic bones and
32 helpers, the pelvis targets and the corrected Phase 5.0 seat/pelvis
reference, every equipment constant, and the meaning of each contact. The
clips' rotations are unchanged, except that the BikeErg and SkiErg hinges
turn the hip bone, and so the trunk and arms, about the lateral axis.

## Consequences

- The athlete's SkiErg hand path and BikeErg trunk angle differ from the
  web's. That is intended, and no web fixture asserts them. Tests pin the
  derivation, the web reference rig's exclusion, and the measured results.
- The derived SkiErg scale is 0.778 (a 22.2 % shrink). A skeleton-only
  shrink needed 24.5 % to close every frame. The derived value alone left
  17 of 100 frames open, 87.5 mm at worst (230.3 mm before). The cause was
  the hand, not the arc: where the grip sits beside the wrist, behind the
  hips, the arm's usable reach is shorter than its length. The SkiErg hip
  hinge closes them. With the pole grip of item 8 it only extends the
  trunk. Since item 5's closed-hand reach it acts in the release only, by
  up to 1.10° (before: also up to 2.90° late in the pull), and the hands
  close to rounding (7.0e-16 m) at every step of the dense sweep.
  Before item 8's revision it reached 12.0° of extension and 6.4° of
  flexion, with the hands 1.2 mm open.
- The BikeErg hinge is 20.3° to 22.5° over the cycle, and the torso stays
  at 44°. Both hands and both feet close.
- The dense 2000-step sweep (2026-12-02,
  `closure_residuals_and_continuity_over_the_dense_sweep` and
  `no_wrist_or_shoulder_jumps_over_the_dense_sweep`) records the result.
  The BikeErg and the SkiErg are closed and continuous: the SkiErg wrist
  moves at most 17.8 mm in one step beyond its target (102.3 mm before). On
  the RowErg the wrist jumps 27.3 mm in one step, which is the web
  reference rig's level (25.1 mm) and the continuity bound for every
  sport. The RowErg hands miss the real handle by up to 26.4 mm. Before
  item 8 they missed it by 34.9 mm, and 4.5 mm was the figure against the
  web's moved target. That and the feet are
  Phase 6's. The figures, with the web reference rig's for comparison, are
  in [the rebuild document](../blender-phase5-athlete-rebuild.md).
- The SkiErg hinge was quick late in the pull (0 to 2.7° in five steps
  from step 458). Item 5's closed-hand reach removed that: the hinge is 0
  through the pull, its largest step is 0.31° (0.61° before) and the
  shoulder's 2.1 mm (4.7 mm). Per rendered frame the SkiErg's hip angle
  and shoulder move less than the RowErg's at every playback speed.
- One quick hinge is left, in the release (steps 656 to 720, at most
  1.10°). There the web's flying pole tip is farther from the athlete's
  shoulder than the pole's length plus the arm's reach, so no grip on the
  pole is reachable and the trunk moves. The shoulder's frame-to-frame
  change is still above the RowErg's at every speed (12.3 mm against
  5.7 mm at half speed; from 1× up it is below the web reference rig's
  own). Deriving the flying tip from the athlete's hand would remove it
  and would change a pole tip, so it is a new decision. Nothing is
  smoothed.
- After the revert of 2026-12-03 (item 8) the SkiErg figures of the three
  points above no longer hold: the hinge is -12.0° to 6.4° again, the wrist
  moves at most 8.8 mm in one step beyond its target, and the closed-hand
  reach and the release-only hinge went with the pivot's grip law.
- The wrists are measured in every sport
  (`wrists_against_the_normal_range_over_the_dense_sweep` in
  `athlete_checks.rs`). Outside the
  range: SkiErg extension up to 139.8°, radial deviation 82.3° and ulnar
  76.5° (1729 of 2001 steps, after the revert), RowErg
  radial deviation up to 36.3° (179 steps), BikeErg ulnar deviation 32.7°
  (every step). All three are recorded, not accepted.
- Skin contact is a separate measurement (Layer B). A closed solver contact
  does not prove it.
- Changing the reference, the bound or the form of either law is a new
  decision.
