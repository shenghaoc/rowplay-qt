# Athlete refinement: how far can it go?

Exploration report, 2026-12-03. This is not a phase and not a plan. Nothing here
was folded into the `blender/05a`/`05b` stack, the roadmap, the specs, the ADRs,
`MANIFEST.json`, the gates or any committed asset. All work is under
`explore/athlete/` on the local branch `explore/athlete`, which is not pushed.

A second round on the same day added:
- a like-for-like deformation table for the elbows, knees, shoulders and wrists
  at eleven native phases (D4);
- native close-ups of the sharpened elbow and knee (D5);
- the shoulder fixes and helper-joint prototypes (D6), and the wrists (D7);
- a tuned brow and lip bake, checked in both schemes ("Face tuning" in
  section 1).

The summary and the ranked list include this round.

## Summary

- **The face is where the cheapest large gain is.**
  - Brows, an iris colour and a lip tint go into the athlete's existing vertex
    colours (`COLOR_0`), with a baked vertex ambient occlusion. They change no
    triangle, no material, no shader and no code, and the committed exporter
    accepts the result unchanged.
  - The athlete stops reading as a mannequin (panels 3 and 4).
  - The tuned bake (`v3`) removes the brow staircase: edge error p90 1.95 →
    0.79 mm, less than a sixth of the face's median edge.
  - It turns the first bake's lipstick into a muted rose in both schemes. The
    lips are 2.7 L\* darker and 5.0 a\* redder than the skin in the light
    scheme, and 2.1 L\* and 7.2 a\* in the dark scheme (panels 7–9).
- **Skin shading improves a little, not a step.** A `CustomMaterial` with a
  red-weighted wrap/scatter term and half the specular removes the waxy cheek
  streaks and warms the terminator (dark-quarter R/G 1.215 → 1.340 on the
  SkiErg face). Qt 6.11 has no subsurface scattering, and nothing that a light
  function can do replaces it.
- **Deformation is dominated by linear blend skinning at four joints, and the
  shoulders are as bad as the knees.** At deep flexion 19–35 % of the skin near
  one of these joints sits thinner than 0.8 of its rest distance from the bone (table D1).
  At the shoulder in the SkiErg's overhead poses it is up to 61 % (D4).
- **The like-for-like table (D4) shows a trade, not a winner.** At each joint's
  deepest pose:
  - Sharpened weights cut the thin share to 35–51 % of the baseline. They put
    6–13 % of the near-joint skin over 2× stretch, and folds start at shallower
    angles.
  - Correctives alone cut less, to 54–79 % of the baseline, with at most 3.5 %
    stretch anywhere.
  - Both together give the lowest thin share (elbow at the rowing finish
    22.0 → 4.9 %, knee at the SkiErg release 33.6 → 11.3 %), with the stretch
    of the sharpened weights.
- **By eye (D5), the sharpened elbow and knee trade volume for a crease.**
  - In native close-ups the sharpened elbow gets a hard fold line and a point,
    and a small wedge opens in its crease at the SkiErg recovery.
  - The correctives keep the elbow round and a little fuller.
  - The choice is the owner's eye, so the ranked list makes sharpened weights
    conditional.
- **Shoulders (D6): neither fix from the elbows and knees is enough.**
  - Narrowed weights about halve the thin share, but they fold the deltoid
    (folded area 7.1 → 13.0 % at the rowing catch; a corner and a crease in
    the native close-ups).
  - One corrective keyed at the SkiErg pull cannot serve the rowing and BikeErg
    poses (rowing catch 32.0 → 26.6 %).
  - A half-angle helper joint, prototyped on the CPU only, is the best rig
    change found for rowing and the BikeErg: rowing catch 32.0 → 9.8 % thin
    with folds 7.1 → 0.3 %, and BikeErg quarter 35.4 → 15.7 %, at four
    influences.
  - A twist joint alone changes nothing on the current weights.
  - No variant brings the SkiErg overhead poses below 23 % thin.
  - A helper joint needs exporter, contract and frame changes (ADR 0017).
- **Wrists (D7): the BikeErg forearm roll sits at the wrist.** The rig has no
  forearm twist, so 62–66° of twist on the BikeErg lands on the wrist's linear
  blend. Sharpened weights take the thin share at the BikeErg top from 20.8 to
  8.7 %. A forearm twist joint is the next probe.
- **Corrective shapes work end to end in Qt 6.11**, from Blender shape keys
  through glTF and balsam to driven morph weights. But five committed checks
  refuse them, the replay frame has no slot for their weights, and eight dense
  shapes add 5.33 MB to a 2.02 MB GLB.
- **Hands: the mesh is not the problem.**
  - Finger flesh radius is close to adult anatomy (proximal segments
    10.5–11.9 mm).
  - The skin sinks 11–23 mm into the RowErg handle, the SkiErg thumbs stand
    15–27 mm off the pole, and the BikeErg ring and little fingers float
    7–16 mm off the hood.
  - On the RowErg the penetration swings through the stroke (12 mm for the
    little finger, 14 mm for the palm). A static per-sport pose can centre it
    but not remove it; a per-frame closure channel can.
- **Budget is not the constraint.** 48,632 triangles against the 60,000 target;
  none of the look or weight changes adds one. Every variant's GPU time on the
  M5 is inside the run-to-run noise; SSAO doubles the passes for a barely
  visible result.

## Method

| Item | Value |
|---|---|
| Snapshot | `explore/athlete` from the head of `blender/05b-athlete-rebuild` (`483da9b`, "docs: close Layer B by owner decision"); exploration commits on top only |
| Native captures | Qt 6.11.2, `cocoa` + Metal, Apple M5, window frontmost, 2400 × 1600 grabs (DPR 2), demo data |
| Capture worktree | a detached throwaway worktree at the snapshot, instrumented per run by `tools/capture_variant.py` and restored after each run |
| Blender | 5.3.0, every reported run headless with `--factory-startup --python-exit-code 1`, on scratch copies of the reviewed `.blend` |
| Export | the committed `tools/blender/export_athlete.py`, imported unchanged by `tools/export_variant.py` (one documented relaxation for the morph probe) |
| Deformation and contact | the committed CPU linear-blend-skinning instrument (`tools/blender/contact_skin.py`, `athlete_skin.py`) fed with the joint matrices Qt reported for each frame |
| Like-for-like (second round) | `tools/likeforlike.py`: every variant skinned on the CPU with the joint matrices of the baseline's `all` walk (the skin does not drive the motion), with the corrective weights Qt applied in that variant's own walk |
| Driver check | the CPU drivers against the weights Qt applied: 8 drivers × 11 frames, largest difference 3.3e-4 |
| Capture noise | two identical baseline walks: max channel delta 1, at most 48 px differ, 0 px over delta 4 |
| GPU time noise | the same two walks: p50 differs by up to 1.08 ms, p95 by up to 0.38 ms |
| Figures | truncated to the decimals shown, never rounded up (AGENTS.md). This round restates the first report's deformation tables that way (`tools/report_tables.py`), so some figures read 0.1 lower than in the first report. The look and hands sections keep the first report's rounding |
| Blender MCP | the Blender MCP server (add-on v1.0.3) was not available in this session; all Blender work ran headless instead |

Every render and capture was looked at before the next change, and every claim
below has a number behind it. Captures, scratch `.blend` files, GLBs and renders
are git-ignored; only the review panels in `panels/` and the measurements in
`notes/` are kept.

Selections:
- `look` = row catch and finish, SkiErg plant, BikeErg top. Each phase is
  captured from a chase, upper-body, face and front camera; `--views faces`
  keeps the face and front cameras.
- `deform` = row catch, mid-drive, finish and half-slide recovery, SkiErg plant
  and release, BikeErg quarter. Each phase is captured from a chase, upper,
  lower, left and right camera.
- `all` (second round) = 11 phases: row catch, mid-drive, finish and
  half-slide; SkiErg approach, plant, pull, release and recovery; BikeErg top
  and quarter. Each phase is captured from the chase camera and close-ups of
  the left elbow, knee and shoulder (`--views closeup`). Each variant has 44
  captures, none unsettled.

In some second-round walks the app window was not the active window (the 2D
screens show the macOS inactive accent). Every capture still settled, and the
3D scene uses no accent colour: across the wrist rebuild, the elbow, knee and
shoulder panel crops stayed pixel-identical.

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
  a lower lip ratio when the scatter term is on), not new geometry. "Face
  tuning" below does that tuning.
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

### Face tuning (second round)

The first bake (`v1`) had two faults. Its brows were a hard-edged band whose
outer ends stepped along the mesh edges, and its lips read as lipstick. Two
tuned profiles followed (`tools/bake_vertex_look.py --profile`). Both use the
same AO bake and add no triangle:

- `v2`: a lighter brow (strength 0.88 → 0.62).
  - Its edge is softer than the face's edge length, so the interpolated edge no
    longer steps along the triangles.
  - It keeps its width and fades along the tail, instead of thinning to a line
    the mesh cannot resolve.
  - The distance to the brow arc is exact, not to the nearest of 25 samples.
  - The lip tint is weaker and smaller, with a softer edge.
- `v3`: `v2`'s brows and lip shape. The lip ratio was solved in linear light
  from the `v1` and `v2` captures to cut blue less than green. `v1` and `v2`
  cut green and blue alike, which left the lips more yellow than the skin.

The brow staircase metric compares where Qt draws the brow edge with where it
should be. Qt interpolates vertex colour linearly across each triangle, so the
drawn edge is the 0.5 iso-line of the per-vertex brow profile. The metric is
that line's distance from the analytic edge, where the brow is over 20 % of its
strength.

| Profile | Brow vertices | Edge error p50 | p90 | Max |
|---|---:|---:|---:|---:|
| `v1` | 52 | 1.13 mm | 1.95 mm | 2.67 mm |
| `v2`, `v3` | 110 | 0.34 mm | 0.79 mm | 1.01 mm |

The face's skin edges are 5.06 mm long at p50 and 8.27 mm at p90. The tuned
edge is sub-millimetre at p90, so the two brow edge loops that the first report
listed as a probe are not needed.

Lip contrast is the CIELAB difference between the lips and the nearby skin on
the SkiErg plant face (`tools/lip_contrast.py`):
- The lip mask (5,983 px) is where the `v1` and `v2` tints differ most.
- The skin reference is the surrounding skin that the tints leave unchanged,
  without its darkest fifth (the mouth line and the chin crease).

| Profile | Light ΔL\* / Δa\* / Δb\* (ΔE) | Dark ΔL\* / Δa\* / Δb\* (ΔE) |
|---|---|---|
| baseline | +5.8 / −0.3 / +3.7 (6.9) | +6.3 / +2.3 / +9.0 (11.3) |
| `v1` | −6.6 / +10.5 / +4.7 (13.3) | −5.5 / +12.6 / +7.3 (15.6) |
| `v2` | −0.6 / +3.8 / +4.6 (6.0) | −0.1 / +6.5 / +8.2 (10.5) |
| `v3` | −2.7 / +5.0 / +1.9 (6.0) | −2.1 / +7.2 / +5.7 (9.4) |

- The untinted lips are lighter and yellower than the skin around them
  (+5.8 L\*, +3.7 b\*): the lower lip faces up into the light. A tint must
  overcome that before it reads.
- `v1` reads as lipstick: twice `v3`'s redness and the largest ΔE in both
  schemes.
- `v3` aimed at 4 L\* darker, 7 a\* redder and 1 b\* less yellow than the skin
  in the light scheme. It reached 2.7 L\* darker, 5.0 a\* redder and 1.9 b\*
  more yellow. That is short of the aim, but the yellow cast is less than half
  of `v2`'s. One more solve against the `v3` capture would close part of the
  gap; it was not run.
- In the dark scheme the same ratios multiply a darker skin (`#c98d68` against
  `#d99a72`). The lips read redder there (+7.2 a\*) and more yellow (+5.7 b\*).
  `v3` is the profile that reads in both schemes without lipstick.

By eye (panels 7–9):
- `v1`'s brows have a hard edge and a notched, stepped tail at the outer end.
- `v3`'s brows are a soft, lighter band with a faded tail and no visible step.
  At the face camera's distance they read a little smudgy.
- `v1`'s lips read orange-red. `v3`'s read as a muted rose: subtle in the light
  scheme and clearer in the dark.

The first round's dark-scheme check of the `v1` look still holds:
- The scheme changes the athlete's base colours (`Theme.replaySkin` is
  `#c98d68` dark, `#d99a72` light), and the bake's ratios were taken against
  the light palette.
- In the dark scheme the brows, irises and lips still read, and the specular
  streaks, stronger there, mostly go.
- The lips read redder than in the light scheme and show at the front camera's
  distance. That is why `v3` was tuned against both schemes.

![Dark scheme](panels/look-6-dark-scheme.jpg)
*Panel 6. Dark scheme (first round): baseline and AO + face bake (`v1`) + scatter
skin + fabric.*

![Face tuning](panels/look-7-face-tuning.jpg)
*Panel 7. SkiErg plant face, light scheme (top) and dark scheme (bottom):
baseline, `v1`, `v2`, `v3`.*

![Brows](panels/look-8-brows.jpg)
*Panel 8. Rowing catch brows, light (top) and dark (bottom): `v1` and `v3`.*

![Lips](panels/look-9-lips.jpg)
*Panel 9. The lips of panel 7: baseline, `v1`, `v2`, `v3`; light, then dark.*

## 2. Deformation

### D1. Baseline at seven phases

Thickness near each hinge is each vertex's distance to its own bone segment,
posed over rest. "Thin" is the share of the hinge's vertices below 0.8. The
angle is the included angle at the joint (180° = straight): for the shoulder,
between the clavicle and the upper arm; for the wrist, between the forearm and
the hand.

| Phase | Elbow (angle, p05, thin) | Knee | Shoulder | Wrist |
|---|---|---|---|---|
| row catch | 170°, 0.99, 0 % | 62°, 0.58, **29.3 %** | 109°, 0.64, **32.0 %** | 152°, 0.91, 0 % |
| row mid-drive | 170°, 0.99, 0 % | 160°, 0.97, 0 % | 83°, 0.66, **30.5 %** | 157°, 0.92, 0 % |
| row finish | 61°, 0.60, **22.0 %** | 161°, 0.97, 0 % | 160°, 0.82, 0.9 % | 138°, 0.89, 0 % |
| row half-slide | 170°, 0.99, 0 % | 161°, 0.97, 0 % | 78°, 0.78, 9.8 % | 156°, 0.87, 0 % |
| SkiErg plant | 103°, 0.77, 6.7 % | 60°, 0.56, **29.6 %** | 110°, 0.77, 9.8 % | 106°, 0.72, 11.9 % |
| SkiErg release | 160°, 0.93, 0 % | 42°, 0.46, **33.6 %** | 105°, 0.86, 0 % | 59°, 0.53, **19.3 %** |
| BikeErg quarter | 161°, 0.97, 0 % | 76°, 0.66, **22.7 %** | 92°, 0.59, **35.4 %** | 127°, 0.72, **19.2 %** |

Hips stay at or below 3.8 % thin in every phase. Area compressed below half its
rest area: pelvis 6.3–10.7 % in every phase, shoulders up to 9.1 %, palms 8.1 %
and digits 7.4 % on the BikeErg. The rig has no twist or half-angle helper: all
32 helper joints are the finger bones (16 per hand), and elbow and knee
vertices carry at most two influences.

![Heat-map contact sheet](panels/deform-1-heat-sheet.jpg)
*Panel 10. Blender contact sheet (Workbench, headless) of the athlete skinned
with Qt's own joint matrices at four native poses, each seen from the front and
from the athlete's right side. Colour is hinge thickness: grey = unchanged,
full blue = 0.67 of rest. Rows: baseline, sharpened weights, correctives (the
first probe). The blue patches are the knees at the catch, release and quarter,
the elbows at the finish, the front of the shoulders at the catch and the
wrists at the SkiErg release. The first report's copy of this panel labelled
the side view "left". It shows the athlete's right side (in rig axes the
athlete's left is −x), and the labels are now corrected.*

### D2. Weights only

`tools/weights_pass.py` changes only how the two bones of each elbow and knee
share their combined weight. No group, total or influence count changes.

| Hinge, phase | Baseline p05, thin | Smoothed (wider blend) | Sharpened (narrower blend) |
|---|---|---|---|
| elbow, row finish (61°) | 0.60, 22.0 % | 0.58, 25.1 % | **0.71, 7.8 %** |
| elbow, SkiErg plant (103°) | 0.77, 6.7 % | 0.74, 10.1 % | **0.86, 1.5 %** |
| knee, row catch (62°) | 0.58, 29.3 % | 0.56, 31.8 % | **0.67, 13.5 %** |
| knee, SkiErg plant (60°) | 0.56, 29.6 % | 0.56, 31.8 % | **0.67, 13.1 %** |
| knee, SkiErg release (42°) | 0.46, 33.6 % | 0.44, 36.9 % | **0.58, 16.1 %** |
| knee, BikeErg quarter (76°) | 0.66, 22.7 % | 0.61, 26.7 % | **0.73, 9.8 %** |

The cost of sharpening is a narrower, sharper bend:
- Forearm area stretched over 2× rises from 0 to 2.4 % at the rowing finish,
  and upper-arm area from 0.7 to 2.1 %.
- Shin area rises from 0 to 0.9–1.4 % at deep knee flexion.

These are whole-region shares. D4 measures stretch over the near-joint skin
only, where it is larger.

Smoothing is worse on every measure: the current weights are already a smooth
blend (12 iterations moved the share by only 0.013 at the elbows and 0.019 at
the knees).

![Weights only](panels/deform-2-weights-only.jpg)
*Panel 11. Rowing finish elbow, rowing catch, SkiErg release knees: baseline,
smoothed, sharpened weights. Sharpened, the elbow gets a point instead of a
rounded lump.*

### D3. Pose-driven corrective shapes, end to end

The probe has one corrective per elbow and knee, derived from a native pose:
elbows at the rowing finish (61°), knees at the rowing catch (63°).
- The target restores each vertex's distance from its own bone segment: fully
  on the outside of the bend, and a quarter in the crease.
- Target − LBS is taken back to rest space through the blended skin matrix, so
  Qt's morph-before-skin order reproduces it at that pose.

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
| elbow, row finish (1.00) | 0.60, 22.0 % | 0.68, 12.0 % | 0.71, 7.8 % |
| elbow, SkiErg plant (0.63) | 0.77, 6.7 % | 0.80, 4.6 % | 0.86, 1.5 % |
| knee, row catch (1.00) | 0.58, 29.3 % | 0.64, 19.4 % | 0.67, 13.5 % |
| knee, SkiErg plant (1.00) | 0.56, 29.6 % | 0.64, 20.1 % | 0.67, 13.1 % |
| knee, SkiErg release (1.00, past the 63° key) | 0.46, 33.6 % | 0.53, 26.7 % | 0.58, 16.1 % |
| knee, BikeErg quarter (0.88) | 0.66, 22.7 % | 0.70, 11.7 % | 0.73, 9.8 % |

Area stretched over 2× with the correctives: forearms 0.5 % at the finish
(sharpened 2.4 %), shins 0.2–0.4 % (sharpened 0.9–1.4 %). Each elbow shape
moves about 740 source vertices by at most 10.8 mm. These shapes were derived
on the unchanged weights. D4 derives a second set on top of sharpened weights,
and adds the shoulders and wrists.

![Correctives](panels/deform-3-correctives.jpg)
*Panel 12. Rowing finish elbow, SkiErg release knees, BikeErg quarter: baseline,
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

### D4. Like-for-like at eleven phases

Every variant is measured on the same eleven native frames: Qt's joint matrices
from the baseline's `all` walk, fed to the CPU instrument with each variant's
own skin. For the correctives, the instrument uses the weights Qt applied in
that variant's own walk. The four variants:

- **Baseline**: the committed skin.
- **Weights only**: `tools/weights_pass.py --mode sharpen` on the elbows, knees,
  shoulders and wrists (8 joints). At a shoulder the pass narrows the
  clavicle–upper-arm blend; at a wrist, the forearm–hand blend. The GLB size
  does not change.
- **Correctives only**: one radial volume-restoring shape per joint (8 shapes)
  on the committed skin. Each shape is derived at its joint's deepest captured
  pose: elbows at the rowing finish (61°), knees and wrists at the SkiErg
  release (42°; wrist swing 125°), shoulders at the SkiErg pull (swing 134°,
  twist +103°).
  - Elbows and knees are driven by the included angle: weight 0 at 175°, 1 at
    the key.
  - Shoulders and wrists are driven by the rotation from the key pose: weight
    1 − θ/θ₀, where θ is the child bone's local rotation from its key
    orientation and θ₀ is that of the rest pose.
- **Weights + correctives**: the same eight shapes, derived again on top of the
  sharpened weights.

Each shape moves 555–776 source vertices by at most 10.8 mm
(`notes/correctives-ll-summary.json`).

The angle column gives the included angle for elbows and knees. For shoulders
and wrists it gives the child bone's rotation from rest, split into the swing
of its axis and the twist about it.

The near-joint skin of each joint is fixed by the baseline weights: vertices
with over half their weight on the joint's two bones, within 8 cm of the joint.
Every variant is measured on the same vertices and triangles. Three measures:
- **Thin** is the D1 share.
- **Stretched** is the share of the same skin's area whose largest principal
  stretch exceeds 2.
- **Folded** is the share of that area whose posed triangle faces against the
  rest normal carried through its blended skin matrix: skin turned over itself
  in a crease, which the thin share cannot see.

Elbow (left), thin / stretched, %:

| Phase | Angle | Baseline | Weights only | Correctives only (weight) | Weights + correctives |
|---|---|---|---|---|---|
| row catch | 170° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.04) | 0.0 / 0.0 |
| row mid-drive | 170° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.04) | 0.0 / 0.0 |
| row finish | 61° | 22.0 / 0.0 | 7.8 / 9.4 | 12.0 / 2.3 (1.00) | 4.9 / 10.8 |
| row half-slide | 170° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.04) | 0.0 / 0.0 |
| SkiErg approach | 170° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.04) | 0.0 / 0.0 |
| SkiErg plant | 103° | 6.7 / 0.0 | 1.5 / 6.0 | 4.6 / 0.0 (0.63) | 0.9 / 6.0 |
| SkiErg pull | 105° | 11.1 / 0.0 | 4.0 / 4.3 | 9.9 / 0.0 (0.61) | 2.8 / 4.3 |
| SkiErg release | 160° | 0.0 / 0.0 | 0.0 / 1.3 | 0.0 / 0.0 (0.13) | 0.0 / 1.3 |
| SkiErg recovery | 60° | 22.4 / 0.0 | 8.4 / 9.7 | 13.4 / 2.4 (1.00) | 5.1 / 10.3 |
| BikeErg top | 157° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.16) | 0.0 / 0.0 |
| BikeErg quarter | 161° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.12) | 0.0 / 0.0 |

Knee (left), thin / stretched, %:

| Phase | Angle | Baseline | Weights only | Correctives only (weight) | Weights + correctives |
|---|---|---|---|---|---|
| row catch | 62° | 29.3 / 0.0 | 13.5 / 11.6 | 20.8 / 3.5 (0.84) | 9.5 / 12.5 |
| row mid-drive | 160° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.11) | 0.0 / 0.0 |
| row finish | 161° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.10) | 0.0 / 0.0 |
| row half-slide | 161° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.10) | 0.0 / 0.0 |
| SkiErg approach | 61° | 29.3 / 0.0 | 12.4 / 12.1 | 20.1 / 2.3 (0.86) | 9.5 / 12.8 |
| SkiErg plant | 60° | 29.6 / 0.0 | 13.1 / 12.1 | 20.8 / 2.3 (0.86) | 9.5 / 12.8 |
| SkiErg pull | 54° | 30.7 / 0.0 | 14.2 / 13.1 | 21.9 / 2.7 (0.91) | 10.6 / 14.8 |
| SkiErg release | 42° | 33.6 / 0.0 | 16.1 / 13.1 | 25.2 / 3.2 (1.00) | 11.3 / 15.0 |
| SkiErg recovery | 53° | 30.7 / 0.0 | 14.2 / 13.1 | 22.3 / 2.7 (0.92) | 10.6 / 14.8 |
| BikeErg top | 124° | 1.0 / 0.0 | 0.0 / 3.8 | 0.7 / 0.0 (0.38) | 0.0 / 4.2 |
| BikeErg quarter | 76° | 22.7 / 0.0 | 9.8 / 9.8 | 12.0 / 1.6 (0.74) | 5.8 / 10.7 |

Shoulder (left), thin / stretched, %:

| Phase | Swing, twist | Baseline | Weights only | Correctives only (weight) | Weights + correctives |
|---|---|---|---|---|---|
| row catch | 94°, -19° | 32.0 / 0.0 | 14.2 / 2.6 | 26.6 / 0.0 (0.51) | 12.3 / 3.0 |
| row mid-drive | 92°, -30° | 30.5 / 0.0 | 15.7 / 6.5 | 19.2 / 0.0 (0.45) | 9.8 / 7.3 |
| row finish | 66°, -23° | 0.9 / 0.0 | 0.0 / 0.0 | 0.9 / 0.0 (0.00) | 0.0 / 0.0 |
| row half-slide | 73°, -29° | 9.8 / 0.0 | 4.4 / 6.5 | 4.4 / 0.0 (0.30) | 2.9 / 7.3 |
| SkiErg approach | 140°, +36° | 59.6 / 0.0 | 30.0 / 5.4 | 47.2 / 0.4 (0.84) | 23.6 / 8.7 |
| SkiErg plant | 75°, +11° | 9.8 / 0.0 | 5.4 / 3.0 | 6.4 / 0.0 (0.46) | 2.4 / 5.4 |
| SkiErg pull | 134°, +103° | 61.5 / 0.0 | 31.5 / 8.3 | 48.7 / 0.8 (1.00) | 25.6 / 11.2 |
| SkiErg release | 44°, +24° | 0.0 / 0.0 | 0.0 / 0.0 | 0.0 / 0.0 (0.00) | 0.0 / 0.0 |
| SkiErg recovery | 64°, -3° | 3.9 / 0.0 | 1.9 / 0.3 | 3.9 / 0.0 (0.01) | 1.9 / 0.3 |
| BikeErg top | 91°, -54° | 34.4 / 0.0 | 16.7 / 3.9 | 28.5 / 0.0 (0.41) | 13.3 / 3.9 |
| BikeErg quarter | 92°, -54° | 35.4 / 0.0 | 17.7 / 3.9 | 29.0 / 0.0 (0.42) | 14.2 / 3.9 |

Wrist (left), thin / stretched, %:

| Phase | Swing, twist | Baseline | Weights only | Correctives only (weight) | Weights + correctives |
|---|---|---|---|---|---|
| row catch | 31°, +8° | 0.0 / 0.0 | 0.0 / 1.2 | 0.0 / 0.0 (0.21) | 0.0 / 1.2 |
| row mid-drive | 25°, -22° | 0.0 / 0.1 | 0.0 / 1.2 | 0.0 / 0.1 (0.14) | 0.0 / 1.2 |
| row finish | 46°, -19° | 0.0 / 0.1 | 0.0 / 2.4 | 0.0 / 0.1 (0.00) | 0.0 / 2.4 |
| row half-slide | 23°, -51° | 0.0 / 0.6 | 0.0 / 2.4 | 0.0 / 0.6 (0.07) | 0.0 / 2.4 |
| SkiErg approach | 78°, +31° | 12.8 / 0.4 | 3.9 / 3.4 | 9.9 / 0.5 (0.37) | 3.4 / 3.5 |
| SkiErg plant | 77°, +24° | 11.9 / 0.3 | 3.6 / 2.7 | 9.8 / 0.5 (0.35) | 3.4 / 2.7 |
| SkiErg pull | 30°, +26° | 0.3 / 0.0 | 0.4 / 1.4 | 0.1 / 0.0 (0.16) | 0.1 / 1.4 |
| SkiErg release | 125°, +16° | 19.3 / 1.2 | 6.8 / 6.2 | 13.2 / 2.1 (1.00) | 5.3 / 6.2 |
| SkiErg recovery | 1°, +15° | 0.3 / 0.0 | 0.2 / 0.0 | 0.2 / 0.0 (0.01) | 0.2 / 0.0 |
| BikeErg top | 60°, +66° | 20.8 / 2.4 | 8.7 / 8.0 | 16.7 / 2.6 (0.39) | 7.4 / 8.0 |
| BikeErg quarter | 59°, +62° | 19.2 / 2.2 | 7.4 / 7.8 | 14.8 / 2.6 (0.40) | 7.4 / 7.9 |

Folded skin (left), % of the near-joint area: baseline / weights only /
correctives only / weights + correctives:

| Phase | Elbow | Knee | Shoulder | Wrist |
|---|---|---|---|---|
| row catch | 0.0 / 0.0 / 0.0 / 0.0 | 8.1 / 9.0 / 7.7 / 9.0 | 7.1 / 13.0 / 7.2 / 13.2 | 0.0 / 0.5 / 0.0 / 0.4 |
| row mid-drive | 0.0 / 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 / 0.0 | 7.1 / 10.6 / 7.3 / 10.8 | 0.0 / 0.5 / 0.0 / 0.5 |
| row finish | 4.2 / 4.7 / 3.9 / 4.9 | 0.0 / 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 / 0.0 | 0.0 / 1.5 / 0.0 / 1.5 |
| row half-slide | 0.0 / 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 / 0.0 | 1.4 / 7.5 / 1.3 / 7.4 | 0.0 / 1.2 / 0.0 / 1.2 |
| SkiErg approach | 0.0 / 0.0 / 0.0 / 0.0 | 8.4 / 9.0 / 7.9 / 8.9 | 12.6 / 15.6 / 13.3 / 17.0 | 1.6 / 3.9 / 1.8 / 4.0 |
| SkiErg plant | 1.2 / 4.3 / 1.3 / 4.3 | 8.4 / 9.0 / 7.9 / 8.9 | 0.0 / 7.5 / 0.0 / 7.5 | 1.6 / 3.9 / 1.8 / 4.0 |
| SkiErg pull | 3.7 / 6.7 / 4.8 / 7.2 | 8.8 / 9.0 / 8.3 / 8.9 | 10.1 / 9.3 / 11.3 / 16.9 | 0.0 / 0.2 / 0.0 / 0.2 |
| SkiErg release | 0.0 / 0.0 / 0.0 / 0.0 | 8.8 / 8.8 / 8.2 / 8.7 | 0.0 / 2.6 / 0.0 / 2.6 | 4.3 / 4.3 / 4.7 / 4.6 |
| SkiErg recovery | 5.1 / 4.7 / 4.9 / 4.8 | 8.6 / 9.0 / 8.1 / 8.9 | 0.0 / 4.7 / 0.0 / 4.7 | 0.0 / 0.0 / 0.0 / 0.0 |
| BikeErg top | 0.0 / 0.0 / 0.0 / 0.0 | 0.0 / 5.1 / 0.0 / 5.3 | 8.5 / 12.7 / 9.1 / 13.8 | 0.0 / 3.2 / 0.4 / 3.3 |
| BikeErg quarter | 0.0 / 0.0 / 0.0 / 0.0 | 7.4 / 8.6 / 7.1 / 8.5 | 9.2 / 12.7 / 9.1 / 13.4 | 0.0 / 3.0 / 0.1 / 3.2 |

Reading:
- **No variant is best everywhere.** At each joint's deepest pose (elbow at the
  rowing finish, knee and wrist at the SkiErg release, shoulder at the SkiErg
  pull):
  - Sharpened weights cut the thin share to 35 % (elbow, wrist), 47 % (knee)
    and 51 % (shoulder) of the baseline. They put 6.2–13.1 % of the
    near-joint area over 2× stretch, where the baseline has 0–1.2 %.
  - Correctives alone keep 54 % (elbow), 68 % (wrist), 75 % (knee) and 79 %
    (shoulder) of the baseline's thin share, with at most 3.5 % stretch
    anywhere.
  - Both together give the lowest thin share (22–41 % of the baseline) and the
    most stretch (up to 15.0 % at the knee).
- **Sharpened weights start folds at shallower angles.**
  - The knee at the BikeErg top (124°) folds 5.1 % of its area, against none.
  - The elbow at the SkiErg plant (103°) folds 4.3 %, against 1.2 %.
  - The shoulder at the SkiErg plant folds 7.5 %, against none.
  - The correctives add at most 1.2 points of fold anywhere (shoulder at the
    SkiErg pull 10.1 → 11.3 %), and reduce it at the knees wherever the
    baseline folds.
- **The fold share does not see the elbow's visible wedge (D5).** At the SkiErg
  recovery the baseline and the sharpened weights fold 5.1 % and 4.7 % of the
  elbow's area. The wedge is a few triangles in the crease.
- **Left and right agree.** The right side's thin share is within 0.9 points of
  the left at the elbows, 2.7 at the shoulders and 1.2 at the wrists. The knees
  differ on the BikeErg because the legs are half a pedal stroke apart: at the
  BikeErg top the left knee is at 124° (1.0 % thin) and the right at 53°
  (31.2 %).
- **Qt applied the weights the CPU drivers give**, within 3.3e-4, for all 8
  drivers at all 11 frames.

### D5. Close-ups: the trade by eye

Native close-ups of the left elbow and knee at each joint's worst phases, in
all four variants (`--views closeup`, the same crop for every variant). They
show what the D4 numbers trade.

- **Elbow, rowing finish (61°).** The baseline elbow is a rounded lump with a
  soft inner crease.
  - Sharpened weights replace the crease with a hard straight fold line, and
    the outline becomes a point.
  - The correctives keep the baseline's shape and fill the outline a little.
  - Weights + correctives look like the sharpened weights.
- **Elbow, SkiErg recovery (61°).** The same, plus a small dark wedge in the
  sharpened crease, where the skin folds into itself. The correctives show
  none.
- **Knee, SkiErg release (42°) and rowing catch (63°).** Sharpened weights make
  the knee slimmer and more angular, with a sharper crease. The correctives
  make it fuller and keep it smooth. The polygonal outline in every variant is
  the mesh's silhouette, not the skinning.
- **The trade.** Sharpened weights fix most of the thinning, but at close range
  the crease reads like folded card. The correctives keep the elbow anatomical
  but fix less.
- **At the replay's chase camera** the variants differ from the baseline in
  169–3,295 px over delta 4 (all eleven phases), out of 3.84 million.

![Elbow close-ups](panels/deform-4-elbow-closeups.jpg)
*Panel 13. Left elbow, native close-ups: rowing finish (top two rows) and SkiErg
recovery (bottom two rows). In each pair of rows: baseline and weights only,
then correctives only and weights + correctives.*

![Knee close-ups](panels/deform-5-knee-closeups.jpg)
*Panel 14. Left knee: SkiErg release (top two rows) and rowing catch (bottom two
rows), in the same order.*

### D6. Shoulders

The shoulder has the widest range of the four joints. Across the eleven phases
the upper arm swings 44–140° from rest and twists from −54° to +103° (D4).
First, the two fixes that work at the elbows and knees were tried. Then two
kinds of helper joint were prototyped. The helpers exist only in the CPU
instrument, on a copy of the baseline skin; no Qt run had them, and nothing
was exported.

**Narrowed weights about halve the thin share but fold the deltoid.**
- Thin share: rowing catch 32.0 → 14.2 %, BikeErg quarter 35.4 → 17.7 %,
  SkiErg pull 61.5 → 31.5 %.
- Folded area: rowing catch 7.1 → 13.0 %, half-slide 1.4 → 7.5 %, SkiErg plant
  0 → 7.5 %.
- In native close-ups (panel 15) the deltoid outline gets an angular corner at
  the SkiErg approach, and a fold line appears near the armpit at the BikeErg
  quarter.

Not recommended.

**One corrective keyed at the deepest pose (the SkiErg pull) cannot serve the
other poses.**
- At its key it cuts the thin share 61.5 → 48.7 %, with 0.8 % stretch.
- At the rowing catch and on the BikeErg the rotation driver gives it 0.41–0.51
  weight. The shape was built for an overhead pose, so it helps little there:
  rowing catch 32.0 → 26.6 %, BikeErg quarter 35.4 → 29.0 %.
- Under the shirt it barely shows (panel 15).

One key cannot serve a joint that moves in two dimensions. A multi-key (RBF)
set is the next step, and each key adds about 0.66 MB of dense targets (D4's
8 shapes cost 5.33 MB).

**Helper prototypes** (`tools/likeforlike.py --helpers`). Their joint matrices
derive from Qt's clavicle and upper-arm matrices for each frame:

- `helper-half`: a half-angle joint at the shoulder that turns by half the
  upper arm's local rotation. Each vertex blended between the clavicle and the
  upper arm is re-split across clavicle, helper and upper arm, with the helper
  at the middle of the blend.
- `helper-twist`: the arm's own skin (within 5–7 cm of the rest arm axis)
  moves from the upper arm to a twist-free shoulder frame (swing only) and a
  mid-humerus joint (swing plus half the twist). The twist then grows along
  the arm.
- `helper-both`: both. The half-angle joint takes half the swing only.
- `helper-twist-all`, `helper-both-all`: the twist split on the whole
  upper-arm group. That group also covers lat and armpit skin up to 20 cm from
  the arm axis.

Shoulder (left) prototypes, thin / stretched / folded, %:

| Phase | baseline | helper-half | helper-twist | helper-both | helper-twist-all | helper-both-all |
|---|---|---|---|---|---|---|
| row catch | 32.0 / 0.0 / 7.1 | 9.8 / 0.4 / 0.3 | 33.4 / 0.0 / 7.1 | 7.8 / 0.8 / 1.8 | 33.4 / 0.0 / 5.3 | 7.8 / 0.8 / 0.0 |
| row mid-drive | 30.5 / 0.0 / 7.1 | 5.9 / 2.2 / 4.2 | 30.0 / 0.0 / 8.7 | 5.9 / 2.6 / 2.8 | 26.1 / 0.0 / 2.8 | 3.4 / 0.8 / 0.0 |
| row finish | 0.9 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| row half-slide | 9.8 / 0.0 / 1.4 | 0.4 / 0.4 / 0.3 | 7.3 / 0.0 / 2.7 | 0.9 / 0.0 / 0.0 | 1.4 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| SkiErg approach | 59.6 / 0.0 / 12.6 | 36.4 / 3.0 / 13.1 | 59.6 / 0.4 / 18.3 | 45.3 / 1.8 / 11.8 | 52.2 / 0.0 / 16.5 | 45.3 / 0.8 / 14.2 |
| SkiErg plant | 9.8 / 0.0 / 0.0 | 1.9 / 0.0 / 0.0 | 11.3 / 0.0 / 0.0 | 1.9 / 0.0 / 0.0 | 12.3 / 0.0 / 0.0 | 1.9 / 0.0 / 0.0 |
| SkiErg pull | 61.5 / 0.0 / 10.1 | 38.9 / 3.0 / 7.7 | 61.5 / 5.3 / 18.5 | 43.3 / 4.5 / 12.0 | 33.4 / 0.0 / 9.0 | 30.5 / 0.0 / 7.5 |
| SkiErg release | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| SkiErg recovery | 3.9 / 0.0 / 0.0 | 0.4 / 0.0 / 0.0 | 3.9 / 0.0 / 0.0 | 0.4 / 0.0 / 0.0 | 3.9 / 0.0 / 0.0 | 0.4 / 0.0 / 0.0 |
| BikeErg top | 34.4 / 0.0 / 8.5 | 15.7 / 0.8 / 4.9 | 34.4 / 4.2 / 10.3 | 8.3 / 2.5 / 4.9 | 29.0 / 0.0 / 4.3 | 5.4 / 0.8 / 0.3 |
| BikeErg quarter | 35.4 / 0.0 / 9.2 | 15.7 / 1.3 / 6.3 | 34.4 / 4.2 / 10.3 | 7.8 / 2.1 / 5.3 | 30.0 / 0.0 / 4.3 | 5.4 / 0.8 / 0.3 |

The near-joint sets cannot see damage further out. The collateral table counts
it over every triangle of the shoulder, upper-arm, chest and torso regions,
both sides. Columns: stretched over 2× / expanded over 2× in area /
compressed below half, % of area:

| Phase | baseline | weights | correctives | both | helper-half | helper-twist | helper-both | helper-twist-all | helper-both-all |
|---|---|---|---|---|---|---|---|---|---|
| row catch | 3.1 / 1.9 / 4.5 | 3.7 / 1.9 / 2.9 | 3.1 / 1.9 / 4.5 | 3.8 / 2.0 / 2.9 | 4.4 / 3.0 / 3.9 | 3.1 / 1.9 / 4.2 | 4.5 / 2.6 / 3.6 | 3.1 / 1.6 / 4.9 | 4.4 / 2.1 / 3.7 |
| row mid-drive | 1.7 / 0.6 / 5.1 | 2.5 / 0.9 / 3.3 | 1.7 / 0.6 / 5.0 | 2.6 / 1.0 / 3.3 | 3.3 / 1.4 / 5.5 | 1.7 / 0.7 / 4.4 | 3.4 / 1.4 / 4.2 | 1.6 / 0.7 / 5.3 | 2.6 / 0.9 / 4.9 |
| row finish | 1.8 / 1.1 / 0.3 | 2.0 / 1.3 / 0.8 | 1.8 / 1.3 / 0.3 | 2.0 / 1.4 / 0.8 | 1.5 / 0.9 / 0.3 | 1.8 / 1.3 / 0.8 | 2.0 / 1.5 / 0.7 | 1.8 / 1.3 / 0.2 | 1.8 / 1.4 / 0.4 |
| row half-slide | 1.1 / 0.5 / 4.1 | 1.8 / 0.9 / 3.5 | 1.1 / 0.5 / 4.0 | 1.9 / 1.0 / 3.4 | 1.3 / 0.6 / 4.5 | 1.1 / 0.5 / 3.4 | 1.6 / 0.8 / 3.2 | 1.2 / 0.6 / 4.0 | 1.3 / 0.7 / 3.7 |
| SkiErg approach | 6.0 / 1.3 / 4.8 | 6.9 / 1.3 / 3.5 | 6.1 / 1.3 / 4.3 | 7.1 / 1.3 / 3.3 | 8.9 / 2.3 / 5.1 | 6.2 / 1.7 / 5.5 | 10.2 / 3.4 / 5.0 | 6.1 / 1.9 / 4.3 | 9.4 / 3.1 / 4.3 |
| SkiErg plant | 1.8 / 0.5 / 3.8 | 2.5 / 0.7 / 3.2 | 1.8 / 0.5 / 3.6 | 2.7 / 0.9 / 3.1 | 2.4 / 0.5 / 2.5 | 1.8 / 0.5 / 4.4 | 2.4 / 0.5 / 2.9 | 1.8 / 0.5 / 4.0 | 2.5 / 0.5 / 2.9 |
| SkiErg pull | 6.7 / 1.3 / 6.3 | 8.1 / 1.4 / 4.4 | 6.9 / 1.3 / 5.6 | 8.4 / 1.4 / 4.2 | 10.4 / 2.0 / 5.0 | 8.4 / 2.8 / 6.0 | 12.7 / 5.4 / 3.5 | 7.8 / 3.2 / 4.3 | 10.1 / 4.3 / 2.7 |
| SkiErg release | 1.2 / 0.9 / 1.5 | 1.2 / 0.9 / 1.9 | 1.2 / 0.9 / 1.5 | 1.2 / 0.9 / 1.9 | 1.2 / 0.9 / 1.1 | 1.2 / 0.9 / 1.1 | 1.0 / 1.0 / 1.0 | 1.0 / 0.9 / 0.5 | 1.0 / 0.9 / 0.2 |
| SkiErg recovery | 1.0 / 0.7 / 2.8 | 1.4 / 0.9 / 2.4 | 1.1 / 0.9 / 2.9 | 1.4 / 0.9 / 2.5 | 1.1 / 0.5 / 1.6 | 1.0 / 0.7 / 2.9 | 1.1 / 0.4 / 1.9 | 1.0 / 0.7 / 2.9 | 1.1 / 0.4 / 1.9 |
| BikeErg top | 2.5 / 1.8 / 5.0 | 3.1 / 1.9 / 3.3 | 2.5 / 1.8 / 4.9 | 3.2 / 2.1 / 3.3 | 4.4 / 3.6 / 5.4 | 3.6 / 2.2 / 4.8 | 5.1 / 2.4 / 4.6 | 2.2 / 0.7 / 5.8 | 3.6 / 0.9 / 5.1 |
| BikeErg quarter | 2.6 / 1.4 / 4.9 | 3.3 / 1.6 / 3.2 | 2.7 / 1.4 / 4.8 | 3.3 / 1.7 / 3.3 | 4.4 / 3.3 / 5.4 | 3.7 / 1.8 / 4.7 | 4.9 / 2.4 / 4.5 | 2.3 / 0.7 / 5.6 | 3.3 / 1.0 / 5.0 |

Influences per vertex: `helper-half` needs at most 4. `helper-twist` and
`helper-both` need 5 on 57 vertices, `helper-twist-all` on 964 and
`helper-both-all` on 555.

What the prototypes show:
- **The half-angle helper is the best rig change found for rowing and the
  BikeErg.**
  - Rowing catch: 32.0 → 9.8 % thin with 0.4 % stretch, and folds 7.1 → 0.3 %.
  - BikeErg quarter: 35.4 → 15.7 %.
  - It stays within the exporter's single four-influence set.
  - Its cost: collateral stretch on the shoulder, chest and torso rises (SkiErg
    pull 6.7 → 10.4 %). At the SkiErg approach and pull the heat sheet shows a
    jagged fold on the torso side (panel 16).
- **A twist joint alone does nothing** on the current weights: rowing catch
  32.0 → 33.4 %. The thin skin there is the armpit and the front of the
  deltoid, which the twist joint does not carry.
- **Twist plus the half-angle helper (`helper-both`)** is the best on the
  BikeErg (7.8 % at the quarter).
  - It cuts a groove along the arm and leaves a light sliver at the armpit
    (panel 16).
  - Its fifth influence is refused by the exporter's attribute set
    (`tools/blender/export_athlete.py:207` admits only `JOINTS_0` and
    `WEIGHTS_0`).
- **Giving the twist split the whole upper-arm group (`-all`)** puts a fifth
  influence on 555–964 vertices and swells the torso at the SkiErg pull.
- **No helper brings the SkiErg approach and pull below 30 % thin.** The best
  helper there is the half-angle one (36.4 % and 38.9 %). The lowest of any
  variant is weights + correctives (23.6 % and 25.6 %), which also has the
  largest fold shares measured (17.0 % and 16.9 %). The overhead range needs
  the lat and armpit skin repainted off the upper-arm group, or a multi-key
  corrective set, before a joint can help.

So the shoulders need a helper joint, not only weights or one corrective; the
half-angle helper comes first. A twist joint is worth adding only after the
armpit skin is repainted. Adoption needs:
- the reviewed `.blend` and its weights (ADR 0019);
- a change to the exporter's fixed 51-joint skin
  (`tools/blender/export_athlete.py:177`);
- the contract's bone count, which the viewmodel cross-checks against the skin
  (`crates/rowplay-viewmodel/src/replay/athlete.rs:565`);
- a transform for each helper on every frame, computed in Rust, through a new
  slot in the 225-float frame or a bridge change (ADR 0017). QML must not
  compute it.

![Shoulder close-ups](panels/deform-6-shoulder-closeups.jpg)
*Panel 15. Left shoulder, native close-ups under the shirt. Rows: SkiErg pull,
SkiErg approach, BikeErg quarter, rowing catch. Columns: baseline, weights only,
correctives only, weights + correctives.*

![Shoulder heat sheet](panels/deform-7-shoulder-heat.jpg)
*Panel 16. Blender heat sheet (Workbench, headless) of the left shoulder, skinned
on the CPU with Qt's joint matrices. Columns: BikeErg quarter, rowing catch,
SkiErg approach, SkiErg pull. Rows: the four like-for-like variants, then the
five helper prototypes. Colour is thickness against rest: blue thinner, red
thicker (full at 0.67 and 1.5).*

### D7. Wrists

The rig puts the forearm's roll at the wrist. There is no forearm twist joint,
so on the BikeErg the hand's 62–66° of twist about its own axis lands on the
wrist's two-bone blend (D4 wrist table).
- **The wrist is thin in two places.** At the SkiErg release it is 19.3 %, a
  bend (swing 125°). On the BikeErg it is 20.8 % at the top, with only 60° of
  swing but +66° of twist: there the twist does it.
- **Sharpened forearm–hand weights** take the BikeErg top to 8.7 % and the
  SkiErg release to 6.8 %, at 6.2–8.0 % stretch. On the BikeErg they fold
  3.0–3.2 % of the area, where the baseline folds under 0.1 %.
- **A corrective keyed at the SkiErg release** gets 0.39–0.40 weight on the
  BikeErg and cuts only to 16.7 %. Like the shoulder, one key does not cover
  both bend and twist.
- **The wrist weights pass is local.** It changed 1,120 vertices, all within
  70 mm of a wrist and at least 219 mm from the elbow. The largest change to a
  finger group was 6.9e-6 (rounding).
- **Adding the wrists changed no other result.** The elbow, knee and shoulder
  figures did not change. The elbow, knee and shoulder panel crops stayed
  pixel-identical, because the hands are outside them.

The next probe is a forearm twist joint that takes half of the hand's twist.
That spreads the roll along the forearm, where anatomy puts it.

## 3. Hands and contact

The table uses native frames and the deformed skin. The first number is the
distance to the actual equipment triangles (unsigned). The second is the
distance to the instrument's analytic cylinder (signed: negative is inside).
Left hand; the right hand agrees within 0.4 mm, except the SkiErg thumb
(15.3 mm at the plant and 24.3 mm at the release).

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
*Panel 17. Rowing mid-drive (fingers inside the handle), SkiErg plant (thumb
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
| Vertex AO, face bake (`v1`–`v3`) | 0 | unchanged (the `COLOR_0` attribute already exists) | inside noise |
| Skin scatter, fabric `CustomMaterial` | 0 | 0 | inside noise |
| SSAO | 0 | 0 | passes 2 → 4, draw calls 97 → 193, vertices drawn 387k → 774k; p95 spikes of 14–16.5 ms in two SSAO runs, not in a third |
| Weights-only pass (elbows and knees; second round: all 8 joints) | 0 | +0 B | not timed: same vertex format and influence count |
| Hairline smoothing | 0 | +4 B | not timed: vertex positions only |
| 4 dense corrective targets | 0 | +2,664,984 B | inside noise (p50 3.5–5.8 ms, p95 5.3–6.4 ms) |
| 8 dense corrective targets (elbows, knees, shoulders, wrists) | 0 | +5,330,080 B (7,358,768 B in all) | not timed; 4 targets were inside the noise |
| Shoulder half-angle helper (CPU prototype) | 0 | not exported | not timed; 1 joint per side, at most 4 influences |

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
- balsam writes morph targets per primitive (32 objects for 4 shapes, 64 for
  8), and every copy needs its weight.
- Vertex colours can only darken a role (`COLOR_0` is normalised and
  multiplies the base colour).
- Normal, AO and detail maps are possible in Qt, but the athlete is built
  without textures by policy (`build.rs` asserts none), so they were not tried.

## 6. Ranked adoption list

Ranked by measured value per unit of cost. Ranks 1–4 change only the reviewed
`.blend` or one material parameter, add no triangle and need no code; they can
ship as one asset change. Rank 4 also needs the owner's eye on the close-ups
(D5).

All of them touch the athlete files that the open `blender/05a`/`05b` stack
(#140, #141) owns, so none can land before that stack does. Each is an owner
decision under ADR 0019 (the accepted route and its reviewed source) and
ADR 0002 (an MIT modification of the CC0 base, recorded in
`ASSET_PROVENANCE.md`). Every one re-pins the GLB and contract in
`crates/rowplay-app/build.rs`.

| Rank | Change | Measured value | Cost | Also touches |
|---:|---|---|---|---|
| 1 | Face bake `v3` in `COLOR_0` (brows, iris, lip tint) with vertex AO | the largest perceived gain (panels 3–4, 7–9); brow edge error p90 0.79 mm; lips 2.7 L\* darker and 5.0 a\* redder than the skin (light), 2.1 and 7.2 (dark); 0 triangles, 0 runtime | low: one reviewed bake step in the export pipeline | the bake's ratios are taken against `Theme`'s light palette; checked in both schemes (panel 7) |
| 2 | Hair edge smoothing | staircase median 0.96 → 0.39 mm, p90 3.8 → 1.2 mm; 0 triangles | low: a vertex slide, plus one temple vertex by hand | — |
| 3 | Skin `specularAmount` 1.0 → 0.5 | most of the waxy streaks gone (205,960 px changed on the SkiErg face); no warmth | very low: one material parameter | the contract's material parameters and the material binding in `build.rs` |
| 4 | Sharpened weights for the elbows, knees and wrists, if the owner accepts the crease by eye (D5) | thin share at the deepest pose to 35 % (elbow, wrist) and 47 % (knee) of the baseline; 0 runtime; exporter unchanged | low: weights in the `.blend`; an owner review of the crease and the elbow wedge; 6.2–13.1 % of the near-joint area over 2× stretch at the deepest poses, and folds at shallower angles (D4) | Phase 5.4 acceptance; not the shoulders (D6) |
| 5 | Per-sport grip calibration against the deformed skin | closes the SkiErg thumb (15–27 mm) and BikeErg ring/little (7–16 mm) gaps; centres the RowErg penetration | low to medium | Layer C (#141), which must not start without the owner; the gate's digit-contact counts |
| 6 | Scatter skin `CustomMaterial` | warmer shadows (R/G 1.215 → 1.340); not a step | medium: `build.rs` binds 8 `PrincipledMaterial`s and asserts no texture; a GLSL snippet is a new kind of source; no `SHARED_VARS` (section 5) | `crates/rowplay-app/build.rs`, `qml/RowPlay/Replay/`, a decision record for shader sources |
| 7 | Corrective shapes for the elbows, knees and wrists | thin share at the deepest pose to 54 % (elbow), 68 % (wrist) and 75 % (knee) of the baseline, with at most 3.5 % stretch; the round, anatomical shape by eye (D5); stacks on rank 4 | high: exporter, canonical layout, viewmodel, a Rust weight driver and a frame or bridge change; +3.99 MB for 6 dense shapes (6 × 666,260 B) (sparse needs canonical-layout and balsam work); 48 morph objects to drive | ADR 0017 (the 225-float frame), the corrective-shape rule in `tools/blender/export_athlete.py`, `tools/blender/canonical.py`, `crates/rowplay-viewmodel/src/replay/athlete.rs` |
| 8 | Shoulder half-angle helper joint | rowing catch 32.0 → 9.8 % thin and folds 7.1 → 0.3 %; BikeErg quarter 35.4 → 15.7 %; at most 4 influences | high: a new joint and its weights in the reviewed `.blend`, the exporter's 51-joint rule, the contract and viewmodel bone checks, a Rust-side per-frame transform; not yet tried in Qt; the SkiErg overhead poses stay 36–39 % thin | ADR 0017, ADR 0019, `tools/blender/export_athlete.py`, `crates/rowplay-viewmodel/src/replay/athlete.rs` |
| 9 | Per-frame hand-opening channel | the phase swing (RowErg: 12 mm little finger, 14 mm palm; SkiErg thumb: 8–9 mm) | high | ADR 0017, Layer C (#141) |

Not recommended:
- SSAO (1,358 px on the SkiErg face for twice the passes);
- fabric sheen (marginal);
- a slimmer hand mesh (1–2 mm to gain);
- smoothed weights (worse on every measure);
- delta-mush correctives (they lost volume);
- sharpened shoulder weights (they fold the deltoid: 7.1 → 13.0 % at the
  rowing catch, with a corner and a crease in the close-ups);
- a single shoulder corrective (one key does not cover swing and twist);
- a twist joint on the current shoulder weights (no gain at the rowing catch).

Next probes, if wanted:
- a milder sharpening (between the committed blend and `--gain 2.5`), judged
  in the same close-ups;
- multi-key (RBF) correctives for the shoulder;
- the half-angle helper in Qt, with the lat and armpit skin repainted off the
  upper-arm group;
- a forearm twist joint;
- the same look on llvmpipe under CI's Linux recipe.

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
E=explore/athlete
# a throwaway worktree for captures, at the snapshot (any path outside this checkout)
XA=/tmp/athlete-xa
git worktree add --detach "$XA" explore/athlete
# look variants (tools/variants.py lists them)
/usr/bin/python3 $E/tools/capture_variant.py --worktree "$XA" \
  --variant look-all --selection look --bench 12 --output $E/captures/v-look-all
# vertex-colour bake, then export with the committed exporter
$B -b --factory-startup --python-exit-code 1 $E/scratch/athlete-base.blend \
  --python $E/tools/bake_vertex_look.py -- --ao --features redness,lips,brows,hairline,iris \
  --output $E/scratch/look-glb.blend --report $E/build/look-glb/bake.json
$B -b --factory-startup --python-exit-code 1 --python $E/tools/export_variant.py -- \
  --source $E/scratch/look-glb.blend --output $E/build/look-glb/rowplay-athlete.glb
# weights-only pass
$B -b --factory-startup --python-exit-code 1 $E/scratch/athlete-base.blend \
  --python $E/tools/weights_pass.py -- --mode sharpen --output $E/scratch/weights-sharpen.blend
# correctives: derive, add as shape keys, export with targets
/usr/bin/python3 $E/tools/make_correctives.py --capture $E/captures/v-baseline \
  --pose row-finish-chase:LeftElbow,RightElbow --pose row-catch-chase:LeftKnee,RightKnee \
  --target radial --output $E/build/correctives-radial/correctives.json
# deformation, hands, heat maps
/usr/bin/python3 $E/tools/deform_metrics.py $E/captures/v-deform-baseline
/usr/bin/python3 $E/tools/hand_metrics.py contacts $E/captures/v-deform-baseline
```

Second round:

```bash
# sharpened weights on all eight joints
$B -b --factory-startup --python-exit-code 1 $E/scratch/athlete-base.blend \
  --python $E/tools/weights_pass.py -- --mode sharpen \
  --joints LeftElbow,RightElbow,LeftKnee,RightKnee,LeftShoulder,RightShoulder,LeftWrist,RightWrist \
  --output $E/scratch/ll-weights.blend
$B -b --factory-startup --python-exit-code 1 --python $E/tools/export_variant.py -- \
  --source $E/scratch/ll-weights.blend --output $E/build/ll-weights/rowplay-athlete.glb
# the baseline walk at eleven phases, with close-ups
/usr/bin/python3 $E/tools/capture_variant.py --worktree "$XA" --variant baseline \
  --selection all --views closeup --output $E/captures/v-ll-baseline
# correctives at each joint's deepest pose: on the committed skin, then on the sharpened weights
/usr/bin/python3 $E/tools/make_correctives.py --capture $E/captures/v-ll-baseline \
  --pose row-finish-chase:LeftElbow,RightElbow \
  --pose ski-release-chase:LeftKnee,RightKnee,LeftWrist,RightWrist \
  --pose ski-pull-chase:LeftShoulder,RightShoulder --output $E/build/ll-correctives/correctives.json
/usr/bin/python3 $E/tools/make_correctives.py --capture $E/captures/v-ll-baseline \
  --glb $E/build/ll-weights/rowplay-athlete.glb \
  --pose row-finish-chase:LeftElbow,RightElbow \
  --pose ski-release-chase:LeftKnee,RightKnee,LeftWrist,RightWrist \
  --pose ski-pull-chase:LeftShoulder,RightShoulder --output $E/build/ll-both/correctives.json
# shape keys and export with targets (ll-both: the same from $E/scratch/ll-weights.blend)
$B -b --factory-startup --python-exit-code 1 $E/scratch/athlete-base.blend \
  --python $E/tools/apply_shape_keys.py -- --correctives $E/build/ll-correctives/correctives.json \
  --output $E/scratch/ll-correctives.blend
$B -b --factory-startup --python-exit-code 1 --python $E/tools/export_variant.py -- \
  --source $E/scratch/ll-correctives.blend --output $E/build/ll-correctives/rowplay-athlete.glb --allow-morph
# native walks of the three variants (repeat with ll-correctives and ll-both)
/usr/bin/python3 $E/tools/capture_variant.py --worktree "$XA" --variant ll-weights \
  --selection all --views closeup --output $E/captures/v-ll-weights
# like-for-like, helper prototypes, heat meshes and the report's tables
(cd $E && /usr/bin/python3 tools/likeforlike.py --capture captures/v-ll-baseline \
  --variant baseline=../../assets/replay/authored/rowplay-athlete.glb --variant weights=build/ll-weights \
  --variant correctives=build/ll-correctives --variant both=build/ll-both --helpers \
  --log correctives=captures/v-ll-correctives/gate.log --log both=captures/v-ll-both/gate.log \
  --heat build/heat-ll --heat-names ski-pull,ski-approach,bike-quarter,row-catch \
  --out notes/likeforlike.json && /usr/bin/python3 tools/report_tables.py notes)
for d in $E/build/heat-ll/*/; do
  $B -b --factory-startup --python-exit-code 1 --python $E/tools/heat_render.py -- \
    --dir "$d" --size 480 --views shoulder,front --scale 0.46
done
# face tuning: the v3 bake, face captures in both schemes, lip contrast
$B -b --factory-startup --python-exit-code 1 $E/scratch/athlete-base.blend \
  --python $E/tools/bake_vertex_look.py -- --ao --features redness,lips,brows,hairline,iris --profile v3 \
  --output $E/scratch/look-v3.blend --report $E/build/look-v3/bake.json
$B -b --factory-startup --python-exit-code 1 --python $E/tools/export_variant.py -- \
  --source $E/scratch/look-v3.blend --output $E/build/look-v3/rowplay-athlete.glb
/usr/bin/python3 $E/tools/capture_variant.py --worktree "$XA" --variant look-v3 \
  --selection look --views faces --output $E/captures/v-look-v3-light
/usr/bin/python3 $E/tools/capture_variant.py --worktree "$XA" --variant look-v3 --scheme dark \
  --selection look --views faces --output $E/captures/v-look-v3-dark
/usr/bin/python3 $E/tools/lip_contrast.py --root $E/captures --mask-from v-look-v1-light v-look-v2-light \
  --captures v-baseline v-look-v1-light v-look-v2-light v-look-v3-light \
  v-baseline-dark v-look-v1-dark v-look-v2-dark v-look-v3-dark --out $E/notes/lip-contrast.json
# panels (from explore/athlete; the other panels follow the same pattern)
(cd $E && /usr/bin/python3 tools/make_panels.py --out panels/deform-4-elbow-closeups.jpg --wrap 2 \
  --capture row-finish-elbow --crop 850,500,1550,1100 --capture ski-recovery-elbow --crop 850,500,1550,1100 \
  baseline=captures/v-ll-baseline weights=captures/v-ll-weights \
  correctives=captures/v-ll-correctives both=captures/v-ll-both)
(cd $E && /usr/bin/python3 tools/heat_sheet.py compose --out panels/deform-7-shoulder-heat.jpg \
  --glob '*-shoulder.png' --width 1200 baseline=build/heat-ll/baseline weights=build/heat-ll/weights \
  correctives=build/heat-ll/correctives both=build/heat-ll/both helper-half=build/heat-ll/helper-half \
  helper-twist=build/heat-ll/helper-twist helper-both=build/heat-ll/helper-both \
  twist-all=build/heat-ll/helper-twist-all both-all=build/heat-ll/helper-both-all)
```

`explore/athlete/README.md` lists every tool. The capture tool refuses a run
whose log shows a runtime or shader error, and restores the throwaway worktree
after every run.
