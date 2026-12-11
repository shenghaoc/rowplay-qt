# Athlete silhouette: what stops the mannequin read at the chase camera

Exploration on `explore/athlete-silhouette`, from `main` at `6c43943`.
Nothing tracked outside this folder changed: no asset, gate, roadmap, ADR or
MANIFEST edit. The scripts are prototypes that measure ideas. Under ADR 0002
and 0021 none of them may produce a committed asset; adopting any change
means a reviewed hand edit in `rowplay-athlete.blend` (see
[Adopting](#adopting)). Reproduction commands are in [README.md](README.md).

## Summary

- **Biggest win per unit cost: a sleeveless unisuit.** Moving the sleeve and
  armhole faces from the fabric role to the skin role costs no triangles,
  passes or texture. It changes more chase pixels than any other single
  idea, and by eye it is the change that makes the figure read as a rower
  rather than a man in a T-shirt. The prototype's armhole edge follows
  mesh edges, so it is stepped at close-up, and the ski catch shows the
  suit wall's inside under the arm. A hand-cut edge loop fixes both.
- **Second: a rower's build by vertex moves.** This is zero runtime cost. It
  gives broader trapezius and latissimus (a V-taper from behind), leaner
  upper arms and smaller hips, aimed at the published anthropometry of
  Olympic rowers. It reads clearly on the skier and the cyclist from
  behind and is subtle on the rower side-on. It also improves the shoulder
  deformation measures. It costs a small worsening at the knee.
- **Level of detail works in Qt 6.12.1 with skinning and the eight
  correctives.** balsam's `--generateMeshLevelsOfDetail` output skins and
  morphs on every level. At the chase camera it draws ~1.8k instead of
  48.6k triangles per athlete instance, and the close-ups keep full detail.
  That needs a model bias of 0.25: Qt's default (1.0) drops the hair
  silhouette at chase. It saved 0.7–2.0 ms of render-thread time per frame
  at the high and ultra tiers, a consistent result but inside base's
  run-to-run spread. Its costs are +2.70 MB of binary and a visible loss of
  the rower's facial features at chase.
- **Hair volume and the garment shell are worth it only as hand work.** The
  prototypes read at chase (hair ~380 px per frame, suit bulk and hems
  ~600). Their failures (a stepped hairline, frayed hem edges, a torn
  collar trim) come from scripting the cut. They are not costs of the idea.
- **Shoes: not worth it as prototyped.** A welt and lace panel on the
  existing wedge change ~70 px per chase frame. A real sole needs a
  remodel, and at ~55 px of athlete the foot is 3–4 px tall.
- **No bone had to move.** Every change is soft-tissue volume, surface or
  role assignment. The 241-float frame, the eight correctives and the
  shoulder helpers are unchanged. The correctives were re-derived by the
  committed `athlete_correctives.py`, and the GLBs passed every check in
  the committed exporter.

## Method

**Variants.** `tools/variant.py` opens the committed `.blend`, applies named
steps, re-derives the correctives and exports through the committed
exporter (`tools/make.sh`). Running it with no steps reproduced the
committed source SHA (`2bb7494e…`) and a byte-identical GLB (2,212,064
bytes), so the pipeline itself adds nothing. The variants are:

| variant | steps |
|---|---|
| build | muscle fields: lats, teres major, upper/middle trapezius, lateral/posterior deltoid, erector spinae, quadriceps, hamstrings, gastrocnemius; ankle −3 mm; brachioradialis; neck base |
| lean | build + upper arm −8 mm, hip −6 mm, chest front −5 mm, belly −5 mm |
| suit | garment shell: 3.5 mm bulk, 1 mm wall, 5 mm hem band raised 1.5 mm |
| straps | suit + sleeve and armhole faces moved to the skin role (sleeveless) |
| hair | hairline relaxed (≤5.45 mm), 4 mm inset, 4–13 mm thickness by up-facing normal, seeded tufts |
| shoes | 2.5 mm welt 6–18 mm above the sole, 2 mm lace panel |
| all | build, lean, suit, hair, shoes |
| all2 | build, lean, straps, suit, hair, shoes |

Every field displaces along the normal and is restricted to its owner
bones. The hands, head, feet and eyes are frozen, which keeps the grips,
the face and the foot contact. The fields are smoothed over six rounds.

**Captures.** The release app with debug assertions (`tools/cap.py`) ran
natively on D3D11 on Qt 6.12.1 with the `captures` profile, phase shots and
close-ups. That gives 12 chase frames (row, ski and bike × catch,
mid-drive, finish, mid-recovery, ghost loaded) plus 12 close-ups and 4
blade twins, in the light scheme and the dark (blue-hour) scheme. The table
counts pixels whose largest channel delta exceeds 4 against `base`.

A second run of `base` gave **0** changed pixels in every frame, so the
capture itself is repeatable. Two frames still carry stray differences
from replay timing: `phase-row-middrive` for hair, light (951 px scattered
over the whole frame), and `phase-bike-catch` for hair, dark (the HUD's
"ahead by" text changed). The athlete's share of those frames is about
100–400 px.

**Deformation.** `athlete_deformation.rs`'s `print_the_deformation_table`
ran with `ROWPLAY_ATHLETE_GLB` set to each variant. The tables are in
`notes/deform-*.txt` and the comparison in `notes/deform-compare.md`. Each
cell gives thin / stretched / folded %, worst side.

## The build, against published rowers

The reference is Kerr et al. 2007, *J Sports Sci* 25(1):43–53,
doi:10.1080/02640410600812179: anthropometry of 140 open-class male
Olympic rowers (Sydney 2000), stature 193.3 cm and mass 94.3 kg.

The reference column scales Table 1 by 187.6/193.3 (the athlete's stature).
Chest, arm and forearm girths are the uncorrected Table 3 values, weighted
99:41 between finalists and the rest. Waist, thigh and calf are corrected
girths plus π × an assumed skinfold (1.2, 1.0 and 0.6 cm). Table 2's
proportional Z-scores show the shape: chest depth +1.50 and forearm +1.53,
but hip girth −0.81. Elite rowers are deep-chested with big forearms and
proportionally small hips. Bourgois et al. 2000 (*Br J Sports Med*
34:213–216, junior rowers 187.4 cm / 82.2 kg) agrees on stature and mass;
its tables could not be retrieved (reCAPTCHA).

Girths were measured on the rest pose by plane cuts, taking the loop
nearest the body axis (`tools/sections.py`; `notes/girths.md`):

| cm | rower ref. | base | build | lean |
|---|---:|---:|---:|---:|
| chest | 105.5 | 115.3 | 118.1 | 117.2 |
| waist | 85.0 | 88.4 | 89.9 | 88.7 |
| hips (gluteal) | 99.4 | 105.4 | 105.9 | 104.5 |
| upper arm, mid | 32.5 | 39.1 | 39.3 | 36.1 |
| forearm, max | 30.1 | 31.4 | 31.7 | 31.7 |
| mid-thigh | 57.2 | 58.7 | 59.8 | 59.7 |
| calf, max | 38.0 | 39.6 | 40.4 | 40.4 |
| biacromial (joints) | 42.4 | 44.0 | 44.0 | 44.0 |

The base (the CC0 base scaled ×1.106) is not too small. It is the wrong
shape: a soft chest, heavy upper arms and wide hips for a rower. So rower-like
means **redistributing** volume, not adding it: more trapezius,
latissimus and back, and leaner arms and hips.

The prototype still runs large everywhere except the forearm, because it
only adds back muscle and trims the arms and hips. A hand edit should take
volume off the chest front, waist and hips. The cuts above the waist may
not separate the arm from the torso in the A-pose, which inflates the chest
figure (the suit variants' 145–149 cm chest is that artefact).

## Results

### Chase-camera and close-up pixels

The chase rower is ~55 px tall and the skier ~170 px. Values are pixels
with delta > 4 against `base` (`notes/pixels.md` has every frame):

| | build | lean | suit | straps | hair | shoes | all | all2 | lod025 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 12 chase frames, light | 10,486 | 13,377 | 7,151 | 14,801 | 4,543 | 851 | 18,914 | 25,638 | 18,659 |
| 12 chase frames, dark | 11,498 | 14,497 | 7,488 | 15,133 | 5,172 | 1,089 | 20,266 | 27,117 | — |
| 16 close-ups and blade twins, light | 80,355 | 128,733 | 71,491 | 162,329 | 54,502 | 6,232 | 209,841 | 296,295 | 11,852 |

For scale, #269's face and hand detail changed 44 px at chase.

Per sport (all2, light) the changes are row ~1,000–1,400 px per frame,
ski ~3,000–5,000 and bike ~1,250. The skier is seen from behind and
largest, so the back changes (V-taper, sleeveless) show most there.

### What reads at the chase camera, by eye

Crops were enlarged 2–3× from the native captures, comparing base, all and
straps, light and dark.

- **Sleeveless (straps):** reads at every sport and scheme. The shoulder
  becomes skin-coloured deltoid against the coloured suit. This is the
  colour-blocking change that makes "rowing unisuit" legible at 55 px.
- **Build and lean:** the V-taper and trapezius line read on the skier and
  cyclist from behind. The rower side-on shows slimmer arms and a smaller
  seat, which is subtle.
- **Suit bulk and hems:** a cuff edge is barely visible at chase. At
  close-up the hems read as raised cuffs, but their edges are frayed: the
  hem band follows the trim role's irregular border. The collar trim tears
  at the bike close-up, and base already has a smaller tear there.
- **Hair:** the rounder crown reads at chase as a fuller head. At close-up
  the hairline is still stepped. Its zig-zag is a whole face deep, so
  relaxing the vertices cannot fix it; it needs a re-cut.
- **Shoes:** no visible change at chase.
- **The ghost** follows the athlete in every frame: it is the same mesh and
  materials at the ghost's translucency, and no variant broke its look.

Close-up defects in the prototypes, all from scripting:

1. The straps armhole is stepped along mesh edges (bike close-up).
2. At the ski catch, the armpit shows the inside of the suit's 1 mm wall
   (a pale patch). With a sleeveless cut the wall must be closed or turned
   inward.
3. The hems fray and the collar trim tears (suit).
4. The hairline is stepped (hair).

### Triangles and bytes

| variant | triangles | GLB bytes | Δ GLB | .blend bytes |
|---|---:|---:|---:|---:|
| committed | 48,632 | 2,212,064 | — | 2,333,165 |
| build | 48,632 | 2,212,100 | +36 | 2,335,782 |
| lean | 48,632 | 2,212,048 | −16 | 2,335,943 |
| suit | 49,824 | 2,256,336 | +44,272 | 2,382,712 |
| straps | 50,040 | 2,260,192 | +48,128 | — |
| hair | 48,840 | 2,219,552 | +7,488 | 2,341,690 |
| shoes | 48,632 | 2,212,060 | −4 | 2,333,508 |
| all2 | 50,232 | 2,267,388 | +55,324 | — |

Everything is far below the 60,000 target. The authored pack is 18.84 MB
of its 20 MiB limit; all2 adds 55 kB.

### Deformation

Values are worst side, thin / stretched / folded %, from
`notes/deform-compare.md`:

| joint, phase | base | build | lean | all2 | straps |
|---|---|---|---|---|---|
| Shoulder, row finish | 5.4 / 0.0 / 0.0 | 0.5 / 0.0 / 0.0 | 2.0 / 0.0 / 0.0 | 2.0 / 0.0 / 0.0 | 5.4 / 0.0 / 0.0 |
| Shoulder, ski approach | 12.2 / 0.0 / 0.0 | 10.0 / 0.0 / 0.0 | 10.4 / 0.0 / 0.0 | 10.4 / 0.0 / 0.0 | 12.2 / 0.0 / 0.0 |
| Shoulder, bike top | 7.3 / 0.4 / 2.4 | 6.3 / 0.0 / 1.0 | 6.8 / 0.0 / 1.0 | 6.8 / 0.0 / 1.0 | 7.3 / 0.4 / 2.4 |
| Elbow, row finish | 13.0 / 6.7 / 5.1 | 13.1 / 6.8 / 5.2 | 12.8 / 5.9 / 5.1 | 12.8 / 5.9 / 5.1 | 13.0 / 6.7 / 5.1 |
| Elbow, ski pull | 8.8 / 6.0 / 4.8 | 8.8 / 6.2 / 5.0 | 8.6 / 5.2 / 4.4 | 8.6 / 5.2 / 4.4 | 8.8 / 6.0 / 4.8 |
| Knee, row catch | 13.2 / 7.0 / 9.1 | 13.2 / 7.6 / 9.5 | 13.2 / 7.6 / 9.5 | 13.2 / 7.6 / 9.5 | 13.2 / 7.0 / 9.1 |
| Knee, bike top | 11.0 / 6.8 / 8.7 | 11.3 / 7.4 / 9.1 | 11.3 / 7.4 / 9.1 | 11.3 / 7.4 / 9.1 | 11.0 / 6.8 / 8.7 |

- Shoulder volume improves the shoulder measures in every sport.
- Leaner upper arms improve the elbow.
- The quadriceps and gastrocnemius fields worsen the knee slightly (+0.6
  stretched, +0.4 folded). A hand edit should keep the added volume away
  from the knee's crease, or drop the gastrocnemius field (it is barely
  visible at chase).
- Hair, shoes and straps leave the table identical to base.
- The suit's small shoulder "gain" is the shell's offset, not better
  skinning.

No variant broke the grips: build.rs measures the grip surfaces on every
build, and every variant built. The seat contact was not re-measured. The
lean step takes up to 6 mm off the glutes, so Phase 6's hero fit (seat and
foot-stretcher contact) must be re-checked before adoption.

### Level of detail

**It works in Qt 6.12.1.** `balsam --generateMeshLevelsOfDetail` on the
committed GLB produced a mesh with levels for all eight submeshes. The
standalone probe (`tools/lodprobe/LodProbe.qml`) and the app build
(`cap.py build --lod`, through `tools/balsam-lod.cmd`, with no tree edit)
show:

- **Skinning works on every level.** A forearm rotated 100° deforms
  identically in shape at levels 0 and 1.
- **The eight correctives act on every level.** Morph weights of 0 and 10
  change 4,049 px at the 2.6 m LOD level and 3,438 px at full detail, with
  the same exaggerated shapes in both.
- **build.rs accepts the output unchanged.** Its corrective binding and
  material-role binding pass; it only needs balsam's flag.

Index counts drawn (`renderStats.drawVertexCount`, one athlete, eight
draws) by camera distance and `levelOfDetailBias`:

| distance | full | bias 1.0 (Qt default) | bias 0.5 | bias 0.25 | bias 0.1 |
|---|---:|---:|---:|---:|---:|
| 1.2 m (close-up) | 145,896 | 38,508 | 75,747 | 90,846 | 145,896 |
| 2.6 m | 145,896 | 11,199 | 25,446 | 49,299 | 144,156 |
| 9 m | 145,896 | 3,081 | 5,595 | 13,116 | — |
| 23.6 m (~55 px, chase) | 145,896 | 984 | 1,770 | 5,523 | 11,199 |
| 40 m | 145,896 | 648 | — | 2,982 | — |

By eye at 23.6 m (enlarged 4×), bias 0.25 cannot be told from full detail.
Bias 0.5 and the default 1.0 lose the hair's shape: the head goes bald and
lumpy. At 2.6 m, bias 0.25 keeps the figure and loses some hair volume at
the back. The lowest level (forced with bias 1000) is a broken blob, so
the far end of the chain must never be reached at a distance where it is
seen.

**In the app at bias 0.25**, the close-ups are unchanged: 30–115 px per
frame, against a capture noise of 0. The exceptions are the ski catch and
mid-recovery close-ups (~3,000 px each, where the camera is farther) and
the row finish (1,395). Chase frames change 1,000–2,400 px each. By eye,
ski and bike look the same. The rower's eyes and brows drop out, because
the eye and face-detail submeshes simplify to nothing at 55 px. That is the
same pixel count of change as the silhouette work, but it is a loss.

Costs:

- The athlete mesh grows from 6.37 to 9.07 MB (meshDataSize 2.80 to
  4.20 MB). The binary grows by 2.70 MB (40.74 to 43.45 MB). That counts
  against ADR 0011's replay inventory, though not the authored pack.
- Each level is generated by meshoptimizer inside balsam, so the shapes are
  not reviewed art. They are, however, derived from the reviewed mesh at
  build time, like the existing conversion.

Why it saves less than the triangle count suggests: Qt skins and morphs in
the vertex shader, so a lower level saves vertex-shader invocations
(skinning plus eight morph lookups per vertex), and the fragment work is
the same. At chase the athlete covers ~1,000 px; it is drawn three times
(athlete, ghost, water reflection), and each draw now skins ~1.8k instead
of ~24k vertices.

### Timing

The `quick` profile ran with `ROWPLAY_REPLAY_BENCH=1` and no vsync, on
D3D11 on this machine's integrated GPU. It measures 600 frames per sport
and tier. The runs were interleaved (base, lod025, all2, all2, lod025,
base) with nothing else running. The table gives the mean of the two
runs' medians of `View3D.renderStats.frameTime` (render-thread time), the
two medians in brackets, then the wall frame time (`notes/bench.md`).
GPU timestamps were not measured.

| sport-tier | base | lod025 | all2 |
|---|---:|---:|---:|
| row-high | 20.27 (19.29/21.24) / 17.80 | 18.48 (17.88/19.09) / 16.34 | 20.80 (20.71/20.88) / 18.30 |
| row-ultra | 24.48 (22.97/25.99) / 21.63 | 22.47 (21.96/22.98) / 19.29 | 25.29 (25.00/25.58) / 22.57 |
| ski-high | 13.14 (12.42/13.86) / 10.93 | 12.23 (12.13/12.33) / 10.02 | 13.42 (13.34/13.50) / 11.20 |
| ski-ultra | 17.49 (16.04/18.95) / 14.91 | 16.24 (15.80/16.68) / 14.27 | 18.66 (18.52/18.81) / 15.44 |
| bike-high | 11.22 (10.67/11.77) / 8.50 | 10.00 (9.63/10.37) / 7.81 | 12.30 (11.33/13.27) / 8.68 |
| bike-ultra | 14.72 (14.01/15.43) / 12.27 | 13.97 (13.71/14.23) / 11.54 | 14.50 (14.94/14.05) / 12.62 |

The low and medium tiers sit at a ~6 ms floor in every build and show
nothing.

- **all2 against base:** +0.3 to +1.2 ms, inside base's own run-to-run
  spread (up to 3 ms between its two runs). The silhouette changes add
  ~1,600 triangles and cost nothing measurable.
- **lod025 against base:** 0.7 to 2.0 ms lower (5–9%) in every high and
  ultra row. In every row it is below base's mean, though inside base's
  spread for some tiers. That is a consistent saving at the size the
  vertex-work argument predicts, not a proven one. A GPU-timestamp
  measurement, or more runs, would settle it.

## Ranked: chase gain per unit cost

Ranked by visible gain at the chase camera for the cost in triangles drawn,
passes, texture bytes and frame time. Nothing here adds a pass or a
texture, and none of the costs grows with quality.

| # | change | chase gain | runtime cost | contract impact | files touched |
|---|---|---|---|---|---|
| 1 | **Sleeveless unisuit**: sleeve and armhole faces to the skin role, with a hand-cut armhole edge loop and a closed or inward wall | Largest single change (~7,600 px over suit alone, light). Reads as a rower at every sport and scheme | 0 passes, 0 texture. ~200 triangles for a clean edge loop | None: same eight roles. The theme tint and the ghost's translucency cover a smaller fabric area | `rowplay-athlete.blend`, `rowplay-athlete.glb`, ASSET_PROVENANCE, MANIFEST |
| 2 | **Rower's build**: V-taper (trapezius, latissimus, teres, rear deltoid), leaner upper arm (−3 cm girth), smaller hips and belly | 13,377 px chase (light). Clearest from behind (ski, bike) | 0: vertex moves only. Same triangles and bytes. all2 timing is within noise of base | None. Correctives re-derived. Hero fit re-check (seat contact −6 mm at the glutes) | same as 1 |
| 3 | **Hair volume and a re-cut hairline** | 4,543 px chase. A fuller crown at chase; the hairline matters only in close-ups | +208 triangles (prototype) | None | same as 1 |
| 4 | **Garment hems and bulk** (raised cuffs at the leg and sleeve hems, ~3 mm body bulk) | 7,151 px chase, mostly the bulk outline | +1,192 triangles | None | same as 1 |
| 5 | **Level of detail** (balsam `--generateMeshLevelsOfDetail`, athlete `levelOfDetailBias: 0.25`) | A cost saving, not a gain. Small loss: the rower's eyes at chase | Saves ~47k skinned triangles per instance at chase (×3 instances). −0.7 to −2.0 ms render-thread time at high and ultra (inside noise). +2.70 MB binary | No asset contract change. Build-time: one balsam flag for the athlete pack in `build.rs`, one QML property on the generated Model | `crates/rowplay-app/build.rs` (balsam flag, bias line in the generated component or on the scene's athlete instances), `docs/qt-bridges-notes.md` |
| 6 | **Shoes** (welt, laces) | 851 px chase. Invisible at 55 px | 0 (prototype) | None | same as 1 |

Rejected, or not worth it at this camera:

- **Alpha-tested hair cards.** Their cost grows with quality (overdraw, an
  extra transparent sort, texture). The hair shell above gives the chase
  outline for 208 triangles.
- **Normal or detail textures for seams.** #269 showed surface detail is
  invisible at chase. Textures also add bytes and break the "no images"
  exporter rule.
- **A racerback cut.** Its edges follow mesh edges (ragged). It belongs to
  the same hand edit as item 1, if wanted.
- **Colour blocking by vertex colours** (side panels within the suit). This
  was not built. It would add a `COLOR_0` attribute and a material change
  to read it, which is a contract change to the role materials, for a
  pattern the sleeveless cut already gives at chase.

## Infeasible as scripted, feasible by hand

- **Hairline.** The scalp/hair border is a whole face deep. Smoothing the
  border vertices (≤6 mm) cannot remove the steps. It needs a re-cut of the
  hair faces along a drawn line.
- **Armholes and hems.** Clean garment edges need edge loops placed where
  the edge should be. Insetting the existing role borders gives frayed
  edges.
- **Shoes.** The shoe is a low-poly wedge. A sole that reads needs a
  remodel (~300–500 triangles), and at 55 px it would still not read.
- **Hip crease.** The lean step's hip field cannot separate the glute fold
  from the thigh at the seat. Hand sculpting is needed.

## Adopting

1. Apply the chosen changes as reviewed hand edits in
   `assets/replay/authored/rowplay-athlete.blend` on the CC0 base. Use the
   prototype's fields (in `tools/variant.py`, with amplitudes and centres)
   as a guide, not as a generator.
2. Re-run `tools/blender/athlete_correctives.py` and export with
   `tools/blender/export_athlete.py`. Update the source SHA, ASSET_PROVENANCE
   and MANIFEST.
3. Re-check Phase 6's hero fit (grips, seat, foot stretchers, pedals),
   `print_the_deformation_table` at the deepest poses, and the capture
   gates.
4. LOD is independent of the asset: one balsam flag and a bias of 0.25 on
   the athlete Model, verified with the close-up captures (which must stay
   at full detail) and the timing bench.
