# Evidence: the baked SkiErg and BikeErg skies (issue #67)

Evidence for the pull request from `claude/baked-sport-skies`, which bakes the
SkiErg and BikeErg skies through the rower's sky pipeline and removes the
run-time `ProceduralSkyTextureData`. Nothing here is a build input. All of it
comes from one 4-core Linux VM: Ubuntu 24.04, Qt 6.11.3, Xvfb + llvmpipe
(Mesa 25.2.8, LLVM 20.1.2), `QT_QPA_PLATFORM=xcb`, `QSG_RHI_BACKEND=opengl`,
`LIBGL_ALWAYS_SOFTWARE=1`, debug builds, 2026-12-02.

## What was measured, at which commits

| Side | Captures | Timings |
| --- | --- | --- |
| before | `main` at `43b10f2`, with the procedural sky (light); `4186251`, the replay-entry trace branch on that `main`, trace off (dark) | `4186251` |
| after | `baf5e41`, this change before its rebase onto `8a09ab1`, which changed no rendering code | `9771cae` with the trace branch's two commits cherry-picked onto it (local) |

`4186251` and `baf5e41` were not pushed under those names. The trace branch
(`claude/trusting-hopper-rhls6y`) was rebased onto `8a09ab1` since, and
`8a09ab1` changes only the Windows release binary's subsystem. `9771cae` is
on `claude/baked-sport-skies`, and the commits after it change only docs.

## Captures (`sport-skies/captures/`, `sport-skies/sheets/`)

These are the full gate walk's replay captures (`replay-ski`, `replay-bike`,
`replay-row`, 1200 × 800), taken before and after in each scheme. Each sheet
shows the two captures, a 2× zoom across the horizon, and the difference
amplified 25×, both at the zoom and for the whole frame.

- **Light:** `ROWPLAY_FORCE_COLOR_SCHEME=light`.
- **Dark:** `ROWPLAY_FORCE_COLOR_SCHEME=dark` plus
  `QT_QPA_PLATFORMTHEME=gtk3 GTK_THEME=Adwaita:dark`. Under Xvfb the scheme
  pin alone leaves the palette light, and with it the walk.

| Scheme | Sport | Pixels that differ | Largest delta | Pixels above delta 3 | Where |
| --- | --- | --- | --- | --- | --- |
| light | ski | 60.5 % | 3 | 0 | everywhere, by 1 (a few by 2–3) |
| light | bike | 59.8 % | 10 | 10,153 | rows 172–182: the horizon line |
| dark | ski | 70.4 % | 51 | 8,644 | rows 152–175, columns 0–537: the horizon where it shows |
| dark | bike | 36.8 % | 17 | 17,402 | rows 167–185: the horizon line |
| light / dark | row | 5 / 9 px | 1 / 2 | 0 | unchanged (noise) |

Two light walks of the same tree differed by 13 px (ski) and 24 px (bike), at
delta 2 at most. The differences above are therefore the change, not noise.

- **Sky and lighting:** away from the horizon, the sky and the lit scene
  agree within delta 3.
- **The horizon line is softer.** The skies keep their colours, but
  where the sky meets the ground the edge spreads over about twice as many
  rows. In the dark ski capture at column 100, the step from the sky
  (46, 99, 130) to the snow runs over rows 168–174 before and over rows
  160–174 after.
- **The cause** is the probe's face size. Quick 3D's run-time prefilter made
  512 px cube faces. The baked probes use the rower's compaction to 128 px
  faces (`tools/blender/probes.py`), and the sky box samples the probe's
  sharpest level.
- **The sun disc** is not in frame in any capture.

## Replay entry (`sport-skies/timing/`)

These are `tools/replay-entry.py --runs 3 --cache both` outputs: the press to
the first presented frame, with medians of three runs. A cold run has every
Qt and Mesa shader and pipeline cache empty; a warm run follows one priming
walk.

```bash
QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  xvfb-run -a python3 tools/replay-entry.py --runs 3 --cache both --out <dir>
```

In both sets, the first warm SkiErg run after the priming walk generated
410–419 ms of shaders that the other two did not. The cause is unexplained;
the median leaves that run out.

## Scripts (`sport-skies/scripts/`)

`skydiff.py <before.ppm> <after.ppm>` prints a pair's pixel statistics (the
gate also saves each capture as a PPM). `sheets.py <dir> <out>` draws the
sheets from `<dir>/caps/{before,after}-*` and expects `skydiff.py` at
`<dir>/bin/`.
