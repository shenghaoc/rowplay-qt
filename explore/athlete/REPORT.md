# Athlete refinement: how far can it go?

Exploration report, 2026-12-03. This is not a phase and not a plan. Nothing here
was folded into the `blender/05a`/`05b` stack, the roadmap, the specs, the ADRs,
`MANIFEST.json`, the gates or any committed asset. All work is under
`explore/athlete/` on the local branch `explore/athlete`, which is not pushed.

## Summary

- **The face is where the cheapest large gain is.** Brows, an iris colour and a
  lip tint baked into the athlete's existing vertex colours (`COLOR_0`), plus a
  baked vertex ambient occlusion, change no triangle, no material, no shader and
  no code. The committed exporter accepts the result unchanged. The athlete stops
  reading as a mannequin (panels 3 and 4). The brow tails show the vertex
  resolution (52 brow vertices) as a staircase.
- **Skin shading improves a little, not a step.** A `CustomMaterial` with a
  red-weighted wrap/scatter term and half the specular removes the waxy cheek
  streaks and warms the terminator (dark-quarter R/G 1.215 → 1.340 on the
  SkiErg face). Qt 6.11 has no subsurface scattering, and nothing that a light
  function can do replaces it.
- **Deformation is dominated by linear blend skinning at four joints, and the
  shoulders are as bad as the knees.** At deep flexion 19–36 % of the skin near a
  hinge sits thinner than 0.8 of its rest distance from the bone (table D1).
- **A weights-only pass halves that at zero runtime cost.** Sharpening the hinge
  blend (no new bone, no new data) takes the elbow at the rowing finish from
  22.1 % to 7.9 % and the knee at the SkiErg release from 33.7 % to 16.1 %,
  at the cost of a sharper crease (1–2.5 % of forearm/shin area stretched over
  2×). The committed exporter accepts it unchanged.
- **Corrective shapes work end to end in Qt 6.11**, from Blender shape keys
  through glTF and balsam to angle-driven morph weights, but five committed
  checks refuse them and the replay frame has no slot for their weights.
  Driven by the joint angle in a probe, they take the elbow at the rowing finish
  from 22.1 % to 12.1 % and the knee at the catch from 29.3 % to 19.4 %: less
  than sharpened weights, with about a third of their stretch. The two can be
  combined.
- **Hands: the mesh is not the problem.** Finger flesh radius is close to adult
  anatomy (proximal segments 10.5–11.9 mm). The skin sinks 11–23 mm into the
  RowErg handle, the SkiErg thumbs stand 15–27 mm off the pole, and the BikeErg
  ring and little fingers float 7–16 mm off the hood. On the RowErg the
  penetration swings through the stroke (12 mm for the little finger, 14 mm for
  the palm), so a static per-sport pose can centre it but not remove it; a
  per-frame closure channel can.
- **Budget is not the constraint.** 48,632 triangles against the 60,000 target;
  none of the look changes adds one. Every variant's GPU time on the M5 is
  inside the run-to-run noise; SSAO doubles the passes for a barely visible
  result.

## Method

| Item | Value |
|---|---|
| Snapshot | `explore/athlete` from the head of `blender/05b-athlete-rebuild` (`483da9b`, "docs: close Layer B by owner decision"); exploration commits on top only |
| Native captures | Qt 6.11.2, `cocoa` + Metal, Apple M5, window frontmost, 2400 × 1600 grabs (DPR 2), demo data |
| Capture worktree | a detached throwaway worktree at the snapshot, instrumented per run by `tools/capture_variant.py` and restored after each run |
| Blender | 5.3.0, every reported run headless with `--factory-startup --python-exit-code 1`, on scratch copies of the reviewed `.blend` |
| Export | the committed `tools/blender/export_athlete.py`, imported unchanged by `tools/export_variant.py` (one documented relaxation for the morph probe) |
| Deformation and contact | the committed CPU linear-blend-skinning instrument (`tools/blender/contact_skin.py`, `athlete_skin.py`) fed with the joint matrices Qt reported for each frame |
| Capture noise | two identical baseline walks: max channel delta 1, at most 48 px differ, 0 px over delta 4 |
| GPU time noise | the same two walks: p50 differs by up to 1.08 ms, p95 by up to 0.38 ms |
| Blender MCP | the Blender MCP server (add-on v1.0.3) was not available in this session; all Blender work ran headless instead |

Every render and capture was looked at before the next change, and every claim
below has a number behind it. Captures, scratch `.blend` files, GLBs and renders
are git-ignored; only the review panels in `panels/` are kept.

Selections: `look` = row catch and finish, SkiErg plant, BikeErg top, each from a
chase, upper-body, face and front camera. `deform` = row catch, mid-drive, finish
and half-slide recovery, SkiErg plant and release, BikeErg quarter, each from a
chase, upper, lower, left and right camera.

## 1. Look

### What was tried

| Variant | Change | Changed px > delta 4 (SkiErg face) | Verdict |
|---|---|---:|---|
| `skin-identity` | `CustomMaterial` reproducing `PrincipledMaterial` (control) | 0 (max delta 1) | instrument valid |
| `skin-identity-spec05` | the same, `specularAmount` 1.0 → 0.5 | 205,960 | fewer waxy streaks, no warmth |
| `skin-wrap-lowspec` | per-channel wrap lighting, shadow bleed, specular 0.5, specular anti-aliasing | 503,891 | warmer, flatter |
| `skin-scatter` | Burley kept, plus a red-weighted wrap band and shadow bleed, specular 0.5, specular anti-aliasing | 453,491 | warmer, keeps more contrast; best shader |
| `fabric-sheen` | fabric wrap and rim sheen, low specular | 259,404 (378,828 on the rowing-finish upper body) | a lighter, flatter shirt; the shirt's modelled relief already carries it |
| `ssao` | `SceneEnvironment` SSAO (strength 55, distance 0.09) | 1,358 (max 11,867 on any capture) | barely visible, 2× passes |
| `glb-ao` | vertex AO baked into `COLOR_0` (96 rays, 50 mm) | 109,819 | visible depth in eye sockets, ears, creases |
| `glb-face` | brows, iris, lip tint, hairline shading baked into `COLOR_0` | 67,050 | largest perceived gain |
| `look-all` | `glb-ao` + `glb-face` + `skin-scatter` + fabric | 861,837 | best overall |

Skin tone on the SkiErg plant face (skin mask; luminance p05–p95; dark-quarter R/G
ratio, higher is warmer in shadow):

| Variant | Mean RGB | Luminance p05–p95 | Dark-quarter R/G |
|---|---|---|---:|
| baseline | 212, 175, 140 | 147.9–210.5 | 1.215 |
| specular 0.5 | 212, 173, 136 | 145.4–209.5 | 1.231 |
| wrap, specular 0.5 | 228, 179, 138 | 157.2–210.8 | 1.332 |
| scatter | 224, 175, 136 | 154.4–210.6 | 1.340 |

Vertex AO on the same face, measured against its own mask: luminance p05 138.5 →
128.4 and the p05–p95 span 72.7 → 80.8. The AO multiplier is 1.0 on most of the
body (median 0.999, p25 0.980) and reaches 0.63 at p05, so only creases darken.

![Skin shading](panels/look-1-skin-shading.jpg)
*Panel 1. Baseline, wrap with half specular, scatter. The baseline's bluish-white
cheek and jaw streaks are specular on the faceted surface; both shaders remove
most of them.*

![Vertex AO and the QML look](panels/look-2-vertex-ao-and-qml.jpg)
*Panel 2. Baseline, baked vertex AO, and scatter + fabric + SSAO done in QML.*

![Face features](panels/look-3-face-features.jpg)
*Panel 3. Baseline, face bake, and their difference ×4: brows, iris, lips and the
hairline band.*

![Combined look](panels/look-4-combined.jpg)
*Panel 4. Baseline, AO + face bake, and AO + face bake + scatter skin + fabric.*

### Critique

- The face bake gives the head brows, brown irises and a lip line. The brows'
  outer ends step along the mesh edges, and with the scatter shader the brows
  read heavy and the lips read as lipstick. Both are tuning (lighter brow ratio,
  a lower lip ratio when the scatter term is on), not new geometry.
- The hairline is a staircase in every head view. The hair cap is a face
  selection of the base mesh, and its edge follows the quad grid.
  Sliding only the 104 vertices of that edge along the surface
  (`tools/hairline_smooth.py`: smoothing along the boundary loop, projection
  back onto the head, and a guard that refuses any step that would fold a face)
  cuts the staircase's median step from 0.96 mm to 0.39 mm and its p90 from
  3.8 mm to 1.2 mm, at zero triangles (panel 5). One step at the right temple
  stays (max 4.5 mm), where the guard refused the move; it needs one
  hand-placed vertex or an edge loop.
- The `athlete-face-detail` role ("brows, lips" in `Theme.qml`) is the inner
  mouth. An unlit magenta probe of that role showed 0 px in every face close-up
  and 1,586 px only as a sliver in the lip gap at the rowing finish. The athlete
  has no visible brows or lips today.
- Vertex colours multiply the base colour, so a bake can only darken a role.
  The bake computes each feature's ratio against the light-palette skin, hair
  and eye colours, which couples the asset to those `Theme` values.
- Fabric sheen and SSAO are not worth their cost here: the shirt is already
  carried by its modelled relief, and SSAO's contact darkening is a few
  thousand pixels per capture.

![Hairline](panels/look-5-hairline.jpg)
*Panel 5. Baseline, smoothed hair edge, and their difference ×4.*

## 2. Deformation

### D1. Baseline at seven phases

Thickness near each hinge: each vertex's distance to its own bone segment,
posed over rest. "Thin" = share of the hinge's vertices below 0.8. The angle is
the included angle at the joint (180° = straight): for the shoulder, between
the clavicle and the upper arm; for the wrist, between the forearm and the hand.

| Phase | Elbow (angle, p05, thin) | Knee | Shoulder | Wrist |
|---|---|---|---|---|
| row catch | 170°, 1.00, 0 % | 63°, 0.58, **29.3 %** | 110°, 0.64, **32.0 %** | 153°, 0.91, 0 % |
| row mid-drive | 170°, 1.00, 0 % | 160°, 0.97, 0 % | 84°, 0.67, **30.5 %** | 157°, 0.92, 0 % |
| row finish | 61°, 0.61, **22.1 %** | 162°, 0.98, 0 % | 161°, 0.82, 1.0 % | 138°, 0.90, 0 % |
| row half-slide | 170°, 1.00, 0 % | 161°, 0.97, 0 % | 78°, 0.78, 9.9 % | 156°, 0.88, 0 % |
| SkiErg plant | 104°, 0.78, 6.7 % | 61°, 0.57, **29.7 %** | 111°, 0.77, 9.9 % | 107°, 0.73, 12.0 % |
| SkiErg release | 160°, 0.94, 0 % | 42°, 0.47, **33.7 %** | 105°, 0.86, 0 % | 59°, 0.54, **19.3 %** |
| BikeErg quarter | 162°, 0.97, 0 % | 77°, 0.66, **22.7 %** | 93°, 0.60, **35.5 %** | 128°, 0.72, **19.2 %** |

Hips stay at or below 3.8 % thin in every phase. Area compressed below half its
rest area: pelvis 6.4–10.7 % in every phase, shoulders up to 9.1 %, palms 8.1 %
and digits 7.5 % on the BikeErg. The rig has no twist or half-angle helper: all
32 helper joints are the finger bones (16 per hand), and elbow and knee
vertices carry at most two influences.

![Heat-map contact sheet](panels/deform-1-heat-sheet.jpg)
*Panel 6. Blender contact sheet (Workbench, headless) of the athlete skinned
with Qt's own joint matrices at four native poses, coloured by hinge thickness:
grey = unchanged, full blue = 0.67 of rest. Rows: baseline, sharpened weights,
correctives. The blue patches are the knees at the catch, release and quarter,
the elbows at the finish, the front of the shoulders at the catch and the
wrists at the SkiErg release.*

### D2. Weights only

`tools/weights_pass.py` changes only how the two bones of each elbow and knee
share their combined weight. No group, total or influence count changes.

| Hinge, phase | Baseline p05, thin | Smoothed (wider blend) | Sharpened (narrower blend) |
|---|---|---|---|
| elbow, row finish (61°) | 0.61, 22.1 % | 0.59, 25.1 % | **0.72, 7.9 %** |
| elbow, SkiErg plant (104°) | 0.78, 6.7 % | 0.75, 10.2 % | **0.87, 1.5 %** |
| knee, row catch (63°) | 0.58, 29.3 % | 0.56, 31.9 % | **0.67, 13.6 %** |
| knee, SkiErg plant (61°) | 0.57, 29.7 % | 0.56, 31.9 % | **0.67, 13.2 %** |
| knee, SkiErg release (42°) | 0.47, 33.7 % | 0.45, 37.0 % | **0.58, 16.1 %** |
| knee, BikeErg quarter (77°) | 0.66, 22.7 % | 0.62, 26.7 % | **0.74, 9.9 %** |

The cost of sharpening is a narrower, sharper bend: forearm area stretched over
2× rises from 0 to 2.5 % at the rowing finish, upper arm from 0.7 to 2.2 %,
shins from 0 to 1.0–1.5 % at deep knee flexion. Smoothing is worse on every
measure: the current weights are already a smooth blend (12 iterations moved the
share by only 0.013 at the elbows and 0.019 at the knees).

![Weights only](panels/deform-2-weights-only.jpg)
*Panel 7. Rowing finish elbow, rowing catch, SkiErg release knees: baseline,
smoothed, sharpened weights. Sharpened, the elbow gets a point instead of a
rounded lump.*

### D3. Pose-driven corrective shapes, end to end

Probe: one corrective per elbow and knee, derived from a native pose (elbows at
the rowing finish, 61°; knees at the rowing catch, 63°). The target restores each
vertex's distance from its own bone segment, fully on the outside of the bend and
a quarter in the crease; target − LBS is taken back to rest space through the
blended skin matrix, so Qt's morph-before-skin order reproduces it at that pose.
A delta-mush target was also built and rejected: it lost more volume than it
restored.

| Step | Result |
|---|---|
| Shape keys in Blender | 4 keys on a scratch copy (Basis + 4); 136 coincident source vertices share their deltas |
| glTF export | committed exporter, three checks relaxed; Blender writes sparse targets by default, which the canonical layout refuses, so the probe asks for dense ones |
| GLB size | 2,028,688 → 4,693,672 B (+2.66 MB): dense position and normal targets for all 27,644 exported vertices × 4 shapes |
| balsam 6.11.2 | 32 `MorphTarget` objects (`Position \| Normal`), one per shape **per primitive**, all on the one `Model` |
| Runtime | the viewmodel refuses morph targets (`crates/rowplay-viewmodel/src/replay/athlete.rs:411`); patched in the throwaway worktree only |
| Zero-weight control | pixel-identical to the baseline: max delta 1, at most 21 px, on 49 captures; GPU time inside the noise |
| Driven weights | each weight ramps from 0 at 175° to 1 at its derivation angle; Qt applied them (17,846 px changed in the rowing-finish elbow view against the zero-weight run); results in the table below |

The first driven run set no weight: the driver expected 4 targets and found 32.
Every copy of a shape must get its weight (matched by `objectName`).

| Hinge, phase (weight) | Baseline p05, thin | Correctives | Sharpened weights |
|---|---|---|---|
| elbow, row finish (1.0) | 0.61, 22.1 % | 0.69, 12.1 % | 0.72, 7.9 % |
| elbow, SkiErg plant (0.63) | 0.78, 6.7 % | 0.80, 4.6 % | 0.87, 1.5 % |
| knee, row catch (1.0) | 0.58, 29.3 % | 0.65, 19.4 % | 0.67, 13.6 % |
| knee, SkiErg plant (1.0) | 0.57, 29.7 % | 0.65, 20.1 % | 0.67, 13.2 % |
| knee, SkiErg release (1.0, past the 63° key) | 0.47, 33.7 % | 0.54, 26.7 % | 0.58, 16.1 % |
| knee, BikeErg quarter (0.88) | 0.66, 22.7 % | 0.70, 11.7 % | 0.74, 9.9 % |

Area stretched over 2× with the correctives: forearm 0.6 % at the finish
(sharpened 2.5 %), shins 0.3–0.4 % (sharpened 1.0–1.5 %). Each elbow shape moves
about 740 source vertices by at most 10.8 mm. The shapes were derived on the
unchanged weights; deriving them on sharpened weights is the obvious next probe.
Shoulders and wrists, as bad as the knees in D1, have no corrective yet.

![Correctives](panels/deform-3-correctives.jpg)
*Panel 8. Rowing finish elbow, SkiErg release knees, BikeErg quarter: baseline,
angle-driven correctives, sharpened weights. The correctives keep the elbow
round and full; the sharpened weights give it a point.*

What blocks adoption:

1. `tools/blender/export_athlete.py` refuses shape keys in the source and targets
   in the output ("unapproved images, actions, corrective shapes or embedded
   scripts").
2. `tools/blender/canonical.py` refuses morph targets and sparse accessors.
3. `crates/rowplay-viewmodel/src/replay/athlete.rs` refuses targets.
4. The weights need a per-frame source. The 225-float frame (ADR 0017) has no
   slot, and AGENTS.md keeps per-frame arithmetic out of QML. The probe's QML
   driver (angles from joint scene positions) is an instrument, not a design.
   Adoption means a Rust-side driver and a frame or bridge change, which is an
   ADR 0017 decision.
5. `crates/rowplay-app/build.rs` pins the pair by SHA-256 and length (a normal
   re-pin, not a blocker).

## 3. Hands and contact

Native frames, deformed skin against the actual equipment triangles (first
number, unsigned) and against the instrument's analytic cylinder (second number,
signed: negative is inside). Left hand; the right hand agrees within 0.4 mm,
except the SkiErg thumb (15.3 mm at the plant and 24.3 mm at the release).

| Phase | Palm | Index | Middle | Ring | Little | Thumb |
|---|---|---|---|---|---|---|
| row catch | 0 / −6.7 | 0 / −16.9 | 0 / −14.5 | 0 / −13.8 | 0 / −10.7 | 0 / −15.6 |
| row mid-drive | 0 / −11.0 | 0 / −14.6 | 0 / −13.7 | 0 / −13.6 | 0 / −12.5 | 0 / −18.5 |
| row finish | 0 / −16.5 | 0 / −11.3 | 0 / −12.3 | 0 / −13.6 | 0 / −10.7 | 0 / −20.8 |
| row half-slide | 0 / −2.2 | 0 / −18.6 | 0 / −18.8 | 0 / −18.5 | 0 / −22.6 | 0 / −15.9 |
| SkiErg plant | 0 / −2.5 | 0 / −13.2 | 0 / −13.5 | 0 / −15.1 | 0 / −10.1 | **18.8** / 13.3 |
| SkiErg release | 0 / −6.7 | 0 / −11.5 | 0 / −12.8 | 0 / −14.0 | 0 / −4.9 | **26.7** / 22.3 |
| BikeErg quarter | 0 / +4.5 | 0 / −4.3 | 0 / −2.1 | **7.3** / −1.6 | **15.9** / −2.4 | 0 / −17.8 |

Finger flesh radius at rest (median distance of each segment's skin from its
bone axis): proximal 10.5–11.9 mm, intermediate 8.0–9.5 mm, distal 5.3–7.8 mm;
the hands hold 10,992 triangles (22.6 % of the athlete).

![Hands](panels/hands-1-baseline-contact.jpg)
*Panel 9. Rowing mid-drive (fingers inside the handle), SkiErg plant (thumb
standing off the pole), BikeErg quarter (ring and little fingers under the hood).*

| Option | What it can fix, by the numbers | Cost |
|---|---|---|
| Better hand mesh | 1–2 mm of flesh: the radius is already anatomical; it cannot remove 11–23 mm of penetration and widens the gaps | high (re-model, re-weight, re-calibrate helpers) |
| Per-sport grip poses | a constant offset per sport: BikeErg ring/little curl, SkiErg thumb closure at the plant; it leaves the phase swing (RowErg: 12 mm little finger, 14 mm palm; SkiErg thumb: 8–9 mm) | low to medium, inside Layer C; `GRIP_ACTIONS` exist |
| Per-frame hand-opening channel | the phase swing as well: a closure per hand (or per digit) derived from the equipment and the measured flesh radius | medium to high: a frame/bridge change (ADR 0017), Layer C (#141) |

## 4. Budget

| Change | Triangles | GLB | GPU time (M5) |
|---|---:|---|---|
| Baseline | 48,632 (target 60,000, ceiling 75,000) | 2,028,688 B | p50 2.5–6.0 ms, p95 5.3–6.3 ms (three baseline walks) |
| Vertex AO, face bake | 0 | unchanged (the `COLOR_0` attribute already exists) | inside noise |
| Skin scatter, fabric `CustomMaterial` | 0 | 0 | inside noise |
| SSAO | 0 | 0 | passes 2 → 4, draw calls 97 → 193, vertices drawn 387k → 774k; p95 spikes of 14–16.5 ms in two SSAO runs, not in a third |
| Weights-only pass | 0 | +0 B | not timed: same vertex format and influence count |
| Hairline smoothing | 0 | +4 B | not timed: vertex positions only |
| 4 dense corrective targets | 0 | +2,664,984 B | inside noise (p50 3.5–5.8 ms, p95 5.3–6.4 ms) |

The M5 does not separate these variants: identical runs differ by up to 1.08 ms
at p50. Weaker GPUs (llvmpipe in CI, integrated Windows GPUs) were not measured
here; SSAO's doubled passes and vertex work are the one change that would show
there. 11,368 triangles of headroom remain to the target; the regions now hold:
hands 10,992, legs 11,392, arms 9,608, torso 7,236, head and neck 6,984.

## 5. What Qt 6.11 cannot do, or did not do

- No subsurface scattering in `PrincipledMaterial`. A `CustomMaterial` light
  function can only shape the per-light response (wrap, scatter band, bleed);
  there is no per-material screen-space blur.
- A `CustomMaterial` that declares `SHARED_VARS` fails to compile when SSAO is
  on (Qt 6.11.2: `'QT_SHARED_VARS' : undeclared identifier`). Reproduced in
  isolation (`fabric-sheen` + SSAO); the same shader compiles without SSAO. The
  shaders kept here avoid `SHARED_VARS`.
- Linear blend skinning only: there is no dual-quaternion option to trade
  against volume loss.
- balsam writes morph targets per primitive (32 objects for 4 shapes), and
  every copy needs its weight.
- Vertex colours can only darken a role (`COLOR_0` is normalised and
  multiplies the base colour).
- Normal, AO and detail maps are possible in Qt, but the athlete is built
  without textures by policy (`build.rs` asserts none), so they were not tried.

## 6. Ranked adoption list

Ranked by measured value per unit of cost. Ranks 1–4 change only the reviewed
`.blend` or one material parameter, add no triangle and need no code; they can
ship as one asset change. All of them touch the athlete files that the open
`blender/05a`/`05b` stack (#140, #141) owns, so none can land before that stack
does, and each is an owner decision under ADR 0019 (the accepted route and its
reviewed source) and ADR 0002 (an MIT modification of the CC0 base, recorded in
`ASSET_PROVENANCE.md`). Every one re-pins the GLB and contract in
`crates/rowplay-app/build.rs`.

| Rank | Change | Measured value | Cost | Also touches |
|---:|---|---|---|---|
| 1 | Face bake in `COLOR_0` (brows, iris, lip tint) with vertex AO, retuned (lighter brows, lower lip ratio) | the largest perceived gain (panels 3–4); 0 triangles, 0 runtime | low: one reviewed bake step in the export pipeline | the bake's ratios are taken against `Theme`'s light palette; the athlete's colours change with the scheme (dark-scheme check below) |
| 2 | Hair edge smoothing | staircase median 0.96 → 0.39 mm, p90 3.8 → 1.2 mm; 0 triangles | low: a vertex slide, plus one temple vertex by hand | — |
| 3 | Sharpened elbow and knee weights | thin share at least halved (elbow 22.1 → 7.9 %, knee 33.7 → 16.1 %); 0 runtime; exporter unchanged | low: weights in the `.blend`; a visual review of the sharper crease (1–2.5 % of area stretched over 2×) | Phase 5.4 acceptance; shoulders (3+ bones) need their own pass |
| 4 | Skin `specularAmount` 1.0 → 0.5 | most of the waxy streaks gone (205,960 px changed on the SkiErg face); no warmth | very low: one material parameter | the contract's material parameters and the material binding in `build.rs` |
| 5 | Per-sport grip calibration against the deformed skin | closes the SkiErg thumb (15–27 mm) and BikeErg ring/little (7–16 mm) gaps; centres the RowErg penetration | low to medium | Layer C (#141), which must not start without the owner; the gate's digit-contact counts |
| 6 | Scatter skin `CustomMaterial` | warmer shadows (R/G 1.215 → 1.340); not a step | medium: `build.rs` binds 8 `PrincipledMaterial`s and asserts no texture; a GLSL snippet is a new kind of source; no `SHARED_VARS` (section 5) | `crates/rowplay-app/build.rs`, `qml/RowPlay/Replay/`, a decision record for shader sources |
| 7 | Corrective shapes for elbows and knees, then shoulders and wrists | elbow 22.1 → 12.1 %, knee 29.3 → 19.4 % on unchanged weights; stacks on rank 3 | high: exporter, canonical layout, viewmodel, a Rust weight driver and a frame or bridge change; +2.66 MB dense (sparse needs canonical-layout and balsam work); 32 morph objects to drive | ADR 0017 (the 225-float frame), the corrective-shape rule in `tools/blender/export_athlete.py`, `tools/blender/canonical.py`, `crates/rowplay-viewmodel/src/replay/athlete.rs` |
| 8 | Per-frame hand-opening channel | the phase swing (RowErg: 12 mm little finger, 14 mm palm; SkiErg thumb: 8–9 mm) | high | ADR 0017, Layer C (#141) |

Not recommended: SSAO (1,358 px on the SkiErg face for twice the passes),
fabric sheen (marginal), a slimmer hand mesh (1–2 mm to gain), smoothed weights
(worse on every measure), delta-mush correctives (they lost volume).

Next probes, if wanted: correctives derived on top of sharpened weights;
a weights pass for the shoulders (clavicle, upper arm and chest share the
region); the triangle cost of two brow edge loops; the same look on llvmpipe
under CI's Linux recipe.

Dark-scheme check for rank 1. The scheme changes the athlete's base colours
(`Theme.replaySkin` is `#c98d68` dark, `#d99a72` light), and the bake's ratios
were taken against the light palette. In the dark scheme the brows, irises and
lips still read, and the specular streaks, stronger there, mostly go. The lips
read redder than in the light scheme and show at the front camera's distance,
so the lip ratio is tuned against both schemes, not one.

![Dark scheme](panels/look-6-dark-scheme.jpg)
*Panel 10. Dark scheme: baseline and AO + face bake + scatter skin + fabric.*

## 7. Not used

No AI-generated meshes, textures or rigs, no scans, no video motion capture and
no downloaded human data were used. Two would be step changes for the hands and
the face:

- **Scanned or parametric human data** (for example SMPL-family body models or
  public head scans) would give anatomical hands, faces and pose-dependent
  correctives learned from real bodies. Their licences are mostly
  non-commercial research licences with registration, which conflict with
  ADR 0002 (GPL tooling, MIT/CC0 assets) and with redistribution in a public
  repository. Not usable as is.
- **A CC0 parametric human** (for example the base assets of the MakeHuman
  project) could give a denser knuckle and face topology under a licence that
  fits ADR 0002, but each asset's licence has to be checked, and it would be a
  new human base, which ADR 0019 and ADR 0002 reserve for an explicit owner
  decision.
- **Video or optical motion capture of real rowers** would give real hand
  closure and shoulder motion per phase. It needs recorded people and their
  consent, and it would replace the web-parity motion that ADR 0020 keeps.

## 8. Reproduce

```bash
source .envrc
export QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal LANG=C.UTF-8
B=/Applications/Blender.app/Contents/MacOS/Blender
# a throwaway worktree for captures, at the snapshot (any path outside this checkout)
XA=/tmp/athlete-xa
git worktree add --detach "$XA" explore/athlete
# look variants (tools/variants.py lists them)
/usr/bin/python3 explore/athlete/tools/capture_variant.py --worktree "$XA" \
  --variant look-all --selection look --bench 12 --output explore/athlete/captures/v-look-all
# vertex-colour bake, then export with the committed exporter
$B -b --factory-startup --python-exit-code 1 explore/athlete/scratch/athlete-base.blend \
  --python explore/athlete/tools/bake_vertex_look.py -- --ao --features redness,lips,brows,hairline,iris \
  --output explore/athlete/scratch/look-glb.blend --report explore/athlete/build/look-glb/bake.json
$B -b --factory-startup --python-exit-code 1 --python explore/athlete/tools/export_variant.py -- \
  --source explore/athlete/scratch/look-glb.blend --output explore/athlete/build/look-glb/rowplay-athlete.glb
# weights-only pass
$B -b --factory-startup --python-exit-code 1 explore/athlete/scratch/athlete-base.blend \
  --python explore/athlete/tools/weights_pass.py -- --mode sharpen --output explore/athlete/scratch/weights-sharpen.blend
# correctives: derive, add as shape keys, export with targets
/usr/bin/python3 explore/athlete/tools/make_correctives.py --capture explore/athlete/captures/v-baseline \
  --pose row-finish-chase:LeftElbow,RightElbow --pose row-catch-chase:LeftKnee,RightKnee \
  --target radial --output explore/athlete/build/correctives-radial/correctives.json
# deformation, hands, heat maps
/usr/bin/python3 explore/athlete/tools/deform_metrics.py explore/athlete/captures/v-deform-baseline
/usr/bin/python3 explore/athlete/tools/hand_metrics.py contacts explore/athlete/captures/v-deform-baseline
```

`explore/athlete/README.md` lists every tool. The capture tool refuses a run
whose log shows a runtime or shader error, and restores the throwaway worktree
after every run.
