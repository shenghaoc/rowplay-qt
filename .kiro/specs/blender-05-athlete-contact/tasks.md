# Blender Phase 5 — seat/pelvis, contact truth and athlete

Authority: [ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
restores the athlete to Phase 5 and defines the contact/hero-fit/water sequence.
[ADR 0016](../../../docs/decisions/0016-authored-overcast-lighting.md) governs
procedural versus modelled Blender source of truth;
[ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs licensing and provenance, with the exact reviewed CC0 source exception
in [ADR 0021](../../../docs/decisions/0021-reviewed-cc0-athlete-source.md).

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
divergence from the web V4 athlete. The app draws the approved replacement
since the switch (ADR 0022), and V4 is removed; git history keeps its bytes
as the audit baseline. The replacement's acceptance gates are still open. The
original roadmap PR implemented none of these tasks.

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
| BikeErg | The handlebar-anchor parity test and 10/10 closure provide a control case with simpler contact geometry and stronger existing parity. | Use it to distinguish global V4 hands/skin failures from cylindrical-closure, SkiErg-specific or motion-solve failures; it is not proof of skin contact by itself. |

Read the [source-map divergences](../../../docs/source-map.md#divergences-recorded-by-the-rust-port)
and [parity audit](../../../docs/parity-coverage.md) with their chronology.
The old SkiErg retreating-plant defect was corrected in implementation
Phase 7.5; its historical 0.977 m delta is not a current measurement.
Later arm/wrist/contact work is recorded there too. Re-measure the current
plant, approach and contact behavior; do not reopen an old numerical defect
by copying an obsolete bound or equate target parity with skin acceptance.
The SkiErg's reference strokes keep the tip planted through the contact
([design](../../../docs/blender-phase5-reference-motion.md#the-ik-layer)).
The owner's decision of 2026-12-08, a tip derived from the hand (the
[Layer C design](../../../docs/blender-phase5-layer-c-design.md#1-the-skierg-pull)),
is not built.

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
now complete and the owner accepted Route 3A in ADR 0021. That decision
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

## Phase 5.2 — Existing V4 athlete audit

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
  existing V4 mesh** before concluding geometry must be replaced. Hold mesh
  geometry, rig and pose fixed; compare flat material treatment, normals,
  roughness, skin/fabric separation and lighting response under controlled
  Qt views. Diagnose the lighting contribution separately. This experiment
  cannot excuse genuinely bad geometry or deformation.

The audit recorded the source comparison, bilateral hand overlays,
topology/weights, native deformation and controlled presentation experiment
(ADR 0021 carries what it decided). It selected
no route, budget or production refinement; the later owner choice is below.

## Phase 5.3 — Recommendation and owner checkpoint

The Phase 5.3 recommendation analysed the routes, the reuse decisions and
the budget; ADR 0021 records its outcome.
**Owner decision accepted on 2026-09-27; Phase 5.4 authorized.**

- [x] Recommend one route, with evidence and tradeoffs:
  1. Retain V4 geometry and improve presentation.
  2. Substantially refine V4 in Blender.
  3. Replace V4 using a permissively licensed base human.
  4. Owner-authored sculpt, with the agent handling rig/export/validation.

  Recommended: Route 3 (variant 3A) — replace the V4 adaptation by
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
  modeling**, with counting scope and validation recorded. There is no
  replacement-rower budget exemption. Approved:
  60,000 exported-triangle target, 75,000 hard ceiling,
  complete-athlete exported-GLB counting scope, regional allocation
  guidance and machine validation. Regional guidance is neither independent
  hard caps nor minimums; count the complete exported athlete.
- [x] **STOP for owner decision.** Satisfied by the explicit Route 3A owner
  decision, recorded in ADR 0021 before incorporating the source. Preserve
  the approved semantics, re-derive anatomical transforms/helpers/weights
  and calibrate actual skin against fixed equipment. Phase 5.4 remains open.

### Licensing checkpoint

Apply [ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
rigorously. ADR 0021 makes one narrow exception for the exact reviewed Human
Base Meshes v1.4.1 male snapshot; it does not amend ADR 0002's bytes or permit
MakeHuman/MPFB, another extraction/version, clothing or hair packs, morphs,
textures, scans, likenesses or user images. No commit may incorporate the CC0
source without ADR 0021's decision: the decision lands in the commit that first
brings the source in. Use the existing
pinned reference bytes after verifying their hash, not a new download.
The Phase 5.3 recommendation recorded each route's ADR 0002 path and
verified the reviewed CC0 base's
upstream terms (ADR 0021); it imported nothing, and the recording obligations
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
the decision with the authored athlete and its runtime integration first,
final contact calibration/acceptance after. (The decision was first a
documentation-only layer of its own; the owner folded it into the athlete's
commit on 2026-12-07.) Do not merge the stack
or request/retrigger AI/code-bot review; normal CI runs on each PR.

Phase 5.4 work so far, in the order it landed. None of it is an acceptance
of the athlete.

- [x] **The athlete's source and export.**
  `assets/replay/authored/rowplay-athlete.blend` and `.glb`; objects
  `rowplayAthlete` and `rowplay-athlete-root`. Exported in the rest pose,
  with no animation. The GLB is the whole athlete: the bone and helper roles
  are its joints' names, the measured hand and sole constants are the hand
  and foot joints' glTF `extras`, and joints, rest transforms and inverse
  binds are its skin's.
- [x] **The body solver (ADR 0022).** `replay::body` poses the athlete from
  the step's rig pose with no clips: the trunk from the procedural avatars'
  attitudes over its bone roles, analytic two-bone IK with poles and joint
  limits, the grip closure against its measured hand frame, and the reach
  adaptation (RowErg arm authority on its own bones, SkiErg converged
  closure, BikeErg hip hinge). Over the dense sweep the hands close to
  0.01 mm at worst and nothing moves 28 mm in a step
  (`tests/athlete_body.rs`; figures in
  `docs/blender-phase5-athlete-rebuild.md`). The app does not draw it yet.
- [x] **The SkiErg thumb toward the top of the grip** (owner decision,
  2026-12-03). The opposition is derived from the athlete's hand
  (`grip::ski_thumb_toward_the_grip_top`); the web's 1.75 rad folds the
  thumb toward the tip. `tests/athlete_body.rs` asserts the direction.

- [ ] Implement only the selected route. An artistically modeled human uses a
  reviewed `.blend` source plus deterministic export/validation tooling.
  It stores the final anatomy, skeleton, helpers and all newly authored skin
  weights. Do not create a Python human-body generator, repeat V4's segment
  scaling or carry forward its region-threshold weights. Exporters inspect,
  validate and export the authored source; they do not recreate it.
- [x] Give the replacement a distinct identity; preserve V4 bytes and old
  audit evidence. Switch build-time Balsam/static Qt integration to the new
  committed GLB and stop converting/packaging V4 once runtime does not need
  it. No normal-build Blender dependency, RuntimeLoader, runtime download,
  new scene discovery or additional per-frame bridge crossing.
  - The switch: `build.rs` reads the athlete from its GLB (the skeleton,
    the roles and the measured constants) and converts the GLB with balsam; the app
    poses it with the body solver and packs the same 19 bones into the
    frame. The scene reads the bone names from the backend
    (`Replay.boneNames`, one constant property) and binds the athlete's own
    materials, which keep their authored PBR values, to the palette. The
    old athlete's GLB and contract are removed (owner decision,
    2026-12-02); git history keeps their bytes, and the audit evidence
    stays as written. No bridge crossing was added per frame.
  - The checks moved to the athlete: `athlete_checks.rs` records its
    figures, and the gate expects its digit counts: RowErg 10/10, SkiErg
    8/10, BikeErg 8/10. Worse figures than the old record are the Layer C list
    in `docs/blender-phase5-athlete-rebuild.md`.
  - The checks and the solver read joint angles through one module,
    `rowplay_core::replay::joint_angles` (2026-12-09): the ISB convention
    (Wu et al. 2005), typed ranges with their sources, and the swing–twist
    split the wrist budget uses. Moving to the module moved no pose; the
    ranges that came with it move the BikeErg's (below), and the RowErg's
    and the SkiErg's stay bit-identical (a dense dump of 2,000 steps
    each). The checks gained the forearm's
    pronation and the shoulder's axial rotation in every sport, and the
    elbow's hinge; the records are re-pinned in the new convention
    (`docs/source-map.md`, "Athlete checks").
  - The ranges are the population's mean + 2 SD where a normative study
    gives a mean and an SD (owner decision, 2026-12-09): Engstrand et al.
    2021 for the wrist and the forearm, Inui et al. 2009 for external
    rotation, both small samples; AAOS's typical values elsewhere, internal
    rotation included. The BikeErg's elbow swing reads the ulnar end, so
    its bound moved from 30° to 51°, deliberately: its upper arms and hand
    joints turn by up to 16.6° (1,544 of 2,000 steps). The RowErg and the
    BikeErg wrists are now inside.
  - The analytic arm solver, `rowplay_core::replay::arm_ik` (2026-12-09):
    Tolani et al. 2000 with Kallmann 2008's feasible swivel intervals. Every
    ranged joint is held inside its published range, with two exceptions: the
    shoulder's axial rotation is not checked where the shoulder is not read
    (below 20° of elevation or above 160°), and the elbow's sideways bend is
    held within ±15°, the carrying angle's upper end either way, not within
    the 5–15° carrying angle. The elbow stays on its hinge, or the solve
    returns `Infeasible`. The SkiErg's reference strokes solve their arms
    with it; the RowErg and the BikeErg move onto it next
    (`docs/blender-phase5-layer-c-design.md`, "The arm solver the pull is
    built on").
- [ ] Preserve plausible source anatomy, preferably with mostly global
  scaling near the existing 1.87–1.90 m hero scale. Record height, shoulder
  breadth, arm/forearm/hand/thigh/shin/foot dimensions and joint centres
  against the reviewed source and V4. Measure palms, webbing, thumb bases,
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
  wrist, palm/digit, torso, hip, knee and ankle deformation against V4; inspect
  normal, clay and production material views with fixed camera/equipment.
  - Measured and refined, not accepted (2026-12-08). The tools measure
    each joint in regions fixed in the rest pose and capture six joint
    views per phase, as drawn and in clay (`--selection deformation`). The
    shoulders' transition was repainted and the thighs' reach up the back
    cut: over the ten phases the shoulders' compressed share fell from
    14.92 % to 11.09 % on average and the torso's from 3.35 % to 1.51 %,
    with the hips, elbows, wrists and knees as they were. The rebuild
    record's "Deformation" says what the two native captures showed.
  - Open: the shoulders (16.92 % compressed at worst), the upper arms (at
    the RowErg mid-drive 7.56 % compressed before and 8.10 % after, over
    the same triangles, and 9.89 % stretched past 2× from 2.37 %) and the
    crease at the flexed hip, which weights do not fix. Corrective shapes
    are proven from the `.blend` to Qt Quick 3D with weights from Rust, and
    need the frame to grow, so none is authored until that is decided. The
    SkiErg arm rolls up to 151.0° about its own axis in one step at three
    steps of its cycle; that is the pose solver's, and comes first.
- [ ] Calibrate final contact against the actual final hand mesh: palm
  dimensions, finger lengths, joint centres, grip-seat depth, flesh-radius
  assumptions and helper pivots must match that geometry. Do not blindly
  inherit V4 helper offsets or contact geometry for a refined/replacement mesh.
- [ ] Re-run the actual-skin measurements, phase captures and deformation
  checks for the final athlete, with numerical and Qt visual acceptance,
  deterministic export, triangle-budget checks, provenance and parity evidence.
  Publish the final athlete/contact reference for Phase 6.
- [ ] Capture the phases and views specified above for both hands, with
  actual deformed skin against actual rendered equipment triangles. Validate
  offline reconstruction against native Qt. Pin source/GLB hashes, committed
  instrument ancestry, exact current Cargo executable/OUT_DIR and renderer,
  scheme, tier, replay/pose/camera/equipment state; refuse stale artifacts.
  - The measurement (2026-12-07): a capture pass took the athlete the
    app draws at each sport's phases and its worst wrist steps, with both
    hands' views and masks read from the source's face sets; a skin pass
    checked the native silhouettes against CPU skinning and measured the
    deformed skin against the equipment. Nothing of it is committed.
  - The captures (2026-12-07): one native set on Linux (Xvfb, llvmpipe,
    light scheme, Medium tier), 23 samples plus the SkiErg plant and
    release from the front and side;
    the native and CPU silhouettes agree (IoU at least 0.9875). The skin
    and deformation figures are the rebuild record's "Layer B", and those
    worse than before are on its Layer C list. Contact tolerances are not
    derived from them yet (the next item).
- [ ] Derive final contact tolerances from final hand scale, grip geometry,
  skin deformation and native evidence. Check gaps/penetration, palm seating,
  finger wrap, thumb and pinky/ring reach, wrist orientation and intentional
  release. Helper contact must describe visible skin; no arbitrary offsets,
  inflated radii, unevidenced limits or weights chosen to force a count.
  - Decided (2026-12-08), A and A2 built: the
    [Layer C design](../../../docs/blender-phase5-layer-c-design.md)
    records the owner's decisions, each with its measurements and what it
    depends on. In order:
    - A, built: the digit flesh, measured on the mesh by the export and
      written to the hand joints' glTF extras (`digitFlesh`); the closure holds each digit
      by its own stations, with no compression. One exception: on the
      SkiErg and the BikeErg it holds the thumb by its pad alone, not by
      its middle or end joint. The BikeErg thumb stays so: its seat is an
      open item. Its figures are the rebuild record's Layer C.
    - A2, built: the grip surfaces, measured in Rust on the drawn
      equipment's GLBs at build time (`replay::grip_surface`), in each
      hand's closure frame: the RowErg handle a cylinder of 22.35 mm, the
      SkiErg grip a surface of revolution ending at its drawn top, 32.99 mm
      above the channel centre, and the BikeErg hood its drawn sections.
      The closure holds them in place of the web's radii, and the channel
      centre takes each surface's seat radius. The hand targets, arms and
      wrists that follow the channel are re-pinned. The skin capture
      after A2 is taken,
      and the acceptance is not met: the counts and the skin agree on 6,
      7 and 4 of 10 digits. Beyond the thumbs (B), with no step yet: the BikeErg ring fingers and pinkies 2.4 to 2.8 mm
      off the hood (the skin over a flexed end joint is 1.8 to 2.5 mm
      thinner than its rest flesh, so the 2 mm acceptance cannot be met
      there with rest-pose flesh; measuring the flesh on the posed skin is
      the candidate later step), and the RowErg pinkies, SkiErg pinkies
      and SkiErg right index off in one sample each. The SkiErg thumb is
      posed as on `main`, straight toward the handle end, and unseated:
      under the rule, on a realistic grip, it reaches past the top (the
      nearest seated pose is 19.4 mm off, fully folded). Its seat is open,
      with no step.
    - B: the RowErg thumb's opposition derived from the athlete's hand
      (`grip::row_thumb_on_the_end_face`: −3.38° and −3.32° against the
      web's 17.18°; the web's 40 mm anchor stays, so the hand targets, the
      oar, the arms and every finger are unchanged and both thumbs seat,
      10/10), and the BikeErg forearm squared from the hood's contact axis:
      the elbow turns toward it until the forearm is within the wrist
      joint's published normal ulnar range (30°) of square, so the ulnar
      deviation was 30.00° at most (the bound has been 51° since
      2026-12-09, and the upper arms and hand joints moved with it)
      ([design § 3](../../../docs/blender-phase5-layer-c-design.md#bikeerg-the-hood-and-the-forearm)).
      The BikeErg thumb is posed as on `main`, its seat an open
      item ([design § 3](../../../docs/blender-phase5-layer-c-design.md#bikeerg-the-thumb-open)).
      The hood under the ring finger and pinky is measured in A2.
    - C, the pole's length, built: 83 % of stature, as FIS measures it
      ([design, decision 3](../../../docs/blender-phase5-layer-c-design.md#the-decided-law)).
    - The SkiErg pull, built: keyframed reference strokes authored in
      Blender 5, carried in the athlete GLB as glTF animation and blended
      in Rust, with an IK layer for the contacts
      ([design](../../../docs/blender-phase5-reference-motion.md),
      [ADR 0022's amendment](../../../docs/decisions/0022-athlete-posed-in-rust.md#amendment-accepted-2026-12-10-keyframed-reference-strokes-for-the-skierg)).
      The arc law decided on 2026-12-08 is not built: the push built
      under its arc released at step 175 of 2,000.
      - The GLB reader is gltf-rs (built, with every reader's output over
        the committed assets byte-identical to the hand-written
        reader's). The SkiErg drive share is the sources' poling share
        (built).
      - Four clips, one per glide (5.7, 6.5, 8.0 and 9.4 m a stroke),
        blended in Rust by a stateless blend key, with the IK layer
        closing the pole in both phases (built in the view-model and
        tested). Out of contact the elbow is flexed by at least 20°
        (Holmberg 2005's pole-off), and every clip is inside every range
        at every sample.
      - Tested over every tenth of a metre from 5.7 to 9.4 m and four
        glides outside: no infeasible arm-step, every joint inside its
        range, test D at most 4.89° (the jump at pole-off), and no tip under the
        snow. The demo
        workouts' sequences and stroke changes pass test D. The clips'
        arms are reported against Stöggl and Holmberg 2016, with
        warnings beyond 2 SD
        ([the checks](../../../docs/blender-phase5-reference-motion.md#the-checks)).
      - The backend draws the athlete and the ghost from `pose_stroke`
        (built). What it replaced is gone: the skier body channels of
        `motion_graph` (its accents stay for the course's cues), the
        SkiErg part of `rig_pose` and `pose::rig_targets`,
        `ski_grip_reach`, and the SkiErg closure in `body.rs` with its
        wrist keep-cap and shoulder share.
      - The hand stays closed all cycle. The closed hand's pivot range is
        a hard limit, enforced: the pole as posed never pivots past it,
        at any glide. The blend asks 0.7745° more of the right hand at
        most, and the wrist takes it inside its own range. There is no
        hand opening and no frame channel for one
        ([the strap hold](../../../docs/blender-phase5-reference-motion.md#the-strap-hold-the-hand-stays-closed)).
    - The pose solve's budget: under 1 ms a frame for the athlete and the
      ghost in release (`crates/rowplay-viewmodel/tests/pose_budget.rs`),
      the SkiErg's reference strokes included. The figure is the mean per
      frame of the fastest of three sweeps, not a cap on any one frame.
    - The clavicle takes about one third of the arm's swing (amends ADR
      0022's solver law when it lands).
    - The athlete's look, built: the export bakes shading, a skin tone,
      brows, the hairline's shading, lips and irises into the vertex
      colours (`tools/blender/athlete_look.py`), the source's hair
      boundary is smoothed, and the skin's specular is 0.5. No triangle,
      material, image or shader is added, and the frame is unchanged
      (`tools/blender/README.md`, `ASSET_PROVENANCE.md`).
    - The deformation contract, built
      ([ADR 0025](../../../docs/decisions/0025-deformation-block-in-the-frame.md)):
      the frame is 241 floats, with a block after the equipment for eight
      corrective shape weights and two shoulder half-angle helpers'
      rotations. The exporter, the canonicaliser, the reader, `build.rs`
      and the scene accept the shapes (position-only, sparse) and the
      helper joints.
    - The deformation itself, built: mildly narrowed weights at the
      elbows, knees and wrists; a half-angle helper joint at each
      shoulder; eight corrective shapes with their key poses
      (`tools/blender/athlete_correctives.py`); and their drivers in Rust
      (`body/deformation.rs`). Thin skin near the four joints is about
      halved at the eleven judged phases, measured on the skin as Qt
      draws it (`tests/athlete_deformation.rs`;
      `docs/blender-phase5-athlete-rebuild.md`, "Narrowed weights,
      shoulder helpers and corrective shapes"). The gate forces the
      shoulder shapes once and requires the capture to change.
    - Forearm twist joints: decided by the owner on 2026-12-10, not
      built ([design](../../../docs/blender-phase5-forearm-twist-joints.md)). Two
      leaf joints a forearm take half and the whole of the hand's turn
      about the forearm, so the forearm joint stays a hinge and the wrist
      carries no turn. The weight split adds no fifth influence. The frame
      grows by 16 floats, to 257 after ADR 0025's block, when the step is
      built, which the owner has accepted; ADR 0022 is amended with the build. The build comes in
      a later stack, after the RowErg and the BikeErg move to `ArmIk`.
    - The "intentional release" above is not a hand opening: the hand
      opening and the strap release are dropped, and the hand stays closed
      on the pole.
- [ ] Publish source-to-final comparisons, budget/topology/weight/material
  results, deterministic export proof, native deformation/contact evidence,
  regression/parity/gate results and remaining limits. Run quick gates on
  intermediate stack layers and the full gate on the final layer. Keep Phase
  5.4 open for any unresolved acceptance failure; do not weaken a gate.

Preserve authoritative Rust replay state, stroke timing, the 241-float frame
contract (ADR 0025), replay-driven pose, grip/contact semantics and hand/oar and hand/pole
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
