# Blender Phase 5.4 — replacement athlete

Status: **blocked at Layer B acceptance**. Phase 5.4 is **not complete**.
Layer C has not started. ADR 0019's approved Route 3A is used; Route 4 has
not been invoked. The draft asset is a reviewable candidate, not an accepted
final athlete. No additional architectural decision is implemented.

The source decision was renumbered from ADR 0018 to ADR 0019 when this stack
was rebased onto `main` on 2026-12-02; `main` had taken 0018 for the Plasma
decision. The retained evidence under `docs/evidence/blender054/` is pinned
by hash and keeps the number and the commit identifiers it was recorded
with. They name the same decision and the pre-rebase commits.
The pre-rebase heads are kept on GitHub as `archive/05a-pre-rebase-a6fe62d`
and `archive/05b-pre-rebase-d094b4d`, so the evidence's pinned commit
`5f7f0c6` stays reachable. It is not an ancestor of the rebased branch: the
capture tool's ancestry check will ask for new captures, and none has been
taken since the rebase.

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

The measurement uses the same current Qt palette whose 22 light-scheme
hand silhouettes agree with CPU linear skinning (minimum IoU 0.987858).
The final committed evidence records the repeat capture's exact values.
The bound assumes the measured .blend/weights and the fixed shoulder
position; it is not a claim that every conceivable human mesh is unable
to reach this bike. Source overlays place the new shoulder inside the
actual deltoid volume, and elbow/wrist on the anatomical boundary loops.
V4's old source shoulder marker lies above the shoulder surface. Moving
the new bone there or stretching the forearm to V4's 374.940 mm would
repeat the very adaptation this route was meant to replace.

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

`assets/replay/authored/rowplay-athlete-v5.blend` is the modelled source.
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
The source SHA is required explicitly, and an incorrect SHA fails before
the source is opened. Ordinary Cargo builds need only committed outputs.

The 19 semantic animation channels retain the immutable V4 key times and
motion graph, expressed in the fitted bones' bases. V4's node TRS contains
an initial animated pose; its actual semantic inverse-bind rotations are
identity. The exporter verifies that premise. The Rust test compares the
animated world skin rotation deltas against those actual binds, including
between keys. Using V4's node TRS as its bind pose is an instrument error.

V4 is the athlete the app runs. Ordinary builds convert and package V4, as
on `main`. A build with the `athlete-v5` feature of `rowplay-app` converts
and packages V5 instead (`cargo test -p rowplay-app --features athlete-v5`;
`ROWPLAY_CARGO_FEATURES=athlete-v5` for the packaging scripts). The first
version of this branch ran V5 unconditionally; that was withdrawn on
2026-12-02 because V5 is not accepted. For V5, build-time static material
properties bind the
eight explicit roles to the existing Theme colours while preserving the
source's PBR values and albedo. No runtime discovery or new frame crossing
is introduced. V4 bytes are unchanged. `build.rs` checks that the GLB and
contract it reads come from one export. Historical schema/type identifiers remain for
compatibility; the source/output asset identity is explicitly V5.

## Native evidence in progress

`capture_athlete_v5.py` reuses the Phase 5.1 transform recorder and Phase
5.2 material inventory without changing either historical instrument.
It requires committed inputs, verifies instrument ancestry, selects only
the current Cargo invocation's exact executable/OUT_DIR, pins their bytes,
and verifies all eight actual Qt materials. Captures cover all established
Row/Ski/Bike phases, two schemes and Medium/High tiers.

Initial Qt loading succeeded. The existing quick gate rejects the new
RowErg helper count (8/10 against the legacy 10/10 assertion). This is an
open calibration result, not a reason to change a threshold or claim skin
contact. Native geometry/material acceptance must precede Layer C.

The corrected seat/pelvis baseline and every equipment asset/transform
remain fixed. Phase 6 fit and Phase 7 water work have not started.

### RowErg thumb closure: open until Layer C (measured 2026-12-02)

The 8/10 RowErg helper count is both thumbs. All eight fingers close. Each
thumb stops 14.6 mm inside the flat handle-end stop.

The cause is a web constant that describes V4's thumb, not a pivot or length
error in the V5 helpers. The scull contract opposes the thumb by 0.3 rad from
its rest pose (`SCULL_THUMB_OPPOSE`). V4's thumb root helper sits part-way
along the thumb with a 23.9 mm first segment; the angle moves the knuckle
6 mm and leaves it 0.9 mm inside the stop, in the 4 mm contact band. V5's
root helper is at the anatomical thumb base with a 54.5 mm first segment.
The same angle moves the knuckle 14 mm, to 14.6 mm inside the stop.

The owner's rule for a per-athlete value: derived from V5's measured thumb,
stored in the V5 contract, and one value for all three sports. No such value
exists:

| Sport | Web opposition | V5 thumb closes for opposition in | V5 at the web value |
| --- | ---: | --- | --- |
| RowErg | 0.30 rad | at or below 0.08 rad | open, -14.6 mm both hands |
| SkiErg | 1.75 rad | 1.558 to 1.984 rad | closed, 0.0 mm |
| BikeErg | 1.56 rad | 1.524 to 1.997 rad | closed, +0.9 / +0.7 mm |

An offset of the rest opposition needs at least 0.22 rad for RowErg and at
most 0.036 rad for BikeErg. A scale of the web angle needs at most 0.27 for
RowErg and at least 0.89 for SkiErg. The scale derived from the measured
first thumb segments (V4 over V5, 0.44) closes none of RowErg. So no value
is added to the contract, and the thumb closure stays open until Layer C.
`crates/rowplay-viewmodel/tests/athlete_v5.rs` records the search and pins
both athletes' counts: the web's counts for V4 (RowErg 10/10, SkiErg 8/10,
BikeErg 10/10), and V5's own (RowErg 8/10 with the thumbs open, SkiErg
10/10 because V5's pinkies reach the pole grip, BikeErg 10/10). Helper
counts say where the chains stop; they do not prove skin contact.

## Part 3 memo: what proportions the contact contract is built around (measured 2026-12-02)

Status: measurement and prototypes only. Nothing below is applied. The
prototypes ran in a throwaway worktree at this branch's head and are not
committed. The owner decides.

Method and limits:

- The numbers come from a test harness that drives the committed
  `PoseSolver` with both athletes over 100 steps of each sport's fallback
  stroke (30 spm), and over the 128 RowErg samples of
  `replay-rig-phase-parity.json`.
- A prototype changes one input to that solver: the skeleton's translations
  (scale, arm length), a clip rotation channel (posture), or a contact target
  (equipment). No `.blend` was changed and nothing was re-exported.
- So these are skeleton results. They say where the solver's hand and foot
  contacts close. They do not prove skin contact, and no capture was taken:
  the Mac's screen was locked for the whole session, and offscreen draws no
  Quick 3D.
- "Closed" means a hand residual no worse than V4's own worst in the same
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

ANSUR measures surface landmarks. The rigs hold joint centres. The V5 skin
over the shoulder is 54.2 mm above the shoulder joint, so both are given
where they differ.

| Length (mm) | V4 | V5 | ANSUR II mean, scaled to V5's stature |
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

| Ratio to stature | V4 | V5 | ANSUR II |
| --- | ---: | ---: | ---: |
| Shoulder to wrist (skin landmark) | 0.401 | 0.318 | 0.338 |
| Shoulder to wrist (joint centres) | 0.404 | 0.291 | |
| Span | 1.116 | about 1.07 | 1.033 |
| Leg | 0.512 | 0.481 | 0.471 |

Is V4's 765 mm arm anatomically plausible? **No, not as a
shoulder-to-wrist length.** At V4's stature the survey mean is 640 mm with
a standard deviation of about 33 mm, so V4 is about 3.6 standard deviations
long. V4 gets there with a hand that is half length: 102 mm from wrist to
fingertip against an expected 208 mm. Its shoulder-to-fingertip length
(876 mm) and its span (2.114 m, ratio 1.116, about 1.7 standard deviations
high) are those of a long-limbed person. In effect V4's wrist joint sits
where a real hand's knuckles are. The contract then grips 42.7 mm beyond
that wrist, 808 mm from the shoulder.

V5's arm is within the normal range and on the short side: 597 mm against
633.5 mm expected for its stature, about 1.1 standard deviations short. Its
hand length matches the survey. Its solver reach is 629 mm.

The web's own rig constants show what the contract assumes. The SkiErg rig
records `upperArmLength` 0.49 and `forearmLength` 0.47 for a
`standingHeight` of 1.64 (`replay-current-main-equipment.json`): a 0.96 m
arm, 0.585 of stature. The RowErg oar law uses 0.39 + 0.38. **The contact
contract is built around a mannequin's reach, not a person's.** A
mean-proportioned adult of V5's stature would have a solver reach of about
663 mm, still about 145 mm short of the contract's 808 mm.

### 2. The gaps, all three sports

Worst residual over the cycle, same posture and equipment:

| | V4 | V5 |
| --- | ---: | ---: |
| RowErg hands | 4.5 mm | 4.5 mm |
| RowErg feet (legs extended, steps 400–1400) | 31.2 mm | **92.4 mm** |
| SkiErg hands | 2.7 mm | **230.3 mm** (step 500, hands behind the hips); 170.6 mm (step 1900, hands high in front) |
| SkiErg feet | 0.0 | 0.0 |
| BikeErg hands | 0.0 | **161.5 mm** (143.7 to 161.5 over the whole cycle) |
| BikeErg feet | 0.0 | 0.0 |
| Pelvis to its target | 0.0 | 0.0 |

Two entries are new. V5's RowErg feet miss the stretcher by 92.4 mm when the
legs are straight (V5's leg is 69 mm shorter than V4's). V4 itself misses by
31.2 mm there. And the SkiErg gap is larger than the BikeErg gap that this
document's first section reports.

V5's elbow is at its 9.8° extension floor in every failing frame. The
shoulder-to-target distances are 759–764 mm (SkiErg) and 762–780 mm
(BikeErg) against 629 mm of reach.

### 3. RowErg oar angles

The RowErg hands close on V5 only because the oar moves to the hand. The
web's law (`placeArms` in `renderer3dRowAvatar.ts` at the pinned commit)
takes the shoulder and the arm reach from the athlete's own skeleton and
solves the oar yaw to meet that reach. The port does the same. So the oar
angle depends on the athlete by design.

Right oar yaw across the stroke, V5 against V4, both in the port:

| Cycle | V4 yaw (rad) | V5 yaw (rad) | Difference | Handle moved | V5 hand residual if V4's yaw is forced |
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

Over 100 steps the difference is at most 19.6° and 15.2° on average. V5's
catch is about 20° shorter: the blade enters later and the handle sits up to
259 mm nearer the body. The finish agrees. With V4's yaws forced, V5's hands
miss by up to 225.8 mm.

**A finding about the oracle, not about V5.** No fixture records the web
hero athlete's oar yaw. `replay-rig-phase-parity.json` records the web's
procedural rig, whose shoulder comes from the torso, not from the V4
skeleton. Against that fixture the port's own V4 differs by up to 21.7°
(12.2° on average), and its shoulder is up to 240 mm from the fixture's.
V5 differs by up to 34.9°. The pelvis targets agree to 0.00 mm in all 128
samples. So "the web's oar angles" for the hero athlete are not pinned
anywhere. The V4 column above is the port's, and it is the nearest
available proxy. Before any oar fit, a web-derived fixture should record the
hero path's yaw (the `tools/gen-*.mjs` pattern), as AGENTS.md requires for a
mapping that no fixture consumes.

### 4. Options: the smallest change that closes every gap

The 5.0 seat/pelvis reference holds in every prototype except where noted:
the pelvis targets were not touched and the pelvis residual stayed 0.0.

**(a) Scale V5 to a taller athlete.** Scale alone does not close the gaps at
any plausible height.

| Uniform scale | Stature | RowErg feet | SkiErg hands | BikeErg hands | Oar yaw vs V4, max |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.00 | 1.876 m | 92.4 | 230.3 | 161.5 | 19.6° |
| 1.05 | 1.970 m | 42.9 | 211.9 | 139.9 | 16.4° |
| 1.10 | 2.064 m | 0.0 | 198.8 | 119.0 | 13.7° |
| 1.25 | 2.345 m | 0.0 | 113.7 | 0.0 | |
| 1.40 | 2.626 m | 0.0 | 89.1 | 0.0 | 17.7° |

Closing needs ×1.093 (2.05 m) for the RowErg feet, ×1.250 (2.34 m) for the
BikeErg and ×1.63 (3.06 m) for the SkiErg. ×1.05 is already 3.1 standard
deviations above the survey mean stature. Lengthening only the arm closes
the BikeErg at 645 mm (×1.18) and the SkiErg at 732 mm (×1.34): that is
V4's proportion again. Effect on the 5.0 reference: none on the pelvis
target. The sit surface offset (`BIKE_SIT_SURFACE_FROM_HIP_Y`) is fitted to
a body, so a scaled body's skin would sit about 8 mm lower at ×1.05 (an
estimate, not measured on skin). Motion parity: the clips' rotations are
unchanged. The knee range changes (BikeErg minimum flexion 58° to 73° at
×1.05).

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
  property of V5 no longer holds for the trunk and arms.
- The feet were not rechecked under the hinge.

Posture alone does not close every gap.

**(c) Move the equipment.**

- BikeErg: the bar 98.4 mm toward the shoulder (76 mm up, 62 mm back). Along
  one axis: 159.5 mm back, or 145.6 mm up.
- SkiErg: there is no machine to move. The hand path is an authored arc
  sized for the 0.96 m arm. Shrinking it 24.5 % toward the shoulder closes
  it. The poles follow the hand; pole length and plant were not rechecked.
- RowErg: the stretcher 92.5 mm toward the seat closes the feet. The oar
  yaw still differs from V4's by up to 19.6°. Making V5 reproduce V4's yaws
  would need the handles about 213–226 mm nearer the shoulders, a change to
  the oarlock or inboard geometry that was not prototyped.
- 5.0 reference: untouched. Motion parity: the body's motion is unchanged.
  The equipment constants leave the web's values, so the fixtures that pin
  them at 1e-12 (`replay-current-main-equipment.json`) stop being parity
  assertions for those constants. The RowErg items are Phase 6's subject
  ("do not fit the boat twice").

**(d) Combinations.** Remaining change after a scale and an arm length:

| Stature | Arm (joint centres) | RowErg feet | BikeErg: bar shift, or hip hinge | SkiErg arc shrink | Oar yaw vs V4, max / mean |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.876 m | 547 mm (V5 as is) | 92.4 | 98.4 mm, or 15.5° | 24.5 % | 19.6° / 15.2° |
| 1.876 m | 601 mm (+10 %) | 92.4 | 43.5 mm, or 6.9° | 17.3 % | 14.6° / 10.8° |
| 1.970 m | 574 mm | 42.9 | 77.4 mm, or 11.7° | 21.8 % | 16.4° / 13.3° |
| 1.970 m | 631 mm (+10 %) | 42.9 | 19.7 mm, or 3.0° | 14.2 % | 10.7° / 8.7° |
| 1.992 m | 581 mm | 31.0 (V4's own) | 72.5 mm, or 10.9° | 21.3 % | 15.7° / 12.9° |
| 1.992 m | 639 mm (+10 %) | 31.0 | 14.1 mm, or 2.2° | 13.5 % | 10.3° / 8.1° |

No plausible body closes the SkiErg arc or reproduces V4's oar angles. Every
row still needs the SkiErg arc changed.

### 5. Recommendation

Choose (d), and make the athlete the reference instead of the mannequin:

1. Keep V5's anatomy. Do not stretch its arm toward V4's: the survey says
   V4's shoulder-to-wrist length is the implausible one. At most, lengthen
   V5's arm to the survey mean for its stature (about +6 %, 33 mm). That is
   within the modelled-source route, and it is optional.
2. Keep V5's stature, or go to 1.97 m at most. Scale buys little: 5 % of
   stature removes 22 mm of a 162 mm BikeErg gap.
3. BikeErg: take the hip hinge (15.5° for V5 as is). A rider hinges forward
   to reach a bar, the pelvis reference stays, and no equipment moves.
4. SkiErg: shrink the authored hand arc to the athlete's reach (24.5 % for
   V5 as is). The arc's size is a rig constant fitted to a 0.96 m arm; it
   has no physical counterpart to preserve.
5. RowErg: leave the hands. Defer the stretcher (92.5 mm; V4 already misses
   by 31.2 mm) and any oar or oarlock fit to Phase 6, after a web-derived
   hero oar-yaw fixture exists. Accept until then that V5's catch is about
   20° shorter than V4's.

Items 3 and 4 change replay posture and a rig constant. Both are contract
changes that the Phase 5.4 brief does not authorize, so each needs the
owner's decision, and each needs its fixture written first.

The alternative, if the web's motion must be kept exactly, is to stop
fitting an anatomical athlete to this contract and keep V4.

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
([ADR 0020](decisions/0020-contract-adapts-to-the-athlete.md)). It runs only
for a modelled athlete, so only with the `athlete-v5` feature. These are
solver results over 100 steps per sport. Skin contact is Layer B's
measurement, below.

| | Before | With the adaptation |
| --- | ---: | ---: |
| BikeErg hands, worst | 161.5 mm | 0.0 mm |
| BikeErg feet, pelvis | 0.0 mm | 0.0 mm |
| BikeErg hip hinge | none | 20.3° to 22.5° over the cycle |
| BikeErg torso angle from the horizontal | 65° | 44.2° (bound: 40°) |
| SkiErg hands, worst | 230.3 mm | **87.5 mm** |
| SkiErg frames with a hand more than 1 mm open | | **17 of 100** |
| SkiErg pole tips moved | | 0.000 mm; shaft length kept to 1e-6 m |
| SkiErg hand target moved | | up to 247.8 mm |
| RowErg hands / feet, worst | 4.5 / 92.4 mm | unchanged (Phase 6) |

BikeErg: the hinge is larger than the 15.5° skeleton minimum in the memo.
The memo's figure only closed the solver contact with the elbows locked.
The derived law gives V5's arms the same extension V4's have (0.9785 of
reach), so the elbows keep V4's soft bend.

SkiErg: the derived scale is V5's reach over V4's, 0.6286 / 0.8078 = 0.778,
a 22.2 % shrink. The memo's skeleton-only shrink needed 24.5 %. The derived
value does not close every frame. What stays open, per step of 2000 (worst
hand, mm):

| Steps | Phase | Open by |
| --- | --- | ---: |
| 460–540 | end of the push, hands behind the hips | 30.1, 41.0, 43.1, **87.5**, 10.8 |
| 660–740 | hands trailing, start of the recovery | 43.0, 42.3, 41.3, 39.5, 36.1 |
| 860–880 | recovery | 2.7, 1.3 |
| 1840–1920 | hands high in front, before the plant | 1.6, 4.0, 6.5, 9.6, 13.4 |

In those frames the hand target is already inside the arm's nominal reach
(the pole solve caps the shoulder-to-target distance at 608.6 mm). The arm
still falls short because the grip channel sits beside the wrist in those
hand orientations, so the usable reach is shorter than the arm's length
plus the hand offset. V5's wrist-to-channel distance is 82 to 84 mm against
V4's 42.7 mm. This is recorded as open. Closing it needs either a reach
measure that knows the hand's orientation or a change to the wrist budgets,
and each is a further decision.

## Candidate findings and remaining work

The [bounded native evidence](evidence/blender054/README.md) retains the
exact transform palettes, raw masks, material state, per-digit measurements
and conservative reach proof. [Validation](evidence/blender054/validation.txt)
records 603 passing Qt-free tests, passing fmt/clippy/assets/export tests,
and the unchanged failing full Qt acceptance assertion.

![Native BikeErg reach blocker](evidence/blender054/reach-blocker.jpg)

![Native phase deformation comparison](evidence/blender054/deformation.jpg)

| Observable | Historical V4 | V5 candidate |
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
| Single-influence source/export vertices | 71.6% (V4 export) | 28.895% (saved source) |
| Ski recovery shoulder rest area compressed below half | 26.42% | 1.86% |
| Ski recovery upper-arm rest area compressed below half | 13.28% | 4.50% |
| Ski pull shoulder rest area compressed below half | 0.54% | 11.99% |
| Row mid-drive upper-arm rest area compressed below half | 0.10% | 6.99% |
| Actual Qt material roles | one uniform active material | eight independent static roles |

The reviewed base's left-hand PCA extents are 192.691 × 145.108 × 53.715 mm.
V5's dimensions are the uniform 1.106488485 scale of those source dimensions;
it does not repeat V4's short/broad hand retarget. PCA breadth includes the
spread thumb and must not be misreported as central palm breadth. The two
weight percentages use different seam duplication bases and are labelled
accordingly. Deformation regions use the historical dominant-bone labelling
rule; changes in weights move region boundaries, so the native images remain
necessary alongside these statistics.

The candidate improves the worst V4 recovery collapse but is **not accepted**:
elbow creases, some shoulder/hip compression and hand webbing remain. The
weight audit finds 703 exported vertices with >1% contralateral thigh or
clavicle influence beyond 50 mm from the midline. Some central torso sharing
is plausible, but the hip transitions need refinement. A bounded local
weight-smoothing trial increased the stressed-region compression fraction
(for example row catch 9.38% to 10.24% after six passes); it was rejected
without changing the saved source. No quality claim follows from reducing
the single-influence percentage.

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
