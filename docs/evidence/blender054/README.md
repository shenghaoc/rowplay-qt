# The athlete's native captures (Linux, 2026-12-07)

The athlete as the app draws it, posed by the body solver (ADR 0022), in a
native Qt window: Linux, Xvfb with Mesa llvmpipe (`xcb`, OpenGL), Qt
6.11.3, light scheme, Medium tier. It was captured at the commit "feat:
draw the one athlete and remove the vendored one", with the tools of the
commit below it ("tools: capture and measure the athlete natively"); each
`manifest.json` pins the commit, the instruments, the `.blend`, GLB and
contract, the equipment and the executable it ran. It is measurement, not
acceptance: the owner judges the athlete from captures like these.

| Directory | Samples | Views |
| --- | --- | --- |
| `light/` | 23: each sport's phases and its worst wrist steps (below) | chase, both hands, both hand masks, upper and lower body, face |
| `plant-release/` | the SkiErg plant (step 0) and release (step 540) | the same, plus the whole athlete from the front and the side |

The samples, by step of the 2,001-step cycle:

- RowErg: catch 0, mid-drive 380, finish 760, half-slide 1380; the worst
  wrist step 724, flexion 800, radial deviation 812, ulnar deviation 1875.
- SkiErg: plant 0, pull 300, release 540, recovery 1100, approach 1900;
  the forearm roll's first and last steps past its range, 192 and 525; the
  worst extension 533, radial deviation 627, flexion 1286, ulnar deviation
  1399.
- BikeErg: top 0, quarter 500; the worst extension 293, ulnar deviation
  1336.

The worst steps are the ones `athlete_checks.rs` reports.

## What is kept

The record keeps what a reader needs and nothing the tools regenerate
cheaply: 13 files, 1.3 MB. `tools/blender/athlete_record.py` wrote them
from the capture's directory.

- `<sport>-panel.jpg`: a row per sample, with the chase view and each
  hand (and, in `plant-release/`, the front and side), cut from the native
  grabs. A panel is for review; no measurement reads it.
- `skin.csv`: per sample, hand and region (the palm and five digits), the
  deformed skin's distance to the equipment's own triangles
  (`equipment_min_mm`, its 5th percentile, the fraction within 2 mm), its
  signed distance to the equipment's labelled cylinder (negative inside it,
  and the fraction inside), each fingertip helper's distance to its own
  skin and to the equipment, and the palm's contract landmark's distance to
  the palm skin and to the equipment.
- `silhouettes.csv`: each hand mask's native and CPU-skinned silhouettes
  and their IoU.
- `deformation.csv`: per sample and body region, the skinned triangles'
  area ratio to rest, their stretch, the rest area whose area falls below
  half, and the rest area whose largest principal (linear) stretch exceeds
  2×.
- `manifest.json`: the capture's manifest, one key per line, with paths
  written from the repository's root.

The raw grabs, transform palettes, masks and full JSON are not kept. To
regenerate them, check out the commit it was captured at and follow
`tools/blender/README.md`, "Capturing the athlete" (`--selection
plant-release` for the second directory).

## Checks that ran

- Every grab used here is opaque (alpha 255 everywhere), and in no chase
  view does one colour cover more than 47.8 % of the frame. Grabs at
  different steps differ: the RowErg catch and finish chase views in
  36.5 % of their pixels, the SkiErg plant and release in 61.0 %, the
  BikeErg top and quarter in 19.8 %.
- The native and CPU-skinned hand silhouettes agree: minimum IoU 0.9875
  (`light/`) and 0.9935 (`plant-release/`), against the tools' floor of
  0.97.
- The eight material roles hold their source values in every capture.
- The gate's capture check refused eight grabs, all of them hand masks:
  the RowErg mid-drive, worst wrist step, flexion and radial-deviation
  samples, both hands. A mask is drawn flat on purpose (the hand over a
  magenta clear colour), and in those close views the magenta covers 60.6
  to 72.2 % of the view, past the check's 60 %. The capture tool accepts a
  refused mask and nothing else; the silhouettes of all eight are measured
  above.

## Figures

The Layer B summary of these figures, against the previous record, is in
[the rebuild record](../../blender-phase5-athlete-rebuild.md#layer-b).

![SkiErg plant and release](plant-release/ski-panel.jpg)
