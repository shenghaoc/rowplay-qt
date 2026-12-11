# The authoring record: the silhouette findings adopted as three pull requests

This folder is the record of how `rowplay-athlete.blend` was edited for
the stack `athlete/02-build` → `athlete/03-unisuit` → `athlete/04-hair-hems`
(2026-12-12). The edits were made in Blender 5.3.0's interface on the Mac,
driven through Blender's MCP bridge: each step presses the operator an
artist would (select, Shrink/Fatten with proportional editing, Bisect,
Knife Project, Select Loops, Assign), and `session.py` wraps and logs
them. Nothing here is a generator. No image is kept.

| file | what |
|---|---|
| `session.py` | the helpers loaded into the running Blender |
| `01_build.py`, `.log.json` | PR 1: the rower's build, vertex moves only |
| `02_unisuit.py`, `.log.json` | PR 2: the armhole loops |
| `02b_outfits.py`, `.log.json` | PR 2: the outfit regions (ADR 0026): slots, the short sleeves' hems, the wrist and knee rings, the headband |
| `03_hair_hems.py`, `.log.json` | PR 3: the hairline, the hair's volume, the collar band |
| `03b_outfits_on_hair.log.json` | PR 3: `02b_outfits.py` made again on the PR 3 source |
| `pipeline.sh`, `pin.py` | after File > Save: correctives, export, pins, measurements, captures |
| `gates.sh`, `cap_mac.sh`, `capdiff.py`, `crop.py`, `sheet.py` | the gates and the capture comparison |
| `compare_sources.py`, `deform_diff.py`, `shape_roles.py`, `trial.sh`, `export_variant.py`, `run_counted.py` | checks used on the way |

## Order of work, and one thing to know

PR 2 was first made as one sleeveless suit and PR 3 was made on it. The
owner then decided on an outfit per sport. `02b_outfits.py` was made on the
PR 2 source, and made again on the finished PR 3 source
(`03b_outfits_on_hair.log.json`), instead of repeating the hair session by
hand. So the PR 3 source is PR 2's plus the hair and collar edits, except
on the head: there the headband's edges are cut on the new hair and have
other vertices than PR 2's.

`03_hair_hems.py` is the record of a session made by hand and is not
re-runnable: Knife Project gave 261 new vertices on a re-run against the
session's 187. `01`, `02` and `02b` re-run to the same result.

Blender was started for this with `--online-mode` so that the MCP add-on
could listen on localhost. The repository's exporter and tools ran
headless with `--factory-startup` as always.

## Measurements

Captures are 2400 × 1600, Metal, Qt 6.12.1. Pixels are those that differ
by more than 4 in a channel, summed over the twelve chase frames or the
twelve close-ups of the phase walk. Two runs of one build differ by 0
pixels, except the BikeErg's catch frame, where the HUD's clock moves
(2,471 pixels).

| | triangles | GLB bytes | `.blend` bytes | authored pack bytes | chase px vs previous (light / dark) | close-up px vs previous |
|---|---:|---:|---:|---:|---:|---:|
| main | 48,632 | 2,212,064 | 2,333,165 | 18,830,085 | | |
| PR 1 build | 48,632 | 2,212,064 | 2,330,812 | 18,827,732 | 24,464 / 24,720 | 191,909 / 182,374 |
| PR 2 outfits | 49,414 | 2,293,208 | 2,380,516 | 18,958,580 | 133,279 / 132,836 | 720,083 / 717,083 |
| PR 3 hair, collar | 49,900 | 2,324,024 | 2,406,051 | 19,014,931 | 15,408 / 12,878 | 212,744 / 203,326 |

The pack's bound is 20,971,520 bytes. The triangle target is 60,000.

Frame time (`ROWPLAY_REPLAY_BENCH=1`, debug builds, two interleaved runs of
each, twelve profiles): every median is 7.90 to 8.11 ms and every p95 9.24
to 10.31 ms on all four builds. That is this Mac's display interval, so
the runs show no build missing a frame and nothing finer. The athlete
draws sixteen primitives from PR 2 on, where it drew eight.

Hero fit: every bounded row keeps its value and verdict on all three. The
deformation table: PR 1 improves ten shoulder rows and worsens three by
0.1; the knees read as on main; PR 2 and PR 3 read as PR 1.

The earlier, sleeveless PR 2 measured 44,614 / 44,273 chase pixels against
PR 1 with 48,950 triangles and a 2,221,692-byte GLB.
