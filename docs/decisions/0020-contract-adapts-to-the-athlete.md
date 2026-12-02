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
   and its switch moved the hand 83 mm in one step. The SkiErg spin relief
   reads its angle on the hand's own side, up to a quarter turn past
   opposite, because the athlete's forearm goes past opposite where the
   web's wrapped angle changes sign (102.3 mm in one step). The tilt
   relief fades out toward the same wrap with the web's own guard. The
   clamps and weights are the web's. These are corrections of
   discontinuities, not calibrations: no value is tuned to a gate.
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
  hinge closes them: up to 12.0° of extension behind the hips and up to
  6.4° of flexion before the plant, and the hands close to 1.2 mm in every
  frame of the dense sweep.
- The BikeErg hinge is 20.3° to 22.5° over the cycle, and the torso stays
  at 44°. Both hands and both feet close.
- The dense 2000-step sweep (2026-12-02,
  `closure_residuals_and_continuity_over_the_dense_sweep` and
  `no_wrist_or_shoulder_jumps_over_the_dense_sweep`) records the result.
  The BikeErg and the SkiErg are closed and continuous: the SkiErg wrist
  moves at most 8.8 mm in one step beyond its target (102.3 mm before). On
  the RowErg the wrist jumps 27.3 mm in one step, which is the web
  reference rig's level (25.1 mm) and the continuity bound for every
  sport. The RowErg hands miss the real handle by up to 26.4 mm; 4.5 mm
  was the figure against the web's moved target. That and the feet are
  Phase 6's. The figures, with the web reference rig's for comparison, are
  in [the rebuild document](../blender-phase5-athlete-rebuild.md).
- The SkiErg hinge is quick in places: up to 1.19° in one step of 2000,
  and the shoulder moves up to 8.8 mm in one step. It is inside the
  continuity bound and recorded.
- Skin contact is a separate measurement (Layer B). A closed solver contact
  does not prove it.
- Changing the reference, the bound or the form of either law is a new
  decision.
