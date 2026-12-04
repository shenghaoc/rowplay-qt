# Blender Phase 5 — seat/pelvis, contact truth and athlete

Authority: [ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
restores the athlete to Phase 5 and defines the contact/hero-fit/water sequence.
[ADR 0016](../../../docs/decisions/0016-authored-overcast-lighting.md) governs
procedural versus modelled Blender source of truth;
[ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs licensing and provenance, with the exact reviewed CC0 source exception
in [ADR 0019](../../../docs/decisions/0019-reviewed-cc0-athlete-source.md).

Status: Phase 5.0, the Phase 5.1 investigation, the Phase 5.2 athlete audit
and Phase 5.3 complete. On 2026-09-27 the owner accepted Route 3A and the
60,000 exported-triangle target / 75,000 hard ceiling. The owner checkpoint
is satisfied and Phase 5.4 is authorized, not complete. Rendered contact
remains unaccepted; see
the [contact report](../../../docs/blender-phase5-contact-audit.md).
Its [open calibration questions](../../../docs/blender-phase5-contact-audit.md#open-contact-calibration-questions)
remain future owner/architecture decisions; no contact architecture is selected.
Blender Phases 1–4 are merged and complete.
This is the Blender roadmap, separate from the original implementation phases.
[ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md) brings
athlete refinement/replacement back into scope as an intentional visual
divergence from the web's hero athlete. The original roadmap PR implemented
none of these tasks.

On 2026-12-02 the owner decided that there are no athlete versions. There is
one athlete, the modelled one, and git history is the archive. The old
athlete (vendored from the web) is removed. In this file "the old athlete"
names it, and "the athlete" names the modelled one. The athlete's acceptance
is still open; see Phase 5.4.

Order: correct the authoritative seat/pelvis reference, understand the contact
chain, audit the human asset, obtain the owner's decision, then implement the
chosen athlete. Fit the shell around that final athlete in
[Phase 6](../blender-06-hero-fit/tasks.md). Do not fit the boat twice.

## Phase 5.0 — Correct #130 and freeze the seat/pelvis reference

- [x] Correct the authoritative anchor and pelvis target tracked in
  [#130](https://github.com/shenghaoc/rowplay-qt/issues/130), with web-derived
  evidence and regression coverage; freeze and record the corrected reference
  before either audit. This is Step 0 of Phase 5, not work between Phases 5
  and 6. Do not implement it in the docs-only roadmap PR.
- [x] Re-capture the baseline against the corrected reference. The current
  target sits below the web's: auditing it now would contaminate judgments of
  seated height, pelvis position, torso scale, knee path, foot/stretcher
  relationship, cockpit clearance and apparent athlete/boat proportions.
  Record any resulting shell mismatch for Phase 6 rather than pre-fitting it.

## Phase 5.1 — Contact-truth audit

Keep two questions separate: **A. Is the human asset visually/structurally
poor? B. Is the pose/contact machinery putting a good or bad asset in the
wrong place?** Persistent hands/grips and hands/SkiErg poles failures are a
first-class requirement. Neither the asset nor the solver is presumed guilty.

### Existing evidence and its limits

These are existing records and the owner's reported visible defects, not new
measurements performed by this roadmap PR. Reproduce them after Step 0.

| Sport | Evidence to carry into the audit | What it does not establish |
| --- | --- | --- |
| RowErg | `the_composed_oar_grip_target_matches_the_web_hand_target` in `crates/rowplay-viewmodel/src/replay/pose.rs` pins the composed grip target to the web hand target at 1e-9; the closure and runtime gate report 10/10 digit contacts. The rendered hand still visually reads wrong against the oar. | Logical contact parity is not sufficient evidence of correct visible contact. Test hand-bone orientation, helper-joint placement, digit-chain proportions, skin weights, hand mesh proportions, palm thickness, grip-seat geometry and target-point versus deformed-skin location. |
| SkiErg | `crates/rowplay-app/tests/qml_runtime_gate.rs` records 8/10 digit contacts from `replay-current-main-grips.json`: both pinkies stay short of the pole. The source map and parity audit record pole/hand-target motion concerns, including plant/contact behavior; visible hand/pole contact remains wrong. | The digit shortfall, motion behavior and visible skin failure need separate diagnoses. Distinguish pole motion/plant target, hand-target/IK, wrist orientation, digit-helper geometry and skinned hand geometry. Correct or isolate solver-level errors before blaming the mesh. |
| BikeErg | The handlebar-anchor parity test and 10/10 closure provide a control case with simpler contact geometry and stronger existing parity. | Use it to distinguish global hand/skin failures of the old athlete from cylindrical-closure, SkiErg-specific or motion-solve failures; it is not proof of skin contact by itself. |

Read the [source-map divergences](../../../docs/source-map.md#divergences-recorded-by-the-rust-port)
and [parity audit](../../../docs/parity-coverage.md) with their chronology.
The old SkiErg retreating-plant defect was corrected in implementation
Phase 7.5; its historical 0.977 m delta is not a current measurement.
Later arm/wrist/contact work is recorded there too. Re-measure the current
plant, approach and contact behavior; do not reopen an old numerical defect
by copying an obsolete bound or equate target parity with skin acceptance.

### Trace the full chain for all three sports

- [x] Audit each layer independently and locate where each error first enters:

  ```text
  authoritative equipment geometry
          ↓
  logical hand/contact target
          ↓
  wrist / hand / digit bones and helper joints
          ↓
  skinned hand mesh
          ↓
  visible contact in Qt
  ```

- [x] For each observed defect, record phase, side, evidence, responsible
  layer(s), proposed correction and verification. Classify as one or more of:
  equipment transform; contact target; IK / arm solve; wrist solve;
  digit-helper geometry; skeleton proportions; skin weights; hand mesh
  geometry; material / shading illusion. Prove the attribution by isolating
  layers. Correct defects in their owning layer; arbitrary QML-node offsets
  to make contact look right are prohibited.

### Measure the actual skinned hand

- [x] Evaluate the actual deformed/skinned hand mesh against the equipment
  surface at representative contact phases. Measurement must correspond to
  the skin rendered in Qt, not joint origins or helper points. Validate any
  offline skinning reconstruction against that Qt frame and record transforms,
  asset/version, replay time, sport, side, renderer, scheme and tier.
- [x] For cylinders (grips/poles), inspect or calculate minimum skin-surface
  distance, visible gaps, penetration/intersection, palm seating, finger wrap,
  thumb seating, pinky/ring-finger reach and wrist orientation relative to the
  grip axis. A single minimum distance cannot prove whole-hand contact.
- [x] Establish and justify tolerances during Phase 5 from hand scale,
  grip/pole radius, skin deformation and visual inspection. This roadmap
  invents no skin-contact tolerance; existing target-test tolerances are not
  skin acceptance thresholds.

Success means **the rendered, skinned hand visibly and geometrically contacts
its equipment correctly**, not merely that an abstract hand target equals a
mathematical grip target. Intentional release must remain release; the audit
must not force contact through a phase that calls for separation.

### Required views and phases

| Sport | Minimum phases |
| --- | --- |
| RowErg | Catch; mid-drive; finish; recovery / half slide. |
| SkiErg | Pre-plant approach; plant/contact; loaded pull; pole release; recovery. |
| BikeErg | Representative replay phases as the control, checking both hands. |

- [x] At each phase capture ordinary chase/replay framing, a hand close-up,
  and the equipment surface; add a skeleton/helper overlay or diagnostic
  render when useful. Resolve floating hands, hand intersection, grip through
  palm, fingers failing to wrap and implausible wrist orientation clearly.
- [x] Publish the classified contact report before drawing conclusions about
  retaining or replacing the human mesh. Record unresolved causes explicitly.

### Stop after Phase 5.1

Phase 5.0 is complete and the Phase 5.1 investigation is complete. **Rendered
hand contact is NOT accepted.** Phase 5.2 and the Phase 5.3 recommendation are
now complete and the owner accepted Route 3A in ADR 0019. That decision
authorizes Phase 5.4; it does not accept the old skin or select an answer to
every contact architecture question. Make any further architectural decision
needed for final contact calibration from evidence on the final athlete.
Preserve the audit's
[open questions](../../../docs/blender-phase5-contact-audit.md#open-contact-calibration-questions)
as questions until that evidence and decision exist.

Helper parity is insufficient to accept rendered skin contact. Do not recover
a green contact count through arbitrary QML offsets, inflated grip radii,
increased finger limits without evidence, or skin-weight edits merely to force
numerical contact. Future acceptance must rerun the actual-skin instrument
and native Qt phase evidence against the chosen athlete, not only helper tests.

## Phase 5.2 — Audit of the old athlete

Only after the contact chain is understood, inspect the athlete itself against
the corrected Step 0 reference.

- [x] Geometry/appearance: silhouette, anthropometric proportions, shoulder
  width, hip width, torso length, arm/leg proportions, hands/fingers, feet,
  head, facial treatment, clothing shape, topology, normals and UVs.
- [x] Rigging/deformation at catch, mid-drive, finish, recovery / half slide
  and representative SkiErg phases: skin weights, shoulders, elbows, wrists,
  fingers, hips, knees, feet and grip deformation.
- [x] Attribute the mannequin appearance among geometry, proportions,
  materials, normals, Qt lighting/material configuration, rigging, weight
  painting and pose, including combinations. Separate it from contact-chain
  defects rather than calling every problem a bad mannequin.
- [x] Run a **material/normal-only improvement experiment in Qt on the
  old athlete's mesh** before concluding geometry must be replaced. Hold mesh
  geometry, rig and pose fixed; compare flat material treatment, normals,
  roughness, skin/fabric separation and lighting response under controlled
  Qt views. Diagnose the lighting contribution separately. This experiment
  cannot excuse genuinely bad geometry or deformation.

[Audit report and evidence](../../../docs/blender-phase5-athlete-audit.md)
record the source comparison, bilateral hand overlays, topology/weights,
native deformation and controlled presentation experiment. That audit selected
no route, budget or production refinement; the later owner choice is below.

## Phase 5.3 — Recommendation and owner checkpoint

The [Phase 5.3 recommendation](../../../docs/blender-phase5-athlete-recommendation.md)
records the route analysis, the reuse decisions and the budget.
**Owner decision accepted on 2026-09-27; Phase 5.4 authorized.**

- [x] Recommend one route, with evidence and tradeoffs:
  1. Retain the old athlete's geometry and improve presentation.
  2. Substantially refine the old athlete in Blender.
  3. Replace the old athlete using a permissively licensed base human.
  4. Owner-authored sculpt, with the agent handling rig/export/validation.

  Recommended: Route 3 (variant 3A) — replace the old athlete's adaptation by
  rebuilding from the already reviewed CC0 Human Base Meshes v1.4.1
  snapshot as a reviewed `.blend` in this repository. Fallback: Route 4 on
  the same pipeline only after a further owner decision. The owner accepted
  Route 3A; do not invoke Route 4 automatically.
- [x] State separately whether the existing skeleton, hand helpers, digit
  chains and skin weights are reusable or need replacement/calibration.
  Recorded in the recommendation's reuse table: the semantic contracts
  (19-bone skeleton, helper/digit roles, solver structure, replay
  semantics) are reusable; the concrete bone transforms, helper geometry
  and closure parameters, and all current skin-weight values are not, and
  are re-derived against the final mesh.
- [x] Establish an explicit athlete triangle budget **before substantial
  modeling**, with counting scope and validation recorded. The old exemption
  from a replacement-rower budget is superseded. Approved:
  60,000 exported-triangle target, 75,000 hard ceiling,
  complete-athlete exported-GLB counting scope, regional allocation
  guidance and machine validation. Regional guidance is neither independent
  hard caps nor minimums; count the complete exported athlete.
- [x] **STOP for owner decision.** Satisfied by the explicit Route 3A owner
  decision, recorded in ADR 0019 before incorporating the source. Preserve
  the approved semantics, re-derive anatomical transforms/helpers/weights
  and calibrate actual skin against fixed equipment. Phase 5.4 remains open.

### Licensing checkpoint

Apply [ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
rigorously. ADR 0019 makes one narrow exception for the exact reviewed Human
Base Meshes v1.4.1 male snapshot; it does not amend ADR 0002's bytes or permit
MakeHuman/MPFB, another extraction/version, clothing or hair packs, morphs,
textures, scans, likenesses or user images. The governance commit must be an
ancestor of every commit incorporating the CC0 source. Use the existing
pinned reference bytes after verifying their hash, not a new download.
The [Phase 5.3 recommendation](../../../docs/blender-phase5-athlete-recommendation.md)
records each route's ADR 0002 path and verifies the reviewed CC0 base's
current upstream terms; it imports nothing, and the recording obligations
below remain import-time obligations for Phase 5.4.

- [ ] Audit clothing, hair, textures, accessories, morphs and community assets
  separately; do not infer their terms from the base or generator.
- [ ] Record source URLs/repository, paths, commits or versions, hashes,
  licence texts and required notices under ADR 0002. Distinguish incorporated
  material, measurements/reference inputs and visual references only.
- [ ] For a CC0 base, record **CC0 base + MIT RowPlay modifications**. Preserve
  third-party terms and attribution; do not imply CC0 geometry became
  exclusively MIT-owned. Owner-authored reusable assets follow ADR 0002's
  ownership/provenance test; export/validation tooling remains GPL.

## Phase 5.4 — Implement the approved athlete and calibrate contact

Authorized by the owner decision above. Deliver through a real `gh-stack`:
governance first (documentation only), authored athlete/runtime integration
second, final contact calibration/acceptance third. Do not merge the stack
or request/retrigger AI/code-bot review; normal CI runs on each PR.

Current implementation: the athlete's source, deterministic outputs and
static Qt integration are committed on Layer B (PR #141). **Layer B is
closed** (owner decision, 2026-12-03), on green CI on every job for #141's
head; the accepted items and the open lists are in the
[report](../../../docs/blender-phase5-athlete-rebuild.md#layer-b-closure-owner-decision-2026-12-03).
The open items are carried in the Layer C list below and in Phase 6's spec.
Next: deformation refinement and native deformation acceptance, on a new
branch from `main` after the stack merges, with its own spec section; then
Layer C. The history below is kept as written.
With the web's unadapted contract, at bike quarter-cycle, even unrestricted
rotations cannot bring any palm skin within 18.8 mm of the actual hood with
the fixed shoulder posture; the skin gap measured then was 83.2 mm. Native
deformation also needs refinement. The Layer B rerun, with ADR 0020's reach
adaptation, is done on macOS (2026-12-02,
[evidence](../../../docs/evidence/blender054-macos/README.md)): the BikeErg
skin reaches the hoods; the SkiErg release left the fingers 9.2 to
24.6 mm off the grip. The third capture (all sports, 18 samples, the worst
steps included) follows the pole grip law and the bounded pivot: every
SkiErg finger touches with the hand closed, with the wrist past the normal
range in the plant, the pull and the approach (ulnar deviation up to
80.8°, left visible by owner decision); where the pole pivots in the open
phases the fingers do not follow it. Both SkiErg grip laws of the third and fourth captures were reverted
on 2026-12-03 (below), and this tree is not recaptured. The fourth capture (2026-12-03,
SkiErg only) follows the oblique closed grip and the pole solve on the
closed hand's reach: ulnar deviation is at most 69.9°, still past the
range in the plant, the pull and the approach, and the hinge no longer
acts in the pull. In every closed phase the fingers
pass into the grip, which Layer C calibrates. It is a measurement, not
acceptance, and it is not Linux evidence. The checklist remains open as a whole; Layer
C/final calibration has not started. No tolerance or equipment is changed
to evade the failure. The replay posture and the SkiErg hand arc change only
as [ADR 0020](../../../docs/decisions/0020-contract-adapts-to-the-athlete.md)
decides. Route 4 has not been invoked.

Decisions and changes of 2026-12-02:

- [x] **Contract adaptation (ADR 0020).** The motion and contact contract
  adapts to the athlete's measured reach: the SkiErg hand arc by reach
  ratio, the BikeErg hip hinge with a cited torso bound. Derived, never
  fitted. RowErg feet and oar go to Phase 6.
- [x] **No athlete versions (owner decision).** There is one athlete. The
  `athlete-v5` Cargo feature, its CI step and its packaging hook are
  removed, so the adaptation applies to the athlete unconditionally. This
  is not an acceptance of the athlete.
- [x] **Old athlete removed.** `assets/replay/rowplay-athlete-v4.glb` and its
  contract are deleted. Git history is the archive. The Phase 5.1/5.2 audit
  CLIs that needed that asset are removed with it; `contact_skin.py`,
  `audit_athlete.py`, `capture_contact.py` and `athlete_evidence.py` remain
  as libraries. The retained evidence under `docs/evidence/` is unchanged.
- [x] **Renames.** `assets/replay/authored/rowplay-athlete.blend`, `.glb`
  and `.contract.json`; contract `assetIdentity` `rowplay-athlete`; objects
  `rowplayAthlete` and `rowplay-athlete-root`. Three datablock names in the
  `.blend` were renamed by script. The exported GLB's binary chunk is
  byte-identical before and after; only names in its JSON differ.
- [x] **Motion source.**
  `assets/replay/authored/sources/rowplay-athlete-motion.json` (MIT) holds
  the three cycle clips, the bone/helper hierarchy, the contract's
  animation block and the animated joints' bind rotations, extracted from
  the web's hero athlete pack by `tools/blender/athlete_motion_source.py`.
  `export_athlete.py` reads it instead of the old GLB.
- [x] **Web reference rig.** `tests/fixtures/web-reference-rig.glb` and
  `web-reference-rig.contract.json` (`tools/gen-web-reference-rig.py`) hold
  the web's hero athlete without its mesh. The pose solver's 32 web-parity
  unit tests load it and pass unchanged. It takes no reach adaptation. It
  is test-only: never built, packaged or drawn.
- [x] **Blender 5.3.0 export pin.** The athlete's export pin moved from
  Blender 5.2.2 LTS to 5.3.0 in its own commit. The repeat export is
  byte-identical; only the glTF generator string differed from the 5.2.2
  export.
- [x] **Gate counts.** The runtime gate expects the athlete's own
  digit-contact counts: RowErg 8/10 (both thumbs open, recorded and not
  accepted, until Layer C), SkiErg 10/10, BikeErg 10/10. `rowplay-core`'s
  `grip_closure_parity` keeps the pure closure's web parity.
- [x] **RowErg one-frame hand flip.** The right scull hand flipped for
  single frames (8.4 mm residual, 97.3 mm wrist jump): the unit-vector
  rotation read some exactly opposite pairs as identical. Corrected in
  `rowplay-core`'s `quat_from_unit_vectors`; the RowErg wrist is now at
  the web reference rig's level (wrist jump 27.3 mm against 25.1 mm).
- [x] **SkiErg reach, wrist jump and honest residual (2026-12-02).** The
  SkiErg hip hinge is derived from reach on top of the arc scale, with a
  one-sided hip-angle bound (92° to 148°, Lindinger et al. 2005). The
  spin relief reads its angle on the hand's own side, the tilt relief
  fades toward its wrap, and the athlete's residual is always against the
  real grip. Dense sweep: SkiErg hands 1.2 mm at worst (94.3 mm before),
  wrist jump 8.8 mm (102.3 mm before). Every sport is inside the RowErg's
  level, 28 mm per step (`no_wrist_or_shoulder_jumps_over_the_dense_sweep`).
- [x] **SkiErg pole grip, wrist guard and bounded pivot (2026-12-02,
  later).** This replaces the spin and tilt reliefs of the item above for
  the athlete. The hand takes a ski pole's freedom (`pole_grip`,
  `pole_grip_freedom`): a turn about the round shaft to the arm's side, and
  a pivot in the palm bounded by how far the strap carries the pole (one
  minus the web's pole contact channel; nothing with the hand closed).
  Every sport's wrist is measured against the AAOS range
  (`wrists_against_the_normal_range_over_the_dense_sweep`). Dense sweep:
  SkiErg hands closed to rounding, wrist jump 17.8 mm, hinge at most 2.90°.
  Dropping the forgiven shortfall moved the hands in every sport (an
  earlier note said the RowErg pose was unchanged; that was wrong): RowErg
  hands by up to 26.3 mm toward the handle, BikeErg hands 34.5 to 35.8 mm
  onto the hoods.
- [x] **SkiErg oblique closed grip and the pole solve's reach
  (2026-12-03).** The closed hand holds the pole along the athlete's own
  knuckle line, 10.85° from square (`Athlete::closed_grip_obliquity`;
  Pheasant's *Bodyspace* and Young 2003 for the oblique power grip), the
  strap's pivot is counted from there, and the finger closure closes at
  that angle. The pole solve uses the closed hand's own reach
  (`ski_one_arm_demand`), so the hinge no longer arrives late in the pull.
  Measured: plant ulnar deviation 79.2° to 69.9°, pull 67.2° to 57.4°,
  approach 80.8° to 69.9°; 385 of 2001 steps outside the range (429);
  hinge 0 through the pull and at most 1.10° in the release; hip angle
  and shoulder per frame below the RowErg's at every speed. The plant and
  the pull are not inside the range, and the frame-to-frame change is
  still above the RowErg's. Both are in the Layer C list below.
- [x] **SkiErg pole pivot and oblique grip reverted (owner decision,
  2026-12-03).** Orientation checks (`athlete_checks.rs`) showed the
  pole's pivot turned the hand along the pole: the thumb toward the tip on
  694 of 2001 steps and the shaft off the little-finger side on 567. The
  two items above are reverted, and the SkiErg hand is the web's law
  again. Shaft, little finger and palm checks pass at every step. The
  thumb itself dips just below level on steps 595 to 638 (left failing in
  the test). The over-bent wrist and the forearm roll are in the Layer C
  list below. The owner poses the grip by hand: the `.blend` carries the
  two pose actions and the pole references, and
  `tools/blender/ski_grip_pose.py` exports them.
- [x] **SkiErg thumb toward the grip top, plant accepted, pivot taken
  out (owner decisions, 2026-12-03).** A modelled athlete's SkiErg thumb
  opposition is derived (`grip::athlete_closure_options`, about -0.67 rad),
  since the web's 1.75 rad folds the thumb toward the tip. The thumb check
  reads the thumb as drawn and passes at every step with all its clauses.
  The forearm roll is read from the thumb-up clinical neutral (its own
  test). The plant is accepted inside the wrist ranges at about 80°
  supination, a known limit shared with `main`'s athlete; the pole stays
  1.37 m (Phase 6's visual list). A strap pivot in the opening hand was
  tried again and taken out: it jumped 140 mm at the release onset and laid
  the shaft along the hand on 721 steps
  ([report](../../../docs/blender-phase5-athlete-rebuild.md), "SkiErg
  thumb, plant and release").
- [ ] **Open after the adaptation.** RowErg: against the real handle the
  hands miss by up to 26.4 mm (34.9 mm before the correction above; 4.5 mm
  was against the web's moved target), and the feet by 92.4 mm. Both are
  Phase 6's (`closure_residuals_and_continuity_over_the_dense_sweep`).
  The Layer C list below holds the rest.

- [x] **Layer B closed (owner decision, 2026-12-03).** Accepted on the
  list in the
  [report](../../../docs/blender-phase5-athlete-rebuild.md#layer-b-closure-owner-decision-2026-12-03);
  the open items are carried below and in Phase 6's spec.

### Layer C: requirements and open items carried from Layer B (recorded 2026-12-02)

Layer C has not started. These are recorded for it; nothing here is done or
accepted. Figures are the athlete's over the dense 2001-step sweep (arm64;
CI's x86 run asserts the same bounds), the third macOS capture for the
RowErg and the BikeErg (`pivot-bound/`) and the fourth for the SkiErg
(`oblique-grip/`;
[evidence](../../../docs/evidence/blender054-macos/README.md)). The SkiErg
items were revised on 2026-12-03, and again that day after the revert of
the pole pivot and the oblique grip: the SkiErg captures predate it.

- [ ] **SkiErg over-bent wrist: open, and the owner poses the grip.**
  After the revert of 2026-12-03 the hand is a fist square on the pole
  (the web's law), and the wrist is outside the AAOS range on 1729 of 2001
  steps. Per phase, the largest flexion, extension, radial and ulnar
  deviation, and the steps outside:
  - Plant: 37.1°, 2.2°, 0, **69.2°**; 241 of 300.
  - Pull: 13.1°, **125.9°**, 0, **64.2°**; 152 of 240.
  - Release: 11.0°, **139.8°**, **82.3°**, **39.0°**; 530 of 560.
  - Recovery: 36.3°, 46.9°, 9.8°, **76.5°**; 705 of 800.
  - Approach: 7.7°, 4.2°, 0, **67.5°**; 101 of 101.
  - No other numeric fix is looked for (owner decision). The owner poses
    the grip at the plant (step 0) and the release (step 651) in
    `rowplay-athlete.blend`; `tools/blender/ski_grip_pose.py` exports the
    poses to `authored/sources/rowplay-athlete-ski-grip.json`. The solver
    does not read that file yet: using it is a separate decision.
- [ ] **SkiErg release and recovery wrist (2026-12-03, latest).** Right
  hand, by the pole's strap channel (no pivot in the tree):
  - Release (steps 491 to 575): extension **139.8°**, 85 of 85 steps
    outside the range.
  - Recovery (576 to 1886): extension 135.2°, radial **82.3°**, ulnar
    **76.5°**; **1186 of 1311** steps outside the range.
  - Recovery elbow: flexion up to **160.9°**, past 145°. It is the
    motion's, and it was there before the thumb and plant changes.
  - A pivot of the pole in the opening hand that is a function of the step
    alone must jump at the release onset (steps 532 to 560, where the
    hand's in-palm angle passes through ±180°); one that keeps state would
    break seeking and scrubbing. Any fix there needs a different design,
    to be decided in Layer C.
- [x] **SkiErg thumb dip.** Closed on 2026-12-03 by the derived thumb
  opposition: the thumb check passes at every step.
- [ ] **SkiErg thumb skin off the pole (round 6, 2026-12-03).** With the
  derived opposition the thumb's helper pad is on the pole, but the
  rendered thumb skin is 11.4 to 26.7 mm off it at the plant and the
  release (`docs/evidence/blender054-macos/round-6/`). The helper does not
  describe the thumb's skin.
- [ ] **SkiErg forearm roll.** Outside 80° of pronation or supination on
  611 of 2001 steps (170 to 534, 1268 to 1513); 597 on the vendored
  athlete. It is the web's motion: the bend hint lifts the elbow level
  with the hand through the pull. Recorded, not accepted.
- [ ] **A per-frame hand-opening channel** stays a possible Layer C
  requirement for the strap release. Its earlier evidence was the pole's
  pivot, which is reverted, so its case has to be made again from the
  owner's poses. It changes the frame contract and needs its own recorded
  decision first.
- [ ] **SkiErg hip hinge.** After the revert it reaches -12.0° in the
  release and 6.4° in the recovery, and 1.19° in one step.
- [ ] **BikeErg digits.** The palm touches the hood, the ring finger is
  7.3 mm off it and the pinky 16.0 mm off it, in both samples, and the
  helpers read 10/10. Helper contact does not describe the skin here.
- [ ] **BikeErg wrist.** Ulnar deviation is 32.7° at every step, against
  30°, on fixed hoods with the contract's grip frame (the web reference
  rig: 31.7°).
- [ ] **RowErg thumbs.** Both stay open: 8/10, recorded and not accepted.
- [ ] **Fingers inside the grip.** In every closed sample the fingers pass
  into the grip: to 22.8 mm on the RowErg, 14.6 mm on the SkiErg, 4.3 mm
  on the BikeErg.
- [ ] **SkiErg palm.** With the hand closed the palm is 3.8 to 4.7 mm off
  the pole in seven samples. No sample is the cycle's worst step for this
  measure: skin distances exist only for captured samples.
- Phase 6's, recorded in [its spec](../blender-06-hero-fit/tasks.md): the
  RowErg hands (26.4 mm) and feet (92.4 mm), and the RowErg wrist's radial
  deviation (36.3° on 179 steps), which the oar handle's angle sets.

- [ ] Implement only the selected route. An artistically modeled human uses a
  reviewed `.blend` source plus deterministic export/validation tooling.
  It stores the final anatomy, skeleton, helpers and all newly authored skin
  weights. Do not create a Python human-body generator, repeat the old
  athlete's segment scaling or carry forward its region-threshold weights. Exporters inspect,
  validate and export the authored source; they do not recreate it.
- [ ] Give the athlete one identity with no version (`rowplay-athlete`;
  owner decision, 2026-12-02). Preserve the old audit evidence; the old
  athlete's bytes are removed, and git history is the archive. Build-time
  Balsam/static Qt integration uses the committed GLB, and nothing converts
  or packages the old athlete. No normal-build Blender dependency, RuntimeLoader, runtime download,
  new scene discovery or additional per-frame bridge crossing.
- [ ] Preserve plausible source anatomy, preferably with mostly global
  scaling near the existing 1.87–1.90 m hero scale. Record height, shoulder
  breadth, arm/forearm/hand/thigh/shin/foot dimensions and joint centres
  against the reviewed source and the old athlete. Measure palms, webbing, thumb bases,
  digit lengths, MCP/PIP/DIP landmarks and fingertip extents. Fit the semantic
  skeleton to the anatomy, not anatomy to the old rest skeleton.
- [ ] Validate complete exported triangle counts (target 60k, reject over
  75k; measured PR justification for 60,001–75,000) and actual regional
  allocation. Inspect manifoldness, duplicate/degenerate triangles, unintended
  boundaries, slivers, hidden internal geometry and useful deformation loops.
- [ ] Author generic hair/clothing/footwear/detail, with explicit skin,
  fabric, lower, footwear, hair, trim, eye and face-detail roles. Verify static
  role completeness/uniqueness, deliberate UVs and albedo without baked fake
  highlights in production Qt. No downloaded textures; any authored maps
  need provenance, budget and native acceptance.
- [ ] Validate metre scale, axes/root transform, the 19 semantic bones and
  32 helper roles/hierarchies, finite transforms, skin/inverse binds,
  normalized finite weights, supported influence counts and plausible local
  influences. Inspect bilateral transitions and deformation; report weight
  distribution without optimizing a single-influence percentage.
- [ ] Pin the `.blend` hash, Blender version and export settings; reject
  unsupported glTF extensions, unapproved external dependencies, accidental
  source-path leakage and embedded animation that competes with replay.
  Prove repeated deterministic exports and validate the committed output.
- [ ] **Before contact calibration**, accept native Qt deformation at row
  catch/mid-drive/finish/half-slide, ski approach/pull/release/recovery and
  representative bike phases. Compare measurable shoulder, elbow, forearm,
  wrist, palm/digit, torso, hip, knee and ankle deformation against the old
  athlete's retained evidence; inspect normal, clay and production material views with fixed camera/equipment.
- [ ] Calibrate final contact against the actual final hand mesh: palm
  dimensions, finger lengths, joint centres, grip-seat depth, flesh-radius
  assumptions and helper pivots must match that geometry. Do not blindly
  inherit the old athlete's helper offsets or contact geometry for a refined/replacement mesh.
- [ ] Re-run the actual-skin measurements, phase captures and deformation
  checks for the final athlete, with numerical and Qt visual acceptance,
  deterministic export, triangle-budget checks, provenance and parity evidence.
  Publish the final athlete/contact reference for Phase 6.
- [ ] Capture the phases and views specified above for both hands, with
  actual deformed skin against actual rendered equipment triangles. Validate
  offline reconstruction against native Qt. Pin source/GLB hashes, committed
  instrument ancestry, exact current Cargo executable/OUT_DIR and renderer,
  scheme, tier, replay/pose/camera/equipment state; refuse stale artifacts.
- [ ] Derive final contact tolerances from final hand scale, grip geometry,
  skin deformation and native evidence. Check gaps/penetration, palm seating,
  finger wrap, thumb and pinky/ring reach, wrist orientation and intentional
  release. Helper contact must describe visible skin; no arbitrary offsets,
  inflated radii, unevidenced limits or weights chosen to force a count.
- [ ] Publish source-to-final comparisons, budget/topology/weight/material
  results, deterministic export proof, native deformation/contact evidence,
  regression/parity/gate results and remaining limits. Run quick gates on
  intermediate stack layers and the full gate on the final layer. Keep Phase
  5.4 open for any unresolved acceptance failure; do not weaken a gate.

Preserve authoritative Rust replay state, stroke timing, the 225-float frame
contract, replay-driven pose, grip/contact semantics and hand/oar and hand/pole
relationships unless separately decided. Phase 5 does not authorize a new
animation architecture. If the audit proves a skeleton/helper/contact contract
itself encodes the defect and prevents correct rendered contact, stop and
preserve the evidence/options as open questions. After the athlete-route owner
decision, record any necessary architectural choice before changing that
contract; do not compensate in another layer merely to preserve it.

Rust owns meaning and replay truth. Qt/QML owns the runtime presentation object
graph. Blender + Qt tooling owns authored/renderable assets.

Exit: owner decision implemented, corrected anchor frozen, final athlete and
contact system accepted with measured skin and Qt evidence, budget/provenance
recorded, and roadmap/source map/ADR/spec updated. Whole-system proportional
fit belongs to Phase 6; wake, foam, spray and water polish belong to Phase 7.
Keep the corrected Phase 5.0 reference, 7.8 m shell, cockpit, seat, rails,
stretcher and riggers fixed. Record mismatches for Phase 6 without fitting
the boat in this phase.
