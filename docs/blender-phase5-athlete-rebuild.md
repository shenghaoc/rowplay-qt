# Blender Phase 5.4 — the athlete

Status: **Layer B is closed** (owner decision, 2026-12-03; see
[Layer B closure](#layer-b-closure-owner-decision-2026-12-03)). Phase 5.4 is
**not complete**: deformation refinement and Layer C have not started.
ADR 0019's approved Route 3A is used; Route 4 has not been invoked. One
architectural decision is implemented:
[ADR 0020](decisions/0020-contract-adapts-to-the-athlete.md), the reach
adaptation.

## Layer B closure (owner decision, 2026-12-03)

The owner accepted Layer B on 2026-12-03 on the list below, on green CI on
every job for the head of draft PR #141 that carries this record. This
closes the authored athlete and its runtime integration. It does not accept
contact, deformation or the open items, which are carried as listed.

Accepted, with the evidence:

- **The athlete and its export.** One athlete from the reviewed CC0 Human
  Base Meshes v1.4.1 snapshot (ADR 0019). The `.blend`, `.glb` and
  contract are pinned; the repeat export is byte-identical on Blender
  5.3.0; provenance is in `ASSET_PROVENANCE.md` (`asset_hashes`, the asset
  tests, `glb_and_contract_are_one_export`).
- **One athlete, no versions.** The old athlete is removed. The web
  reference rig fixture keeps the pose solver's 32 web-parity tests.
- **Qt integration.** The GLB is built in by `build.rs`, with no Cargo
  feature. The eight material roles are checked in every capture
  (`material-validation.json`).
- **ADR 0020's reach adaptation**, derived and not fitted: the SkiErg hand
  arc and hip hinge, the BikeErg hip hinge.
- **Solver checks over the dense 2001-step sweep**
  (`crates/rowplay-viewmodel/tests/athlete.rs`, `athlete_checks.rs`):
  continuity and closure residuals in every sport; the SkiErg orientation
  checks (thumb, shaft, little finger, palm) at every step. The gate counts
  are RowErg 8/10, SkiErg 10/10, BikeErg 10/10.
- **Native captures, macOS only**: the third, fourth and fifth captures
  (`docs/evidence/blender054-macos/`). The BikeErg skin reaches the hoods.
  Linux evidence is CI's gate walk and its captures.

Open, and where each is carried:

- **Layer C** ([Phase 5 spec](../.kiro/specs/blender-05-athlete-contact/tasks.md),
  "Layer C"):
  - SkiErg wrist: plant and approach ulnar deviation about 69°, release
    extension 139.8°, 1186 of 1311 recovery steps outside the range; the
    recovery elbow at 160.9°.
  - The release design: a pivot of the pole in the opening hand needs a new
    design (a stateless one jumps at the release onset; a stateful one
    breaks seeking).
  - The SkiErg thumb's skin 11.4 to 26.7 mm off the pole; fingers inside
    the grips in all three sports; the SkiErg palm gap.
  - The SkiErg forearm roll (611 steps outside the range) and hip hinge.
  - The BikeErg ring finger and pinky off the hood, and its 32.7° ulnar
    deviation.
  - The RowErg thumbs (8/10); the hand-opening channel decision; whether
    the solver reads the owner's Blender poses.
- **Phase 6** ([its spec](../.kiro/specs/blender-06-hero-fit/tasks.md)):
  the RowErg hands (26.4 mm), feet (92.4 mm) and radial deviation (36.3°);
  the oar fixture (#163); the cockpit refit; the SkiErg pole length (visual)
  and the plant's roll limit.

Next, in order: deformation refinement and native deformation acceptance
(the spec requires them before contact calibration), on a new branch from
`main` after this stack merges, with its own spec section and PR; then
Layer C, starting with the hand-opening channel and the release design;
then Phase 6.

There are no athlete versions (owner decision, 2026-12-02). There is one
athlete, the modelled one this document describes, and git history is the
archive. In this document "the athlete" is that one. "The old athlete" is
the copy of the web's hero athlete that the app drew until 2026-12-02; it
is removed from the tree. "The web reference rig" is the test fixture that
holds the web's hero athlete without its mesh. Measurements below that name
the old athlete were taken while it was in the tree. That decision did not
accept the athlete; the Layer B closure above does. The Layer B rerun is done
(macOS, 2026-12-02) and is reported [below](#layer-b-rerun-on-macos-measured-2026-12-02).

The source decision was renumbered from ADR 0018 to ADR 0019 when this stack
was rebased onto `main` on 2026-12-02; `main` had taken 0018 for the Plasma
decision. The retained evidence under `docs/evidence/blender054/` is pinned
by hash and keeps the number and the commit identifiers it was recorded
with. They name the same decision and the pre-rebase commits.
The pre-rebase heads are kept on GitHub as `archive/05a-pre-rebase-a6fe62d`
and `archive/05b-pre-rebase-d094b4d`, so the evidence's pinned commit
`5f7f0c6` stays reachable. It is not an ancestor of the rebased branch: the
capture tool's ancestry check asks for new captures. The macOS captures of
2026-12-02 are the only ones taken since the rebase; no Linux capture has
been.

## Fixed-posture reach blocker

BikeErg quarter-cycle exposes an incompatibility between anatomical arm
lengths and the preserved body posture/equipment targets. The candidate's
upper arm is 288.142 mm and forearm 258.560 mm. The current shoulder-to-grip
target distance is 780.247 mm; the measured palm channel offset is 82.8 mm.
Even aiming that offset optimally gives only 629.5 mm of shoulder-to-channel
reach, before joint limits. In the actual solve, both palm channels remain
161.5 mm from the fixed target. The actual rendered palm surface is 83.2 mm
from the closest hood triangle.

An independent conservative skin bound removes the wrist/calibration
assumption altogether. For each palm vertex and each of its skin influences,
sum the bone-translation lengths from the fixed shoulder to that influence
and the vertex's inverse-bind radius. The normalized weighted sum bounds
that skinned vertex for **any** rotations of every arm/hand/finger joint.
The maximum over all palm vertices also bounds every palm triangle.
This allows physically impossible rotations and ignores collisions, so it
overestimates useful reach. It does not assume a cylinder, a helper tip,
the current closure angles, or a favourable vertex subset.

| Bike quarter-cycle | Left | Right |
| --- | ---: | ---: |
| Conservative radius containing all reachable palm skin | 689.437 mm | 689.332 mm |
| Shoulder to nearest actual hood triangle | 708.259 mm | 708.259 mm |
| Minimum possible palm/hood gap under that generous bound | **18.821 mm** | **18.927 mm** |
| Current native palm/hood sampled minimum | 83.182 mm | 83.192 mm |

The measurement uses the same current Qt palette whose 22 light-scheme hand
silhouettes agree with CPU linear skinning (minimum IoU 0.987858). The final
committed evidence records the repeat capture's exact values. The bound
assumes the measured .blend/weights and the fixed shoulder position; it is
not a claim that every conceivable human mesh is unable to reach this bike.
Source overlays place the new shoulder inside the actual deltoid volume, and
elbow/wrist on the anatomical boundary loops. The old athlete's source
shoulder marker lies above the shoulder surface. Moving the new bone there
or stretching the forearm to the old athlete's 374.940 mm would repeat the
very adaptation this route was meant to replace.

**Stop required by the Phase 5.4 brief:** grip calibration cannot bridge
this distance while preserving the final anatomy, fixed equipment and
current shoulder posture. Options for the owner are a narrowly authorized
anatomical posture/fit recalibration in the Rust pose owner, or a changed
phase boundary allowing equipment fit. Neither has been applied. Keeping
the 225-float frame and 19 semantic bones appears compatible with a posture
change, but that does not authorize changing replay pose semantics. A new
source or Route 4 would not by itself resolve this reach constraint.

No tolerance is raised, no helper count is forced, no QML offset is added,
and no phase is marked accepted. The corrected seat/pelvis, shell, riggers,
rails, stretcher and all equipment remain fixed.

## Authoritative source

`assets/replay/authored/rowplay-athlete.blend` is the modelled source
(SHA-256 `6c762299d7ac394951e3bd1c707f803faec02aa051f60bfad840f11b0a4848e0`; `909240c3…` until 2026-12-03, when the SkiErg grip poses were added to it).
Until 2026-12-02 it was `rowplay-athlete-v5.blend` (SHA-256 `757365b6…`).
The rename changed four datablock names by script (the armature data, the
mesh data and the two objects), so the objects are now `rowplayAthlete` and
`rowplay-athlete-root`. The exported GLB's binary chunk is byte-identical
before and after; only names in its JSON differ. `ASSET_PROVENANCE.md`
holds the record, with both hashes in full.
`sources/rowplay-human-base-male-v1.4.1.blend` preserves the exact reviewed
CC0 snapshot. ASSET_PROVENANCE.md and MANIFEST.json pin both; the anatomical
base remains CC0, with MIT RowPlay modifications. Export/validation tooling
is GPL-3.0-or-later. No human regeneration script is retained.

Bounded one-off Blender editing was explicitly authorized by the owner.
The source anatomy received a uniform scale of 1.1064884850315604, to 1.87 m
before hair. The modelling operations reduced head/feet density, kept hand
loops, cut deliberate jersey/shorts/cuff regions, shaped a short integrated
scalp, and fitted closed shoes from the base's foot dimensions. Eye iris
colour is albedo; no vertex lighting or downloaded maps are used.

The saved mesh has 48,632 triangles against the 60,000 target and 75,000
hard ceiling. The initial allocation is hands 10,992; arms 9,608; torso
7,236; legs 11,392; feet/shoes 1,058; head/neck 6,984; eyes 596; hair 766.
Full height is 1.875918525 m including hair. Shoulder joint breadth is
0.440382421 m. The contract records every fitted joint centre and bone
length in metres. Final native anatomical/deformation measurements follow
in the acceptance evidence; these counts alone do not establish quality.

New anatomical bone centres, helper pivots and heat-solved skin weights are
stored in the .blend. Four normalized influences at most are exported.
The source distribution is 7,029 vertices with one influence, 8,921 with
two, 4,156 with three, and 4,220 with four (28.895% single-influence).
It is a diagnostic, not a quality target. All 19 semantic and 32 helper
names/hierarchies survive. Final palm/flesh/closure calibration is pending.

## Export and runtime

`tools/blender/export_athlete.py` validates the saved source and exports
eight material primitives in Blender 5.3.0. It creates no artistic
geometry. The repeat export is byte-identical for both GLB and contract.
The export pin moved from Blender 5.2.2 LTS to 5.3.0 in its own commit;
only the glTF generator string differed from the 5.2.2 export. The outputs
are `rowplay-athlete.glb` (SHA-256
`d64e735d5bb9b2c598392e60553a17c59f9606ed03eadce1ed1af60d739a4e98`) and
`rowplay-athlete.contract.json` (SHA-256
`2d915cdc5d50fbb3f364216b20d671d3575f186032a5f2c21827b8b765220a61`), whose
`assetIdentity` is `rowplay-athlete`.
The source SHA is required explicitly, and an incorrect SHA fails before
the source is opened. Ordinary Cargo builds need only committed outputs.

The motion comes from the pinned motion source,
`assets/replay/authored/sources/rowplay-athlete-motion.json` (MIT, SHA-256
`ef5b406cc4cb284b031a31ddd45146ce76f69b7612fe77b62ace85f95deb5f6e`). It
holds the three cycle clips, the bone/helper hierarchy, the contract's
animation block and the animated joints' bind rotations.
`tools/blender/athlete_motion_source.py` extracts it from the web's hero
athlete pack (rowplay `static/replay-assets/rowplay-athlete-v4.glb` @
`011e8303b66b4d2265a6f1ec8b3ed9d8ed497086`). The exporter reads it instead
of the old athlete's GLB.

The 19 semantic animation channels retain the web's key times and motion
graph unchanged, expressed in the fitted bones' bases. The web's hero
athlete's node TRS contains an initial animated pose; its actual semantic
inverse-bind rotations are identity. The exporter verifies that premise.
The Rust test compares the animated world skin rotation deltas against
those actual binds, including between keys. Using the web athlete's node
TRS as its bind pose is an instrument error.

The athlete is the one the app runs. Ordinary builds convert, package and
draw it; there is no Cargo feature. Earlier on 2026-12-02 this branch kept
it behind an `athlete-v5` feature of `rowplay-app`, with a CI step and a
packaging hook, while the old athlete stayed the default. The owner's
no-versions decision removed the feature, the CI step, the packaging hook
and the old athlete. This is not an acceptance of the athlete. Build-time
static material properties bind the
eight explicit roles to the existing Theme colours while preserving the
source's PBR values and albedo. No runtime discovery or new frame crossing
is introduced. `build.rs` checks that the GLB and
contract it reads come from one export. The web's schema identifier
(`rowplay.replay.athlete.v4`) remains for compatibility; it is not the asset
identity.

The pose solver keeps its web parity on the web reference rig
(`tests/fixtures/web-reference-rig.glb` and `web-reference-rig.contract.json`,
from `tools/gen-web-reference-rig.py`): the web's hero athlete without its
mesh, 63,808 bytes instead of 4.58 MB, plus the web contract verbatim. The
solver's 32 web-parity unit tests in `rowplay-viewmodel` (`athlete.rs` 5,
`grip.rs` 6, `pose.rs` 21, including the issue #40 and #44 guards) load it
and pass unchanged. It is never built, packaged or drawn.

## Native evidence in progress

`capture_athlete.py` (until 2026-12-02 `capture_athlete_v5.py`) reuses the
Phase 5.1 transform recorder and Phase 5.2 material inventory. Those remain
as libraries (`capture_contact.py`, `contact_skin.py`, `audit_athlete.py`,
`athlete_evidence.py`); the old athlete's audit CLIs were removed with it.
`athlete_skin.py` and `test_athlete.py` are the former `athlete_v5_skin.py`
and `test_athlete_v5.py`.
It requires committed inputs, verifies instrument ancestry, selects only
the current Cargo invocation's exact executable/OUT_DIR, pins their bytes,
and verifies all eight actual Qt materials. Captures cover all established
Row/Ski/Bike phases, two schemes and Medium/High tiers.

Initial Qt loading succeeded. The quick gate of the time rejected the new
RowErg helper count (8/10 against the web's 10/10 assertion). This is an
open calibration result, not a reason to claim skin contact. Since
2026-12-02 the runtime gate expects the athlete's own digit-contact counts:
RowErg 8/10 (both thumbs open, recorded and not accepted, until Layer C),
SkiErg 10/10 and BikeErg 10/10. The gate's old web-parity count assertion
is gone; `rowplay-core`'s `grip_closure_parity` still holds the pure
closure's web parity. Native geometry/material acceptance must precede
Layer C.

The corrected seat/pelvis baseline and every equipment asset/transform
remain fixed. Phase 6 fit and Phase 7 water work have not started.

### RowErg thumb closure: open until Layer C (measured 2026-12-02)

The 8/10 RowErg helper count is both thumbs. All eight fingers close. Each
thumb stops 14.6 mm inside the flat handle-end stop.

The cause is a web constant that describes the web hand's thumb, not a pivot
or length error in the athlete's helpers. The scull contract opposes the
thumb by 0.3 rad from its rest pose (`SCULL_THUMB_OPPOSE`). The old
athlete's thumb root helper sits part-way along the thumb with a 23.9 mm
first segment; the angle moves the knuckle 6 mm and leaves it 0.9 mm inside
the stop, in the 4 mm contact band. The athlete's root helper is at the
anatomical thumb base with a 54.5 mm first segment. The same angle moves the
knuckle 14 mm, to 14.6 mm inside the stop.

The owner's rule for a per-athlete value: derived from the athlete's
measured thumb, stored in the athlete's contract, and one value for all
three sports. No such value
exists:

| Sport | Web opposition | The athlete's thumb closes for opposition in | The athlete at the web value |
| --- | ---: | --- | --- |
| RowErg | 0.30 rad | at or below 0.08 rad | open, -14.6 mm both hands |
| SkiErg | 1.75 rad | 1.558 to 1.984 rad | closed, 0.0 mm |
| BikeErg | 1.56 rad | 1.524 to 1.997 rad | closed, +0.9 / +0.7 mm |

An offset of the rest opposition needs at least 0.22 rad for RowErg and at
most 0.036 rad for BikeErg. A scale of the web angle needs at most 0.27 for
RowErg and at least 0.89 for SkiErg. The scale derived from the measured
first thumb segments (the old athlete's over the athlete's, 0.44) closes
none of RowErg. So no value is added to the contract, and the thumb closure
stays open until Layer C. `crates/rowplay-viewmodel/tests/athlete.rs`
records the search (`no_single_thumb_opposition_value_closes_every_sport`)
and pins the athlete's own counts (`the_athletes_grip_counts_are_its_own`):
RowErg 8/10 with the thumbs open, SkiErg 10/10 because the athlete's pinkies
reach the pole grip, BikeErg 10/10. The web's counts (RowErg 10/10, SkiErg
8/10, BikeErg 10/10) describe the web's hand; `rowplay-core`'s
`grip_closure_parity` holds them. Helper counts say where the chains stop;
they do not prove skin contact.

## Part 3 memo: what proportions the contact contract is built around (measured 2026-12-02)

Status: measurement and prototypes only, as written before the owner's
decision. Nothing in the memo itself is applied; ADR 0020 then took its
combination, with derived values (next section). The prototypes ran in a
throwaway worktree at this branch's head and are not committed. The old
athlete was in the tree when these were measured; its skeleton is the web's
hero athlete's, which the web reference rig keeps.

Method and limits:

- The numbers come from a test harness that drove the committed
  `PoseSolver` with the athlete and the old athlete over 100 steps of each sport's fallback
  stroke (30 spm), and over the 128 RowErg samples of
  `replay-rig-phase-parity.json`.
- A prototype changes one input to that solver: the skeleton's translations
  (scale, arm length), a clip rotation channel (posture), or a contact target
  (equipment). No `.blend` was changed and nothing was re-exported.
- So these are skeleton results. They say where the solver's hand and foot
  contacts close. They do not prove skin contact, and no capture was taken:
  the Mac's screen was locked for the whole session, and offscreen draws no
  Quick 3D.
- "Closed" means a hand residual no worse than the old athlete's own worst in the same
  sweep: RowErg 4.5 mm, SkiErg 2.7 mm, BikeErg 0.0 mm (plus 0.1 mm).

### 1. Proportions against published anthropometry

Source: Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel:
Methods and Summary Statistics* (ANSUR II), NATICK/TR-15/007, males,
n = 4,082. Means, with the standard deviation in brackets, in mm: stature
1756.2 (68.6); acromion-radiale length 335.2 (17.5); radiale-stylion length
267.9 (15.4); sleeve outseam 593.1 (30.8); hand length 193.3 (9.9); span
1814.2 (84.6); trochanterion height 900.9 (49.2); lateral femoral epicondyle
height 491.7 (26.6); lateral malleolus height 72.9 (5.7); acromial height
1440.7 (63.3).

ANSUR measures surface landmarks. The rigs hold joint centres. The athlete's
skin over the shoulder is 54.2 mm above the shoulder joint, so both are
given where they differ.

| Length (mm) | The old athlete | The athlete | ANSUR II mean, scaled to the athlete's stature |
| --- | ---: | ---: | ---: |
| Stature (mesh) | 1894.8 | 1875.9 | 1875.9 |
| Upper arm, joint centres | 390.1 | 288.1 | |
| Forearm, joint centres | 374.9 | 258.6 | |
| Shoulder joint to wrist joint | 765.1 | 546.7 | |
| Skin over the shoulder to wrist joint | 760.4 | 597.1 | 633.5 (sleeve outseam) |
| Wrist joint to fingertip | 102.2 | 209.5 | 206.5 (hand length) |
| Shoulder joint to fingertip | 876.1 | 750.0 | |
| Wrist to grip channel centre (solver) | 42.7 | 82–84 | |
| Shoulder joint to grip channel, the solver's reach | 808 | 629 | |
| Span | 2114.2 (T-pose mesh) | about 2006 (A-pose estimate) | 1937.8 |
| Thigh, joint centres | 491.5 | 474.1 | 437.1 (trochanterion to epicondyle) |
| Shin, joint centres | 479.4 | 427.4 | 447.3 (epicondyle to malleolus) |
| Leg | 970.9 | 901.5 | 884.4 |
| Hip joint to shoulder joint, vertical at rest | 492.2 | 505.7 | 576.6 (acromial minus trochanterion height) |

| Ratio to stature | The old athlete | The athlete | ANSUR II |
| --- | ---: | ---: | ---: |
| Shoulder to wrist (skin landmark) | 0.401 | 0.318 | 0.338 |
| Shoulder to wrist (joint centres) | 0.404 | 0.291 | |
| Span | 1.116 | about 1.07 | 1.033 |
| Leg | 0.512 | 0.481 | 0.471 |

Is the old athlete's 765 mm arm anatomically plausible? **No, not as a
shoulder-to-wrist length.** At the old athlete's stature the survey mean is
640 mm with a standard deviation of about 33 mm, so the old athlete is about
3.6 standard deviations long. The old athlete gets there with a hand that is
half length: 102 mm from wrist to fingertip against an expected 208 mm. Its
shoulder-to-fingertip length (876 mm) and its span (2.114 m, ratio 1.116,
about 1.7 standard deviations high) are those of a long-limbed person. In
effect the old athlete's wrist joint sits where a real hand's knuckles are.
The contract then grips 42.7 mm beyond that wrist, 808 mm from the shoulder.

The athlete's arm is within the normal range and on the short side: 597 mm
against 633.5 mm expected for its stature, about 1.1 standard deviations
short. Its hand length matches the survey. Its solver reach is 629 mm.

The web's own rig constants show what the contract assumes. The SkiErg rig
records `upperArmLength` 0.49 and `forearmLength` 0.47 for a
`standingHeight` of 1.64 (`replay-current-main-equipment.json`): a 0.96 m
arm, 0.585 of stature. The RowErg oar law uses 0.39 + 0.38. **The contact
contract is built around a mannequin's reach, not a person's.** A
mean-proportioned adult of the athlete's stature would have a solver reach
of about 663 mm, still about 145 mm short of the contract's 808 mm.

### 2. The gaps, all three sports

Worst residual over the cycle, same posture and equipment:

| | The old athlete | The athlete |
| --- | ---: | ---: |
| RowErg hands | 4.5 mm | 4.5 mm |
| RowErg feet (legs extended, steps 400–1400) | 31.2 mm | **92.4 mm** |
| SkiErg hands | 2.7 mm | **230.3 mm** (step 500, hands behind the hips); 170.6 mm (step 1900, hands high in front) |
| SkiErg feet | 0.0 | 0.0 |
| BikeErg hands | 0.0 | **161.5 mm** (143.7 to 161.5 over the whole cycle) |
| BikeErg feet | 0.0 | 0.0 |
| Pelvis to its target | 0.0 | 0.0 |

Two entries are new. The athlete's RowErg feet miss the stretcher by 92.4 mm
when the legs are straight (the athlete's leg is 69 mm shorter than the old
athlete's). The old athlete itself misses by 31.2 mm there. And the SkiErg
gap is larger than the BikeErg gap that this document's first section
reports.

The athlete's elbow is at its 9.8° extension floor in every failing frame. The
shoulder-to-target distances are 759–764 mm (SkiErg) and 762–780 mm
(BikeErg) against 629 mm of reach.

### 3. RowErg oar angles

The RowErg hands close on the athlete only because the oar moves to the
hand. The web's law (`placeArms` in `renderer3dRowAvatar.ts` at the pinned
commit) takes the shoulder and the arm reach from the athlete's own skeleton
and solves the oar yaw to meet that reach. The port does the same. So the
oar angle depends on the athlete by design.

Right oar yaw across the stroke, the athlete against the old athlete, both
in the port:

| Cycle | Old athlete's yaw (rad) | Athlete's yaw (rad) | Difference | Handle moved | Athlete's hand residual if the old athlete's yaw is forced |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0.00 (catch) | +1.198 | +0.856 | −19.6° | 258.8 mm | 213.3 mm |
| 0.10 | +0.874 | +0.550 | −18.6° | 245.5 mm | 209.7 mm |
| 0.20 | +0.354 | +0.080 | −15.7° | 207.8 mm | 199.3 mm |
| 0.30 | −0.010 | −0.233 | −12.8° | 168.6 mm | 95.5 mm |
| 0.40 (finish) | −0.848 | −0.845 | +0.2° | 2.6 mm | 0.0 mm |
| 0.50 | −0.006 | −0.242 | −13.5° | 183.5 mm | 123.7 mm |
| 0.60 | +0.181 | −0.085 | −15.2° | 206.5 mm | 190.2 mm |
| 0.70 | +0.322 | +0.045 | −15.9° | 215.5 mm | 192.8 mm |
| 0.80 | +0.643 | +0.335 | −17.6° | 238.9 mm | 200.3 mm |
| 0.90 | +0.958 | +0.627 | −19.0° | 257.1 mm | 213.6 mm |

Over 100 steps the difference is at most 19.6° and 15.2° on average. The
athlete's catch is about 20° shorter: the blade enters later and the handle
sits up to 259 mm nearer the body. The finish agrees. With the old athlete's
yaws forced, the athlete's hands miss by up to 225.8 mm.

**A finding about the oracle, not about the athlete.** No fixture records
the web hero athlete's oar yaw. `replay-rig-phase-parity.json` records the
web's procedural rig, whose shoulder comes from the torso, not from the hero
athlete's skeleton. Against that fixture the old athlete in the port differs
by up to 21.7° (12.2° on average), and its shoulder is up to 240 mm from the
fixture's. The athlete differs by up to 34.9°. The pelvis targets agree to
0.00 mm in all 128 samples. So "the web's oar angles" for the hero athlete
are not pinned anywhere. The old athlete's column above is the port's, and
it is the nearest available proxy. Before any oar fit, a web-derived fixture
should record the hero path's yaw (the `tools/gen-*.mjs` pattern), as
AGENTS.md requires for a mapping that no fixture consumes.

### 4. Options: the smallest change that closes every gap

The 5.0 seat/pelvis reference holds in every prototype except where noted:
the pelvis targets were not touched and the pelvis residual stayed 0.0.

**(a) Scale the athlete up.** Scale alone does not close the gaps at
any plausible height.

| Uniform scale | Stature | RowErg feet | SkiErg hands | BikeErg hands | Oar yaw vs the old athlete, max |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.00 | 1.876 m | 92.4 | 230.3 | 161.5 | 19.6° |
| 1.05 | 1.970 m | 42.9 | 211.9 | 139.9 | 16.4° |
| 1.10 | 2.064 m | 0.0 | 198.8 | 119.0 | 13.7° |
| 1.25 | 2.345 m | 0.0 | 113.7 | 0.0 | |
| 1.40 | 2.626 m | 0.0 | 89.1 | 0.0 | 17.7° |

Closing needs ×1.093 (2.05 m) for the RowErg feet, ×1.250 (2.34 m) for the
BikeErg and ×1.63 (3.06 m) for the SkiErg. ×1.05 is already 3.1 standard
deviations above the survey mean stature. Lengthening only the arm closes
the BikeErg at 645 mm (×1.18) and the SkiErg at 732 mm (×1.34): that is the
old athlete's proportion again. Effect on the 5.0 reference: none on the
pelvis target. The sit surface offset (`BIKE_SIT_SURFACE_FROM_HIP_Y`) is
fitted to a body, so a scaled body's skin would sit about 8 mm lower at
×1.05 (an estimate, not measured on skin). Motion parity: the clips'
rotations are unchanged. The knee range changes (BikeErg minimum flexion 58°
to 73° at ×1.05).

**(b) Change posture.**

- BikeErg: a forward hip hinge of 15.5° closes both hands with the pelvis,
  saddle and bar where they are (23.6° if taken at the spine instead).
  Moving the pelvis instead needs 146–160 mm, which breaks the 5.0
  reference.
- SkiErg: no lean closes it. The two failing phases pull in opposite
  directions (hands 0.54 m behind the pelvis at step 500, 0.71 m ahead and
  1.6 m high at step 1900). Every lean tried made one of them worse (220 to
  388 mm).
- RowErg feet: posture cannot close them without moving the pelvis 92 mm
  toward the stretcher, which breaks the 5.0 reference.
- Motion parity: a hinge changes the trunk's world rotation by the hinge
  angle in every frame, so the inherited "world rotation deltas preserved"
  property of the athlete no longer holds for the trunk and arms.
- The feet were not rechecked under the hinge.

Posture alone does not close every gap.

**(c) Move the equipment.**

- BikeErg: the bar 98.4 mm toward the shoulder (76 mm up, 62 mm back). Along
  one axis: 159.5 mm back, or 145.6 mm up.
- SkiErg: there is no machine to move. The hand path is an authored arc
  sized for the 0.96 m arm. Shrinking it 24.5 % toward the shoulder closes
  it. The poles follow the hand; pole length and plant were not rechecked.
- RowErg: the stretcher 92.5 mm toward the seat closes the feet. The oar
  yaw still differs from the old athlete's by up to 19.6°. Making the athlete reproduce the old athlete's yaws
  would need the handles about 213–226 mm nearer the shoulders, a change to
  the oarlock or inboard geometry that was not prototyped.
- 5.0 reference: untouched. Motion parity: the body's motion is unchanged.
  The equipment constants leave the web's values, so the fixtures that pin
  them at 1e-12 (`replay-current-main-equipment.json`) stop being parity
  assertions for those constants. The RowErg items are Phase 6's subject
  ("do not fit the boat twice").

**(d) Combinations.** Remaining change after a scale and an arm length:

| Stature | Arm (joint centres) | RowErg feet | BikeErg: bar shift, or hip hinge | SkiErg arc shrink | Oar yaw vs the old athlete, max / mean |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.876 m | 547 mm (the athlete as is) | 92.4 | 98.4 mm, or 15.5° | 24.5 % | 19.6° / 15.2° |
| 1.876 m | 601 mm (+10 %) | 92.4 | 43.5 mm, or 6.9° | 17.3 % | 14.6° / 10.8° |
| 1.970 m | 574 mm | 42.9 | 77.4 mm, or 11.7° | 21.8 % | 16.4° / 13.3° |
| 1.970 m | 631 mm (+10 %) | 42.9 | 19.7 mm, or 3.0° | 14.2 % | 10.7° / 8.7° |
| 1.992 m | 581 mm | 31.0 (the old athlete's own) | 72.5 mm, or 10.9° | 21.3 % | 15.7° / 12.9° |
| 1.992 m | 639 mm (+10 %) | 31.0 | 14.1 mm, or 2.2° | 13.5 % | 10.3° / 8.1° |

No plausible body closes the SkiErg arc or reproduces the old athlete's oar
angles. Every row still needs the SkiErg arc changed.

### 5. Recommendation

Choose (d), and make the athlete the reference instead of the mannequin:

1. Keep the athlete's anatomy. Do not stretch its arm toward the old athlete's: the survey says
   the old athlete's shoulder-to-wrist length is the implausible one. At most, lengthen
   the athlete's arm to the survey mean for its stature (about +6 %, 33 mm). That is
   within the modelled-source route, and it is optional.
2. Keep the athlete's stature, or go to 1.97 m at most. Scale buys little: 5 % of
   stature removes 22 mm of a 162 mm BikeErg gap.
3. BikeErg: take the hip hinge (15.5° for the athlete as is). A rider hinges forward
   to reach a bar, the pelvis reference stays, and no equipment moves.
4. SkiErg: shrink the authored hand arc to the athlete's reach (24.5 % for
   the athlete as is). The arc's size is a rig constant fitted to a 0.96 m arm; it
   has no physical counterpart to preserve.
5. RowErg: leave the hands. Defer the stretcher (92.5 mm; the old athlete already misses
   by 31.2 mm) and any oar or oarlock fit to Phase 6, after a web-derived
   hero oar-yaw fixture exists. Accept until then that the athlete's catch is about
   20° shorter than the old athlete's.

Items 3 and 4 change replay posture and a rig constant. Both are contract
changes that the Phase 5.4 brief does not authorize, so each needs the
owner's decision, and each needs its fixture written first.

The alternative, if the web's motion must be kept exactly, is to stop
fitting an anatomical athlete to this contract and keep the old athlete.

### Reproduction

The harness is `crates/rowplay-viewmodel/tests/zz_part3.rs` in the throwaway
worktree (not committed). It uses only public API of `rowplay-viewmodel` and
`rowplay-core`:

```bash
cargo test -p rowplay-viewmodel --test zz_part3 --release -- --nocapture
```

## Reach adaptation (ADR 0020): solver results (measured 2026-12-02)

The owner chose the memo's combination, with the adjustments derived from
the athlete's measured reach
([ADR 0020](decisions/0020-contract-adapts-to-the-athlete.md)). It applies
to the athlete unconditionally; there is no Cargo feature. The reference
reach constants are the web reference rig's measured reach
(`the_reference_reach_is_the_web_rigs_measured_reach`). On the web
reference rig the solver takes no adaptation
(`the_web_reference_rig_takes_no_reach_adaptation`), which keeps the
web-parity tests valid. Skin contact is Layer B's measurement, below.

Two sweeps are reported. The first table and the SkiErg step table are the
100-step sweep per sport. The dense 2000-step sweep follows them.

### 100-step sweep

| | Before | With the adaptation |
| --- | ---: | ---: |
| BikeErg hands, worst | 161.5 mm | 0.0 mm |
| BikeErg feet, pelvis | 0.0 mm | 0.0 mm |
| BikeErg hip hinge | none | 20.3° to 22.5° over the cycle |
| BikeErg torso angle from the horizontal | 65° | 44.2° (bound: 40°) |
| SkiErg hands, worst | 230.3 mm | 87.5 mm with the arc scale alone; 1.2 mm with the hip hinge (dense sweep, below) |
| SkiErg frames with a hand more than 1 mm open | | 17 of 100 with the arc scale alone; none with the hip hinge |
| SkiErg pole tips moved | | 0.000 mm; shaft length kept to 1e-6 m |
| SkiErg hand target moved | | up to 247.8 mm |
| RowErg hands / feet, worst | 4.5 / 92.4 mm | unchanged (Phase 6) |

BikeErg: the hinge is larger than the 15.5° skeleton minimum in the memo.
The memo's figure only closed the solver contact with the elbows locked.
The derived law gives the athlete's arms the same extension the web
reference rig's have (0.9785 of reach), so the elbows keep that rig's soft
bend.

SkiErg: the derived scale is the athlete's reach over the web reference
rig's, 0.6286 / 0.8078 = 0.778,
a 22.2 % shrink. The memo's skeleton-only shrink needed 24.5 %. The derived
value alone did not close every frame: 17 of 100 stayed open, 87.5 mm at
worst. In those frames the hand target is already inside the arm's nominal
reach (the pole solve caps the shoulder-to-target distance at 608.6 mm).
The arm still fell short because the grip channel sits beside the wrist in
those hand orientations: the athlete's wrist-to-channel distance is 82 to
84 mm against the web reference rig's 42.7 mm. The SkiErg hip hinge, next,
closes them.

### SkiErg hip hinge and wrist continuity (2026-12-02)

Three defects were in the solver, and each is corrected in the layer that
owns it. The web reference rig takes none of these paths.

1. **A hidden shortfall.** The web forgives a reach shortfall of up to
   80 mm by moving the hand target, so the residual read against the moved
   target. The switch at 80 mm moved the hand 83 mm in one step (step 454).
   The athlete's residual is now always against the real grip, in every
   sport. **Correction (2026-12-02, later):** this item first said the
   pose does not change where the shortfall was forgiven. That was wrong.
   The solver's later passes aimed at the moved target, so dropping it
   moved the hands. Measured against the tree before the change: RowErg
   hands moved by up to 26.3 mm toward the handle, on 1523 of 2001 steps
   (34.9 mm from the real handle before, 26.4 mm after; 4.5 mm was
   recorded against the moved target), and BikeErg hands moved by 34.5 to
   35.8 mm onto the hoods at every step (35.8 mm from the real hoods
   before, closed after). The RowErg's remaining 26.4 mm is the oar's, and
   Phase 6's (see [#163](https://github.com/shenghaoc/rowplay-qt/issues/163)).
2. **The wrist jump.** (Superseded the same day by the pole grip law in
   the next section; kept as the record of what was tried.) The web's spin
   relief turns the hand about the pole
   toward the forearm, clamped to 48°, by a signed angle that wraps where
   the forearm is exactly opposite the hand. The web's own motion holds the
   forearm near opposite through the release and the recovery, always on
   the hand's own side (the reference rig: at most 3.016 rad). The
   athlete's forearm goes 0.10 rad past opposite. The wrapped angle changed
   sign there, the clamped relief with it, and the wrist moved 102.3 mm in
   one step. The athlete now reads that angle on the hand's own side, up to
   a quarter turn past opposite (`adaptation::SKI_SPIN_PAST_OPPOSITE`); the
   clamp and its weight are the web's. The tilt relief had the same wrap
   (73.2 mm in one step) and fades out toward it with the web's own guard
   for that wrap (`placeArms`, the rower's flat-wrist roll). Three other
   laws were measured and rejected: fading the spin relief to zero at the
   wrap left the wrist folded at its 150° budgets, where the frame is
   singular (70 mm steps); letting the hand follow the forearm all the way
   round jumped where the forearm passes the pole's axis (150 mm); blending
   the two as rotations has one singular point, and the path goes through
   it (104 mm).
3. **The reach.** The trunk now turns about the hip bone, per frame, by
   the smallest angle that brings both arms inside their reach of the
   grips. It is derived, like the BikeErg hinge: the demand is the
   solver's own first arm solve with the refined grip orientation, and the
   limit is the limb solve's own reach. There is no fitted constant. The
   pelvis, the poles and the feet stay where they were.

The plausibility bound is the hip angle (shoulder midpoint, hip joint
midpoint, knee midpoint): 92° to 148°. Those are the smallest mean minimum
during the poling phase and the largest mean angle at its start in
Lindinger, Holmberg, Stöggl and Müller, "Different technical strategies and
biomechanical aspects of double poling in elite cross-country skiing",
ISBS 2005 (Beijing), pp. 206–209, Table 1
([proceedings](https://ojs.ub.uni-konstanz.de/cpa/article/view/1017/930)):
eleven elite skiers on roller skis at 85 % of maximal double-poling
velocity, by goniometer. Two limits of that source are stated here:

- It measures double poling, the movement the SkiErg trains, not a SkiErg.
  Concept2's technique pages give no angle.
- The web's own motion is already outside it. The reference rig's hip
  angle runs from 58.6° to 101.3°, so it is under 92° for part of every
  cycle, and the athlete's from 62.4° to 105.4°. The bound is therefore
  one-sided: the hinge flexes the trunk only while the angle stays at or
  over 92°, and extends it only while the angle stays at or under 148°. It
  never moves the angle away from the range. It does not bring the web's
  motion inside the range, and nothing here claims that.

Worst hand residual per phase over the dense sweep, with the solver of
that commit (superseded by the next section's figures):

| Phase (steps of 2000) | Arc scale alone | Arc scale and hinge | Hinge |
| --- | ---: | ---: | --- |
| Plant (0–299) | 0.0 mm | 0.0 mm | none |
| Pull (300–539) | 58.8 mm | 1.1 mm | up to 8.3° of extension |
| Release (540–1099) | 43.8 mm | 1.2 mm | up to 12.0° of extension |
| Recovery (1100–1899) | 21.4 mm | 0.9 mm | up to 6.4° of flexion |
| Approach (1900–2000) | 21.3 mm | 0.4 mm | up to 6.2° of flexion |

The arc scale alone read 94.3 mm at worst before the wrist correction, and
58.8 mm after it. The hinge extends the trunk where the hands go behind the
hips, and flexes it as the hands come up before the plant. The bound never
stops it: the hands close in every frame. What stays is the difference
between the first arm solve and the final one, 1.2 mm at worst.

The hinge is fast in places. It changes by up to 1.19° in one step of 2000,
in the step where the web's own hand target moves 20.4 mm (step 654), and
by about 1° per step for eight steps as the release begins (steps 638 to
645). The shoulder moves at most 8.8 mm in one step. That is inside the
continuity bound below, and it is recorded here because it is quick.

### SkiErg pole grip, wrist range and the bounded pivot (2026-12-02, later)

(The SkiErg figures here are superseded by "SkiErg closed-grip axis and
the pole solve's reach" below; kept as the record.)

The rerun above left the wrist bent far past what a wrist does. A wrist
guard now measures every sport against the normal range of motion, and the
SkiErg hand takes its pole's own freedom in place of the web's two fitted
reliefs. The web reference rig keeps the web's law verbatim.

**The guard.** `wrists_against_the_normal_range_over_the_dense_sweep` reads
each wrist as a goniometer would, from the posed joints alone: the
forearm's direction in the hand's own frame. The range is the American
Academy of Orthopaedic Surgeons': flexion 80°, extension 70°, radial
deviation 20°, ulnar deviation 30° (*Joint Motion: Method of Measuring and
Recording*, 1965, as tabulated by Schoenmarklin and Marras, "Dynamic
capabilities of the wrist joint in industrial workers", *International
Journal of Industrial Ergonomics* 11 (1993) 207–224, Table 8). Before the
new law the SkiErg read extension 139.8°, radial 82.3° and ulnar 76.5°.

**The law** (`pole_grip` in `pose.rs`, `pole_grip_freedom` in
`rowplay-core`). The replay's SkiErg athlete holds ski poles, so the
freedom is a pole's:

1. The grip is round, so the hand may sit at any angle about the shaft. It
   comes to the pole from the arm's side: it turns to the forearm the arm
   would have with its wrist at the grip. That angle is read on the hand's
   own side, cut a quarter turn past opposite
   (`adaptation::SKI_SPIN_PAST_OPPOSITE`). The cut is not fitted: it has
   to keep opposite (which the athlete's arm reaches) apart from the
   square grip a full turn on, and a quarter turn past opposite is halfway
   between them. The arm's side stays between 39.6° short of square and
   7.3° past opposite, at least 50° from the cut.
2. The pole pivots in the palm for the wrist deviation past the range, but
   only while its strap carries it. The strap joins the hand to the top of
   the grip: Exel's patent
   ([US 7,014,210](https://patents.google.com/patent/US7014210)) has it
   "able to pivot along with the hand with respect to the handgrip" once
   the hand lets go, and Salomon's
   ([US 5,092,629](https://patents.google.com/patent/US5092629)) fixes it
   "proximate a center of rotation zone" of the pole. A closed hand lets
   the pole pivot by nothing: its fingers lie on the grip's surface, where
   the finger closure puts them. How far the strap carries the pole is one
   minus the web's own pole contact channel (`GripFrame::pole_carried`): 0
   while the basket is on the course, 1 from pole-off through the recovery.
   The pole may pivot by that share of a quarter turn.
3. The hand turns further about the shaft for the flexion or extension
   still past the range.

Nothing is fitted. The first version of the law let the pole pivot in
every phase. No step was then outside the range, but the pole crossed a
closed hand by more than 30° on 1195 of 2001 steps, and by 40° to 45°
through the plant. The owner decided (2026-12-02): bound the pivot, and
leave the loaded phases' wrist to show.

Two solver corrections came with the law. `rotation_between` returned the
identity for directions within 0.256°; neither the web nor Studio has that
dead zone, and it left the hand up to 1.2 mm open (RowErg wrists moved by
up to 1.2 mm when it went). And the forearm the grip reads is the one the
grip and the arm agree on (`settled_pole_forearm`), not the first solve's.

**The wrists over the dense sweep** (arm64; worst per row, degrees):

| | Flexion | Extension | Radial | Ulnar | Steps outside the range | Pole pivot |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| SkiErg plant (0–299) | 15.2 | 1.3 | 0 | **79.2** | 240 of 300 | 0 |
| SkiErg pull (300–539) | 54.0 | 0 | 0 | **67.2** | 132 of 240 | 17.4 |
| SkiErg release (540–1099) | 19.6 | 4.4 | 20.0 | 4.0 | 0 of 560 | 70.9 |
| SkiErg recovery (1100–1899) | 26.1 | 9.0 | 9.4 | 30.0 | 0 of 800 | 74.1 |
| SkiErg approach (1900–2000) | 15.2 | 0 | 0 | **80.8** | 57 of 101 | 39.4 |
| RowErg | 62.8 | 2.8 | **36.3** | 26.0 | 179 of 2001 | |
| BikeErg | 0 | 39.3 | 0 | **32.7** | 2001 of 2001 | |
| Web reference rig, SkiErg | 26.4 | 126.1 | 68.8 | 65.4 | 1666 of 2001 | |
| Web reference rig, RowErg | 63.9 | 21.3 | | 35.0 | 335 of 2001 | |
| Web reference rig, BikeErg | | 54.7 | | 31.7 | 2001 of 2001 | |

- **The SkiErg's loaded phases are outside the range and are left to
  show.** With the hand closed on the pole, ulnar deviation is past 30° on
  429 of 2001 steps, by up to 50.8°: the forearm runs nearly along the
  pole there. That is the motion's own demand on a closed hand.
  [`ski-wrist-per-step.csv`](evidence/blender054-macos/pivot-bound/ski-wrist-per-step.csv)
  holds every step.
- The release and the recovery are inside the range at every step, with
  the pole pivoting by up to 74.1°.
- **RowErg and BikeErg are recorded, not changed.** Their handles cannot
  turn in the hand, and their grip frames are the contract's: an oar
  handle and a bar's hoods. RowErg radial deviation reaches 36.3° on 179
  steps near the finish; BikeErg ulnar deviation is 32.7° at every step.

**The hinge and the hands.** The hands close to rounding at every step
(6.8e-16 m). The hinge only extends the trunk: by up to 2.90° late in the
pull and 1.10° in the release (it reached −12.0° to +6.4° before the law).

**Per rendered frame** (`the_skierg_per_frame_against_the_rowerg`; 60 fps,
the demo library's median rates: SkiErg 40, RowErg 28 strokes a minute;
"change" is how much the shoulder's move differs from one frame to the
next):

| Speed | SkiErg hinge | SkiErg hip angle | SkiErg shoulder | SkiErg change | RowErg hip angle | RowErg shoulder | RowErg change |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.5× | 2.76° | 2.57° | 18.5 mm | 21.7 mm | 8.75° | 17.9 mm | 5.7 mm |
| 1× | 2.82° | 3.89° | 27.7 mm | 26.9 mm | 13.01° | 35.4 mm | 11.6 mm |
| 1.5× | 2.88° | 5.20° | 36.9 mm | 43.9 mm | 15.71° | 52.5 mm | 16.8 mm |
| 2× | 2.89° | 5.94° | 41.9 mm | 43.2 mm | 18.79° | 69.0 mm | 22.5 mm |
| 4× | 2.89° | 9.96° | 73.7 mm | 61.5 mm | 28.11° | 133.0 mm | 59.5 mm |

The SkiErg's hip angle changes less per frame than the RowErg's at every
speed, and its shoulder does too except at half speed (18.5 mm against
17.9 mm). Its frame-to-frame change is above the RowErg's at every speed.
**This is open.** The cause is the hinge late in the pull: the closed
hand's arm runs out of reach at step 458, and the trunk takes over the
hand's travel inside one frame (0 to 2.7° in five steps of 2000). Nothing
is smoothed: smoothing in time needs state the solver does not have, and a
hand that opens with the pole (Layer C) removes the cause. With the pole
free to pivot in every phase the hinge was at most 1.10° and the change at
half speed 12.3 mm, against 5.7 mm for the RowErg and 7.1 mm for the web
reference rig's SkiErg.

### Dense 2000-step sweep (measured 2026-12-02)

Pinned by `closure_residuals_and_continuity_over_the_dense_sweep` and
`no_wrist_or_shoulder_jumps_over_the_dense_sweep`, with
`the_web_reference_rig_sweep_is_the_comparison` for the right-hand column.
Residuals are the worst over the sweep. A wrist jump is the largest
movement of a wrist in one step beyond its hand target's own movement.

| | The athlete | The web reference rig |
| --- | ---: | ---: |
| BikeErg hands, feet, pelvis | closed: under 0.1 mm | closed |
| BikeErg wrist jump | 0.00 mm | |
| BikeErg hinge change per step | at most 0.000099 rad | no hinge |
| RowErg feet | 92.4 mm (Phase 6) | 31.3 mm |
| RowErg hands | up to 26.4 mm against the real handle | 4.5 mm against its moved target |
| RowErg wrist jump | 27.3 mm in one step | 25.1 mm |
| SkiErg hands | closed: 6.8e-16 m | 9.0 mm against its moved target |
| SkiErg wrist jump | 17.8 mm in one step | 29.1 mm |
| SkiErg wrist, largest step with its target | 28.7 mm (the target: 20.4 mm) | 40.6 mm |
| SkiErg shoulder, largest step | 4.7 mm | 0.9 mm |
| SkiErg hinge, largest step | 0.61° | no hinge |

The continuity bound is the RowErg's level: no wrist may move more than
28 mm in one step beyond its target, and no shoulder more than that, in
any sport. The BikeErg and the SkiErg are closed and continuous. The RowErg
wrist is at the web reference rig's level; its hands and feet are Phase
6's. Before these corrections the SkiErg read 94.3 mm and a 102.3 mm wrist
jump. The SkiErg rows are the bounded pivot's; with the earlier spin and
tilt reliefs they read 1.2 mm, 8.8 mm, 22.2 mm and 8.8 mm.

The first sweep recorded RowErg hands at 8.4 mm and a 97.3 mm wrist jump.
Both were one defect, found when CI's Linux run read 4.5 mm where macOS
read 8.4 mm. The athlete's right scull hand turns half a turn from the
oar's frame on every frame, and the web's `setFromUnitVectors` port read
some exactly opposite pairs as identical: their `dot + 1` was one ULP of 1
with a zero cross product. The right hand then flipped for single frames
(step 1561 on arm64). `quat_from_unit_vectors` in `rowplay-core` now takes
the half turn there too, and
`opposite_unit_vectors_take_a_half_turn_whatever_their_rounding` pins it.

### SkiErg closed-grip axis and the pole solve's reach (measured 2026-12-03)

One more SkiErg round, on two questions: whether the closed hand's pole
axis is why the loaded wrist is past the range, and why the hinge arrived
inside five steps at step 458. **These figures supersede the SkiErg rows
of the three sections above.** The web reference rig takes neither change.
The 225-float frame is unchanged, and so are the helper counts (RowErg
8/10, SkiErg 10/10, BikeErg 10/10).

**The closed-grip axis.** The pole law held the pole square across the
closed hand. A hand does not hold a handle that way:

- Pheasant, *Bodyspace* (2nd ed., Taylor & Francis 1996), ch. 5, Fig. 5.7:
  "the long axis of a cylindrical handle that is held firmly in the hand,
  makes an angle of 100–110° to the axis of the forearm". With a neutral
  wrist that is 10° to 20° from square.
- Young, "Evolution of the human hand: the role of throwing and clubbing",
  *Journal of Anatomy* 202(1) (2003) 165–174, after Marzke: the handle
  lies in "a cylindrical cavity lying diagonally across the palm".
- Napier's 1956 paper, the usual citation for the oblique power grip, was
  not available to read. Nothing here is attributed to it.
- No published hand-to-pole angle for a ski pole was found.

The angle is not taken from those numbers. It is the athlete's own knuckle
line: the line from the index knuckle to the little finger's, measured in
the hand joint's frame (`Athlete::closed_grip_obliquity`). It is 10.85°
from square, the thumb end toward the fingertips, in both hands. That is
inside Pheasant's 10° to 20°.
`the_closed_grip_angle_is_the_athletes_knuckle_line` pins it. The web
reference rig has no hand calibration and reads 0.

The closed hand now holds the pole at that angle. The strap's pivot is
counted from there (`pole_grip_freedom`'s `oblique`), and the SkiErg
finger closure closes around the pole at that angle
(`Athlete::grip_hand_frame`, `HandFrame::across_the_palm`).

**The wrist, per phase** (dense sweep, both hands, degrees;
`wrists_against_the_normal_range_over_the_dense_sweep`; AAOS range:
flexion 80°, extension 70°, radial 20°, ulnar 30°):

| Phase | Flexion | Extension | Radial | Ulnar | Steps outside | Pole in hand, most |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Plant | 3.6° | 0 | 0 | **69.9°** | 220 of 300 | 10.8° |
| Pull | 29.9° | 0 | 6.1° | **57.4°** | 114 of 240 | 21.8° |
| Release | 19.6° | 4.4° | 20.0° | 0 | 0 of 560 | 70.9° |
| Recovery | 26.1° | 9.0° | 20.0° | 30.0° | 0 of 800 | 74.1° |
| Approach | 3.9° | 0 | 0 | **69.9°** | 51 of 101 | 42.0° |

Before the oblique grip the ulnar deviation was 79.2° in the plant, 67.2°
in the pull and 80.8° in the approach. Steps outside the range fell from
429 to 385 of 2001, and the most past the range from 50.8° to 39.9°.
**The plant and the pull do not come inside the range.**

**What is left, and where it comes from.** It is the web's arm against the
web's pole, not the grip:

- At the plant (step 0) the forearm is 10.8° from the pole (8.9° on the
  web reference rig). The pole is 13.9° from vertical. The grip is 0.208 m
  above the shoulder and 0.442 m ahead of it, the elbow is at 106.6° and
  hangs under the hand (the web's bend hint). A forearm that nearly lies
  along the pole needs about 80° of ulnar deviation on any hand that holds
  the pole near square.
- With the hand closed (steps 0 to 499) the forearm-to-pole angle sweeps
  the ulnar deviation from 69.9° (step 0) to 2.0° (step 345): 67.9°. The
  whole normal range, radial to ulnar, is 50°. So **no fixed closed-grip
  angle holds the loaded phases inside the range**
  (`no_closed_grip_holds_the_loaded_phases_inside_the_range`). Trial
  angles showed it: 25° leaves 54.6° at the plant and puts 12° to 26° of
  radial deviation elsewhere; 55° brings the plant to 17.5° and puts 47°
  to 59° of radial deviation elsewhere. They were trials, and none is in
  the tree.
- Forearm rotation does not help: the hand already turns freely about the
  round shaft, and deviation is what is left after that turn.

The remedy is therefore in the motion: where the elbow sits at the plant,
or the pole's angle there. Both are the web's, and the owner's rule keeps
pole tips, plants and equipment the web's. This stops here.

**What it means for the hand-opening channel.** The channel cannot fix
the plant or the pull: the hand is closed there by design. Its scope is
the release and the recovery, where the pole pivots in the open hand by up
to 70.9° and 74.1° while the fingers still close around it, and the
approach while the hand closes (pivot to 42.0°). It stays a Layer C
requirement for those. The loaded wrist is a separate item.

**The hinge at step 458.** `adapt_targets`' pole solve kept the grip
inside the arm's reach less 0.02 m, and that reach counts the wrist-to-grip
offset in line with the arm. A hand closed across a pole is not in line.
Late in the pull the grip sat up to 11.9 mm past what the closed hand
reaches, and the hinge (the smallest angle that lets the arms close) took
the difference inside five steps. The pole solve now shrinks its reach, by
bisection, to the largest one at which the solver's own first arm solve
closes (`ski_one_arm_demand`). The grips move on 53 of 2001 steps (461 to
527). Nothing is smoothed.

| SkiErg hinge by phase (it only extends the trunk) | Before | Now |
| --- | ---: | ---: |
| Plant | 0 | 0 |
| Pull | up to 2.90° | 0 |
| Release | up to 1.10° | up to 1.10° (steps 656 to 720) |
| Recovery, approach | 0 | 0 |

**Per rendered frame** (`the_skierg_per_frame_against_the_rowerg`, as
above):

| Speed | SkiErg hinge | SkiErg hip angle | SkiErg shoulder | SkiErg change | RowErg hip angle | RowErg shoulder | RowErg change | Web rig SkiErg shoulder | Web rig SkiErg change |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.5× | 1.10° | 1.26° | 9.3 mm | 12.3 mm | 8.75° | 17.9 mm | 5.7 mm | 9.7 mm | 7.1 mm |
| 1× | 1.10° | 2.51° | 18.6 mm | 13.9 mm | 13.01° | 35.4 mm | 11.6 mm | 19.4 mm | 14.8 mm |
| 1.5× | 1.10° | 3.76° | 27.8 mm | 21.3 mm | 15.71° | 52.5 mm | 16.8 mm | 29.1 mm | 22.6 mm |
| 2× | 1.06° | 5.01° | 37.1 mm | 28.2 mm | 18.79° | 69.0 mm | 22.5 mm | 38.7 mm | 29.9 mm |
| 4× | 1.01° | 9.96° | 73.7 mm | 61.5 mm | 28.11° | 133.0 mm | 59.5 mm | 76.9 mm | 65.1 mm |

- Hip angle and shoulder: below the RowErg's at every speed, and the test
  asserts it.
- Frame-to-frame change: **still above the RowErg's at every speed, so the
  target is not met on this measure.** From 1× up the SkiErg's figure is
  below the web reference rig's own, which has no hinge: it is the web's
  motion. At 0.5× it is not: 12.3 mm against the rig's 7.1 mm, and it is
  the hinge in the release (step 663.9).

**The hinge that is left** is in the release only, at most 1.10°, and it
still arrives quickly (0 to 0.99° in about four steps). The pole solve
cannot remove it. In flight the web places the pole tip from its own rig's
hand, and that tip is farther from the athlete's shoulder than the pole's
length plus the arm's reach (1.984 m against 1.37 m + 0.609 m at step
663). No grip on that pole is inside the reach, so the trunk moves.
Deriving the flying tip from the athlete's hand would remove it, and it
would change a pole tip, which the owner's rule keeps the web's bit for
bit. **It needs an owner decision.** It concerns flying tips only: a planted
tip is on the course and would stay the web's.

**Dense sweep, SkiErg rows now:** hands closed (7.0e-16 m); wrist jump
17.8 mm; wrist, largest step with its target 28.8 mm; shoulder, largest
step 2.1 mm (4.7 before); hinge, largest step 0.31° (0.61° before); hip
angle 62.1° to 105.4°.

**Fourth capture on macOS (2026-12-03, SkiErg only).** The 11 SkiErg
samples were captured again, light Medium and dark High
([evidence](evidence/blender054-macos/README.md), `oblique-grip/`). These
rows supersede the SkiErg rows of the third capture below. RowErg and
BikeErg were not captured again: neither change touches them (the oblique
grip and the pole solve are the SkiErg's only), and their rows stand.
Light and dark give the same skin distances.

| Sample | Step | Helpers | Palm gap | Finger gap | Fingers inside the grip |
| --- | ---: | --- | ---: | ---: | --- |
| SkiErg approach | 1900 | 10/10 | 0 | 0 | 8–24 %, to 14.4 mm |
| SkiErg plant | 0 | 10/10 | 4.2 mm | 0 | 20–24 %, to 15.0 mm |
| SkiErg pull | 300 | 10/10 | 4.2 mm | 0 | 20–24 %, to 15.0 mm |
| SkiErg release | 540 | 10/10 | 3.8 mm | 0 | 20–24 %, to 15.0 mm |
| SkiErg recovery | 1100 | 10/10 | 4.7 mm | 0 | 20–24 %, to 14.8 mm |
| SkiErg `ski-pull-ulnar` | 440 | 10/10 | 4.6 mm | 0 | 20–24 %, to 15.0 mm |
| SkiErg `ski-reach` | 462 | 10/10 | 4.0 mm | 0 | 20–24 %, to 15.0 mm |
| SkiErg `ski-release-pivot` | 651 | 10/10 | 0 | index 0.5 mm, pinky **4.8 mm** | 0–44 %, to 15.9 mm |
| SkiErg `ski-hinge` | 663 | 10/10 | 0 | index 0.3 mm, pinky **3.9 mm** | 0–51 %, to 16.0 mm |
| SkiErg `ski-pivot` | 1294 | 10/10 | 0 | pinky **4.1 mm** | 0–32 %, to 13.8 mm |
| SkiErg `ski-ulnar` | 1999 | 10/10 | 4.2 mm | 0 | 20–24 %, to 15.0 mm |

With the hand closed around the oblique pole every finger touches, and the
palm is 3.8 to 4.7 mm off the pole (5.2 to 5.9 mm with the square grip).
Where the pole pivots in the open hand the fingers still do not follow it.
The wrist at the plant is visibly bent in the captures, as the table of
angles says. It is a measurement, not acceptance.

### SkiErg pole pivot and oblique grip reverted (owner decision, 2026-12-03)

**This supersedes the SkiErg figures of the two sections above ("SkiErg
pole grip, wrist range and the bounded pivot" and "SkiErg closed-grip axis
and the pole solve's reach"), the SkiErg rows of the dense sweep, and the
third and fourth macOS captures' SkiErg rows.** They stay as the record of
what was tried.

The owner judged the SkiErg hand visually wrong: turned along the pole,
with the thumb toward the snow tip. Orientation checks were added
(`crates/rowplay-viewmodel/tests/athlete_checks.rs`) and run at three
commits. They found the cause in the pole's pivot in the open hand, not in
the oblique grip:

| Check (2001 steps, both hands) | Before the pivot | With the pivot, before the oblique grip | With the pivot and the oblique grip |
| --- | --- | --- | --- |
| Thumb toward the top of the pole | thumb itself just below level on 44 steps (595 to 638) | fails on 694 steps: thumb down the pole on 607 to 916, its base below the little finger's knuckle on 1263 to 1646 | the same steps |
| Shaft leaves the hand on the little-finger side | passes | fails on 567 steps | the same steps |
| Little finger on the tip side; palm toward the shaft | pass | pass | pass |
| Forearm roll outside 80° of pronation or supination | 611 steps | 595 | 604 |
| Wrist, steps outside the AAOS range | 1729 | 429 | 385 |

No sign was inverted. With the pole pivoted by up to 74° the hand lay along
the pole: in the release the fingers and the open thumb pointed to the tip,
and in the recovery the shaft ran along the wrist.

The owner decided (2026-12-03): **a correct fist with an over-bent wrist
is a smaller error than a hand turned along the pole.** The three grip
commits are reverted ("revert: take the pole pivot and the oblique grip
back out of the SkiErg hand"), and the owner will pose the grip by hand
(below). No other numeric fix is looked for.

- The oblique grip went with the pivot. It was built on the pivot's grip
  law. With only the pivot switched off in that law the orientation checks
  pass, but the hands are left up to 160 mm open and the hip hinge reaches
  20°. That was a trial and is not in the tree.
- The SkiErg hand is the web's law again (its spin and tilt reliefs).
- `rotation_between` keeps no dead zone (its own change). With it the hands
  close to rounding, where this law left them 1.2 mm open before.
- The tests that went with the revert: the athlete's own
  `wrists_against_the_normal_range_over_the_dense_sweep`,
  `the_skierg_per_frame_against_the_rowerg`,
  `no_closed_grip_holds_the_loaded_phases_inside_the_range` and
  `the_closed_grip_angle_is_the_athletes_knuckle_line`. The wrist range is
  now checked in `athlete_checks.rs`, for every sport.

**The checks now** (dense sweep, arm64):

| Check | The athlete | The vendored athlete on `main` |
| --- | --- | --- |
| Shaft on the little-finger side | passes at every step | passes |
| Little finger on the tip side; palm toward the shaft | pass | pass |
| Thumb toward the top of the pole | **fails on 44 steps, 595 to 638**: the thumb itself is just below level (cosine to the pole at worst -0.03, step 616). Its base and the hand's thumbward axis stay up the pole | passes: the thumb's cosine is at least +0.10 (step 586) |
| Forearm roll | outside on 611 steps (170 to 534, 1268 to 1513); it runs the whole turn | outside on 597 steps (163 to 525, 1308 to 1541); it runs the whole turn |

The thumb's dip is left failing in the test. It is the same place in the
cycle on both athletes (the start of the release). At each athlete's own
worst step the modelled thumb is about 2° below level and the vendored
one about 6° above it; the two worst steps differ (616 and 586). The forearm roll is the web's
motion on both: the bend hint lifts the elbow level with the hand through
the pull while the hand keeps its thumb up the pole.

**The over-bent wrist is open.** Per phase, both hands, degrees (AAOS
range: flexion 80°, extension 70°, radial 20°, ulnar 30°):

| Phase | Flexion | Extension | Radial | Ulnar | Steps outside | `main`'s athlete: extension, radial, ulnar; steps outside |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Plant | 37.1° | 2.2° | 0 | **69.2°** | 241 of 300 | 47.4°, 0, 65.1°; 285 |
| Pull | 13.1° | **125.9°** | 0 | **64.2°** | 152 of 240 | 126.1°, 30.6°, 54.6°; 150 |
| Release | 11.0° | **139.8°** | **82.3°** | **39.0°** | 530 of 560 | 108.1°, 68.8°, 22.6°; 357 |
| Recovery | 36.3° | 46.9° | 9.8° | **76.5°** | 705 of 800 | 86.2°, 0, 65.4°; 773 |
| Approach | 7.7° | 4.2° | 0 | **67.5°** | 101 of 101 | 41.7°, 0, 64.0°; 101 |
| Whole cycle | 37.1° | 139.8° | 82.3° | 76.5° | 1729 of 2001 | 126.2°, 68.8°, 65.4°; 1666 |

Where the deviation is near 90° the flexion reading is not defined, so
read the extension figures of the release with that in mind.

**Other SkiErg figures now** (dense sweep): hands closed to rounding; hip
hinge -8.3° to 0 in the pull, -12.0° to 0 in the release, 0 to 6.4° in the
recovery, 0 to 6.2° in the approach; wrist jump 8.8 mm beyond its target
and 22.5 mm with it; shoulder 8.8 mm in one step; hinge 1.19° in one step;
hip angle 62.4° to 105.4°.

**Not recaptured.** There is no macOS capture of this tree. The second
capture (`ski-rerun/`) is of the same hand law with the hands still 1.2 mm
open. The helper counts are unchanged (SkiErg 10/10).

**The owner's poses.** `rowplay-athlete.blend` carries two pose actions and
a pole reference per hand, at the solver's output for the plant (step 0)
and the release (step 651). `tools/blender/README.md`, "Posing the SkiErg
grip", says what to move and how to export. The export
(`authored/sources/rowplay-athlete-ski-grip.json`) is not read by the
solver.

### SkiErg thumb, plant and release (owner decisions, 2026-12-03, latest)

**This supersedes the thumb row of the checks above.** The SkiErg hand is
still the web's law, and no pivot is in the tree.

**Thumb.** The closure's web opposition (1.75 rad) folds the thumb toward
the tip, on the web's hand and on this athlete's. For a modelled athlete
the SkiErg thumb's opposition is now derived
(`grip::athlete_closure_options`, `ski_thumb_toward_the_grip_top`): the
thumb is laid along the pole toward the top of the grip and turned toward
it until the closure's own solve puts its pad on the surface (about
-0.67 rad on this athlete). Nothing is fitted. The web reference rig keeps
the web's value. `athlete_checks.rs` now reads the thumb as drawn, with the
closure laid over the pose, and
`the_skierg_thumb_is_toward_the_top_of_the_pole` passes at every step with
all three of its clauses: the thumbward axis, the thumb's base above the
little finger's knuckle, and the thumb itself up the pole.

**Forearm roll reference.** The roll is read from the clinical measuring
position (elbow at 90°, thumb up; Norkin and White, as summarised by
Physiopedia), not from the rig's rest pose.
`the_forearm_roll_reads_from_the_thumb_up_neutral` turns the athlete's hand
by 0, ±45 and ±80° in that position and reads the turn back to within
2.36°, a constant offset between the knuckle plane and the hand's
calibrated axes.

**Grip angle for the pose scans.** The Blender pose scans held the pole at
27° from the hand's transverse axis. That angle was chosen from within the
15–30° range of Buchholz and Armstrong (1992), *J Biomech* 25(2):149–162,
diagonal volar grasp. The paper does not print a measured angle. The
scans are not in the tree; the solver does not use the angle.

**Plant: accepted inside the ranges at about 80° supination (owner
decision).** With the derived thumb, the plant is inside the wrist ranges
with the forearm roll at -79.7°, at the edge of the range. This is a known
limit, and `main`'s athlete shares it. The pole stays 1.37 m, 73 % of the
athlete's 1.876 m stature, against about 83 % for the classic fitting rule
(Phase 6's visual list, with its sources marked as search summaries).

**Release: the strap pivot was tried again and taken out (owner
decision).** The pivot turned the pole in the opening hand by up to
(1 − pole contact) × 90°, spent only on wrist deviation past the range,
with a forearm settled between the hand law and the arm. Against the tree
without it, over the dense sweep:

| Check | With the pivot | Without it |
| --- | --- | --- |
| Largest wrist move in one step | **140 mm** (bound fails) | passes |
| Hands off the grip in the release | **8.7 mm** (hinge test fails) | closed |
| Thumb toward the tip | **84 steps** (553 to 620, 633 to 648) | passes |
| Little finger above the index finger | **59 steps** (556 to 614) | passes |
| Shaft along the fingers or the wrist | **721 steps** (511 to 870, 1275 to 1635) | passes |
| Right wrist outside the range in the recovery | 3 of 1311 steps | 1186 of 1311 |

At the release onset (steps 532 to 560) the hand's in-palm angle passes
through ±180° while the strap's share rises from 0.44 to 0.92. A pivot that
is a function of the step alone must jump there, whatever its law. A pivot
that keeps state from step to step would break seeking and scrubbing: the
replay gives the same pose for a step however it got there. The pivot also
brought back the shaft along the hand, which the owner had rejected. Any
fix at the release needs a different design, to be decided in Layer C. The
patch is kept outside the tree.

**The wrist now, right hand, by the pole's strap channel** (degrees; AAOS
range: flexion 80, extension 70, radial 20, ulnar 30; elbow as flexion from
straight; the largest wrist move in one step with its target's move):

| Phase | Steps | Flexion | Extension | Radial | Ulnar | Outside the range | Elbow, largest | Wrist move |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plant and pull (hand closed) | 0–490 | 37.0 | 76.4 | 0 | 69.2 | 343 of 491 | 102.3 | 10.6 mm |
| Release (strap's share rising) | 491–575 | 0 | **139.8** | 25.5 | 64.2 | 85 of 85 | 41.1 | 13.5 mm |
| Recovery (strap carries the pole) | 576–1886 | 36.3 | **135.2** | **82.3** | **76.5** | **1186 of 1311** | **160.9** | 22.5 mm |
| Approach (hand closing) | 1887–2000 | 7.7 | 4.3 | 0 | 67.5 | 114 of 114 | 76.3 | 5.6 mm |

The recovery's elbow flexion past 145° is the motion's, and it was there
before these changes. The both-hands table above, by the motion's phases,
holds the same worst figures (1729 of 2001 steps outside). The release's
139.8° extension, the recovery's 1186 steps and the elbow are open
defects, carried to Layer C.

**Round 6 (native macOS, 2026-12-03).** The plant and the release in the
chase, front and side views and both hands
([evidence](evidence/blender054-macos/README.md), "Round 6"). The helpers
read 10/10, and the fingers and the palm reach the pole. **The thumb's
rendered skin is 11.4 to 26.7 mm off the pole** while its helper's pad is
on the surface; with the web's folded thumb the skin passed into the pole.
Carried to Layer C.

## Layer B rerun on macOS (measured 2026-12-02)

This is macOS evidence only (Apple M5, cocoa + Metal, Qt 6.11.2, a 2x
display): [evidence and reproduction](evidence/blender054-macos/README.md).
It is a measurement, not acceptance. Layer C has not started.

The instrument holds: the native hand masks match the CPU-skinned
silhouettes at IoU 0.9948 or better over 28 masks, and no hold ran out its
bound. Rendered-skin contact, for the worse hand:

| Phase | Helpers | Palm gap | Finger gap | Fingers inside the grip |
| --- | --- | ---: | ---: | --- |
| RowErg catch | 8/10 | 2.5 mm | 0 | 45–65 %, to 22.9 mm |
| RowErg mid-drive | 8/10 | 0 | 0 | 41–69 %, to 22.9 mm |
| RowErg finish | 8/10 | 0 | 0 | 20–44 %, to 13.6 mm |
| RowErg half-slide | 8/10 | 0 | 0 | 42–71 %, to 23.0 mm |
| SkiErg approach | 10/10 | 5.4 mm | 0 | 19–34 %, to 13.9 mm |
| SkiErg plant | 10/10 | 3.3 mm | 0 | 18–24 %, to 15.1 mm |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 19–25 %, to 14.6 mm |
| SkiErg release | 10/10 | 0 | **9.2–24.6 mm** | none |
| SkiErg recovery | 10/10 | 5.4 mm | 0 | 19–24 %, to 14.6 mm |
| BikeErg top | 10/10 | 13.1 mm | 0; pinky 2.9 mm | 1–20 %, to 13.6 mm |
| BikeErg quarter | 10/10 | 13.1 mm | 0; pinky 0.5 mm | 2–17 %, to 12.3 mm |

- The BikeErg skin reaches the hoods. Before the hip hinge the nearest
  finger was 35.5 mm (top) and 48.5 mm (quarter) away, on Linux. The
  conservative reach bound, which fell short by at least 18.8 mm, now
  exceeds the hood's distance by at least 141.0 mm.
- The SkiErg holds the grip in four of five phases. At the release the
  fingers are 9.2 to 24.6 mm off it (109.9 mm before): that phase is in the
  window where the arm's usable reach runs out.
- The RowErg skin touches in every phase, as before. The thumb stays open.
- In every closed phase the fingers pass into the grip, on the RowErg to
  the handle's axis. The helper chains close on the grip's surface and the
  skin around them is thicker than they assume. Layer C owns that
  calibration. Nothing is fitted here.
- The SkiErg release reads 10/10 helpers with every finger off the grip:
  helper counts do not prove skin contact.
- Deformation is unchanged and still needs refinement (torso, upper arms,
  digits, palms).

### Third capture on macOS (2026-12-02, the pole grip and the worst steps)

(Its SkiErg rows are superseded by the fourth capture above. Its RowErg
and BikeErg rows stand.)

All three sports were captured again, light Medium and dark High, with
seven worst-step samples beside the 11 phases
([evidence](evidence/blender054-macos/README.md), `pivot-bound/`). **These
rows supersede every row of the two tables around this section**: the
hands of all three sports moved (the forgiven-shortfall correction above),
and the SkiErg grip law changed. Light and dark agree to 0.05 mm.

| Sample | Helpers | Palm gap | Finger gap | Fingers inside the grip |
| --- | --- | ---: | ---: | --- |
| RowErg catch | 8/10 | 0 | 0 | 30–48 %, to 16.9 mm |
| RowErg mid-drive | 8/10 | 0 | 0 | 27–50 %, to 14.6 mm |
| RowErg finish | 8/10 | 0 | 0 | 20–44 %, to 13.6 mm |
| RowErg half-slide | 8/10 | 0 | 0 | 42–71 %, to 22.6 mm |
| RowErg, largest radial deviation (step 731) | 8/10 | 0 | 0 | 19–44 %, to 13.6 mm |
| RowErg, largest hand residual (step 1731) | 8/10 | 0 | 0 | 41–64 %, to 22.8 mm |
| SkiErg approach (pivot 34.5°) | 10/10 | 0 | 0 | 8–23 %, to 14.3 mm |
| SkiErg plant (ulnar 79.2°) | 10/10 | 5.6 mm | 0 | 19–25 %, to 14.6 mm |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 19–25 %, to 14.6 mm |
| SkiErg release | 10/10 | 5.8 mm | 0 | 19–24 %, to 14.6 mm |
| SkiErg recovery | 10/10 | 5.2 mm | 0 | 19–24 %, to 14.6 mm |
| SkiErg, largest ulnar deviation in the pull (step 434) | 10/10 | 5.9 mm | 0 | 19–25 %, to 14.6 mm |
| SkiErg, arm out of reach (step 462) | 10/10 | 5.9 mm | 0 | 19–24 %, to 14.6 mm |
| SkiErg, largest pivot in the release (step 651, 70.9°) | 10/10 | 0 | 0; pinky 5.0 mm | 0–43 %, to 15.8 mm |
| SkiErg, largest pivot (step 1294, 74.1°) | 10/10 | 0 | 0; pinky 4.2 mm | 0–32 %, to 14.3 mm |
| SkiErg, largest ulnar deviation (step 1999, 80.8°) | 10/10 | 5.3 mm | 0 | 19–24 %, to 14.6 mm |
| BikeErg top | 10/10 | 0 | 0; ring 7.3 mm, pinky 16.0 mm | 4–7 %, to 4.3 mm |
| BikeErg quarter | 10/10 | 0 | 0; ring 7.3 mm, pinky 16.0 mm | 4–7 %, to 4.3 mm |

- RowErg: the skin touches in every sample, the two worst steps included.
  The thumb stays open.
- BikeErg: the palm now touches the hood (13.1 mm off before), and the
  ring finger and the pinky do not (the pinky was 0.5 to 2.9 mm off
  before). The helpers read 10/10 all the same.
- SkiErg with the hand closed: every finger touches, with the wrist as far
  as 80.8° into ulnar deviation.
- SkiErg with the pole pivoted: the fingers are still closed around a
  square grip, so the pole crosses them. The pinky is 4.2 to 5.0 mm off
  the pole and up to 43 % of a finger is inside it, with 10/10 helpers.
- Helper counts are solved once per sport switch, in the hand's own frame.
  They did not change, and they cannot follow the pivot.
- No sample is the worst step of the palm gap: skin distances exist only
  for captured samples. 5.9 mm is the largest of these 18.

Open after this capture, and where each goes:

| Open item | Evidence | Goes to |
| --- | --- | --- |
| SkiErg ulnar deviation past the range in the plant, the pull and the approach: up to 80.8°, 429 of 2001 steps | the wrist table above; `ski-wrist-per-step.csv` | Layer C (the hand-opening channel) |
| The SkiErg hand does not open as the pole pivots: pinky 4.2–5.0 mm off, fingers to 43 % inside, 10/10 helpers | `ski-release-pivot`, `ski-pivot` | Layer C (the hand-opening channel) |
| SkiErg hinge arrives inside one frame late in the pull: shoulder change 21.7 mm at half speed (RowErg 5.7 mm) | the per-frame table above | Layer C (the same channel removes the cause) |
| BikeErg ring 7.3 mm and pinky 16.0 mm off the hood with 10/10 helpers | `bike-top`, `bike-quarter` | Layer C (digit calibration) |
| BikeErg ulnar deviation 32.7° at every step, on fixed hoods | the wrist table above | Layer C (contact calibration) |
| Fingers pass into every grip, to 22.8 mm on the RowErg | every row above | Layer C (digit calibration) |
| RowErg radial deviation 36.3° on 179 steps, on the oar handle | the wrist table above; `row-radial` | Phase 6 (the oar fit) |
| RowErg hands 26.4 mm from the handle, feet 92.4 mm from the stretcher | the dense sweep; `row-reach` | Phase 6 |
| Deformation (torso, upper arms, digits, palms) | `deformation.json` | Layer B, before contact calibration |

### SkiErg rerun on macOS (2026-12-02, after the SkiErg corrections)

(Superseded by the third capture above; kept as the record.)

The five SkiErg phases were captured again, light Medium and dark High
([evidence](evidence/blender054-macos/README.md), `ski-rerun/`). The
SkiErg rows of the table above are superseded by these; the RowErg and
BikeErg rows stand.

| Phase | Helpers | Palm gap | Finger gap | Fingers inside the grip |
| --- | --- | ---: | ---: | --- |
| SkiErg approach | 10/10 | 5.3 mm | 0 | 19–24 %, to 14.9 mm |
| SkiErg plant | 10/10 | 3.3 mm | 0 | 18–24 %, to 15.1 mm |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 19–25 %, to 14.6 mm |
| SkiErg release | 10/10 | 0.1 mm | **0** (was 9.2–24.6 mm) | 7–23 %, to 14.0 mm |
| SkiErg recovery | 10/10 | 5.4 mm | 0 | 19–24 %, to 14.6 mm |

- The release gap is gone: every finger touches the grip.
- The helpers read 10/10 with the skin off the grip because the count
  comes from the digit closure, solved in the hand's own frame around the
  grip the hand aims at. The finger rotations are bit-identical in the
  capture with the gap and the one without. With the hand short of the
  pole the closure still closed.
- At the release the wrist is bent past what a wrist does: flexion reaches
  131° and deviation 112°, over 100° for 68 of 2000 steps (the web
  reference rig: 109°, 8 steps). The contract's grip frame sits opposite
  the forearm there. It is recorded as open with deformation.
- Finger penetration is unchanged, and Layer C's.

## Candidate findings and remaining work

The [bounded native evidence](evidence/blender054/README.md) retains the
exact transform palettes, raw masks, material state, per-digit measurements
and conservative reach proof. [Validation](evidence/blender054/validation.txt)
records 603 passing Qt-free tests, passing fmt/clippy/assets/export tests,
and the unchanged failing full Qt acceptance assertion.

![Native BikeErg reach blocker](evidence/blender054/reach-blocker.jpg)

![Native phase deformation comparison](evidence/blender054/deformation.jpg)

| Observable | The old athlete | The athlete (candidate) |
| --- | ---: | ---: |
| Complete exported triangles | 106,256 | 48,632 |
| Complete height, including details/hair | 1.894786 m | 1.875919 m |
| Shoulder joint breadth | 480.000 mm | 440.382 mm |
| Upper-arm joint length | 390.141 mm | 288.142 mm |
| Forearm joint length | 374.940 mm | 258.560 mm |
| Left hand PCA extents (open hand, including spread thumb) | 148.814 × 138.441 × 55.625 mm | 213.210 × 160.561 × 59.435 mm |
| Left palm extents in that hand basis | 87.171 × 90.435 × 55.625 mm | 130.700 × 95.268 × 59.435 mm |
| Thigh joint length | 491.471 mm | 474.109 mm |
| Shin joint length | 479.427 mm | 427.428 mm |
| Single-influence source/export vertices | 71.6% (the old athlete's export) | 28.895% (saved source) |
| Ski recovery shoulder rest area compressed below half | 26.42% | 1.86% |
| Ski recovery upper-arm rest area compressed below half | 13.28% | 4.50% |
| Ski pull shoulder rest area compressed below half | 0.54% | 11.99% |
| Row mid-drive upper-arm rest area compressed below half | 0.10% | 6.99% |
| Actual Qt material roles | one uniform active material | eight independent static roles |

The reviewed base's left-hand PCA extents are 192.691 × 145.108 × 53.715 mm.
The athlete's dimensions are the uniform 1.106488485 scale of those source
dimensions; it does not repeat the old athlete's short/broad hand retarget.
PCA breadth includes the spread thumb and must not be misreported as central
palm breadth. The two weight percentages use different seam duplication
bases and are labelled accordingly. Deformation regions use the historical
dominant-bone labelling rule; changes in weights move region boundaries, so
the native images remain necessary alongside these statistics.

The candidate improves the old athlete's worst recovery collapse but is
**not accepted**: elbow creases, some shoulder/hip compression and hand
webbing remain. The weight audit finds 703 exported vertices with >1%
contralateral thigh or clavicle influence beyond 50 mm from the midline.
Some central torso sharing is plausible, but the hip transitions need
refinement. A bounded local weight-smoothing trial increased the
stressed-region compression fraction (for example row catch 9.38% to 10.24%
after six passes); it was rejected without changing the saved source. No
quality claim follows from reducing the single-influence percentage.

Initial contact diagnostics are deliberately **not final tolerances**:

| Phase | Helpers | Left/right palm distance to actual equipment |
| --- | --- | --- |
| Row catch | 8/10 | 2.54 / 2.15 mm; digits penetrate the cylinder envelope by up to 22.9 mm |
| Row finish | 8/10 | near zero; palm penetrates the cylinder envelope by 16.5 mm |
| Ski plant | 10/10 | 5.25 / 5.32 mm |
| Ski approach | 10/10 | 64.54 / 64.39 mm |
| Ski release | 10/10 | 65.71 / 66.83 mm; release semantics must be considered before final interpretation |
| Bike top | 10/10 | 69.67 / 71.63 mm |
| Bike quarter | 10/10 | 83.18 / 83.19 mm |

These sampled minima have a ≤1 mm surface-cover bound and use exact
point-to-equipment-triangle distance. Zero minimum can mean intersection,
not successful wrapping. Signed cylinder values are explicitly proxy
diagnostics, not signed distance to the complete irregular equipment mesh.
The full per-digit tables preserve both quantities. Final flesh radii,
closure limits, wrist comfort, thumb placement and contact tolerances have
not been selected. This candidate is not the Phase 6 athlete freeze.

Qt materials were inspected in native Linux Wayland/OpenGL, Medium/light
and High/blue-hour, with normal and close views. All eight roles retain
their source PBR values and albedo; iris colour uses the eye role. No maps
or emission are present. High-tier self-shadow artefacts and the remaining
deformation defects preclude a final visual acceptance claim. These are
Linux results, not macOS/Windows pixel verification.
