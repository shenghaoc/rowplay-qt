# rowplay-qt roadmap

> **ADR 0020.** rowplay's code is read, never run: the repository holds no
> Node tooling and no fixture recorded from running the web. Where a phase
> note names the bake or a recording, it states how a delivered asset or
> figure was obtained, not a tool that exists. Venues are vendored assets
> with no in-repo generator, and a native builder ported by reading
> `renderer3dEnvironment.ts` is future work.

## Delegating to established libraries (in progress, 2026-12-11)

ADR 0007's dependency rule (owner, 2026-12-11): prefer a maintained,
well-established library to code we write ourselves. One pull request per
replacement, stacked, each keeping the existing tests as the library's
acceptance tests and stating every output it changes.

- [x] The rule itself (ADR 0007 amendment).
- [x] `sha2` (RustCrypto, 0.10, the line keyring already locks) for the
      fixtures crate's own SHA-256.
- [x] `tempfile` for the preferences file's atomic replace (now also flushed
      to disk before the rename).
- [x] `chrono` for the calendar arithmetic in `rowplay_core::datetime`; the
      strict input shapes and length bounds stay ours, because `chrono`'s
      parsers are looser.
- [x] `url` for `HttpUri` in the Concept2 client; the redirect policy stays
      ours, with its refusals checked before and after `url` resolves.
      `url`'s repairs stand: a `Location` with extra slashes after the scheme
      (`https:///host/…`) is the same URL as `https://host/…` and is followed
      when that is our origin (the old resolver refused it). The origin check
      is unchanged.
- [x] `csv` for the rival CSV reader. The crate owns the quoting and the byte
      order mark, with no quote handling of ours before it (ADR 0007, rule 6:
      the first case). Three readings change: a quote that never closes takes
      the rest of the input as its field (the old reader refused the file); a
      quote after white space is text, so `0, "10"` is skipped as not a number
      (the old reader read 10); and text beside a quoted field joins it, so
      `"5"0` is 50 (the old reader refused the file).
- [x] `quick-xml` for the rival TCX reader; a DOCTYPE, a second root and an
      unclosed element still fail the file. So now does XML that is not well
      formed anywhere in it, such as a bare `&` in a note, which the old
      scanner read as text.
- [x] `fitparser` for the rival FIT decoder. It checks the header and data
      CRCs, which the old decoder skipped, and a corrupted file no longer
      panics (the old decoder could read past the end of the input). Its
      timestamps arrive as `chrono` local date-times; only the instant is
      used. With both in a record, the native `enhanced_speed` is used before
      `speed` (the old decoder took `speed`), and field 253 is a base for
      compressed timestamps only where it decodes as a timestamp.
- [x] `base64` (the version ureq already locks) for the test-only fixture
      decoders in `rowplay-core`.
- [x] `glam` for the replay's vector, quaternion and matrix maths, through
      `rowplay_core::replay::vector`; the arrays stay the data model. The
      tests pass unchanged; the athlete reports move only in the last
      digits, and the hero fit's two least clearances (0.0002 m and
      0.0012 m) are near-ties whose step moved (440 to 500, 974 to 766).
- [x] `clap` for xtask's command line: the same tasks, flags and exit code
      2 on a usage error, with generated help for each task.
- [x] NumPy for the Blender shell script's polynomial fit
      (`numpy.polynomial.polynomial.polyfit`); its coefficients, rounded to
      10 significant digits as before, are the same, so `rowing-shell.glb`'s
      `replayHullSections` does not change.

Kept, with the reason (revisit when the reason goes):

- `rowplay-platform::logging`'s rotating file: `flexi_logger` was left out
  because it needs Rust 1.91, above the MSRV then. The MSRV is higher now,
  so it is due a fresh look. `file-rotate` (0.9.0) builds on it but does not keep
  the file's guarantees: it counts its own writes rather than reading the
  file's length, which two app instances sharing the folder need; its byte
  limit splits a line across two files; it asserts, and so panics, when a
  rolled file already exists, which a second instance can cause; and it has
  no fallback when Windows refuses a rename. It would also rename the rolled
  files (`rowplay-qt.log.1` for the documented `rowplay-qt.1.log`).
- `rowplay-viewmodel::dates`' month names and date patterns: they reproduce
  `Intl.DateTimeFormat`'s component-bag output, which the web's goldens pin.
  ICU4X (`icu` 2.x) formats by its own field sets and gives other strings
  for the same dates (German `01.03.2026` for `1. März 2026`, Japanese
  `2026/03/01` for `2026年3月1日`, a two-digit year in the date-time, a
  narrow no-break space before `AM`), so matching the web would mean writing
  the patterns ourselves again.
- `rowplay-viewmodel::replay::glb`'s hardened accessor readers: gltf-rs's
  own readers do unchecked arithmetic on counts and offsets that come from
  the file.
- `rowplay_core::num` and `formatting`, and `demo`'s generator: their output
  is the web's, digit for digit, and the fixtures pin it.
- The i18n `{name}` placeholders and `Tr.t`: the catalogue format is fixed by
  `i18n/README.md`.
- `ChartUtils.niceInterval`: Qt Graphs' automatic interval does not give the
  chart's ticks.

## Blender Direction C pass (in progress)

The owner-approved art direction adds script-generated overcast lighting,
silver rippled water, fixed course references and a blue-hour companion to the
existing rowing replay. ADR 0016 permits repository-generated sky probes.
Blender Phases 1–4 are merged and complete. Their delivered scope and evidence
below remain historical; [ADR 0017](decisions/0017-athlete-contact-truth-and-hero-fit.md)
records the revised remaining plan (2026-09-27), superseding ADR 0016's
consequence that dropped replacement-rower work and exempted its budget.
The owner has accepted Route 3A under
[ADR 0021](decisions/0021-reviewed-cc0-athlete-source.md): rebuild from the
exact reviewed CC0 Human Base Meshes v1.4.1 snapshot, with a 60k exported
triangle target and 75k hard ceiling. Blender Phases 5, 6 and 7 are merged:
the app draws the modelled athlete (the old athlete, V4, is removed: ADR
0022) on a rig and cockpit fitted to real single sculls, in a hull that
floats with its load, with the water effects. What remains of the three
(the final inspection of the look, the Layer C items still open, the
recorded hero-fit mismatches and the water effects' final acceptance) is
tracked in [#259](https://github.com/shenghaoc/rowplay-qt/issues/259). The chase camera and loop remain the baseline too.
See `docs/blender-audit.md` and `tools/blender/README.md` for completed work.
Missing SkiErg/BikeErg venue furniture remains tracked in #121. Do not claim
macOS verification from Linux captures.

| Blender phase | Scope | Status |
| --- | --- | --- |
| [1](#blender-phase-1-direction-c-pipeline-complete) | Direction C pipeline | Complete |
| [2](#blender-phase-2-shell-and-oars-complete) | Shell and oars | Complete |
| [3](#blender-phase-3-environment-and-water-complete) | Environment and water | Complete |
| [4](#blender-phase-4-course-dressing-and-venue-furniture-complete) | Course dressing and venue furniture | Complete |
| [5](#blender-phase-5-seatpelvis-contact-truth-and-athlete-complete-the-rest-in-259) | Seat/pelvis correction + contact-truth audit + athlete audit/refinement/replacement | 5.0–5.4 complete and merged; Route 3A and the 60k/75k budget decided by ADR 0021; the Layer C items still open and the final acceptance of the look are #259's |
| [6](#blender-phase-6-hero-fit-integration-numerical-acceptance) | Hero-fit integration | Numerical acceptance complete and merged (2026-12-11), the hull's mid-body reshaped with it; visual acceptance in #259 |
| [7](#blender-phase-7-wake-foam-spray-and-final-water-polish-71-and-72-complete-the-rest-in-259) | Wake, foam, spray and final water polish | 7.1 and 7.2 complete: the RowErg's wake, catch spray and drive mist, the SkiErg's snow trail and pole spray, re-verified on the accepted hero system (2026-12-11); the final acceptance is #259's, hull-side foam not built |

Correct the authoritative seat/pelvis reference and understand hand/equipment
contact failures before deciding which athlete asset to keep; then fit the
shell around the final athlete. **Do not fit the boat twice.** These Blender
phase numbers are separate from the original implementation roadmap below.

Phase 5.4 proceeds through governance, authored athlete/runtime integration,
then actual-skin/native Qt contact acceptance in a `gh-stack`. The `.blend`
owns anatomy, bone/helper geometry and new weights; Rust retains replay
truth, the motion graph and the frame (241 floats since ADR 0025). Native deformation acceptance
precedes final contact calibration. The corrected Phase 5.0 seat/pelvis and
equipment remain frozen; Phases 6 and 7 have not started. Route 4 needs a
further owner decision. Historical audit/recommendation evidence below is
unchanged and does not constitute acceptance of the replacement.

### Blender Phase 1: Direction C pipeline (complete)

Source-first closeout tightened only the GLB/KTX generator input contracts;
committed assets and runtime remain unchanged. See `docs/blender-audit.md` for
Qt source tracing and the isolated filter timing comparison. Both hardware
acceptance gates passed on Apple M5/Metal at the audited head; see the
acceptance and current-main integration records in `docs/blender-audit.md`.

### Blender Phase 2: shell and oars (complete)

The single scull and its sculls are rebuilt inside the V3 rowing contract: the
7.8 m shell, the oarlock pivots, and the node names and roles the scene maps
materials onto. The rig tests and the grip and pivot checks are unchanged.
The shell is procedural under the amended ADR 0016 (its script is its source).
It is drawn with 46,164 triangles against a 60,000 budget, and fitted to the
athlete the app draws. Scope, evidence and the fit are in
`docs/blender-audit.md`.
Found on the way and left for their own changes: the blades never squared
(#129, since squared: the frame's blade roll is applied per side and pinned
against the web's rendered blades), and the seat and pelvis sit below the
web's (#130). Squaring them showed the hull rolling undamped through the
drive, which sank the left blade and floated the right (#186); the roll now
takes the web's 80 % damping while the blades are buried, pinned against the
web's rendered roll (`replay-hull-roll-parity.json`).

### Blender Phase 3: environment and water (complete)

The water is a seeded wind-sea spectrum on an 8 m tile, fixed in the world
and irregular enough to lose Phase 1's lattice. The basin gains a near bank
(woodland banks, the campus quay, a wetland reed shore), mid-distance mass
(woodland stands with continuous canopies, parkland, a poplar row) and a far
bank (a forest belt, distant hills). The environment is the first modelled
asset: `rowing-environment.blend` is its source, and
`tools/blender/export_environment.py` exports and validates it. It replaces the
baked web venue's rowing land and vegetation round the basin (ADR 0016,
amended); the venue's structures and the island at the course's centre stay
until Phase 4. The frame, the camera, the rig and the loop are
unchanged. Scope, budgets, evidence and measurements are in
`docs/blender-audit.md`.

### Blender Phase 4: course dressing and venue furniture (complete)

The basin reads as a rowing venue. Every structure the web bake still drew
was audited from the chase camera and round the lap, then rebuilt as a
generic, unbranded authored asset: a judges' tower with a finish-line boom,
a start jetty from the island, a floating launch pontoon, a footbridge from
the island to the bank, a boathouse, a clubhouse and a regatta office, the
wetland boardwalk and hide; the blank distance posts became numbered boards
at 250, 500 and 750 m from the finish line, and the web's flat island an
authored one planted from the environment's own vegetation. A coaching
pontoon with its launch marks the far bank, and instanced furniture
(bollards, benches, life rings, flagpoles with plain flags, an upturned
single on slings, finish buoys) gives the zones human scale by tier.
`rowing-dressing.blend` is the second modelled source under ADR 0016;
`tools/blender/export_dressing.py` exports and validates it against the
Phase 3 terrain, the lane band and the plants. Nothing of the rower bake is
drawn any more. The frame, the camera, the rig and the loop are unchanged.
Scope, the audit, budgets, evidence and measurements are in
`docs/blender-audit.md`.

### Blender Phase 5: seat/pelvis, contact truth and athlete (complete; the rest in #259)

[Phase 5.0–5.1 report](blender-phase5-contact-audit.md): #130 corrected and
baseline frozen; stale rowing wrist frame and pole leaf fit corrected;
actual skin measured against native Qt. Hand contact remains unaccepted.
The audit records [open contact-calibration questions](blender-phase5-contact-audit.md#open-contact-calibration-questions)
for Phase 5.2/5.3 and any later architectural decision after the owner's
athlete-route choice; no contact architecture is selected.
The Phase 5.2 athlete audit and the Phase 5.3 recommendation are complete:
Route 3A — rebuild from the already reviewed CC0 Human Base Meshes v1.4.1
snapshot as a reviewed `.blend` — with a 60,000 exported-triangle target
and 75,000 hard ceiling. The owner accepted that route and budget on
2026-09-27.
[ADR 0021](decisions/0021-reviewed-cc0-athlete-source.md) records the exact
CC0 source exception and satisfies the owner checkpoint. It lands with the
athlete it authorizes, in one commit. Phase 5.4 was built in pull request
#141 and the stack below it, and merged; the look's final acceptance is
#259's. The athlete is posed in Rust from its
own proportions, with no motion clips but the SkiErg's reference strokes
([ADR 0022](decisions/0022-athlete-posed-in-rust.md) and its amendment): its pose solver closes
both hands on every step of the dense sweep in every sport, and the app draws
it. Its wrist figures worse than the old athlete's record are the Layer C
list in [the rebuild document](blender-phase5-athlete-rebuild.md). Native captures measure the deformed skin
against the equipment (the document's Layer B); the figures that are worse
join that list. Its shoulder weights were then repainted and its
deformation measured natively before and after (the document's
"Deformation"): the chest, back and waist are cleaner, the shoulders and
the flexed hip are still open, and the SkiErg arm's roll between steps is a
defect of the pose solver found on the way. Layer C is decided, and its
first steps are built: the [Layer C design](blender-phase5-layer-c-design.md)
records the owner's decisions of 2026-12-08. In order: the digit flesh
(built: the closure holds each digit by its flesh measured on the mesh,
the rebuild document's Layer C); the grip surfaces (built: the closure
holds each hand on the surface measured on the drawn equipment, with the
SkiErg grip's real top; its skin capture shows the helper counts and the
skin still disagree on every sport, beyond the thumbs too; the SkiErg
thumb stays as on `main`, straight toward the handle end and unseated,
its seat an open item); the RowErg thumb and the BikeErg forearm (built:
the RowErg thumb's opposition is derived from the athlete's hand, so it
seats on the handle's end; the BikeErg elbow turns toward the hood until the
wrist's ulnar deviation is inside its normal range; the BikeErg thumb is
posed as on `main`, its seat an open item); the SkiErg pole's length
(built: 83 % of stature to the drawn strap, as FIS measures it); the
SkiErg pull (built: a
[keyframed reference](blender-phase5-reference-motion.md) authored in
Blender 5, four clips by glide read from the athlete GLB with gltf-rs and
blended in Rust, with an IK layer on the pole
([ADR 0022's amendment](decisions/0022-athlete-posed-in-rust.md#amendment-accepted-2026-12-10-keyframed-reference-strokes-for-the-skierg));
the app draws the athlete and the ghost from it, and the earlier SkiErg
closure is gone; the arc law decided on 2026-12-08 is not built); then
the clavicle's share of the arm's swing. The hand stays closed on the pole
all cycle: the closed hand's pivot range holds the pole, and the wrist
takes what the blend asks beyond it, under 1°
([measured](blender-phase5-reference-motion.md#the-strap-hold-the-hand-stays-closed)).
No hand opening or strap release is planned, and the frame has no channel
for one. Corrective shapes come last.
Their contract is accepted and built
([ADR 0025](decisions/0025-deformation-block-in-the-frame.md), which
supersedes the draft ADR 0023): the frame is 241 floats, with slots for
eight shape weights and two shoulder helpers' rotations. The shapes, the
helper joints and their drivers are built. Forearm twist joints are
decided and not built
([design](blender-phase5-forearm-twist-joints.md)): two joints a forearm,
so that the forearm's turn sits neither at the elbow nor at the wrist. The
frame grows by 16 floats, to 257, when they are built, which the owner has
accepted. They are built in a later stack, after the RowErg and the
BikeErg move to `ArmIk`. Phase 6's numerical acceptance is in pull request
#261 (below); Phase 7's slices 7.1 and 7.2 are built and re-verified on it
(2026-12-11); its final acceptance is #259's.

The athlete's silhouette at the chase camera is worked on in a stack of
three, after the exploration on the branch `explore/athlete-silhouette`
(its `REPORT.md`); each is a hand edit of the source, with the eight
shapes derived again and the hero fit and deformation re-measured
(`ASSET_PROVENANCE.md` holds the records):

- [x] The rower's build: a wider back, leaner upper arms, flanks, hips and
      front, by vertex moves only (2026-12-12). The seat contact and every
      bounded hero-fit row are unchanged.
- [x] An outfit per sport on the one mesh (ADR 0026, 2026-12-12): a
      sleeveless suit on the RowErg, a cross-country race suit with
      gloves and a headband on the SkiErg, a short-sleeved jersey and bib
      shorts to above the knee on the BikeErg. Eight outfit regions are
      eight more primitives, each drawn with the material of the role
      `OutfitRegion::role` gives for the sport. Cuts: the armholes, the
      short sleeves' hems and the headband's edges.
- [x] Hair and collar: a hairline cut along one drawn line, with
      sideburns and a lower nape, the cap's lip smoothed away and 5 mm of
      volume at the same height; one collar band on the mesh's own edge
      rings (2026-12-12). The waist's and legs' hems were clean rows
      already; the shoes are not changed.

ADR 0017 governs the Phase 5–7 athlete/contact/hero-fit sequence. ADR 0016
continues to govern procedural versus modelled Blender source of truth;
ADR 0002 governs common-asset licensing and provenance with ADR 0021's narrow
source exception.
The [Blender tooling guide](../tools/blender/README.md) follows ADR 0017:
V4 remains the audit baseline, and the 60k target / 75k ceiling is approved
before substantial modeling. The old 40k proposal
is historical, not an active budget.

Phase 5 started with **5.0: correct #130 and freeze the seat/pelvis
reference**. Then 5.1
traces equipment geometry → logical target → bones/helpers → skinned hand →
visible Qt contact for RowErg, SkiErg and BikeErg. Target parity and digit
closure counts do not establish contact of the rendered skin. Measure that
skin against equipment, capture the required contact phases, classify each
defect and correct it in its owning layer; no arbitrary QML offsets.

Only then does 5.2 audit V4 geometry, proportions, rigging/deformation and
presentation, including a material/normal-only experiment in Qt. Recommend
retaining, refining, replacing from a permissive base, or an owner-authored
sculpt; report skeleton/helper/digit/weight reuse and set an athlete triangle
budget before substantial modeling. That sequence and owner checkpoint are
complete. Implement the approved modelled source next, accept its native Qt
deformation, then calibrate final skin contact. No commit may bring in the
source without ADR 0021's decision; CC0 base and MIT RowPlay
modifications remain distinct. The protected replay contracts and frozen
equipment remain fixed, and Route 4 requires a further owner choice.
What remains of Phase 5 is tracked in [#259](https://github.com/shenghaoc/rowplay-qt/issues/259). The rules its work
follows, and the views the contact evidence is captured in, are in the
rebuild record's
[Rules and what remains](blender-phase5-athlete-rebuild.md#rules-and-what-remains).

### Blender Phase 6: hero-fit integration (numerical acceptance)

[Phase 6](blender-phase6-hero-fit.md) integrates the
implemented athlete, seat, rails, stretcher, cockpit, riggers, oars/poles and
shell/machine numerically (owner decision 2026-12-11, ADR 0017 decision 5).
The chase view's comparison with real single-scull photographs and the final
rendered-skin contact re-verification moved to #259's "Final check". Correct
athlete/contact/anchor issues first, re-evaluate the Phase 2 shell second,
and reshape its mid-body/cockpit only if a mismatch remains. Keep its 7.8 m
length and grip semantics; never uniformly widen the hull or lose bow/stern
slenderness. The rig follows real single sculls (owner decision 2026-12-08,
ADR 0017 decision 5): span, gate height, inboard and oar length move inside
the [real-world bounds](blender-phase6-references.md#rig-bounds), an intended
divergence from the web until rowplay takes it back. The rig and the cockpit
were set together (2026-12-08): span 1.60 m, gate height 0.17 m, inboard
0.88 m, oar 2.89 m, the seat 0.155 m above the heel cups, and the Phase
5.0 pelvis re-measured on the final athlete
([cockpit bounds](blender-phase6-references.md#cockpit-bounds); before and
after in the [Phase 6 record](blender-phase6-hero-fit.md)). The hull's mid-body has Falcon's 7.8 m
single-scull sections, and the water lies where the hull floats with 14 kg
of boat and the athlete's estimated 88.8 kg, on the finest bottom that
keeps the feet inside the hull's inner skin: the freeboard is 0.076 m, the
seat's sitting surface stands 0.1055 m above the water against the 5 cm
World Rowing's Figure 1 draws, and the swivel 0.2755 m against its 22 cm,
recorded mismatches tracked in #259. On those higher pins the rower's wrists
and shoulders pass their ranges just after the finish, tracked in #259.

Numerical acceptance: every row of `cargo xtask hero-fit` has a bound and
its source, or says why it has none, and a row outside its bound fails the
command and `the_athlete_fits_the_boat_inside_every_bound`
([Hero-fit bounds](blender-phase6-references.md#hero-fit-bounds)). The rows
that failed were fixed in their owning layer: the rig (the seat no longer
bobs on the rails; the shoes 13 cm apart, each foot flat in its shoe along
the boat, the foot target 0.1303 above the floor and 0.733 along, inside the
leg's reach) and the cockpit (rails 165 mm apart, the footboard at 42°, the
heel cups under the heels, the rails under the seat's whole travel). The
rower's hips and ankles stay inside Roaas and Andersson's normal ranges at
every step. The hull's beams at the waterline, at its greatest and over
the gunwales sit inside Falcon's and Maas's figures. The waterline beam is
measured at the equilibrium waterline, and that is the acceptance: the
displacement equals the load by construction and is reported as a
residual.
The SkiErg's drawn pole is authored at the solver's length
(`authored/ski-pole.glb`), and its tip, strap and basket are checked
against the solver's. Real-world visual acceptance (the chase camera
against the photographs, "reads as a real single scull", same-state
captures) moved to #259's "Final check", after all phases.

The RowErg oar prerequisite is met (refs #163). The web's authored
athlete's RowErg oar solve was measured on the driven web (a route ADR 0020
closes; the repository holds no such fixture), and the port keeps its own
arm law, an intentional divergence (`docs/source-map.md`, "Rower oar solve,
authored athlete"). Since the switch to the modelled athlete (ADR 0022) the
yaw is the body solver's, solved with the athlete's own arm
(`the_rower_oar_yaw_is_solved_with_the_arm`). Fit the oar, oarlock and
stretcher against the yaw the app draws.

Numerical acceptance:

- [ ] Measure shoulder and hip width against the cockpit opening; thigh and
  knee clearance; seat width; rail spacing; stretcher width; heel-cup
  placement; rigger span relative to torso and arms; gunwale height;
  cockpit beam; the bow/stern transition; hand/grip and hand/pole contact;
  apparent scale. The shell's cockpit was measured on the old athlete:
  measure it again on the athlete the app draws.
- [ ] **SkiErg pole length.** The owner decided on 2026-12-08 that the pole
  is 83 % of stature, 1.557 m, the FIS cap for classical technique (ICR
  Book II, article 343.8.1). The length changes in Blender Phase 5, with
  the SkiErg pull, because the pull's arc depends on it
  ([Layer C design](blender-phase5-layer-c-design.md#1-the-skierg-pull)).
  Until then it is 1.37 m:
  `rowplay_viewmodel::replay::pose::geometry::SKI_POLE_LENGTH` sizes the
  drawn pole and the arm solve, and `rowplay-core`'s
  `ski_equipment::POLE_LENGTH` is a separate constant of the same value, so
  the two change together. Left for this phase: look at the longer pole in
  the hero views, and fit the drawn pole (grip, strap, basket) to it. Which
  length the 83 % measures on the drawn pole is stated when the pull is
  built: FIS measures from the tip to the strap's highest attachment.
- [ ] Record values, coordinate spaces, reference basis and justified bounds
  over the relevant replay phases. Re-verify Phase 5's rendered-skin contact
  acceptance, including the SkiErg and BikeErg controls. Passing collision
  tests is necessary but not sufficient.

Real-world visual acceptance:

- [ ] Compare the Qt chase camera with real single-scull photographs at the
  catch, the finish and recovery at half slide, across several athletes and
  body types. Record source URLs and provenance, and account for camera
  perspective rather than tuning anatomy to one photograph.
- [ ] Use photographs as calibration evidence only: do not vendor them as
  runtime assets, trace copyrighted silhouettes, reproduce branding, clone
  one athlete or model one manufacturer's shell exactly.
- [ ] Answer, with measured and visual evidence in Qt (not a Blender render
  or a collision pass), whether the athlete and equipment plausibly read as
  a real single scull. Keep ordinary replay views alongside close-ups and
  numerical checks.

Correction order and shell constraints:

1. Correct remaining athlete geometry, contact and pose-anchor issues in
   their owning layer, within Phase 5's decision boundary.
2. Re-evaluate the Phase 2 shell against the final athlete.
3. Modify the shell only if a real mismatch remains.

- [ ] If the shell needs adjustment, keep the 7.8 m overall length, the
  oarlock/rig contract unless separately decided, and grip semantics.
  Reshape the mid-body and cockpit sections; never uniformly widen the hull
  or lose bow/stern slenderness. Record the mismatch first.
- [ ] Recheck the whole athlete/seat/rails/stretcher/cockpit/riggers/
  equipment relationship after any change, especially hand/grip and
  hand/pole contact. Preserve replay state, timing and frame truth.
- [ ] Record numerical tables, photograph provenance, same-state Qt
  captures, visual acceptance and the local and runtime checks. Carry any
  unresolved finding explicitly; do not hide it in water effects.

Exit: the hero system passes numerical and real-world visual acceptance,
with Phase 5's contact acceptance re-verified.

The [reference set](blender-phase6-references.md) of nine Commons
photographs (links and judged cameras only) is for #259's visual check;
`cargo xtask hero-fit` on the final athlete is the numerical acceptance
above.

### Blender Phase 7: wake, foam, spray and final water polish (7.1 and 7.2 complete; the rest in #259)

[Phase 7](blender-phase7-water-effects.md) follows Phase 6's
numerical acceptance, which has merged (ADR 0017 decision 6, owner decision
2026-12-11); it does not wait for the visual acceptance, which is #259's
"Final check". It changes no athlete, pose, grip or shell code.
It may consume authoritative replay motion; it may not invent speed/distance
models, scroll the world or compensate for circular-course compression.

Phase 7.0 is the audit and plan
([design](blender-phase7-water-effects.md)); it draws
nothing. Its findings:

- The Qt scene has no wake, foam or spray. `rowplay-core` carries the
  budgets, a droplet pool, two catch counters and the foam colour. The first
  three are unit-tested, and none is used by the scene.
- The web draws a distance-sampled trail of fading discs behind both lanes
  and a catch burst with a drive mist on the live lane, random and on the
  wall clock. It draws no blade puddles in 3D.
- The port's wake and spray budgets are the web's table from before
  rowplay#171, taken through Studio. Owner decision (2026-12-07): adopt the
  web's current values (wake 0/20/32/52, pool 0/64/80/112, 0/7/8/10 per
  side). The code changes in slice 7.1.
- Owner direction (2026-12-07): the effects are Qt Quick 3D Particles,
  declared in QML, with no instance tables of our own and no C++. They are
  random, like the web's. Determinism is kept only where tests need it: the
  gate walk fixes the particle seed, and the fit and contact views run with
  the effects off.
- Rust keeps meaning and timing (catches, side, where the blade is, whether
  it is in the water, the boat's speed); Qt owns the particles. The wake is
  an emitter at the stern whose rate is the replay's speed over the web's
  0.18 m stamp spacing; the spray is a burst at each blade tip at each
  catch; the mist is the same emitter while the blade is in the water. Foam
  against the hull is a water-material term for after Phase 6.
- Values are read from the web's source at the pin and written down with
  file:line references (ADR 0020); nothing runs the web's code.
- Acceptance is set before code: per-tier budgets, frame-time ceilings on
  the reference machine (the Intel UHD 630) with the Apple M5 as a looser
  second check, no regression from a recorded baseline on CI's llvmpipe,
  chase captures in both themes, and the fit and contact views that stay
  effects-off.
- Packaging: the AppImage already ships the Particles3D module; the Windows
  packages do not, and macOS is unconfirmed. Slice 7.1 adds a check to each
  package script.

The slices, one pull request each: 7.1 RowErg water (wake, catch spray and
drive mist, with the budgets, the switch, the baseline and the packaging
check); 7.2 SkiErg; 7.6 final polish and sign-off after Phase 6. Blade
puddles are not built (owner decision, 2026-12-07); they could return after
7.6.

**Slice 7.1 (2026-12-07).** The RowErg replay has a wake behind both lanes, a
burst of spray at each blade at each catch, and a mist through the drive
(`qml/RowPlay/Replay/WaterEffects.qml`). They are Qt Quick 3D Particles; Rust
sends one small bundle a frame beside the 241-float frame
(`rowplay_viewmodel::replay::water`): the catch count, the mist window, each
wake's rate and life span, and a seek counter.

- The budgets are the web's. The particles are allocated once, at the Ultra
  budget; the tier sets the wake's length and the burst count.
  `ParticlePool` is removed from `rowplay-core`.
- The wake is white, opens in the web's V and starts at an opacity of 0.45,
  so it reads on Direction C's lighter water as the web's does on its own.
  It starts at the hull's stern as the scene places it, read off the hull
  node each frame (3.9 m astern, `row_equipment::HULL_STERN`; the web's
  point is 4.15 m behind the lane), rising with the hull's bob and not with
  its surge.
- Off at Low, for the other sports, under reduce motion and with
  `ROWPLAY_WATER_EFFECTS=off`. Qt redraws the window on every frame while
  a particle system exists, so there is one only while the replay plays and
  for a second after a pause, long enough for the spray to land; a paused
  replay then shows no foam and idles. A seek drops the particles and the
  wake is laid again on the next playing frame.
- The gate's full walk has a water walk: the rower and a rival play into the
  drive, and the frame the replay pauses on is captured as
  `water-row-middrive`. The test holds the budgets per tier, the catch
  against the burst, the fixed seed, that the paused replay stops
  presenting frames, and the capture against its twin without the
  particles.
- Every package script checks that the package holds the Particles3D plugin
  and library.
- One thing went wrong on the way and is in the bridge notes: Qt's
  `VectorDirection3D` starts at 100 units a second upward unless its
  direction is set, so the first wake left the water at once.

Evidence, measurements and what was looked at are in the slice's pull
request and in the spec's design file.

**Slice 7.2 (2026-12-07).** The SkiErg replay has a snow trail behind both
lanes and a burst at each pole basket at each plant, with no mist; the
BikeErg has no effect. It is slice 7.1's particle system: the trail's
emitters 1.6 m behind the skier, the burst emitters under the baskets as the
scene has placed them.

- The trail is the web's white disc, with a peak opacity of 0.30. It reads
  at blue hour; on the light theme's near-white snow it barely does. It is
  left as the web has it, and slice 7.6 looks at it again.
- The gate's water walk goes on to the skier for one capture,
  `water-ski-plant`, just after a pole plant.

**Re-verification on the accepted hero system (2026-12-11).** Phases 5 and
6 merged, and the stack was rebased onto them. The wake moved: it started
at the web's lane point, 4.15 m astern, and now starts at the hull's stern
as the scene places it (`WaterEffects.qml` `sternOnLane`, 3.9 m,
`row_equipment::HULL_STERN`), rising with the hull's bob; the gate holds
both wakes there, and a rower without its hull Model fails the walk. The
spray and mist sit under the blade leaves as placed, with the mist on while
both leaves are under the water plane; the pole spray sits on the authored
pole's baskets; no particle starts in the cockpit opening. What 7.6 planned
beyond that is #259's "Final check": the final acceptance on both themes
and all tiers, the frame time on the reference machine and the Apple M5,
the blue-hour captures, emit-rate tuning, and the SkiErg trail on the light
theme. Hull-side foam is not built.

### Licensing of the authored assets (2026-09-26)

Everything under `assets/replay/authored/` is MIT (ADRs 0002 and 0016). That
is Direction C's skies, probes, water normals, buoy and course, the Phase 2
shell, the Phase 3 environment and the Phase 4 dressing (their `.blend`
sources, meshes and placements), and the manifest. The exception is ADR
0021's athlete: the unchanged source snapshot
`sources/rowplay-human-base-male-v1.4.1.blend` is CC0-1.0, and
`rowplay-athlete.blend` and `.glb` are `MIT AND CC0-1.0`,
a CC0 anatomical base with MIT RowPlay modifications. The owner holds the
copyright of the rest and its provenance is clean; being generated is not
the reason. The Blender scripts that generate
it stay GPL-3.0-or-later, and their licence decides nothing about their
output. Its inputs from elsewhere are recorded with their licences in
`ASSET_PROVENANCE.md`: rowplay's MIT work (the V3 pack's rowing contract and
the web's rig and lane constants) and the CC0 base mesh of the athlete the
shell is fitted to.

## Qt 6.12, surroundings, water reflection and venue (stack, complete)

Six dependent pull requests in one `gh-stack`. The first four were rebased
onto `main` on 2026-12-11 after Blender Phases 5, 6 and 7 merged, each
conflict resolved in the layer that owns it, and layers 5 and 6 were added
on top.
They merge as one stack. The gates ran again on the
rebased stack on macOS (Cocoa, Metal), in both schemes. What the rebase
reconciled:

- **Qt 6.12.1 and Phase 5's shapes.** balsam 6.12.1 names the athlete's
  root `root` (6.11.2: `node`) and writes its 64 morph targets in the same
  order. `build.rs` reads the root's id from the generated file and finds
  the materials by name. The first eight entries still draw every shape on
  every primitive, and the gate's `replay-ski-shapes` check passes (ADR
  0025, "Verified again on Qt 6.12.1").
- **Qt 6.12.1 and Phase 7's particles.** Qt Quick 3D Particles draw the
  wake, catch spray and drive mist as before, and a content layer on the
  particle system keeps them out of the water's mirror view (ADR 0016,
  "The water's particles are not mirrored").
- **Phase 6's water level.** The mirror camera's near plane is the water
  plane, `y = 0`, where the rig's origin sits, and the floating hull's bob
  is in the frame's rig pose, so its reflection follows it. The frame is
  241 floats (ADR 0025), and the mirror camera stays its own property.
- **Assets.** The tree-line impostors were generated again from Phase 3's
  unchanged environment, and layer 6 generated them again from its new
  trees. With layers 5 and 6 the pack is 38 files, 18,830,085 bytes, with
  2,141,435 left of the 20 MiB bound (ADR 0016).

| Layer | Scope | Status |
| --- | --- | --- |
| 1 | Qt 6.12.1 in CI, the setup docs and the local environment; qtbridge 0.4.1 unchanged | Complete (pull request #246) |
| 2 | Atmosphere and sky: a cloud sky that Qt 6.12's `SkyMaterial` draws and lights the scene with, haze in the sky's horizon colour, the blue hour's own dusk sky, haze colour and lit windows | Complete (pull request #249) |
| 3 | Far-bank tree-line impostors: cards drawn from the environment's own tree variants and scattered over the ridge, with their own triangle, texel and byte budgets | Complete (pull request #251) |
| 4 | Water: a planar reflection from a second view of the scene at Medium and above, with the reflected light tonemapped once; a dark body (`#33464a`); a wet band on the banks at the waterline; Phase 7's particles kept out of the reflection | Complete (pull request #252) |
| 5 | Structures: the campus buildings, the finish tower's cabin and the wetland hide rebuilt at the camera's scale in one palette, the pontoons' and the start jetty's decks, floats, piles and ladders, ambient occlusion baked into the point colours of every structure but the island, the new glazing lit at blue hour (ADR 0016, "The campus, the tower's cabin, the hide and the pontoons") | Complete (pull request #265) |
| 6 | Vegetation: the crowns shaded in their point colours, the conifer rebuilt as a spruce, a dense reed clump and reed beds along the shore, the far bank's cards drawn again from the new trees; no wind sway, leaf cards, trim sheets, baked textures, bevels or mesh levels of detail (ADR 0016, "The plants") | Complete (pull request #266) |

## Athlete levels of detail (complete, 2026-12-12)

- [x] balsam generates the athlete's levels of detail; the scene sets their
      bias, the close-up lens draws the full mesh, and the gate counts what
      each view draws and forces the shoulder shapes on the coarser levels.
      Figures and the choice of bias are in
      [the notes](qt-bridges-notes.md#levels-of-detail-on-the-athlete).

## Original implementation roadmap

rowplay-qt is RowPlay's cross-platform desktop app and its lead
implementation: Rust for all logic, Qt Bridges for Rust to QML, Qt Quick 3D
for the replay, Qt Graphs for charts (see `docs/decisions/`). rowplay
(SvelteKit + three.js) and rowplay-studio (Swift) are prior art read for
behaviour (ADR 0024).

Each phase lands as its own pull request from its own session. Phases 0 and 1
were delivered together as the bootstrap PR.

## Bridge maintenance (2026-09-26)

Qt Bridge for Rust is pinned to 0.4.1 (0.3.0 until 2026-12-02, qt-bridges-notes #24); Rust MSRV is 1.100.1. It builds and runs
against Qt 6.12.1 with no source change. Manual `RowPlay`
1.0 singleton registration and the existing worker/frame paths are retained.
The macOS App job verifies the CXX generator alignment before it builds.
See [bridge migration notes](qt-bridges-notes.md#21-migration-to-qtbridge-030-2026-09-26)
for source references, lockfile alignment and validation. The phase records
below retain their original toolchain history.

## Dependency maintenance (2026-09-26)

Dependabot checks Cargo dependencies weekly for the complete root workspace
and shared `Cargo.lock`, and GitHub Actions weekly across `.github/workflows/`.
There is no separate fuzz workspace or per-crate updater. The Actions updater
excludes only `dtolnay/rust-toolchain`: its refs select the Rust toolchains,
and are deliberately synchronized by hand with the local and
release pins. Dependency and other action updates remain subject to PR review
and CI; the exact qtbridge pin is retained until a deliberate upgrade.

## Sign-out deletes the account's data (2026-12-02)

Issue #77: the logout dialog's text (web `settings.deleteConfirm`) promised to
delete the cached workouts and replay data, and the action only removed the
token. Log out now does what it says, like the web's delete-and-sign-out flow:

- `rowplay-platform::account` orders it. `AccountWriters` hands every sync
  and live poll a write lease; a sign-out refuses new leases, cancels the
  held ones and waits until they are dropped, then empties the cache in one
  transaction (`WorkoutCache::clear`, followed by `VACUUM`), then removes the
  token. New leases stay refused until the app has applied the outcome. A
  cache failure deletes nothing (a sync it cancelled leaves the full-sync
  checkpoint cleared, as any cancelled sync does, since every sync clears it
  before its first request; issue #197); a token failure leaves an
  empty cache and the user still signed in, with Log out still offered. On the
  in-memory fallback for a database that could not be opened, a log out
  empties that database too, or fails and keeps the token.
- `Settings.logOut` runs it on a worker thread; on the outcome the shell
  resets `Sync`, `Live`, `Replay` and `Library` to the signed-out state
  without a restart. Preferences, demo mode included, are kept.
- The QML test `tst_sync_and_account.qml` logs out in the middle of a mock
  sync and checks the signed-out state, the empty cache and that the next
  sync downloads every workout again. `tests/sqlite_sync.rs` runs a mock
  sync through the app into a SQLite file and checks that the log out
  leaves the file with no workout and no sync checkpoint.
- Cached workouts can outlive the token: an unavailable keychain keeps it in
  memory only, and its entry can be removed outside the app. Log out shows
  only with a token, so Settings then offers the web's delete section
  (`settings.deleteTitle`), which runs the same `Settings.logOut` (issue
  #188, 2026-12-06). The QML test's first mock sync runs without a token
  and checks that the delete is offered.

Mapping and divergences: [source map, "Sign-out"](source-map.md#sign-out-issue-77).

## Gate capture check (2026-12-02, refs issue #102)

Hardware GL on Intel iris saved replay grabs that were transparent, nearly
white and, for the bike, almost byte-identical to the ski. The gate now checks
every replay grab once it is saved (`backend/capture_check.rs`). It refuses a
grab that is fully transparent, a view one colour covers 60 % of, a sport
switch that changed under 20 % of the view's tiles, or a grab it cannot
measure. It logs the issue's statistics for every grab, exits with status 3
after the walk and fails the gate test with the cause. Every replay grab is
checked: only the offscreen platform, which draws no Quick 3D, skips the
check. `ROWPLAY_GATE_GRAB=window` adds the second grab path
(`QQuickWindow::grabWindow`), and `ROWPLAY_GATE_GRAB=swap` issues each grab
from the next `frameSwapped`. The root cause on iris is still open: the
hypothesis matrix needs that host. CONTRIBUTING.md ("The capture check") holds the
thresholds and the figures measured under llvmpipe.

## Phase 0 — Bootstrap

Status: delivered (this PR).

- Toolchain verified and reported in the PR: `qmake -query QT_VERSION`,
  Quick 3D and `QtQuick3D.Helpers` imports resolve, `rustc` ≥ 1.87.
- Workspace skeleton: `crates/rowplay-core`, `crates/rowplay-platform`,
  `crates/rowplay-app`, `crates/rowplay-fixtures` (dev only), `qml/`,
  `assets/`, `i18n/`, `tools/`, `tests/fixtures/`, `docs/`.
- Stack smoke test: a qtbridge app with a Rust backend object (`RowPlay.Smoke`,
  one `tick(dt)` slot per frame from `FrameAnimation`), a QML window and a
  `View3D` with one PBR sphere and one cube lit by the procedural-sky
  `lightProbe`, `ExtendedSceneEnvironment` filmic tonemapping and a
  shadow-casting `DirectionalLight`. Headless screenshot test
  (`crates/rowplay-app/tests/smoke_screenshot.rs`) runs under Xvfb with
  Mesa's OpenGL backend and checks the rendered pixels.
- CI (GitHub Actions): Linux fmt / clippy / test for the Qt-free crates; app
  build matrix on Ubuntu, macOS and Windows with `jurplel/install-qt-action`
  (Qt 6.11 with `qtquick3d qtshadertools qtquicktimeline qtgraphs`); the
  Linux app job also runs the screenshot test. No blocking docs-check job —
  docs are enforced in review (CONTRIBUTING.md, "Documentation", and the PR template).
  (2026-09-24: a docs-only pull request skips the app build and test steps
  and the step-529 job, while the app jobs still report their required
  checks, and a newer push cancels the run it supersedes; `docs/ci-and-releases.md`. 2026-09-26: a docs-only pull request, now also
  one that edits a tool README, runs no Rust, Qt or visual gate at
  all; the Qt-free job keeps its `git diff --check` and the other required
  jobs report a notice. `ASSET_PROVENANCE.md`, which the asset tests read,
  is code. The classifier and its cases live in `tools/ci/` 2026-12-02: the app runs in two parallel worker jobs,
  `App walk (debug)` and `App release gate`, behind an aggregate
  `App (ubuntu-24.04)` check, none waiting for the Qt-free job; the
  step-529 job folded into the walk job; Qt comes from a plain cache.
  The walk is then split: `App walk (debug)` runs `full` with the phase
  shots off and `App captures` runs the new `captures` profile, and
  `backend::gate` pins that the two cover the whole walk.)
- Docs: README, LICENSE and `LICENSES/`, `ASSET_PROVENANCE.md`, ADRs
  0001–0006, `docs/source-map.md` (web → Swift → Rust),
  `docs/qt-bridges-notes.md`.

Exit criteria: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test --workspace`, `git diff --check` pass; the app builds wherever Qt is
available and the smoke screenshot shows the lit scene.

## Phase 1 — Core parity foundation

Status: delivered (this PR).

Ported into `rowplay-core` with parity tests (web tests and Studio tests
re-expressed in Rust, plus the golden fixtures):

- Domain models and the `Sport` mapping (`models`).
- Formatting: time, pace, distance, BikeErg watts divisor, challenge distance,
  imperial units (`formatting`).
- Datetime and day keys (`datetime`), pace input (`pace_input`), privacy
  redaction and the share-link guard (`privacy`).
- Analytics (trend fit, distance and duration bands, per-sport summaries,
  dashboard derivations), personal bests (±2% tolerance), the performance
  predictor (Paul's Law), workout query (parse / serialise / filter / sort /
  chips) and workout tags (`analytics`, `personal_bests`,
  `performance_predictor`, `workout_query`, `workout_tag`).
- Deterministic demo library (`demo`), byte-for-byte the web app's
  `mockData.ts` generator.
- Studio's fixtures vendored into `tests/fixtures/` with a SHA-256 manifest and
  a Rust loader crate; replay and Concept2-mapper fixtures land now with
  `#[ignore]` tests naming the phase that enables them.

Exit criteria: every ported helper has tests; divergences from the web app or
Studio are documented in `docs/source-map.md`; no UI beyond the smoke window.

## Later phases (document only)

### Phase 2 — Replay core

Status: delivered (this PR).

Ported into `rowplay-core` as `rowplay_core::replay::*` with unit tests
re-expressed from the web and Studio suites:

- `engine` (`sample_at`, `sample_index_at`, tick-driven `ReplayState`),
  `motion` (`clamp_dt`, `damp_factor`, `warp_stroke_phase`, `stroke_surge`,
  `catch_events`, `ParticlePool`, `PerfGovernor`),
  `stroke_model` (timeline + pose, web pipeline plus Studio's frame-based
  path), `motion_graph` (full channel set, evaluation order identical to the
  web module), `sport_kinematics` + 2D palette `theme`,
  `comparability` + ghost pick, `race_gap` / `race_result` (interpolated
  finish crossing), rival CSV / TCX / FIT parsers with Studio's bounds and
  normalisation, and the quality budgets + degradation ladder.
- `warpStrokePhase` is **C1-continuous and periodic** at the drive/recovery
  seam and the cycle boundary via a per-segment cubic Hermite ramp with unit
  slope at every knot (`dw/du = 1` at the catch, the finish and both sides of
  the seam) — the web/Studio piecewise-linear map is only C0 and caused
  visible speed jumps on SkiErg. It is monotonic for every sanitised drive
  fraction, degenerates to the identity at `f = 0.5` like the web version,
  and `warp_stroke_phase_rate` exposes the analytic derivative with
  derivative-continuity tests guarding the seam.
- The six `#[ignore]`d parity tests are enabled and pass:
  `stroke-pose-parity.json`, `replay-race-gap-parity.json`,
  `replay-race-result-parity.json`, `replay-rival-sources-parity.json`,
  `replay-current-main-motion.json` (1e-10 across 387 samples × 60–78
  channels), `replay-current-main-2d.json` (1e-10 + exact palettes).
- Divergences are recorded in `docs/source-map.md`.

Exit criteria: the Qt-free workspace passes fmt / clippy / test; no UI
beyond the smoke window; every divergence documented.

### Phase 3 — Platform

Status: delivered (this PR).

- `rowplay-core::concept2`: the Logbook raw payload types and the mapper
  (`map_workout`, `map_strokes`, `map_splits`, heart rate, targets, metadata,
  split synthesis, detail assembly) behind a bounded byte-slice API — tenths of
  a second, decimetres, the BikeErg pace divisor and the interval `t`/`d`
  offset accumulation.
- `rowplay-platform::concept2`: the `ureq` (rustls) Concept2 client — HTTPS
  only (loopback excepted), bring-your-own-token, no cookies and no HTTP cache,
  30 s per request / 300 s overall, a 25 MiB body cap, at most three redirects
  followed by hand and only same-origin ones; cross-host redirects and
  HTTPS→HTTP downgrades are typed failures and the token never leaves its host.
- `rowplay-platform::token_store`: the `keyring` store with an explicit native
  backend per target (macOS Keychain, Windows Credential Manager, Linux Secret
  Service), a default-run test that fails if keyring falls back to its mock
  store, and an opt-in live round trip (`ROWPLAY_KEYRING_TESTS=1`).
- `rowplay-platform::workout_cache`: `SqliteWorkoutCache` on `rusqlite`
  (`bundled`) with Studio's schema, `PRAGMA user_version` migrations and
  `0700`/`0600` files, plus `paths` on the `directories` crate.
- `rowplay-platform::preferences`: the atomic JSON file store (temp file +
  rename), tolerant reads and never-fatal corrupt-file fallback.
- `rowplay-platform::sync`: the synchronous, cancellable
  `WorkoutSyncCoordinator` (page all summaries, then fetch and save details;
  per-item failures counted, 401/403/429 abort) and `SyncStateTracker`.
- The `#[ignore]`d Concept2 mapper parity test is enabled for all four fixtures
  in `tests/fixtures/Concept2/`; ADR 0007 records the library choices.

Exit criteria: the Qt-free workspace passes fmt / clippy / test; the mapper
parity fixtures pass; no default-run test touches the network or a credential
store; every divergence documented in `docs/source-map.md`.

### Phase 4 — QML shell

Status: delivered (PRs 4a foundation + 4b screens).

Foundation (4a):

- `rowplay-viewmodel`: the Qt-free UI-logic crate (navigation state port,
  six-language locale date display golden-tested against the web's `Intl`,
  settings options). Dependency direction becomes app → viewmodel → platform
  → core; the qtbridge objects in `rowplay-app` are thin adapters.
- The `Library`, `Detail`, `Settings` and `Sync` QML singletons under the
  `RowPlay` URI, the Fusion-styled application shell (split view, toolbar,
  empty state, shortcuts) and the settings screen: keyring token handling
  (QML sees only `hasToken`), units / home timezone / language preferences,
  demo-mode toggle, and sync on a `std::thread` worker (`mpsc` events,
  `QmlMethodInvoker` pokes, `AtomicBool` cancel, mock-client CI coverage).
- `Theme.qml`: Studio's `DesignTokens` / `DESIGN.md` ported with light and
  dark palettes following `Qt.styleHints.colorScheme`.
- i18n: the six web locales are carried as ID-based `.ts` catalogues,
  maintained directly (ADR 0020; message id = the web's dotted key, empty
  `<source>` so `qsTrId` resolves, English in `<oldsource>` for the web's
  per-key fallback); `build.rs` runs `lrelease` and bundles `qml_<lang>.qm`
  into the rcc; `Tr.t(id, vars)` interpolates `{name}` like the web;
  `Qt.uiLanguage` drives live retranslation. (No numerus forms: the web has
  no plural rules.) The desktop supplement adds the few desktop-only ids the
  web has no use for; each entry carries its own translations (English
  fallback where none is known), one placeholder set across languages, and a
  row in the source map's "Desktop supplement".
- The QML runtime-error gate: a smoke-mode walk over every screen and all six
  languages that fails CI on `TypeError` / `ReferenceError` / `Binding loop` /
  `Unable to assign` / `is not defined`, plus per-screen screenshot artifacts
  (the CI copies only exist since Phase 5a: until then the walk's grabs failed
  silently because the artifacts directory did not exist on a fresh checkout;
  the README's Phase 4 screenshots were always local captures).

Screens (4b):

- Library sidebar: the `Library` singleton as a qtbridge `QListModel`
  (`SidebarRowItem`, 13 roles, bulk `reset()`), day-sectioned rows with PB
  badges, sport / text / date-range filters, the Studio sort menu, and
  keyboard navigation (arrows select, Enter/Space activate, Escape clears).
- Dashboard: metric tiles, personal-best cards, and Qt Graphs panels
  (distance-by-sport bars, recent-pace line with Rust-rendered pace tick
  labels), all series loaded in bulk with `replace(list<point>)`.
- Workout detail: header, metric strip with semantic colours, the
  splits/intervals table (web `replay.th*` headers), targets read-out and
  comments.
- Stroke analysis: pace (negated, average rule, split boundaries), power
  (average-watts rule), stroke rate and heart rate over distance, with
  Studio's 500-point downsample and the stroke-less empty state.
- Performance: 5,000-workout synthetic library — filter + sort 2.5–7.7 ms
  (budget 50 ms), full display-string rebuild ≈ 66 ms, search debounced
  250 ms (`crates/rowplay-viewmodel/tests/perf_5k.rs`, runs in CI).
- Deferred and listed in the PRs: replay (Phase 5), live mode (Phase 8),
  HR import, annotations, comparison panel, file actions/export, rival
  controls; the reduce-motion toggle waits for the replay UI.

Exit criteria: every screen ports its Studio view with web-canonical values;
all six languages switch live; the runtime-error gate walks every screen in
CI on all three OSes; no metric is formatted in QML.

### Phase 5a — Replay assets and scene

Status: delivered (this PR).

- Vendored assets: `assets/replay/` holds the V3 rig pack
  (`rowplay-rigs-v3.glb`), the V4 athlete (`rowplay-athlete-v4.glb` plus its
  contract JSON) and the 13 Poly Haven environment texture families (three
  maps each) from rowplay commit `173c6fa…` — 42 hash-pinned files plus the
  environments `README.md` — with their `ASSET_PROVENANCE.md` rows
  and `crates/rowplay-app/tests/asset_hashes.rs`, which pins path, byte
  count and SHA-256 and fails on any unpinned file.
- `rowplay_viewmodel::replay::glb`: a bounded glTF JSON-chunk reader and
  `validate_v3`, the port of `collectReplayAssetTemplateLibrary` (7 template
  roots, 18 leaf slots, 11 V3 material roles, identity transforms, part
  counts, declared-vs-actual roles, finite accessor bounds, size bound);
  every `AssetError` names the slot, template or node path, and
  `V3Library.mesh_roles` feeds the runtime material walker. Synthesised
  defects are unit-tested in the module.
- `rowplay_viewmodel::replay::{materials, palette, anchors}`: the 15
  `MaterialRole`s (11 V3 plus the four V4-only athlete roles), each with its
  `Theme.qml` token or the venue lane-paint flag, metalness / roughness and
  the 0.45 ghost opacity for equipment (a test scans `Theme.qml` for every
  key); the sky, ground, lane, marker and safety palette from
  `rowplay_core::replay::theme` plus the web's `SUN_OFFSETS` and
  `SHADOW_TARGET_HEIGHT` and the derived procedural-sky sun angles; the
  README anchor table as data.
- `build.rs` runs Qt's `balsam --removeComponentAnimations` on both packs in
  every build (ADR 0008), bundles the generated `RowPlay.ReplayAssets` module
  (`Rigs`, `Athlete`, meshes) as a third `rcc --binary` blob, validates the
  exact bytes converted with `validate_v3` (a drift fails the build with the
  named slot), and the app embeds the same pack and reads the name → role
  map from it at first use. The scene never loads a GLB; debug builds (or
  `ROWPLAY_REPLAY_ASSETS`) re-validate the on-disk pack at startup.
- The `Replay` QML singleton (constant asset / validation mode, material
  specs, mesh roles and anchors; notify load state, sport, colour scheme,
  sky and ground colours, lane paint, sun offset and angles) and
  `qml/RowPlay/Replay/`: `ReplayScene` declares one `PrincipledMaterial`
  per role as static children inside the scene, bound to `Theme` tokens and
  cross-checked against the Rust spec table at startup (a dynamic material
  needs a parent or a retained reference or it is garbage-collected — bridge
  notes; no colour literal in replay QML); the scene is a `View3D` with
  `ExtendedSceneEnvironment` (sky box, MSAA
  high, filmic), a procedural-sky light probe rebuilt on every palette
  change, a per-sport camera with `clipNear: 0.1`, the web's per-sport key
  light aimed through `LookAtNode` and casting two-cascade shadows tuned for
  a metre scene, a palette-tinted ground plane, the `Rigs` component
  re-materialled by `objectName` from the role map with the current sport's
  templates placed at their anchors, and the `Athlete` component unposed
  (T-pose) behind them on balsam's placeholder material over the pack's
  vertex colours (the V4 surface roles are applied when 5b poses it).
- Gate: steps 52–58 push the replay route, switch through the three sports
  and grab `replay-row` / `replay-ski` / `replay-bike`;
  `replay_screenshots_render_per_sport` asserts each capture is a real
  render (≥ 320×200, ≥ 64 distinct colours, top colour < 90 %); "was not
  placed in the graphics scene" is a forbidden pattern; CI uploads the three
  PNGs.

Exit criteria: fmt / clippy / test pass across the workspace; the gate
captures each sport's scene; the scene was run and looked at by hand under
Wayland (`cargo run -p rowplay-app`).

### Phase 5b — Replay playback ✓

- Transport (play / pause / seek / speed) over `replay::engine::ReplayState`
  in the `Replay` singleton, driven by one `FrameAnimation` → `tick(dt)` per
  frame; the whole frame crosses the bridge once as a flat `Vec<f32>` (241
  floats today), with a 600-tick test that asserts exactly one emission per tick.
- The V4 athlete posed via `PoseSolver`: clip-time warping, translation-only
  pelvis alignment, two-bone IK contact pass on each limb with the V4
  contract's bone offsets, 19 semantic joints packed into the frame bundle.
  The ADR 0008 decision gate resolved: balsam components expose the skin
  joints by objectName with no C++ needed.
- Equipment from two `Rigs` balsam components (primary + mirror) for the
  README anchors: 2 oars + 2 blades, 2 skis + 6 pole parts, 2 wheels +
  drivetrain + frame + hull + seat. All leaf transforms (blade positions,
  pole-leaf positions) computed in Rust and packed into the frame.
- The web's chase camera (per-sport framing, speed FOV gain, damped smoothing)
  computed in Rust inside `tick`; HUD formatted in Rust only; reduce-motion
  wired from Settings.
- Gate: fixed equipment inventory per sport (6/8/4 from the assets README);
  shadow luminance margin (≥5%); colour diversity. Sun-disc azimuth
  confirmed correct for all three sports.
  - **The shadow check, replaced 2026-09-25.** From Phase 5c on, the
    captures it read were Medium, which casts no shadows, and once the
    design system hid the sidebar during the replay its centre sample
    landed on the athlete and hull. So it compared their albedo with the
    water's: it passed in light, and failed the dark scheme on Metal at
    4.9 % (the native recipe had pinned light). The gate now grabs
    the rower at High twice, as the tier sets the key light and with its
    shadow off, and the check measures the darkening against the same
    pixels unshadowed: at least 1 % of the capture must lose more than the
    noise delta, and those pixels more than 5 % of their luminance (Apple
    M5: 9.24 % by 10.99 % in light, 8.99 % by 19.08 % in dark). The dark
    scene's shadow is the stronger one. The same diff showed that at High
    the shadow darkens most of the SkiErg and BikeErg ground and none shows
    on the rowing water (#96).
  - **High and Ultra shadows, FIXED 2026-09-25 (#96).** Every venue mesh
    cast and received the key light's shadow: a Qt Quick 3D Model does both
    by default, three.js meshes neither, and the GLB bake carries no flags.
    So the BikeErg roof shell shadowed the whole track, the snow field
    shadowed itself into stripes, and the tower and pontoons shaded
    themselves while the rowing water showed no boat. The venue now takes
    the web's flags by mesh name (`venue_runtime::venue_shadow_flags`,
    checked against `tests/fixtures/replay-venue-shadow-parity.json`, which
    records the web's own objects), the ghost casts and receives nothing,
    and the live equipment only casts. Ultra's map is 2048 as the web's
    (both tiers drew 1024), and a 0.05 m bias with 32-bit depth and 16-sample
    PCF clears the speckle left on the athlete, the one object that still
    casts and receives. Share of the frame the shadow darkens, Apple M5,
    light, High, each sport's demo workout at 0:00: RowErg 8.91 → 1.34 %,
    SkiErg 51.84 → 0.62 %, BikeErg 61.74 → 1.26 %. The gate's rower check
    reads 1.62 % in light and 1.49 % in dark, over its 1 % floor; a 0.1 m
    bias also cleared the speckle but took the rower to 0.96 %. Low and
    Medium cast no shadow and did not change.

### Phase 5c — Quality tiers and polish ✓

- `TierSettings` resolver maps `RenderQuality` + sport to shadow enable/size,
  MSAA samples, environment texture sets (Low/Medium bind none; High
  diffuse + roughness; Ultra adds normals and the SkiErg timber terrace) and
  `QualityBudgets`. User-settable in Settings, persisted, per-tier texture
  gate assertion from the environments README.
- `PerfGovernor` fed `renderStats.frameTime` with outlier clamping (3×
  budget) and a payoff check: if a step-down doesn't materially improve the
  EMA (≥10% drop), the governor rolls back and locks. This prevents
  bottoming out on structural spikes that don't respond to tier changes.
- Ghost athlete + equipment on the ghost loop (26 m) with the ghost material
  variant (45% equipment opacity, athlete opaque). Race gap from
  `race_gap_metres`/`race_gap_seconds` and verdict from `race_result`, both
  worded with the web's locale ids (`replay.ahead`/`replay.behind`,
  `replay.raceVerdictWinSession`/`LoseSession`). *(The gap only since
  2026-09-25: until then it was English built in Rust, in every language;
  see the source map's "Race gap" divergence.)* Compact windows put the localized
  gap on its own wrapping row below two columns of metric chips, so longer
  translations and platform fonts cannot crowd them out; the native gate
  checks all six locales at 480 px.
- Reduce-motion toggle in Settings via a desktop-supplement locale key
  (`settings.reduceMotion`); the pipeline zeroes accents, snaps the camera
  and returns neutral poses.
- Frame times measured on Intel UHD 630 (Mesa 25.2.7, Wayland, 144 Hz,
  `QSG_NO_VSYNC=1`) via `renderStats.frameTime` with wall-clock cross-check.
  The UHD 630 renders the default tier (Medium) close to budget with a ghost
  present: p95 20.0–20.6 ms against the 22 ms governor budget. Ultra with a
  ghost exceeds budget at p95 (22.4 ms rower). The governor steps down once,
  sees no improvement (structural: ~6% of frames spike from doubled balsam
  geometry, confirmed by wall-clock at 42–54 per 720-frame run), rolls back
  and locks. The user stays at Ultra with occasional stalls rather than being
  dropped to Low. Reducing ghost draw calls or instancing the geometry is the
  path to fixing the stalls. *(Re-attributed 2026-09-24: the rate matches
  the diagnostics-driven scene walk, see UI follow-ups.)*
- Deferred: compare control UI (default ghost pick already selects
  automatically), rival file import (core parsers tested, the file dialog is
  UI plumbing for Phase 6).

### Phase 6 — Venues

**6a — the baking pipeline** (delivered, this PR):

- Feasibility checked first: the web builder runs under plain Node
  — its only DOM references are the two guarded lines in
  `loadEnvironmentTexture`, and the web repo's own vitest suite already builds
  all three worlds under `environment: "node"`. No headless browser needed.
  Two Node mechanics were required: `--experimental-transform-types` (the
  builder class uses a constructor parameter property) and a resolve hook for
  its extensionless relative imports.
- Determinism: the builder's randomness is a module-scope unseeded
  `SimplexNoise`; pinning `Math.random` (mulberry32, seed `20260913`) before
  the module is imported fixes the permutation. A double bake is
  byte-identical, asserted on every run.
- The bake (run once; no generator is in the repository, ADR 0020): one GLB
  per sport per tier (12 total; the geometry
  differs at every `environmentDetail` level) plus a contract JSON. Textures are not baked in —
  bindings are recorded in the contract, `repeat` is multiplied into the GLB
  UVs, and the procedural water/snow maps are encoded to PNG by the baker's
  own deterministic `node:zlib` encoder. `InstancedMesh` is split into an
  archetype mesh plus contract instance transforms, because balsam silently
  drops `EXT_mesh_gpu_instancing` and Blender expands it.
- Blender pass (`cleanup.py`, scripted, `--threads 1`, `PYTHONHASHSEED=0`):
  drop loose/degenerate geometry, consolidate the material copies Blender
  splits out (a shared material used by meshes that disagree about vertex
  colours), verify every name/material/UV/colour layer survives, re-export.
  No merge-by-material, no AO baking.
- Vendored into `assets/replay/venues/` (28 files, 9.66 MiB) with SHA-256
  pins in `tests/asset_hashes.rs`, rows in
  `ASSET_PROVENANCE.md` and a `README.md` naming convention. The whole
  `assets/replay/` tree measures 18.29 MiB, so ADR 0011 keeps plain Git and
  raises the ADR 0009 tripwire to 100 MB on the measured numbers.
- `rowplay_viewmodel::replay::venue::validate_venue` plus a `build.rs` drift
  gate: bounded read, all nodes/materials named, `environment:<sport>:`
  prefix, no embedded images, finite POSITION bounds, plausible world extent,
  and a contract inventory cross-check. Defect classes are unit-tested.

**6b — runtime** (delivered, this PR):

- All 12 venue variants convert with balsam into `RowPlay.ReplayAssets` and
  instantiate **statically** inside the `View3D`; exactly the (sport,
  effective tier) match is visible. Dynamically created 3D components
  (`Qt.createComponent` + `createObject` under a scene Node) build a complete,
  walkable object tree but never reach the rendered frame — found in 6b,
  recorded in qt-bridges-notes. Static instantiation is the rigs' own pattern
  and makes governor step-downs instant visibility flips.
- Each variant is walked once on first show. balsam generates the light
  materials from the GLB; `build.rs` writes a QML component beside balsam's
  with each material's dark colour, vertex-colour flag and tier textures as
  properties, and one `FileInstancing` table per instance group, each
  instance's tint as its colour (no custom shaders, one draw per group). The
  walk re-tints live with the scheme, assigns each group's table and binds
  the tier-gated textures from a fourth rcc (`Environments`): none at Low,
  procedural-only at Medium, the sport's sets at High, plus normals at
  Ultra — exactly the 5c resolver.
- Gate: per-sport `replay venue` inventory lines asserted **exactly** against
  the vendored contracts; `replay venue FAILED` anywhere fails the walk; the
  5c per-tier texture assertion extended with per-tier venue binding counts;
  screenshots + shadow margin re-verified on GL.
- Measurements (Intel UHD 630, Mesa 25.2.7, Wayland, 144 Hz, `QSG_NO_VSYNC=1`,
  ghost present, debug binary — the 5c methodology and build, for
  comparability; `renderStats.frameTime` with wall-clock cross-check),
  median / p95 in ms and wall-clock >50 ms stalls per 720 frames:

  | Sport | Low | Medium | High | Ultra |
  | --- | --- | --- | --- | --- |
  | RowErg | 10.8 / 20.7 / 46 | 9.7 / 20.4 / 48 | 11.4 / 28.3 / 55 | 11.6 / 23.2 / 52 |
  | SkiErg | 11.6 / 20.5 / 46 | 11.4 / 21.1 / 47 | 12.1 / 28.2 / 53 | 12.2 / 26.9 / 52 |
  | BikeErg | 10.9 / 21.2 / 47 | 10.5 / 21.0 / 49 | 11.4 / 22.7 / 50 | 11.7 / 23.5 / 54 |

  All measurements in this project are taken on a **debug binary** — the
  gate and bench hooks (`ROWPLAY_SMOKE_GATE`, `ROWPLAY_REPLAY_BENCH`) are
  compiled out of release builds by design — which keeps the 6b table
  comparable with 5c's. The corollary: debug Rust is slower on the CPU side
  of `tick`, so the ~10–12 ms medians are partly an artifact and a release
  build should floor lower; a one-off release spot check (test hooks
  temporarily enabled locally) is recorded in `docs/qt-bridges-notes.md`.
  The finding: medians are identical across builds (the ~10–12 ms floor is
  real render cost, not a debug artifact).
  A p95 repeatability experiment (three additional identical debug bench
  runs, same binary/env/data dir, compared against the PR run and the
  release spot check — five runs total) pins down how much p95 can be
  trusted at 600 frames:
  - **Low and Medium: tight and uniformly under budget.** p95 across all
    five runs spans 17.9–21.3 ms per cell (identical-run spread ≤ 7 %, one
    low outlier aside); the worst sample anywhere is 21.3 ms. The default
    tier's **22 ms budget holds in every one of five independent runs, two
    builds** (medians ~9.7–11.9 ms — 5c measured 20.0–20.6 ms p95 without
    venues: the venue geometry is static and largely hidden behind the
    camera, and the ghost still dominates the frame cost).
  - **High and Ultra: p95 straddles the 22 ms line and is not resolvable at
    600 frames** — identical-run spreads of 23–38 % (e.g. bike-high p95
    21.0/21.0/22.8/29.4). Honest statement: High/Ultra p95 **typically lands
    at or above 22 ms** (ski-high and bike-ultra exceeded it in all runs;
    row-high, row-ultra, ski-ultra flip per run) with medians ~11–12 ms.
    Tail claims at these tiers need repeats or more frames; single-run p95
    there is noise.
  - **Debug vs release: no difference beyond this run variance** — every
    release p95 sits inside the debug repeats' range for its cell.
  Wall-clock stalls are 46–55 per 720 frames (6.4–7.6 %), the same
  structural band 5c measured (~6 %) — the venues did not multiply the stall
  rate. *(Re-attributed 2026-09-24: 720 / 15 = 48 is the diagnostics-driven
  scene walk's cadence, see UI follow-ups.)* Governor: at venue-era
  medians the sustained-over window never
  triggers, so no step-down (and hence no payoff-rollback) fires during the
  Ultra bench — verified by the absence of venue reloads (an effective-tier
  change would re-walk and re-log the venue); the governor's threshold unit
  tests are unchanged and green.
- **Re-measured post-Phase 7.5** (2026-09-20, this machine: Intel UHD 630,
  Mesa 25.2.7, native Wayland / GNOME 49.4, 144 Hz, `QSG_NO_VSYNC=1`, ghost
  present, debug binary at `origin/main` `05d6629`; two isolated 600-frame
  runs, medians in ms): Low/Medium still match the 6b table (9.7–12.2).
  **High/Ultra medians now run ~3–5 ms above the table**: row-high
  14.7/16.5, row-ultra 15.1/18.7, ski-high 15.2/16.4, ski-ultra 14.4/16.3,
  bike-high 14.9/16.6, bike-ultra 15.3/16.8 (table: 11.4–12.2). Both runs
  agree in direction and the between-run spread (~2–4 ms) is smaller than
  the gap; cause not diagnosed — the plausible candidate is the Phase 7/7.5
  rig work (dual rigs, hand layer, ski plant anchor), which landed without
  a re-bench (inferred). p95 stays unresolvable at 600 frames (row-ultra
  24.9/40.1 across the two runs); wall stalls 48–55 per 720, unchanged
  band. The 6b table above stands as the historical record for its build;
  current-main High/Ultra medians are ~15–17 ms, still under the 22 ms
  budget on medians, with p95 straddling it as recorded.
- **Instancing ran for the first time in #121** (2026-12-02). The walk
  looked the plan's instance groups up by name in a list, so no group was
  ever instanced, and the dead branch named Qt Quick 3D's nonexistent
  `Instance` type. Every archetype drew once at the venue origin: SkiErg's
  trees, foothills, peaks, snowbanks, fences, piste poles and floodlights
  and BikeErg's rail posts were missing at every tier. The rower's groups were affected the
  same way until Blender Phases 3–4 replaced the whole web rower venue,
  so the rower draws none of them by design. Both measurement tables above
  were taken without venue instancing. SkiErg now draws 32 / 146 / 304 /
  461 instances at Low / Medium / High / Ultra and BikeErg 8 / 12 / 16 /
  20; no hardware re-bench has been taken since, so their frame cost on the
  UHD 630 is unmeasured (open: the re-bench below). The gate now checks a
  draw inventory read back from the live scene for all twelve variants, and
  the full walk must reach every sport's four tiers (SkiErg's and BikeErg's
  cycle too). A twin capture that hides SkiErg's instanced draws must change
  the frame.
- [ ] **Re-bench with venue instancing on.** Measure the frame cost per
  sport and tier on the Phase 5c reference machine (Intel UHD 630, native
  Wayland, 144 Hz, `QSG_NO_VSYNC=1`, ghost on), and step the tier ladder
  down if Medium exceeds the governor budget at p95. It needs that machine:
  llvmpipe under Xvfb is no stand-in for its budget.

### Phase 7 — Motion

Status: in progress (slices 1–3 landed).

The exploration finding: the web's V4 is "clip-contact-constrained"
— the motion graph drives a procedural rig that provides contact targets, and
the V4 skin constrains onto them. The Rust port already matches that split
(`solve_rig_pose` consumes the parity-pinned graph and derives targets;
`PoseSolver` constrains the clip onto them), so Phase 7 completes the **hand
layer** the port leaves at clip identity rather than rewiring the athlete.

- Slice 1 (landed): `rowplay_core::replay::hand_grip` — the port of the web's
  `handGrip.ts` geometry-closure grip: fitted channel constants, hand-local
  digit chains, and `solve_hand_grip_closure` (staged bounded flexion with
  first-contact bisection, mid-range-touch bracketing, the thicker-than-span
  emerge search, thumb end-press with its own pad allowance, the `v4*Fingers`
  carrying cup, and the opt-in final-enclosure wrap search) with signed
  contact reports. `grip_closure_parity` is enabled and matches the vendored
  fixture exactly (3 sports × 2 hands, every pose and contact at 1e-9), with
  9 module invariant tests alongside.
- Slice 2 (landed): the equipment contracts — `rowplay_core::replay::{row,
  ski, bike}_equipment` plus `bike_saddle` (ports of the web's `rowRig.ts`,
  `skiEquipment.ts`, `bikeRig.js`, `bikeSaddle.js`: shell landmarks, scull /
  pole / hood contact geometry, the fitted bike derivation chain, the saddle
  station table and the oar-yaw / elbow / knee / saddle-drop / skier-elbow
  solves) — with the equipment parity half enabled at Studio's own 1e-12
  (253 samples green on the first run, including the skier kinematics through
  the already-pinned motion graph). Alongside it the wrist layer
  (`replay::wrist`: `orientHandToGripChannel`, spin/tilt relief, the
  swing–twist `constrainWristFrame` with the 75°/150° budgets and the SkiErg
  30° keep + 0.5 shoulder-share rules, 12 unit tests re-expressing the web
  orientation suite). Enabling the equipment fixture first caught one slice-1
  defect: `hand_palm_normal_out` returned the negated construction ray rather
  than the shipped rig's measured outward normal — corrected and pinned.
- Slice 3 (landed): the runtime hand layer. `PoseSolver::pose` takes the
  per-sport grip frames (`rowplay_viewmodel::replay::grip`, mirroring the
  three avatar layers: oar/pole/hood shaft, roll reference and base in
  rig-root space, plus the rower flat-wrist window from the stroke phase)
  and replaces the clip's authored wrist orientation per frame — channel
  alignment, sport refinements, swing–twist budgets with the forearm share —
  then re-closes the hands onto their targets; the two-bone solves and the
  residual/usability gates are unchanged and hold (worst 1.6 cm row,
  3.7 cm ski at reach extremes, inside the 9 cm budget). Ghosts ride the
  same path, so their hands match the player's. The backend solves the
  install-time finger table per sport (`Replay.gripHelpers`, `gripPoses` + `gripContacts`),
  the scene applies it to the finger helper joints on the sport walk
  (player and ghost), and the gate requires `replay grip <sport>: 10/10
  digit contacts` per sport. *(2026-09-24: that held for SkiErg only because
  every sport logged the rower's table, #85. The web's closure gives the
  rower and the bike 10/10 and SkiErg 8/10, and the gate now requires each
  sport's count from the grip fixture.)* Probing the frames anatomically (shafts must
  run midline-ward) caught one sign bug the residuals could not see: the
  left scull shaft pointed outboard — the re-solve had hidden it by moving
  the elbow. Residuals cannot validate orientation; the shaft-direction
  test pins it instead.
- Slice 3 follow-up: the SkiErg elbow-seam excess now splits 50/50 into
  shoulder internal rotation like production (`distributeSkiElbowTwist`,
  forearm world bit-exact), and the wrist metrics carry the unclamped
  `requested_twist` beside the clamped value so the per-stroke check can tell a saturating
  budget from a frame bug. Measured verdict: no flips or wraps anywhere.
  The row finish→recovery swing whip first traced to the feather-window
  weights turned out to be those weights interacting with the inverted
  rower phase (below) — resolved by the phase fix, not by the wrist layer;
  what remains on it is the full-speed feather read.
- Rower phase fix: the first per-stroke capture review caught the
  rower rig stroking backwards against the equipment — Studio's phase
  calibration had been ported op-for-op while Studio itself is inverted
  against the web (seat farthest from the feet at the catch, catch grips
  behind the torso; the web source comments predict the exact symptom).
  Fixed fixture-first with a new web-generated fixture
  (`replay-row-phase-parity.json`, a run of the web's code (closed by ADR 0020)) that
  pins the web avatar's seat/sweep/dip-roll mapping per cycle — the corpus
  had no phase coverage, which is how the inversion slipped through.
  Post-fix the row wrist demand sweeps −41°…+178° continuously (previously
  all-negative and clamped most of the cycle) and the feather-window whip
  halved. Capture tooling gained close-up twins
  (`ROWPLAY_PHASE_CLOSEUPS=1`, torso-and-hands framing) because the wide
  shots cannot resolve wrist detail.
- [ ] **Per-stroke verification.** An end-to-end per-stroke variation test
  and the source map's architecture note. The wrist budgets (75°/150°,
  SkiErg 30° keep) are exact on paper and can still look broken at the
  stroke extremes: run the athlete and look at the catch and the finish on
  all three sports, and at the ghost, which runs the same path, so any
  orientation error doubles on screen. The held-phase close-ups already
  show flat wrists with no snap at either window edge; what remains is the
  full-speed read of the feather, which held frames cannot settle: run the
  app (`cargo run -p rowplay-app`), or assemble a true-frame-rate video from
  deterministic seeks, on a machine with a display. With the demand now
  crossing the budget mid-drive instead of pegging it, a stiff-looking
  wrist at the extremes would indict the 75° budget itself: widen the
  budget rather than chase the frame.
- [ ] Close the phase: the roadmap, source map and Qt Bridges notes, and a
  full validation.
- Post-audit upstream bump (reference `011e8303` → `173c6fa`, rowplay
  PRs #199/#200/#202): regenerated all three web-generated fixtures and
  adopted the two web fixes with recorded divergences (fr `emptyTrend`
  `{n}` placeholder, `distance_band` lowest-band nominal). PR #199's
  `v4HandTargets` surface closed the skierg contact-window coverage gap
  the audit had scoped — and its first consumption found the **seventh
  fixture-found defect**: the oar composition order (`qz ⊗ qy` vs the
  web's Euler-XYZ `qy ⊗ qz`), 0.181 m of grip error at the catch,
  invisible to residuals. Fixed with the pin bump in one change; the
  skierg contact/approach windows are measured (0.977 m / 0.033 m) and
  bounded, attributed to the documented `plant_basket_z` divergence's
  scoped follow-up — **promoted ahead of Phase 8** (author decision,
  Sept 2026): the rewrite is now Phase 7.5 in the queue order, the last
  known rendered defect in the shipped scene, double-confirmed by the
  plant position and the exposed hand target.

**Phase 7.5 — DONE (Sept 2026, PR #31).** The skierg pole-plant rewrite
landed: contact **0.977 m → 0.02 m** against the fixture's exposed
`v4HandTargets`, pole-tip oracle exact at the catch, recovery still
machine epsilon. The plant is fixed at catch in course space; the
carried tip is authored from the technique-phase attitude and rotated in
direction space to converge at contact (position and velocity
continuous at both boundaries). Continuity under the fixed plant needed
three companion port-side laws (the web's full `setArmBendHint`, measured-
once segments, the web's 6+4 orient/solve pass structure) — without them
the two-bone elbow branch flipped and the wrist frame oscillated. Two
web-inherited ±π atan2 wraps (tilt cyc 0.2635, spin cyc 0.7080) are
recorded, not fixed: the web snaps too, and the port's V4-style chain
amplifies the orientation snap into a ~0.11 m position jump
(`docs/parity-coverage.md` ranking 11 has the mechanism and the failed
bounded unwrap attempt). The skierg wrist's pre-clamp twist demand now
*saturates* at the 30° keep budget for the whole cycle (measured max
`|requested_twist|` = π/6 + ~1.4e-15 at step 222 — at the cap, not
inside with headroom) — the pre-rewrite "clamp engaged" assertion was
measuring the branch-flip defect, not coverage, and was converted to pin
the saturation invariant.

### Phase 8 — Live mode

**Status: in progress.** View-model cadence (`rowplay_viewmodel::live`),
platform page-1 poll (`rowplay_platform::live::poll_recent`), preferences
(`live_mode_enabled` / `live_interval_sec` / `live_sound_enabled`), the
`Live` QML singleton (`rowplay-app` backend, Sync-shaped worker + mpsc +
`QmlMethodInvoker`), and `LiveModePanel.qml` in Settings have landed. Qt
runtime / smoke verification is still owed on a machine with Qt 6.11.
**The phase waits for the owner's erg:** live mode polls the Concept2
Logbook for the owner's own fresh uploads, so its verification against real
data, and the decision below, wait until there is one to upload from.
Nothing more lands here until then.

Live mode is logbook polling, not hardware: rowplay reads the Concept2 Logbook
after upload and never connects to a PM5 (web README, repeated in its
limitations; Studio's `Connectivity/` is a mock-only boundary whose spec
excludes real Bluetooth, FTMS and PM protocols). No new subsystem — a timer
runs the Phase 3 pieces (Concept2 client, cache) against a short window: the
newest results page only, never the full history. It must **not** set or clear
`fully_synced` (that checkpoint means a full history walk). The poll is
`Concept2Client::list_results(1, 25)` (web `listRecentWorkouts`) and dedupes
by result **id**. The Concept2 list API has no documented ETag / conditional
GET surface, so polls are unconditional.

- Interval presets 30 / 60 / 120 / 300 s, default **60** (web `LIVE_INTERVALS`),
  minimum 30 per Concept2 rate guidance. Failed polls back off
  30 s → 60 s → 120 s → 300 s cap and retry automatically; three consecutive
  failures raise `liveMode.warning`. 401 stops live mode (`liveMode.reauth`);
  429 surfaces `liveMode.rateLimit` and honours `Retry-After` when present.
- The panel mirrors the web `LiveModePanel`: enable toggle, last-poll time
  (formatted in Rust), polling indicator, manual refresh, warning line.
- When a fresh result lands, `libraryRefreshRequested` reloads the library.
- Demo mode: HTTP is skipped for now (empty poll success) so the cadence/UI
  path stays exercisable; the web's `generateMockWorkout` (random 30 s–3 min
  delay + injected RNG) is deferred.

**Decision memo — visibility-aware polling (post-landing parity check).**
The web's live mode at the pinned commit (`173c6fa`) keys its cadence on tab
visibility: `effectiveIntervalSec` floors at 5 minutes while hidden, the
poller re-polls immediately (`scheduleNext(0)`) when the tab becomes
visible, and aborts the in-flight request when it hides. The port has
`effective_interval_sec` and a `tab_visible` field, but nothing ever sets
them from the window — polls run at the configured interval whether the
window is focused, visible or minimised, which is more aggressive than the
web whenever nobody is looking. Three options:

1. **Match the web.** Drive `tab_visible` from the window state and add
   focus/visibility reactions. The plumbing exists on the QML side
   (`ApplicationWindow` already exposes `active` and `visibility`; a
   `#[qslot]` like the existing `Live.tick()` would carry the change into
   the session — one new slot, no new bridge) and the view-model already
   applies the hidden floor and reschedules from it. Work: a window-state
   watcher in `Main.qml`, one slot on the `Live` backend, and a
   "reschedule now on becoming visible" path; plus tests that drive both
   transitions through `LiveSession`. Cost is small and contained to
   `rowplay-app` + `rowplay-viewmodel`.
2. **Reduce to refresh-on-focus.** Drop the interval timer entirely and
   poll once when the window gains focus. This deletes the 1-second
   cadence `Timer` in `Main.qml`, `LiveSession::on_tick`'s due-poll
   scheduling, `success_delay_ms`/`failure_delay_ms`'s interval math and
   the interval preference surface from PR #33 — the panel keeps only the
   enable toggle and a manual refresh. Cost: the backoff ladder and
   `Retry-After` handling lose their automatic retry (nothing retries
   while unfocused), and the interval UI the PR just built is deleted.
3. **Close PR #33** and record the divergence in `docs/source-map.md`.
   Cost: live mode does not exist on desktop; the parity gap moves from
   "diverges unattended" to "absent", which is an honest place to stand
   but removes the polling groundwork (page-1 poll, id dedupe, the
   `fully_synced` guard) that any future option 1 or 2 would rebuild.

Options 1 and 2 **largely converge**: the web's design is already mostly
focus-driven — an immediate poll when you look at it, and a 5-minute floor
when you don't — so matching canonical (option 1) already delivers most of
what dropping the timer (option 2) would deliver. Also note plainly: the
web ships live mode **off by default**, so no fixture covers it, no replay
maths depends on it, and it is the weakest kind of parity obligation.
Shenghao decides.

Related dead surface (recorded so green tests are not misread as shipped
behaviour): `effective_interval_sec` is only ever reached with
`tab_visible` pinned `true` (above); `failure_delay_ms` has no production
caller — `LiveSession::on_poll_err` inlines the same
`success_delay_ms + backoff` math, so the *behaviour* ships but the
wrapper does not; and `staleness_threshold_ms` has no production caller at
all — the app ships no staleness indicator. All three carry unit tests
pinning behaviour the app does not yet exercise; wiring or removing them
belongs to whichever option above is chosen.

What that dead surface means for the decision (post-review, 2026-09-20):
as shipped, this PR delivers a fixed-interval poller with an enable
toggle and a manual refresh — of the web feature's parts, visibility
awareness, the staleness indicator and (as a named function) the failure
delay are already absent. That strengthens option 2 rather than weakening
it: reducing to refresh-on-focus would delete a timer whose
interval-aware companions are partly dead already, so the trade is
smaller than the original memo implied. It is not a recommendation —
option 1's plumbing still exists and is still small — just the fact that
the "deletes working behaviour" cost of option 2 is overstated above.

### Phase 9 — Packaging

Status: delivered in the Phase 9 PR (ADR 0012), ahead of the remaining parity-audit
rankings by the handover's priority call: a public port with a rigorous
audit and no installer ships nothing.

**Distribution policy (ADR 0014): Linux, macOS and Windows.**
- all three platforms are distributed;
- macOS is checked on a Mac by a person;
- Windows ships verified by CI (#81). Beyond CI there was one manual
  build, install and launch check on Windows 11 (2026-12-03, #83),
  covering the subsystem and launch only; the UI was not reviewed;
- signing and notarisation are open decisions for the author.

- One script per platform under `tools/package/` — `macos.sh`
  (`rowplay-qt.app` + `.dmg` via `macdeployqt`), `windows.ps1` (Inno Setup
  installer + portable zip via `windeployqt`), `linux.sh` (AppImage via
  pinned, SHA-256-verified `linuxdeploy` + Qt plugin, X11 and Wayland) —
  and one workflow, `release.yml`, that runs all three on pull requests
  touching a packaging input, on dispatch, and on `v*` tags, where it drafts
  a GitHub release. The release job still attaches the Linux AppImage and
  `SHA256SUMS` only, and doesn't check that the tagged commit passed CI.
  Attaching the macOS and Windows packages and gating the draft on the
  tagged commit's `CI` run, as ADR 0014 decides, are a workflow change
  awaiting the author's approval. Until then, releases are tagged only on
  commits whose `CI` run passed.
- Every package is launch-checked on its own runner: the deployed binary
  starts from a clean environment (no `PATH`, `DYLD_*`, `LD_LIBRARY_PATH`,
  `QT_*`), renders 30 frames under the new release-safe
  `ROWPLAY_EXIT_AFTER_FRAMES` probe and exits 0, or the build fails
  (`cargo xtask launch-check`; proven to bite on two broken bundles).
- macOS binaries now carry their own `LC_RPATH`s from `build.rs`
  (qt-bridges-notes #10 resolved on our side); the `DYLD_FALLBACK_FRAMEWORK_PATH`
  workaround is gone from CI and the README.
- The icon is the web app's own, vendored with provenance and pinned;
  `.icns` / `.ico` are generated and pinned too.
- A log file for packaged builds (issue #172, after Phase 9): the
  privacy-safe logger also writes `rowplay-qt.log` in the platform's log
  folder, rolled over at 1 MiB and kept to five files (README, "Log file";
  source map, divergences, "Log file"). About opens the folder, and Settings
  says beside the token when the OS keychain is unavailable. Still open:
  Qt's and QML's own messages, which need a message handler the bridge does
  not offer (bridge notes, entry 25; #172 stays open until they reach the
  file, tracked in #193), and on Windows a console for a
  terminal start (`AttachConsole`, out of scope in #172: it needs `unsafe`
  and an ADR).
- Recorded gaps: the gate's pixel assertions run on the Linux leg
  only. The Linux-only policy had closed the macOS and Windows gaps as
  won't-do. Under ADR 0014 they read:
  - **macOS rendering:** verified natively on 2026-09-24 (#66).
  - **Windows rendering:** CI builds and tests it, with no person to look
    at the UI (#81). Beyond CI there was one manual build, install and
    launch check on Windows 11 (2026-12-03, #83), covering the subsystem
    and launch only.
    - The release binary (no debug assertions) is now a GUI-subsystem
      program. It opens no console from Explorer or the Start menu.
    - The build, the app crate's tests, `windows.ps1` and its launch check
      passed there.
    - The UI was not reviewed.
  - **Code signing and notarisation:** open decisions for the author (ADR
    0014 lists what each needs).
  - **The macOS `grabToImage` "black viewport"** (bridge note #17): it was
    the gate test's `offscreen` default. In a real window the same host
    captures the replay.

  Still open: Flatpak (deferred, ADR 0012), pruning the 215 MB macOS
  bundle's `QtQuick` QML tree, and macOS x86_64 / Linux aarch64 (qtbridge's
  support statement, note #8).

## UI follow-ups

Recorded 2026-09-20 from the author's first packaged-artifact inspection and
the review's keyboard walk; the author has said the UI work comes later. **No
code changes here — these are banked so they are not rediscovered.**

1. A workout with no per-stroke data loses its entire detail pane — no title,
   no date, no summary tiles, no charts — even though total time, distance and
   pace are workout-level facts that do not depend on strokes. The empty state
   should replace only the stroke-dependent charts.
2. The empty state's subtext, "No per-stroke sample at this time", suggests
   the condition is a current *time index* rather than the workout lacking
   data. Checked in source (ten-minute check): the state is gated on
   `!Detail.hasStrokes` (`qml/RowPlay/StrokeAnalysisPanel.qml`), a
   workout-level fact — the "at this time" wording is the web locale string's
   phrasing (`inspector.noStrokeData`), not a time-index mechanism. It is
   nonetheless the first thing seen on first launch, because nothing is
   selected yet and an empty `Detail` has no strokes.
3. Replay disables itself silently when a workout has no stroke data
   (`enabled: Detail.hasStrokeData && !Sync.isRunning`,
   `qml/RowPlay/DetailScreen.qml`): it greys out, drops out of tab order, and
   explains nothing. Same fact from the keyboard-walk side: no reachable
   Replay, no reason given.

**Outcome (2026-09-23, the UI stack's `ui/01-fixes`).** Items 1 and 2 had
one cause: the demo library selects its default workout while the
`Library` singleton is constructed, before `Main.qml` connects
`selectionChanged`, so `Detail` was never told and the first launch showed
an empty detail pane (see #55; a genuinely stroke-less workout keeps its
header and metric strip). The "at this time" subtext stays the web string.
Item 3 needed a string the web does not have (#64); since 2026-12 the
detail shows "Replay needs per-stroke data" under the disabled button, as
its accessible description too, from the desktop supplement's
`replay.noStrokeDataHint`. The same pass
found and filed the shell's other standing defects, each with its own
issue: the stroke pace axis printed negated seconds (see #48) over crowded
ticks (#49), wide Y labels overflowed Qt Graphs' fixed 40 px column (#50),
the trend chart's date list was never filled (#51), split boundaries never
drew (#52), the PB cards never showed (#53), tabular figures were never
applied (#54), the dashboard tiles orphaned a tile (#56), scrolled content
stopped short of the pane (#57), the stroke section repeated the splits
heading (#58), the splits table numbered from 0 (#59), the gate's
`detail.png` was the settings screen (#60) and its grabs stored
translucent pixels (#61).

Recorded same day from the author's inspection of the packaged AppImage
(all three sports' replays opened, his report): not everything is ported
(he did not note what was missing at the time); loading feels slow; the
animation feels jerky at times. The jerkiness is not filed as polish —
two candidate causes, separated by a render-cadence measurement
(60 fps, 41 spm, rendered hand position, all three sports, 2026-09-20):

- **The issue #40 wrap discontinuities are user-visible on SkiErg —
  FIXED 2026-09-21.** The frame-to-frame hand snaps this bullet filed
  (0.19 m at cyc ≈ 0.26, 0.13 m at cyc ≈ 0.70) are gone: with the arm
  chain closing on the sport's grip channel by the web's own
  origin-aim law, those windows now measure 0.21 and **0.04** m/frame,
  against the web's own 0.28 and 0.04 at the same cadence. The dense
  guard's carve-out windows are deleted and replaced by a per-step
  comparison against a recorded oracle. The device profiles below (frame
  pacing, and the press ramp's legitimate 0.26 m/frame) are unchanged and
  still the co-cause of the reported jerkiness. The *rendered hand* no
  longer snaps; a ~11x-smaller residue still reached the elbow at the
  snap (issues #44, #43) until issue #44's posed-shoulder closure
  (2026-12-02), which renders the web's hand, elbow and contact at every
  step of the guard sweep, both snaps included.
- **Large per-frame motion also exists legitimately**, and is bigger
  than the snaps: the SkiErg press ramp peaks at 0.23 m/frame at 60 fps
  (sustained over ~8 frames — fast, not snapped), and the rower drive
  reaches 0.11 m/frame. Bike hands are static (0.0001 m/frame), so any
  bike jerkiness can only be frame pacing or camera.
- **Frame pacing remains a co-cause for every sport**: the re-measured
  High/Ultra medians (15.1/18.7 ms) sit below 60 Hz, so frames drop and
  double the apparent per-frame motion. The measurement cannot attribute
  the author's perception between the snaps (SkiErg-only) and pacing
  (all sports); both are real.
- **A periodic GUI-thread stall: FIXED 2026-09-24.** The governor's
  diagnostics string refreshed on every 15th rendered frame through the
  scene-wide `replayChanged` signal, whose QML handler re-ran the whole scene
  rule walk. Nothing displays that string (the 5c diagnostics strip was
  never built), so the walk was the refresh's only effect. The walk re-read
  the `Replay.meshRoles` JSON map for every node (qt-bridges-notes #18), so
  each refresh cost ~115 ms of GUI thread in a debug build. Measured on a
  4-core Linux VM (Xvfb + llvmpipe, rower 5000 m demo at a pinned Low tier,
  10 s windows, median of 3 runs):
  - playback before: 12 inter-frame gaps over 120 ms (12–14), p95 136 ms,
    18.9 fps;
  - playback after: none over 80 ms, p95 53 ms, 22.4 fps;
  - paused before: the scene redrew itself at 66 frames/s for 161 % CPU;
  - paused after: 0 frames, 0.7 % CPU.
  - on macOS (Apple M5, cocoa on Metal, 120 Hz display, debug build, 10 × 1 s
    with `top`), paused went from 44 % to 11 % CPU. The remaining 11 % was
    120 frames/s from the replay's tick animation, which ran while paused
    (#93, fixed below).

  Two side effects went with it. A paused replay does not feed the
  governor, so an idle scene cannot be stepped down any more (it could
  before, and did at 32 s on llvmpipe). That held under llvmpipe only until
  #93's fix: on macOS the paused scene kept rendering and feeding the
  governor. The gate's hold had relied on that
  redraw loop for its frames (qt-bridges-notes, the `grabToImage` entry):
  without it every settle ran out its tick bound and the walk took
  947.7 s; with the hold requesting its own frames it takes 327.8 s
  (310.5 s before; one run each). App startup also sheds the hidden
  replay scene's two walks: launch → first frame → exit went 1527 →
  1228 ms (median of 5, debug). The 5c/6b stall band (42–55 per 720
  frames) matches the old cadence (720 / 15 = 48): re-measure it on the
  UHD 630 before attributing what remains to the ghost geometry.
- **A paused replay rendered at the display rate on macOS: FIXED
  2026-09-25 (#93).** The replay's tick `FrameAnimation` ran whenever a
  workout was loaded, and on cocoa with Metal a running `FrameAnimation`
  keeps the window rendering at the display rate. Closing the replay
  neither paused nor unloaded it, so after the first replay every screen
  kept rendering too. The animation now runs only while the route is shown
  and playing, plus a six-frame settle after a change made while paused;
  each settle frame asks the View3D for a render (qt-bridges-notes, the
  `grabToImage` entry). Leaving the route pauses the replay, which reloads
  from the start anyway. Measured on an Apple M5 (macOS 27, 120 Hz display,
  debug build, rower 1001, 10 s windows; CPU from the process's CPU time
  under `top`, frames from `frameSwapped`):
  - paused: 120 frames/s and 12.1–14.4 % CPU before (n = 3), 0 frames and
    0.2–1.1 % after (n = 3);
  - the detail screen after closing the replay: 120 frames/s and
    18.6–19.0 % before (n = 2), 0–1 frames and 0.1–1.1 % after (n = 3);
  - a seek while paused: 7 frames (the change and the settle), then none;
  - playback: 118.9–120.0 frames/s, p95 inter-frame gap 9 ms and no gap
    over 80 ms, before (n = 3) and after (n = 6). The longest single gap was
    15–26 ms before and 14–55 ms after; the two over 26 ms (35 and 55 ms)
    did not recur in the three runs that logged where each gap fell, whose
    longest were 14–25 ms (the 25 ms one at the third frame after play).

  The fix also made three paused-state changes push their own frame, as a
  seek does: a ghost loaded or dismissed, and a new viewport aspect. The
  last one mends the first replay entry, which drew the frame computed
  while the scene still had the sidebar's width (879 px, the narrow
  framing) and never re-applied it after the scene widened: on macOS that
  first view showed the hull filling the screen until the first seek or
  play. Why a frame applied before that first resize draws wrong was not
  isolated. Playback that reaches the end now tells the transport, which
  kept showing pause. A paused scene does not feed the governor on any
  platform. The Codex review found two paused framing gaps, both fixed
  with a test each. A ghost loaded while paused was framed without the
  ghost: the camera read the ghost's position before the pipeline wrote
  it, so the load ran two passes (one since #97, whose camera places the
  ghost itself). A small aspect change stayed under the camera's 3 m snap
  distance and left a ghost pair too close, so a paused resize now places
  the camera afresh.
- **The ghost never moved: FIXED 2026-09-25 (#97).** The ghost's
  `ReplayState` was built at load and never played, so the ghost stayed on
  its start line and the race gap counted the player's whole distance
  (after 10 s of rower 1001 against 1002 the ghost read 9.6 m where its
  strokes say 48.4 m). Each pipeline pass now seeks it to the player's
  absolute stroke time, as the web samples it (`sampleAt(ghostStrokes,
  f.t)`); Studio's elapsed-time sampling, from the ghost's own first
  stroke, reads 49.7 m there, because the pair's first strokes differ.
  The chase camera places the ghost at that same instant rather than
  reading the previous pass's position, which a paused seek left stale.
  The verdict waits for the finish (the web's `raceFinished`); it had
  shown whenever playback was paused, on the start line too
  ("win|49.5|214" at 0:00). The native gate
  (Apple M5, light) shows the change where a ghost is loaded and nowhere
  else: `replay-ghost` loses the start-line verdict, the phase shots'
  close-ups their mid-race verdict, and the twelve chase-view phase shots
  now frame the pair at its real gap (the rower 96–97 m ahead, the skier
  9 m behind, the bike's shorter rival finished and holding its last
  stroke) instead of around a ghost on its start line; Studio's
  elapsed-time sampling had read 95 m and 12 m there.
- **A rival of another sport: FIXED 2026-12-08 (#218).** The gate walk
  raced the SkiErg and BikeErg workouts against RowErg demo pieces, and the
  ghost kept its own sport, so the rival was posed as a seated rower with
  the live sport's equipment. A race now has one sport, the loaded
  workout's, and the rule has one owner: the view-model's `race::Race`
  holds the sport, the player and the rival, takes a rival only from a
  workout of that sport, and drops it when a workout of another sport
  loads. `ReplayBackend` hands it workouts and shows what it reports. The
  web likewise compares like with like (`comparabilityGuard`).
  The grey translucent shape around that rival was a second fault, which a
  same-sport rival showed too: only the live athlete's pole parts were
  ever scaled, so the ghost's drew at their meshes' full size.

Open question, connection not chased: the review's AT-SPI drive saw the
app **re-create its X window** on the Replay press and paint only after
a long delay, and the author reports slow loading — possibly one
phenomenon (the 3D scene rebuilt from scratch on entry). Worth one
look when the UI work starts. Tracked in #67 with the UI pass's own
observation (more than 12 s from the Replay press to the first frame under
Xvfb + llvmpipe); measured below.

**Replay entry has a budget (2026-09-24, issue #67).** The runtime-error
gate times its step 52 (`Library.requestReplay`, the rower) to the first
presented frame after it, prints the result with the walk's phase
durations, and warns in CI (a `::warning`, never a failure) above
**30 s under llvmpipe**. Measured on a 4-core Linux VM, Xvfb + llvmpipe,
one run per row:

| Case | Entry |
| --- | --- |
| First entry, debug, warm shader caches | 13.7 s |
| First entry, release (test hooks kept) | 13.4 s |
| First entry, debug, empty shader caches (every CI run) | 15.6 s |
| Sport switch, debug / release | 13.3–13.9 s / 12.2–13.0 s |

About 12 s of each is Quick 3D prefiltering the procedural sky into the
light probe's environment map, on the CPU rasteriser: the first frame's
swap takes 11955 ms with every llvmpipe thread in JIT-compiled shader code.
With the probe disabled (an experiment, not a change) first entry takes
1.9 s. Every sport switch rebuilds the sky and bakes again. Pre-baking the
probes would remove it and is ADR 0004 territory; the budget only makes a
regression visible. On a GPU the bake is a GPU job, so the llvmpipe
number says nothing about hardware. The hardware budget is still to be set
from a measurement on the author's machines: run the same gate with a real
window (`QT_QPA_PLATFORM=cocoa` on macOS, `wayland` on Linux, as in the
test commands in CONTRIBUTING.md) and `-- --nocapture`, and read its
"replay entry" line.

**Replay entry measured per sport (2026-12-02, issue #67).**
`ROWPLAY_REPLAY_TRACE=1` stamps the path from the Replay press to the
route's first presented frames on one clock (`backend::trace`): the press,
the route switch, the load, the scene's setup, material validation, rule
and venue walks, the sky rebuild, the first eight frames with the View3D's
own timings, and any window or scene-graph re-creation.
The measurement runs the `entry` gate profile: each run is a fresh
process that opens one sport's demo workout twice. A cold run has every Qt
shader and pipeline cache empty (Mesa's too, on Linux); a warm run follows
one priming walk. Three runs per row, medians, a debug build, the same
4-core VM (Xvfb + llvmpipe, Mesa 25.2.8, LLVM 20.1.2, threaded render
loop):

| Cache | Sport | First entry | GUI thread | First frame: render / swap | Same route again |
| --- | --- | --- | --- | --- | --- |
| cold | row | 3.59 s | 7 ms | 866 / 2584 ms | 0.19 s |
| cold | ski | 17.87 s | 394 ms | 936 / 16508 ms | 0.13 s |
| cold | bike | 17.78 s | 407 ms | 964 / 16397 ms | 0.13 s |
| warm | row | 0.30 s | 8 ms | 82 / 180 ms | 0.19 s |
| warm | ski | 14.79 s | 396 ms | 113 / 14229 ms | 0.14 s |
| warm | bike | 14.83 s | 412 ms | 126 / 14266 ms | 0.13 s |

What the trace shows:

- **The GUI thread's share is small.** The press, the route switch, the
  load, both rule walks (2 ms each) and the venue walk (8 ms) take 7–10 ms
  together. For ski and bike, `ProceduralSkyTextureData` adds about 370 ms,
  generating its sky texture synchronously on the GUI thread.
- **The first frame is the entry.** Its render phase holds Quick 3D's
  shader generation (525–789 ms cold, none warm) and pipeline creation
  (290–368 ms cold, 45–57 ms warm). Its swap holds the work llvmpipe
  defers to the flush:
  - compiling the GL programs, 2.3–2.4 s cold, which the warm Mesa and Qt
    caches remove;
  - for ski and bike, prefiltering the procedural sky into the light probe,
    about 14 s. It runs on every sport change, and no cache keeps it.

  The rower has used a baked KTX probe since ADR 0016, so it has no
  prefilter. Its first entry with warm caches took 13.7 s on 2026-09-24
  and takes 0.30 s now.
- **No window re-creation.** The trace logs no window or scene-graph event
  after start-up, and `xev` on the root window saw no create, destroy, map
  or unmap around the presses. The AT-SPI observation above did not
  reproduce under xcb.
- **Experiments, not changes.** With ski and bike on the rower's baked
  probe, their first entries took 3.46 s and 3.43 s cold, and 0.37 s and
  0.39 s warm. One of the warm ski runs took 1.96 s, because it
  regenerated 520 ms of shaders; the cause is unexplained. The procedural
  sky at its lowest texture quality (512 instead of 1024) cut the GUI
  thread's share to 164–206 ms but left the prefilter at 13.8 s (14.08 s
  and 14.30 s warm), so the prefilter's cost does not follow the sky
  texture's size.

Hardware is not measured yet. Run the `entry` gate profile with
`ROWPLAY_REPLAY_TRACE=1` on Windows D3D11
and on Linux iris. The remedy, baking the
SkiErg and BikeErg skies, follows.

**The SkiErg and BikeErg skies baked (2026-12-02, issue #67).** Measured
with the replay-entry trace (`ROWPLAY_REPLAY_TRACE=1`, PR #179), about 14 s
of every SkiErg or BikeErg entry under llvmpipe was Quick 3D prefiltering
the procedural sky into the light probe on the first frame. That came back
on every sport change, and no cache kept it. The rower has had a baked probe
since ADR 0016. Those two sports' skies are baked now too, unchanged (ADR
0016, amended).
`tools/blender/sport_skies.py` computes Qt's procedural sky from the same
palette inputs, and balsam prefilters it as it does the rower's
(`cargo xtask blender sport-skies`). The scene loads one of six committed probes,
and the run-time `ProceduralSkyTextureData` is gone.

Measured with that PR's replay-entry harness on
the same 4-core VM (Xvfb +
llvmpipe, debug build). The table gives the press to the first presented
frame, with medians of three runs:

| Cache | Sport | Before | After | First frame's swap, before → after |
| --- | --- | --- | --- | --- |
| cold | row | 3.71 s | 3.60 s | 2576 → 2526 ms |
| cold | ski | 17.43 s | 3.38 s | 16070 → 2454 ms |
| cold | bike | 16.89 s | 3.24 s | 15590 → 2369 ms |
| warm | row | 0.30 s | 0.30 s | 180 → 181 ms |
| warm | ski | 14.18 s | 0.33 s | 13641 → 173 ms |
| warm | bike | 13.93 s | 0.35 s | 13385 → 170 ms |

- **SkiErg and BikeErg now enter as fast as the rower.** Generating the
  procedural texture on the GUI thread is gone too (370–396 ms before,
  36–64 ms after).
- **What a cold entry still holds** is shader generation (0.6–0.7 s) and GL
  program compilation in the swap (about 2.4 s). Warm caches remove both.
- **An unexplained outlier, in both sets:** the first warm SkiErg run after
  the priming walk generated 410–419 ms of shaders that the other two did
  not. The median leaves it out.
- **The look is unchanged except at the horizon.** Away from it, the
  SkiErg and BikeErg captures agree within delta 3 in both schemes. The
  horizon line is softer: up to delta 10 (light bike), 17 (dark bike) and
  51 (dark ski, where the dark sky meets the snow), over 10–23 rows. The
  baked probes have the rower's 128 px faces, where the run-time prefilter
  made 512 px ones.

The captures, sheets and timing outputs are on the
[`claude/baked-sport-skies-evidence`](https://github.com/shenghaoc/rowplay-qt/tree/claude/baked-sport-skies-evidence)
branch. Hardware is still unmeasured: Windows D3D11 and Linux iris.

## UI design system (ADR 0013)

One visual design system of our own, the same on Linux, macOS and Windows,
plus a thin platform-behaviour layer, delivered as a
stack of seven PRs, each green on its own:

1. `ui/01-fixes`: the pre-existing defects above, one issue each.
2. `ui/02-foundation`: the Basic style; the tokens (neutral ramps that pass
   WCAG AA, every length and font a ratio of the system font, the system
   accent with a brand-blue fallback, a high-contrast variant); the shared
   controls and themed popups. Screens keep their stock controls,
   coloured by the palette, until their own PR.
   - Delivered in #69 and validated there: the full suite under CI's Linux
     recipe, the controls rendered light, dark and high contrast at 100 %,
     125 % and 150 % text, and the app's captures before and after.
3. `ui/03-shell`: sidebar, toolbar, the platform layer (shortcuts, menus,
   sidebar toggle) and the empty state.
   - Delivered in #70 and validated there: the full suite, the captures
     before and after, the platform layer driven with xdotool, and the
     AppImage's launch check.
   - Codex review of #70: a keyboard press hid the next hover's tooltip,
     settings opened over the replay left it presented, and very large text
     could squeeze the sport filter to 0 px. Each is fixed in its layer
     (the filter's floor is a 2/7 control property).
   - Second-reviewer pass: half-pixel centring, the sort direction for
     screen readers and the list's focus cue off screen, each fixed.
4. `ui/04-dashboard-detail`: tiles, charts, metric grid and splits table.
   - Delivered in #71 and validated there: the full suite and the captures
     before and after, scrolled views included.
   - Second-reviewer pass: Replay's clipped focus ring and scroll-bar
     overlap, and the splits card's jump on hovering its scroll bar, each
     fixed.
5. `ui/05-settings`: the grouped settings page.
   - Delivered in #72 and validated there: the full suite, the captures
     before and after, and the whole-row and direct switch clicks driven
     with xdotool.
6. `ui/06-replay`: the floating HUD with auto-hide, and the sidebar hidden
   during the replay.
   - Delivered in #73 and validated there: the full suite, the captures
     before and after, and the auto-hide cycle and the sidebar's return
     driven with xdotool in both schemes.
   - Second-reviewer pass: the scrubber's half-pixel centring, and Space on
     the focused Close button (fixed in 2/7's `ToolbarButton`).
7. `ui/07-docs`: the README screenshots and the final documentation pass.

**Outcome (2026-09-23, the stack as opened).** PRs #68–#74, in that order;
each builds and passes the full suite on its own, and each carries before /
after captures in both schemes.

- **Delivered.** The Basic style drawn from our own tokens: neutral ramps,
  the PM5 metric colours kept, and every figure measured by the QML runtime
  and truncated (text ≥ 4.78:1, metric colours ≥ 4.53:1 on the grouped
  surface). Lengths and type follow the system font, verified at 125 % and
  150 %. The system accent is used where the platform has one, with a
  high-contrast variant. The shared controls replace every stock one with a
  look of its own. The shell has a full-height sidebar, an icon-only
  toolbar, StandardKey shortcuts, the native macOS menu bar (a toolbar menu
  on Windows and Linux) and an About dialog built from existing strings.
  The dashboard and detail sit in balanced card grids in sentence case, and
  settings is a grouped page. The replay's controls float over the scene
  and hide while it plays, with the sidebar hidden.
- **Found on the way.**
  - The PM5 duration colour measured 4.496:1 on the first light grouped
    surface, printed as 4.50 (2/7 moved the surface one step).
  - Qt Quick sends a synthetic hover after every animated frame, which kept
    the first auto-hide build from ever hiding the HUD.
  - `Timer.restart()` overrides a `running` binding, which let the HUD
    hide while paused or idle (found in review, confirmed by driving it).
  - Large text in a narrow window broke layouts that the default size
    never showed, found at 150 % text in the 1000 px minimum window. The
    toolbar filter ran under its neighbours, the splits table elided
    values, settings rows covered their labels, and the sync buttons ran
    out of their group. Each is fixed in its own layer: the segmented
    control's compact form and the stacking row in 2/7, the toolbar in
    3/7, the table in 4/7 and the settings page in 5/7.
  - `FontMetrics.advanceWidth()` registers no binding dependency, so a
    measure taken before its font landed kept the default font. A
    default-size capture comparison caught it in 5/7's settings (the
    quality control drew 308 px wide instead of 292), and the fix also
    moved 4/7's dashboard pace chart 19 px left: its label reserve had
    been measured at 12 px while the labels draw at 9. Every such binding
    now reads its metrics' font (2/7, and the table in 4/7), so the widths
    also follow a live change of the system font.
  - Qt Quick Layouts round each item's width up to a whole pixel, so the
    splits table's fractional column shares clipped its last column
    wherever the table fits, the default size included; the columns are
    whole pixels now (4/7). A `Flow` does not snap at all, which put a
    sync button off the pixel grid (5/7 uses a grid).
  - The Codex reviews of #68 and #70 (2026-09-24, after the stack was
    opened) raised five findings, all confirmed, the code ones reproduced
    before their fixes:
    - the PB time's inline font still named `Font.TabularNumbers`, and
      the Phase 4 design still prescribed it (1/7);
    - a keyboard press hid the next hover's tooltip (3/7);
    - settings opened over the replay left it presented. 6/7 had fixed
      its own paths only; the fix moved down to 3/7;
    - very large text could squeeze the toolbar's sport filter to 0 px,
      where the segmented control shows nothing (3/7). Its floor
      (`compactWidth`, 2/7) showed that `ComboBox.WidestText` measures
      only a `TextInput`, so the compact form had been sized by its
      background alone.

  - A second-reviewer pass (2026-09-24) found ten more defects, each
    reproduced before its fix, in the layer that owns it:
    - 2/7: a checkable toolbar button lost its toggle role; a window
      shortcut took Space from a focused button; the pop-up list indented
      its current row; scroll bars vanished into Basic's track under the OS
      contrast preference; the progress segment froze off-centre under
      reduce motion;
    - 3/7: the sort direction was invisible to screen readers; the focused
      list showed nothing with its selection off screen;
    - 4/7: Replay's ring was clipped and its edge under the scroll bar; the
      splits card jumped when its scroll bar was hovered;
    - 2/7, 3/7 and 6/7: centred parts sat on half pixels.

    It also filed what lies outside the stack (#76–#80). The macOS menu's
    role titles turned out to be Qt's English "Preferences…" (#80).
    Since 2026-12-02 (#80) the application menu speaks the UI
    language: each `qml_<lang>.qm` depends on Qt's embedded
    `qtbase_<lang>.qm` and carries the platform's Settings title, which
    wins over Qt's "Preferences…". A live switch retitles Settings at once
    and Qt's own items when the window next gains focus, as read on macOS
    26.7.2 (ADR 0013).

  The Qt findings are in `docs/qt-bridges-notes.md`.
- **Verified where.**
  - **Linux**, locally, when the stack was opened: Xvfb + Mesa llvmpipe,
    light, dark and high contrast, 125 % and 150 % text in the minimum
    window with the longest labels (Spanish), driven with xdotool, with
    pixel statistics read before any visual reading. Since then CI only.
  - **macOS**, natively on 2026-09-24 (Apple M5, macOS 27, Qt 6.11.2; #66):
    - the gate walk in a real window, light, dark, forced high contrast
      and Spanish, the 3D replay included;
    - the chords, accent, contrast preference, dialog order and system font
      read from Qt;
    - the package built and launch-checked with `tools/package/macos.sh`.

    #66 lists what still needs a person there: pointer and keyboard
    driving, the OS accent and contrast switches, and VoiceOver.
  - **Windows** ran the gate walk offscreen in CI; nobody has looked at it
    (#81).
- **Open.** Replay entry was slow (#67): SkiErg and BikeErg spent about
  14 s prefiltering their procedural skies, and those are baked now (UI
  follow-ups, "The SkiErg and BikeErg skies baked"). The replay's
  disabled state says why since 2026-12 (#64, `replay.noStrokeDataHint`). Of
  the labels that inherit web wording (#65), the demo-mode switch and the
  replay's back button take desktop supplement ids since 2026-12
  (`settings.demoMode`, `common.back`); the token note's browser-cookie
  wording remains.

### Round 2 — Windows, KDE and HarmonyOS guidance

Rules the Apple and GNOME guidelines did not cover, from Microsoft's
Windows and Fluent guidance (WinUI as reference), the KDE HIG and
HarmonyOS's width breakpoints, each checked against the code first. A
stack of five PRs merged bottom-up:

1. `ui/focus-ring-high-contrast`: the focus ring is two-tone like Windows'
   focus visual (a 1 px band in the window colour right outside the
   control, a 2 px band in the accent outside that), through the one
   `FocusRing`. Under the OS contrast preference every colour role comes
   from the system palette's pairs, as Windows' contrast themes require,
   instead of our strengthened ramps; metric colours stay only where they
   reach 4.5:1, and surfaces that turn the same colour get 2 px outlines.
   - Checked natively on macOS (Apple M5): twelve real controls given Tab
     focus by a scratch probe, in light, dark and forced high contrast in
     both; the ring's pixel runs read the two bands. macOS's palette has
     alpha text roles and a selection highlight at 1.64:1 on the window,
     so the prominent button and an on switch keep their outline there.
   - Not measured: macOS under "Increase contrast" (a system setting, for
     the owner; #66) and Windows' contrast themes (#81).
2. `ui/min-text-cjk`: a text floor under the whole type scale, 12 px on
   Windows and Linux (Windows' minimum for body text), 11 px on macOS and
   12 px in Chinese and Japanese; a caption the floor lifts to the body's
   size keeps its place by regular weight and the secondary colour.
   - A scratch probe listed every elided or overflowing text on four
     screens in English, Chinese, Japanese and Spanish, natively and at
     12 px and KDE's 14 pt test font (18 px) on the offscreen platform.
     The floor made Chinese and Japanese sidebar rows elide their
     distance, which now moves under the date where the two do not fit.
   - Found on the way, older than the floor: the trend chart labelled
     every point, and its dates overlapped in Japanese at the default size
     and in English at 18 px. It labels every n-th point now.
3. `ui/breakpoints-min-window`: HarmonyOS's width breakpoints, scaled with
   the text: compact below 600 px, medium below 840 px, large from there.
   Large keeps the layout as it was. Below it the one sidebar moves into
   a drawer, modal over the content at medium, the list's own page under
   the toolbar at compact. A leading toolbar button named "Workouts" (an
   existing web key) opens it, as do the sidebar toggle and Find, and the
   sport filter takes its compact form. Grids, the detail's rate and
   heart-rate charts and the replay HUD's controls stack where they do
   not fit. The minimum window drops from 1000 × 680 to 480 × 480.
   - A scratch probe walked five screens at the three widths in English,
     Spanish and Japanese, light and dark, natively and at 150 % text:
     nothing elided or past the window's edge beyond the known chart
     labels. A second one pressed real keys and clicks through QtTest's
     `TestEvent`. The gate now walks medium and compact.
   - Two Qt 6.11 behaviours shaped the drawer (docs/qt-bridges-notes.md):
     every window shortcut outside a modal popup, or one that Escape
     closes, is blocked, so the compact page is neither and the toolbar
     and the shortcuts stay live there; and a non-interactive popup
     ignores Escape and the click outside, so the drawer stays
     interactive and turns edge drags off with `dragMargin: 0`.
4. `ui/shortcut-tooltips-timezone-errors`: toolbar tooltips name their
   shortcut in the platform's notation ("Reload (⌘R)"); the timezone
   picker filters as you type, in the view-model; a failed sync is
   labelled "Sync failed" with "Retry sync" in its row; a refused date
   marks its own field, with the form it takes under it; screen-reader
   names lead with what tells an item apart (a sidebar row's title, a
   split's number), and the detail header's name lost an English
   "intervals". The errors and statuses were audited path by path, and
   the application menu holds no Quit or window items (it never did).
   Access keys are assessed in #104, not implemented. (Phase 1 is
   implemented: "Access keys (ADR 0019)" below.)
5. `docs/design-system-round-2`: ADR 0013's round-2 notes (what was not
   adopted, and why: Mica and acrylic, Kirigami and qqc2-desktop-style,
   HarmonyOS Sans and the Huawei visual language), the QML style
   rules, and the documentation pass.
   - Plasma, from the sources: the accent follows the colour scheme,
     because KDE's platform theme sets `QPalette::Accent`, but no KDE
     theme reports a contrast preference, so a high-contrast Plasma
     scheme does not engage the app's high-contrast variant. Not tried on
     a Plasma desktop.
     *Corrected by ADR 0018 (measured on Fedora 44 Plasma):* the
     AppImage's Qt uses qtbase's own KDE theme, not KDE's plugin, and its
     accent is black; the app now reads the highlight there.
   - Still open: macOS under "Increase contrast" (the owner's switch),
     and Windows' contrast themes, focus ring, Snap layouts and text
     sizes (#81, where the round's checklist additions are posted).

## Native Qt styles (ADR 0015)

The owner redirected the design system on 2026-09-25: standard controls
become Qt's own, per platform, and the product's identity lives in its
content (the charts, metric colours, tiles and personal-best cards, the
splits table, the replay and its HUD). ADR 0015 supersedes ADR 0013's
control layer. A stack of pull
requests on the round-2 stack's composed top:

1. `ui/native-style-switch`: no style is forced any more, so Qt 6.11.2
   picks macOS, Windows or Fusion (confirmed in `qquickstyle.cpp`;
   FluentWinUI3 is opt-in only), and `Main.qml` sets no palette role. The
   shared controls are pinned to Basic until their area is replaced.
   `Theme`'s surfaces, text and lines now come from the system palette,
   fitted to the contrast floors, and the metric colours are fitted on
   their surfaces: the PM5 blue measured 4.1:1 on the macOS dark window's
   cards. The macOS `ScrollView` reserves room for a scroll bar that is not
   transient, so the replaced Basic scroll bars looped `contentWidth`; the
   screens use the style's own. CI gains informational Windows walks in a
   real window for the Windows style and FluentWinUI3.
   - Packaging, read from the release workflow's logs: the macOS bundle
     and the Windows package carry their native styles; the AppImage
     carried Fusion but no Qt Svg plugin and only the desktop portal's
     platform theme. The Qt Svg image plugin is added in layer 2.
2. `ui/native-shell`: the shell's controls are the style's. The toolbar's
   buttons show SF Symbols through Qt's Apple icon engine on macOS, Segoe
   glyphs through its Windows engine, and our original SVG glyphs on Linux
   (decoded by the AppImage's Qt Svg plugin); the sport filter is a
   `ComboBox`, the Windows / Linux menu a
   `Menu`, the sidebar's drawer a `Drawer` and About a `Dialog`. Qt asks
   the platform icon engine only while an icon has no source, so a first
   version with both showed our SVGs on macOS. Linux uses its SVG source
   directly because a nonempty source bypasses the freedesktop name.
3. `ui/native-sidebar`: the sidebar's fields are the style's text fields,
   the sort menu its menu, and the rows its item delegates carrying the
   workout's data, with the list's own day sections. Every workout carries
   its day's grouping label, so a second workout cannot create a blank
   section. The selection uses the style's highlight while the list has
   the keyboard and a neutral wash in the row content otherwise, without
   overriding palette roles. The date fields lose round 2's alert outline:
   the style's field has no error state, and the message under it marks
   it.
4. `ui/native-settings`: the settings page is the style's group boxes,
   switches, pop-up buttons, fields, buttons, progress bar and dialog. A
   switch carries no text of its own: the styles elide it (Spanish at the
   minimum width lost the end of the live-mode switch's), so the label
   wraps beside the switch and toggles it. The timezone picker keeps its
   filter, as a field above the pop-up of matches. The live-mode spinner
   stays ours: the macOS style's is a WebP animation, and no Qt install of
   the project carries the WebP plugin (proposed to the owner).
5. `ui/native-detail`: the detail's Replay is the style's highlighted
   button, macOS's default button (the accent only in an active window, as
   every default button there). The detail and the dashboard keep their
   margins inside their scroll views, like settings, so the style's scroll
   bar sits at the pane's edge. Neither page has another control.
6. `ui/native-replay-hud`: the HUD's play button and speed buttons are
   the style's (the toolbar's command button, and checkable tool buttons in
   an exclusive group with one tab stop). The scrubber stays the HUD's own:
   the macOS style's slider hides its track beyond the knob on the HUD's
   grey. Every HUD control answers within at least 40 px without moving
   (round 3's 2f), with no two hit areas overlapping under the macOS style
   or Fusion. The speed and chips now stack against the HUD column's
   width: Spanish at 480 px overflowed once the speed could no longer
   shrink. ADR 0015 is corrected: controls the native styles lack come
   from Basic, not Fusion (measured with Qt's own `qml` runner).
7. `ui/native-theme-cleanup`: the seventeen shared controls nothing uses
   any more are deleted, and `Theme` keeps content tokens only (27 members
   gone). Round 3's motion tokens (2e) replace the last ad hoc durations:
   three durations and M3's two curves, all instant under reduce motion.
   Two Basic imports stay by decision: the HUD's scrubber (content) and
   the live-mode spinner (until the WebP plugin ships). The QML
   rules ([design system](design-system.md#writing-qml)) say to use native Qt Quick Controls as-is.
8. `ui/native-large-layouts`: round 3's 2d. `Theme.widthClass` has M3's
   five classes, adding large (≥ 1200) and extra-large (≥ 1600). In a
   large window whose own column fits two panes, the detail opens M3's
   supporting pane (the stroke charts beside the summary and splits) and
   the dashboard its feed (the charts side by side). Tiles stop at a
   maximum width once they fit one row, the content stops at 1440 px
   centred, and running text at 640 px. Checked at 1200, 1440, 1600 and
   1920 px in English and Japanese, light and dark.
9. `docs/native-design-system`: `docs/design-system.md` (the six
   principles, platform behaviour → Qt API, per platform), ADR 0015's
   verification record, ADR 0013's round-3 notes, and the README's native
   screenshots.
   - The verification's real input (QtTest's `TestEvent`) found the HUD's
     hit areas answering `contains()` but not clicks. Qt 6.11 prunes an
     item from delivery outside its rectangle plus its handlers' margins,
     so #114 now adds a passive `HoverHandler` margin.
   - CI's Windows captures show the Windows style unreadable under the
     dark scheme, while FluentWinUI3 is not; switching is proposed in its
     own pull request.
   - Current composed #118 code verified natively on macOS: full light
     and dark gates; five width classes, en/es/ja, 100/150 % text and both
     schemes; real mouse/keyboard input; actual purple accent, Increase
     Contrast and native menu roles. The check is complete, with original system
     preferences restored. See the [verification record](native-macos-verification.md).
10. `ui/windows-fluent`: Windows gets FluentWinUI3.
    - CI's captures showed the Windows style unreadable under the dark
      scheme: its controls stay light under light text.
    - Qt reads its configuration file through a `QFileSelector`, so
      `qml/+windows/qtquickcontrols2.conf` names FluentWinUI3 for Windows
      alone, beside a base file that names no style.
    - No Rust and no packaging change. ADR 0015's decision 1 is amended.
11. #76, what our content draws on the system's colours.
    - #76 asked for text on any accent to reach 4.5:1. Under ADR 0015 that
      text is the style's: the sidebar's selection and the prominent
      buttons are drawn in the platform's own colour pairs, as every
      native app shows them, so nothing is darkened and no palette role
      is set. ADR 0013 and the round-2 design are corrected.
    - What stays ours is checked over 204 accents and six palettes, light,
      dark and high contrast: the personal-best capsule's label (4.5:1),
      the focus ring and the scrubber's fill (3:1).
    - The sweep found the scrubber's fill was the raw accent, under 3:1
      on its track for macOS's dark blue and Breeze's highlight. It is
      now fitted like the focus ring.
    - It also found fits judged on the unrounded blend landing under
      their floor once drawn at 8 bits a channel (down to 2.97:1 for a
      3:1 ring), so contrast is now measured as drawn.

## Plasma integration (ADR 0018)

The Linux desktop's own manners under KDE Plasma, through Qt and freedesktop
interfaces; the portable AppImage keeps Fusion and gains no KDE dependency
(ADR 0018). Fedora 44
KDE Plasma is the native host; the findings were measured on Plasma 6.6.4
and re-measured unchanged on Plasma 6.7.5, KDE Frameworks
6.30.0, kernel 7.2.7 and host Qt 6.11.2 (Wayland, Mesa 26.2.3, Intel UHD 630).

- What landed:
  - **Identity:** KWin recorded the window as `rowplay-qt`, a desktop entry
    that does not exist. `rowplay-app` now names `io.github.shenghaoc.rowplay`
    at start-up (cxx-qt-lib's `setDesktopFileName`, a direct pin to the release
    qtbridge 0.3.0 already locks; qt-bridges-notes #23). X11's desktop-file
    properties carry it too; `WM_CLASS` is unchanged.
  - **Accent:** qtbase's KDE theme leaves `QPalette::Accent` black, and `Theme`
    took the black for the scrubber's fill and the focus ring. `Theme.resolveAccent`
    reads an accent that is one of Qt's defaults as unset and uses the highlight.
    A custom Plasma accent reaches Qt through the highlight only.
  - **Icons:** a theme file for `icon.name` wins over `icon.source` (ADR 0015 had
    it backwards). The Linux names are the freedesktop standard actions only,
    with our SVG as the fallback; a full-colour category icon had turned the
    Settings button into a solid silhouette.
  - **Contrast:** Plasma reports none to Qt 6.11.2; documented, not guessed.
  - **Services and menus:** none needs code.
    Not adopted: `org.kde.desktop` in the AppImage, Kirigami, KConfig, KI18n, KIO,
    a tray icon, MPRIS, Plasma widgets, and host-module injection.
- What checks it: the gate walk run natively on a Plasma desktop, light and
  dark, 150 % text included, plus CI's generic Xvfb/Fusion leg (ADR 0018;
  CONTRIBUTING.md, "Native walks"). Generic Xvfb validation is not
  evidence for native Plasma behaviour, and a comparison baseline is a
  commit, never a branch name.
- What native runs found: a locked screen starves the gate (the harness inhibits
  it); large text turns the sidebar into a modal drawer, which the walk's date-range
  step had never met (it now opens it); shortcuts fire only in an active window,
  which Xvfb never has (the contract says it was skipped there).
- The gate's keyboard contract: the walk sends the chords the shell documents as
  real key events (Ctrl+F, Tab and Shift+Tab through both date fields, F5, Esc,
  the platform's Preferences chord, Alt+Left, F9, Space, Left, Right, `[`, `]`,
  and a real Ctrl+Q as its exit), and `qml_runtime_gate.rs` asserts them.
- Not automated: pinning to the Task Manager (the user's panel), and key presses
  into the packaged binary (no unprivileged channel on Wayland; AT-SPI focus and
  actions drive it instead).
- Local packaging on a Fedora 44 host produces a broken AppImage: linuxdeploy's
  pinned tools corrupt RELR-packed system libraries. Package comparisons are
  built in `ubuntu:24.04` (the recipe in `linux.sh`'s header).

## Access keys (ADR 0019)

Alt+letter on Windows and Linux, as #104 designed it.

- **Phase 1 (this change): the infrastructure, the menus and the dialogs.**
  - The letters are the `desktop.mnemonic.<key>` entries of the desktop
    supplement (13 keys × 6 languages; `&Replay`, `重放(&R)`), maintained
    directly in the catalogues like every other id.
  - QML asks with `Tr.m`, which gives the plain text on macOS.
  - The style's controls strip the `&`, underline the letter and bind
    Alt+letter. `AccessKeyCues` shows a dialog's underlines only while Alt
    is held. Menus, and the zh and ja texts, keep Qt's underline.
  - In use on the application menu, About included, the sort menu, the
    logout dialog and the About dialog's standard button.
  - The gate walk's keyboard contract presses every letter and holds Alt in
    both dialogs (20 lines). It runs offscreen and on a display with a
    window manager.
  - [ ] A native check on KDE Plasma (Wayland): Alt shows the dialogs'
    underlines, and every key acts, in en and one of zh / ja. The gate walk
    under Wayland runs the contract natively; the rest is by hand.
  - [ ] The de, es and fr letters reviewed by native speakers.
  - [ ] Windows, checked in #81.
- **Phase 2 (planned): the screens' push buttons and the settings rows.**
  Replay, Explore demo, Connect, Retry sync, Cancel, Check now, Close, the
  two sync buttons and About's Open log folder, then each settings row, whose letter sits in its
  label and acts on its control through a `Shortcut` (Qt Quick has no
  buddy). The window context has to be listed screen by screen, and Alt
  pressed while a menu is open closes it and sends the letter to the window.
