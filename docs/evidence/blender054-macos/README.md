# Layer B rerun on macOS (2026-12-02): measurements, not acceptance

This is macOS evidence only: Apple M5, macOS 27, Qt 6.11.2, cocoa + Metal,
a 2x display. It says nothing about Linux. The Linux evidence of the
earlier state is in [`../blender054`](../blender054/README.md) and is kept
as written.

The captures were taken at the commit "fix: take the half turn for opposite
unit vectors at rounding level" (the full SHA is in each `manifest.json`),
with ADR 0020's reach adaptation and one athlete. The thumb stays open on
the RowErg, as decided. Layer C has not started, and nothing here is a
contact tolerance or an acceptance claim.

Five captures are kept here. **The current state is
[`round-6/`](#round-6-skierg-plant-and-release-2026-12-03-fifth-capture)
for the SkiErg plant and release, and
[`oblique-grip/`](#oblique-closed-grip-and-the-closed-hands-reach-2026-12-03-fourth-capture-skierg-only)
for the other SkiErg samples, though their grip law was reverted, and
[`pivot-bound/`](#pole-grip-wrist-range-and-worst-steps-2026-12-02-third-capture)
for the RowErg and the BikeErg.** The third capture's rows supersede every
row of the two before it: the hand positions of all three sports changed in
between. The fourth supersedes the third's SkiErg rows only.

- `light/`: light scheme, Medium tier, all 11 RowErg, SkiErg and BikeErg
  phases. 93 captures, 22 hand masks.
- `dark/`: dark scheme, High tier, row catch, ski release and bike quarter.
  29 captures, six hand masks.
- No hold ran out its bound in either walk (`gate.log.gz`). The screen was
  locked during the walks and the window still rendered every frame.
- `manifest.json` pins the capture and analysis tools, the inputs and the
  build. `frames.json.gz` holds the native joint, equipment, camera and rig
  transforms. `materials.json.gz` holds the Qt material state.
- `raw-capture-hashes.json` pins every full-size PNG. The hand-mask PNGs
  are kept unchanged. The `*-panel.jpg` files are review derivatives
  (chase, left hand, right hand); measurements never read them.
- In these copies the home directory in absolute paths is written `~`.
  Nothing else differs from the tool's output.

## SkiErg rerun (2026-12-02, later the same day)

The SkiErg blocked Layer B, so its five phases were captured again after
the solver corrections of the commit "fix: close the SkiErg hands with a
derived hip hinge and remove the wrist jump" (the SHA of the captured tree
is in each `ski-rerun/*/manifest.json`). `light/` and `dark/` are kept as
captured before those corrections: their RowErg and BikeErg rows still
stand, and their SkiErg rows are superseded by this section.

- `ski-rerun/light/`: light scheme, Medium tier, the five SkiErg phases.
  40 captures, ten hand masks.
- `ski-rerun/dark/`: dark scheme, High tier, the same five phases. 40
  captures, ten hand masks.
- No hold ran out its bound in either walk. Minimum mask IoU 0.9948
  (light) and 0.9937 (dark); every mask has alpha 255.
- Same files and the same `~` rule as above. `skin.json` is kept for both
  schemes; they agree to the figures shown.

| Phase | Helpers | Palm gap | Finger gap (index to pinky) | Thumb gap | Fingers inside the grip | Before the corrections: finger gap |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| SkiErg approach | 10/10 | 5.3 mm | 0 | 0 | 19–24 %, to 14.9 mm | 0 |
| SkiErg plant | 10/10 | 3.3 mm | 0 | 0 | 18–24 %, to 15.1 mm | 0 |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 0 | 19–25 %, to 14.6 mm | 0 |
| SkiErg release | 10/10 | 0.1 mm | **0** | 0 | 7–23 %, to 14.0 mm | 9.2–24.6 mm |
| SkiErg recovery | 10/10 | 5.4 mm | 0 | 0 | 19–24 %, to 14.6 mm | 0 |

- **The release gap is gone.** The fingers were 9.2 to 24.6 mm off the
  grip; every finger now touches it, in both hands and both schemes.
- **Why the helpers read 10/10 while the skin was off the grip.** The
  finger rotations in `frames.json.gz` (`grip`) are identical, bit for
  bit, in the capture with the gap and the capture without it. The helper
  count comes from the digit closure, which is solved in the hand's own
  frame around the grip the hand aims at. It does not read where the
  posed hand is. With the hand short of the pole, the closure still
  closed, around a grip that was not there. The count is a statement
  about the closure, not about contact.
- The plant, pull and recovery rows are unchanged to 0.1 mm: no hinge acts
  at those three samples. The approach row changed (palm 5.4 to 5.3 mm,
  pinky share 34 % to 23 %): that sample is inside the flexion window.
- **The wrist is bent past what a wrist does at the release.** In
  `ski-rerun/light/ski-panel.jpg` the hand is folded back under the
  forearm. The solver's own figures: wrist flexion reaches 131° and
  deviation 112°, and one of them is over 100° for 68 of the 2000 steps
  (524 to 595). The web reference rig reaches 109° and is over 100° for 8
  steps. The grip frame the contract gives sits opposite the forearm
  there, for the web's rig too. This is recorded as open with the
  deformation findings. Nothing was fitted to hide it.
- Fingers still pass into the grip in every phase. Layer C owns that.

Reproduction: as below, with `--selection ski` on both capture commands
and `--contacts` on both analyses.

## Round 6: SkiErg plant and release (2026-12-03, fifth capture)

Taken at the commit "tools: let the athlete capture's steps run past the
gate's sequence" (the full SHA is in `round-6/manifest.json`): the web's
SkiErg hand law with no pivot, and the derived thumb opposition. Light
scheme, Medium tier, `--selection plant-release`: the plant (step 0) and
the two release samples (540, 651), each in the chase, front and side
views and both hands, with hand masks. macOS evidence only.

- No hold ran out its bound. Every capture's alpha is 255. Mask IoU at
  least 0.9954.
- `ski-panel.jpg` is a review derivative: one row per sample, columns
  chase, front, side, left hand, right hand.
- The helpers read 10/10 in all three samples.

Rendered skin to the pole (`round-6/skin.json`; the smallest distance of
the actual skin, and the proxy's smallest signed distance, negative
inside), millimetres, left and right hands:

| Sample | Palm | Index | Middle | Ring | Pinky | Thumb |
| --- | --- | --- | --- | --- | --- | --- |
| Plant (0) | 0 / -2.5 | 0 / -13.3 | 0 / -13.5 | 0 / -15.1 | 0 / -10.1 | **18.8 / 13.3 and 15.3 / 9.2** |
| Release (540) | 0 / -6.7 | 0 / -11.5 | 0 / -12.9 | 0 / -14.0 | 0 / -4.9 | **26.7 / 22.3 and 24.3 / 21.0** |
| Release (651) | 0 / -11.1 | 0 / -9.4 | 0 / -14.4 | 0 / -11.7 | 0 / -15.9 | **15.6 / 15.6 and 11.4 / 11.4** |

The fingers and the palm reach the pole and pass into it, as in every
capture before (a Layer C item). **The thumb's skin is now 11.4 to
26.7 mm off the pole**, while its helper's pad is on the surface. With the
web's opposition the thumb, folded toward the tip, passed into the pole
(proxy -8.2 to -16.0 mm in the captures above). Helper contact does not
describe the thumb's skin here, as on the BikeErg's ring finger and pinky.

## Oblique closed grip and the closed hand's reach (2026-12-03, fourth capture, SkiErg only)

Captured at the commit "tools: capture the SkiErg's new worst steps" (the
SHA is in each `oblique-grip/*/manifest.json`), after the solver commit
"fix: hold the ski pole obliquely in the closed hand and solve the pole on
that hand's reach". This is macOS evidence only.

- `oblique-grip/light/`: light scheme, Medium tier, the 11 SkiErg samples:
  93 captures, 22 hand masks.
- `oblique-grip/dark/`: dark scheme, High tier, the same samples. Its
  `skin.json` gives the same distances as the light one, so its mask PNGs
  are not kept; `raw-capture-hashes.json` pins them.
- No hold ran out its bound in either walk. Minimum mask IoU 0.9946
  (light) and 0.9938 (dark); every mask has alpha 255.
- `ski-panel.jpg` is a review derivative: one row per sample in the order
  of the table, with the chase view, the left hand and the right hand.
- `oblique-grip/ski-wrist-per-step.csv`: the SkiErg wrist at every step,
  as in the third capture, on the new code.
- **RowErg and BikeErg were not captured again.** The two changes are the
  SkiErg's only: the oblique grip applies to the pole, and the reach
  change is in the pole solve. Their rows in the third capture stand.

The worst-step samples changed with the motion:

| Sample | Step | The worst step of |
| --- | ---: | --- |
| `ski-pull-ulnar` | 440 (was 434) | ulnar deviation in the pull, 57.1° (was 67.2°) |
| `ski-reach` | 462 (was `ski-lock`) | the closed hand at the end of its reach; the hinge is 0 here now |
| `ski-release-pivot` | 651 | pole pivot in the release, 70.9° |
| `ski-hinge` | 663 (new) | the hip hinge, 1.10°, in the release |
| `ski-pivot` | 1294 | pole pivot of the cycle, 74.1° |
| `ski-ulnar` | 1999 | ulnar deviation of the cycle, 69.9° (was 80.8°) |

The plant sample (step 0) is also 69.9°.

Rendered-skin contact, for the worse hand (`oblique-grip/light/skin.json`):

| Sample | Helpers | Palm gap | Finger gap (index to pinky) | Thumb gap | Fingers inside the grip |
| --- | --- | ---: | ---: | ---: | --- |
| SkiErg approach | 10/10 | 0 | 0 | 0 | 8–24 %, to 14.4 mm |
| SkiErg plant | 10/10 | 4.2 mm | 0 | 0 | 20–24 %, to 15.0 mm |
| SkiErg pull | 10/10 | 4.2 mm | 0 | 0 | 20–24 %, to 15.0 mm |
| SkiErg release | 10/10 | 3.8 mm | 0 | 0 | 20–24 %, to 15.0 mm |
| SkiErg recovery | 10/10 | 4.7 mm | 0 | 0 | 20–24 %, to 14.8 mm |
| SkiErg `ski-pull-ulnar` | 10/10 | 4.6 mm | 0 | 0 | 20–24 %, to 15.0 mm |
| SkiErg `ski-reach` | 10/10 | 4.0 mm | 0 | 0 | 20–24 %, to 15.0 mm |
| SkiErg `ski-release-pivot` | 10/10 | 0 | 0; index 0.5 mm, pinky **4.8 mm** | 0 | 0–44 %, to 15.9 mm |
| SkiErg `ski-hinge` | 10/10 | 0 | 0; index 0.3 mm, pinky **3.9 mm** | 0 | 0–51 %, to 16.0 mm |
| SkiErg `ski-pivot` | 10/10 | 0 | 0; pinky **4.1 mm** | 0 | 0–32 %, to 13.8 mm |
| SkiErg `ski-ulnar` | 10/10 | 4.2 mm | 0 | 0 | 20–24 %, to 15.0 mm |

What it shows:

- **Hand closed.** The pole lies along the knuckle line, 10.85° from
  square. Every finger touches, and the palm is 3.8 to 4.7 mm off the pole
  (5.2 to 5.9 mm with the square grip). The wrist is still past the normal
  range at the plant and at `ski-ulnar` (69.9° of ulnar deviation against
  30°), and the panel shows it bent. It is left to show.
- **Pole pivoted.** As before: the fingers stay closed while the pole
  crosses the hand, the pinky is 3.9 to 4.8 mm off it, and the helpers
  read 10/10.
- **`ski-hinge`.** The trunk is 1.10° extended, the largest hinge of the
  cycle. The hand is open on the strap there.

Reproduction: as below, with `--selection ski` on both capture commands and
`--contacts` on both analyses.

## Pole grip, wrist range and worst steps (2026-12-02, third capture)

(Its SkiErg rows are superseded by the fourth capture above.)

Captured at the commit "tools: capture the worst step of each measure, not
only the phases" (the SHA is in each `pivot-bound/*/manifest.json`), after
two solver commits: "fix: give the SkiErg hand its pole's freedom and bound
every wrist by the normal range" and "fix: let the ski pole pivot in the
palm only while its strap carries it".

- `pivot-bound/light/`: light scheme, Medium tier. The 11 phases and seven
  worst-step samples, 18 in all: 149 captures, 36 hand masks.
- `pivot-bound/dark/`: dark scheme, High tier, the same 18 samples. Its
  `skin.json` agrees with the light one to 0.05 mm in every row, so its
  mask PNGs are not kept; `raw-capture-hashes.json` pins them.
- No hold ran out its bound in either walk. Minimum mask IoU 0.9947
  (light) and 0.9937 (dark); every mask has alpha 255.
- `row-panel.jpg`, `ski-panel.jpg` and `bike-panel.jpg` are review
  derivatives: one row per sample in the order of the table, with the
  chase view, the left hand and the right hand.
- `pivot-bound/ski-wrist-per-step.csv`: the SkiErg wrist at every step of
  the 2000-step cycle, both hands (flexion, radial deviation, degrees past
  the normal range, pole pivot, hip hinge). It is not a capture: the
  ignored test `print_the_skierg_wrist_per_step` prints it from the solver
  (arm64). Extension and ulnar deviation are negative.

Why all three sports were captured again. Dropping the web's forgiven reach
shortfall for the athlete moved the hands, because the solver's later
passes aimed at the moved target. An earlier record said the pose did not
change; that was wrong. Measured against the tree before the change:

- RowErg hands moved by up to 26.3 mm toward the handle (34.9 mm from it
  before, 26.4 mm after), on 1523 of 2001 steps.
- BikeErg hands moved by 34.5 to 35.8 mm onto the hoods, at every step.

The worst-step samples (steps of the 2000-step cycle):

| Sample | Step | The worst step of |
| --- | ---: | --- |
| `row-radial` | 731 | RowErg wrist radial deviation, 36.3° |
| `row-reach` | 1731 | RowErg hand residual against the handle, 26.4 mm |
| `ski-pull-ulnar` | 434 | SkiErg ulnar deviation in the pull, 67.2° |
| `ski-lock` | 462 | the closed hand's arm out of reach; the hip hinge has just arrived |
| `ski-release-pivot` | 651 | SkiErg pole pivot in the release, 70.9° |
| `ski-pivot` | 1294 | SkiErg pole pivot of the cycle, 74.1° |
| `ski-ulnar` | 1999 | SkiErg ulnar deviation of the cycle, 80.8° |

The plant sample (step 0) is itself the plant's largest ulnar deviation
(79.2°). The BikeErg has no worst step: its wrist and its hand
residual are the same at every step. No sample is the worst step of the
palm gap: skin distances exist only for captured samples, so the largest
palm gap below is the largest of 18 samples, not of the cycle.

Rendered-skin contact, for the worse hand (`pivot-bound/light/skin.json`):

| Sample | Helpers | Palm gap | Finger gap (index to pinky) | Thumb gap | Fingers inside the grip |
| --- | --- | ---: | ---: | ---: | --- |
| RowErg catch | 8/10 | 0 | 0 | 0 | 30–48 %, to 16.9 mm |
| RowErg mid-drive | 8/10 | 0 | 0 | 0 | 27–50 %, to 14.6 mm |
| RowErg finish | 8/10 | 0 | 0 | 0 | 20–44 %, to 13.6 mm |
| RowErg half-slide | 8/10 | 0 | 0 | 0 | 42–71 %, to 22.6 mm |
| RowErg `row-radial` | 8/10 | 0 | 0 | 0 | 19–44 %, to 13.6 mm |
| RowErg `row-reach` | 8/10 | 0 | 0 | 0 | 41–64 %, to 22.8 mm |
| SkiErg approach | 10/10 | 0 | 0 | 0 | 8–23 %, to 14.3 mm |
| SkiErg plant | 10/10 | 5.6 mm | 0 | 0 | 19–25 %, to 14.6 mm |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 0 | 19–25 %, to 14.6 mm |
| SkiErg release | 10/10 | 5.8 mm | 0 | 0 | 19–24 %, to 14.6 mm |
| SkiErg recovery | 10/10 | 5.2 mm | 0 | 0 | 19–24 %, to 14.6 mm |
| SkiErg `ski-pull-ulnar` | 10/10 | 5.9 mm | 0 | 0 | 19–25 %, to 14.6 mm |
| SkiErg `ski-lock` | 10/10 | 5.9 mm | 0 | 0 | 19–24 %, to 14.6 mm |
| SkiErg `ski-release-pivot` | 10/10 | 0 | 0; pinky **5.0 mm** | 0 | 0–43 %, to 15.8 mm |
| SkiErg `ski-pivot` | 10/10 | 0 | 0; pinky **4.2 mm** | 0 | 0–32 %, to 14.3 mm |
| SkiErg `ski-ulnar` | 10/10 | 5.3 mm | 0 | 0 | 19–24 %, to 14.6 mm |
| BikeErg top | 10/10 | 0 | 0; ring **7.3 mm**, pinky **16.0 mm** | 0 | 4–7 %, to 4.3 mm |
| BikeErg quarter | 10/10 | 0 | 0; ring **7.3 mm**, pinky **16.0 mm** | 0 | 4–7 %, to 4.3 mm |

What the table shows:

- **RowErg.** The skin touches in all six samples, the two worst steps
  included, with 8/10 helpers and the thumb open. The catch's 2.5 mm palm
  gap is gone. The fingers still pass into the handle, by less than before
  at the catch and the mid-drive (to 16.9 mm and 14.6 mm; 22.9 mm before).
- **BikeErg.** The palm skin now touches the hood (13.1 mm off before).
  The ring finger is 7.3 mm and the pinky 16.0 mm off it, where the pinky
  was 0.5 to 2.9 mm off before, and the helpers still read 10/10. The hand
  now sits on the contract's grip point, and the two outer fingers do not
  reach the hood from there. Layer C owns that.
- **SkiErg, hand closed (plant, pull, the two pull extremes, release,
  recovery, `ski-ulnar`).** The pole is square in the hand: pivot 0. Every
  finger touches, and the rows agree with each other to 0.7 mm. The wrist
  is what differs: ulnar deviation is 79.2° at the plant sample and 80.8°
  at `ski-ulnar`, against a normal range of 30°. It is left to show.
- **SkiErg, pole pivoted (`ski-release-pivot` 70.9°, `ski-pivot` 74.1°,
  approach 34.5°).** The strap carries the pole and the pole crosses the
  hand. The fingers are still closed, because the closure is solved once
  per sport around a square grip: the pinky is 4.2 to 5.0 mm off the pole,
  up to 43 % of a finger is inside it, and the helpers read 10/10. A hand
  that opens with the pivot needs a per-frame finger channel, which the
  frame does not carry. That is a Layer C requirement, written in the
  spec with this evidence.
- **Helper counts did not change and cannot.** 8/10, 10/10 and 10/10 are
  solved once per sport switch, in the hand's own frame. They read the same
  with the pole square or pivoted, and with the BikeErg's pinky 16 mm off.

Reproduction: as below, with `--selection all` on both capture commands and
`--contacts` on both analyses. The per-step table:

```sh
cargo test -p rowplay-viewmodel --test athlete print_the_skierg_wrist_per_step \
  -- --ignored --nocapture | grep '^CSV,' | cut -c5-
```

## Instrument check

`skin-validation.json`: the native hand mask against the CPU-skinned
silhouette. Minimum IoU 0.9948 (light) and 0.9953 (dark), above the 0.97
the tool requires. Every mask has alpha 255.

A 2x display needed one instrument correction first: the tool cropped the
grab in points, not device pixels, and refused the first capture
(`fix: crop HiDPI native captures in device pixels`).

## Rendered-skin contact (`light/skin.json`)

Distances are from the deformed skin to the actual equipment mesh, per
region, for the worse hand. "Gap" is the nearest skin point. "Inside" is the
share of the region's skin samples inside the grip's cylinder proxy, with
the deepest point. Sampling covers the skin to 1 mm.

| Phase | Helpers | Palm gap | Finger gap (index to pinky) | Thumb gap | Fingers inside the grip | Before ADR 0020 (Linux, left hand): nearest finger |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| RowErg catch | 8/10 | 2.5 mm | 0 | 0 | 45–65 %, to 22.9 mm | 0 |
| RowErg mid-drive | 8/10 | 0 | 0 | 0 | 41–69 %, to 22.9 mm | 0 |
| RowErg finish | 8/10 | 0 | 0 | 0 | 20–44 %, to 13.6 mm | 0 |
| RowErg half-slide | 8/10 | 0 | 0 | 0 | 42–71 %, to 23.0 mm | 0 |
| SkiErg approach | 10/10 | 5.4 mm | 0 | 0 | 19–34 %, to 13.9 mm | 51.8 mm |
| SkiErg plant | 10/10 | 3.3 mm | 0 | 0 | 18–24 %, to 15.1 mm | 0 |
| SkiErg pull | 10/10 | 5.2 mm | 0 | 0 | 19–25 %, to 14.6 mm | 0 |
| SkiErg release | 10/10 | 0 | **9.2–24.6 mm** | 0 | none | 109.9 mm |
| SkiErg recovery | 10/10 | 5.4 mm | 0 | 0 | 19–24 %, to 14.6 mm | 0 |
| BikeErg top | 10/10 | 13.1 mm | 0; pinky 2.9 mm | 0 | 1–20 %, to 13.6 mm | 35.5 mm |
| BikeErg quarter | 10/10 | 13.1 mm | 0; pinky 0.5 mm | 0 | 2–17 %, to 12.3 mm | 48.5 mm |

What the table shows:

- **BikeErg.** The skin now reaches the hoods in both phases. Before the
  hip hinge the nearest finger was 35.5 mm and 48.5 mm away. The palm skin
  stays 9.1 to 13.1 mm off the hood, and the pinky up to 2.9 mm.
- **SkiErg.** Four of five phases hold the grip. At the release the palm
  touches and the fingers are 9.2 to 24.6 mm off the grip: that phase is
  inside the window where the arm's usable reach runs out (the solver's
  94.3 mm residual). Before the adaptation the fingers were 109.9 mm away.
- **RowErg.** Unchanged by the adaptation, as expected: the oar follows the
  arm. The skin touches in every phase.
- **A gap of 0 is not a good grip.** In every closed phase the fingers pass
  into the grip: up to 71 % of a finger's skin is inside the scull handle,
  to its axis (the handle's radius is 23 mm). The helper chains close on
  the grip's surface, and the skin around them is thicker than the helpers
  assume. That is the calibration Layer C owns. It is recorded here, not
  fitted.
- **Helper counts are not skin contact.** The SkiErg release reads 10/10
  with every finger off the grip.
- The RowErg thumb's tip is 5.2 to 36.7 mm from the handle, and it stays
  open as decided.

## Reach bound (`reach-bound.json`)

The conservative palm-skin reach from the captured shoulder now exceeds the
distance to the hood by 141.0 to 144.2 mm in both BikeErg phases (light and
dark agree). In the earlier evidence the same bound fell short by at least
18.8 mm, which was the blocker.

## Deformation (`deformation.json`)

Same singular-value method as before. The worst regions are still the ones
the rebuild document lists: the torso (99th-percentile stretch 3.73 at the
row catch), the upper arms (2.81 at the ski pull, visible in
`light/ski-panel.jpg`), the digits and palms. Deformation was not changed
by this work and still needs refinement.

## Reproduction

```sh
source .envrc
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  python3 tools/blender/capture_athlete.py --output build/athlete-macos-light
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  python3 tools/blender/capture_athlete.py --output build/athlete-macos-dark \
  --scheme dark --tier high --selection stressed
python3 tools/blender/athlete_skin.py build/athlete-macos-light --contacts
python3 tools/blender/athlete_skin.py build/athlete-macos-dark
```

The capture tool needs a clean committed tree, and the analysis needs numpy
and Pillow.
