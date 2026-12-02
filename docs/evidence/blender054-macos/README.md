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
