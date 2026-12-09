# How far can the surroundings go? (exploration report)

Exploration only, not a phase. Base: `main` at `9297080`. Branch
`explore/surroundings`, local, not pushed. No product file, committed asset,
gate, ADR, spec, roadmap or `MANIFEST.json` was edited: every experiment is a
QML patch that the capture harness applies for one run and then restores.
Machine: Apple M5, macOS 27.2.1, Qt 6.11.2 (the pin) on Metal, 1920 x 1080.

## Summary

Five changes together move the scene from "a clean diagram" to "a place",
and they cost about half a millisecond on this GPU:

1. **Haze matched to the sky's horizon** (fog retune): the far bank dissolves
   into the sky instead of turning grey-green. Free.
2. **Impostor tree lines** on the woodland ring and the far bank (2,223 cards
   rendered from our own tree variants): the horizon gets a treeline. +0.1 to
   +0.4 ms.
3. **A cloud sky** (Cycles-rendered procedural clouds as skybox faces, with a
   re-baked probe): the empty gradient gets structure. +0.05 to +0.3 ms.
4. **A planar water reflection** (a second View3D with a mirrored camera):
   banks, tower, buoys and the athlete appear in the water. About +0.35 ms
   at quarter size. This is the biggest single change and the riskiest one:
   four Qt faults were found on the way, and one of them blocks it on Qt
   6.11.2. That one does not reproduce on Qt 6.12.0 (section 4.5).
5. **A wet band and silt lip** where the banks meet the water. Free.

Measured together (`best3`, six interleaved pairs): **+0.45 ms at Medium and
+0.28 ms at Ultra** on a 5.0 to 5.4 ms frame. With everything on, Ultra
renders in 5.6 ms of the 8.33 ms available at 120 Hz.

What did not work: SSR (+22 ms, streak curtains), SSGI (+7 ms, washed-out
frame), SSAO (invisible at chase distances, or uniform darkening when
strong), and the ReflectionProbe (pale water with no banks in it).

Beyond those five:

- **Blue hour needs its own sky, not glow.** A dusk cloud sky and probe,
  haze in the dusk horizon colour and lit windows turn "daylight through a
  blue filter" into a dusk: 63 to 66 % of pixels change (section 4.6). Glow
  costs about 1 ms at Medium and turns the windows white.
- **What the Cycles style frames still have over Qt is tone, not
  structure** (section 5). The Qt set has their clouds, tree lines,
  mirrored banks and lit windows, but its ground and water sit too close to
  the sky. Their water colour (`#33464a`) closes about half to two thirds of
  the water's gap and costs nothing (5.1).
- **Qt 6.12 is the enabler.** The reflection's blocking fault does not
  reproduce on 6.12.0. 6.12's SkyMaterial would replace the baked sky faces
  and probes at the same cost, as long as the clouds do not move: moving
  clouds cost 3 to 19 ms (section 4.10).
- **Baked lightmaps are not usable in Qt 6.11:** instanced models bake as
  one copy at their node origin, and one plane took 23 MB (section 4.11).

Section 9 ranks the changes. Everything but the planar reflection can ship
on Qt 6.11.2 today, most of it as QML and style changes. The cloud faces
and the impostors need about a quarter of a MiB more than the authored
pack has left (ADR 0011).

![Before and after, Medium](report-images/after-light-medium.jpg)

*Before (left, `main`) and after (right, all five changes), Medium tier, at
the approved moment and at 250, 625 and 875 m of the second lap. Native Qt
6.11.2 captures.*

## 1. Tools

| Tool | Check | Use |
| --- | --- | --- |
| Blender 5.3.0 (build 2026-11-10) | `--version` | Cloud skies, the impostor atlas, the style frames and scene inspection, headless (`-b --factory-startup -P`). |
| Blender Lab's MCP server | Not installed. Installing it needs a download, which this session did not do without the owner's approval. | Not used. Every Blender step is a script under `tools/`, which is also easier to review and repeat. |
| Qt 6.11.2 (pinned), cocoa + Metal | Native app runs, 1920 x 1080 View3D grabs, Metal GPU timestamps | Every capture and timing. |
| Qt 6.12.0, separate install in `~/Qt/6.12.0` (present since 2026-10-16) | Its `qml` tool runs a scratch scene | The SkyMaterial test (4.10) and the visibility repro (4.5) only. The repository's pin is unchanged. |
| Own vision | Corroboration only | Every claim below starts from pixel statistics (AGENTS.md). |

## 2. Method

- **Captures.** `tools/xcap.py` patches the QML, builds, opens the app in
  a native window and walks the replay to the approved moment (986 m) and to
  0, 125 ... 875 m of the second lap. At each point it grabs the View3D at
  1920 x 1080, at Medium (tier 1) and Ultra (tier 3). Captures are
  deterministic: the same variant at the same point is identical across runs
  (e9b against e9d: 0.00 % of pixels differ).
- **Frame time.** The harness plays 3 s windows at each point, interleaving
  variants (A, B, A, B), and reads Qt's "last retrieved GPU frame time"
  (Metal command-buffer timestamps, which include every View3D in the
  window). A delta is the median over points of (variant - base) at the
  same tier and point (`tools/paired.py`).
- **Noise.** The M5 changes its GPU clock with load, and these loads are 3 to
  6 ms of an 8.33 ms frame. With 2 to 6 pairs, a delta inside +-0.5 ms is
  noise. Absolute numbers move by about 15 % between runs, so compare only
  inside one run.
- **Contention.** Another session ran its own rowplay-app on this Mac during
  part of the work. A covered window renders a handful of frames, and two apps
  share the GPU. Windows with fewer than 100 frames, or that overlapped
  another rowplay-app, are dropped, and from e7 on the harness holds while
  one runs.
- **Pixels.** `tools/vdiff.py` reports the share of pixels that moved more
  than 8 levels, the mean difference per third of the frame, and the
  luminance spread of the top 12 % (sky structure) and of the band at 30 to
  45 % (the horizon). Every capture's alpha is 255 everywhere (checked
  before reading colours).
- **Order.** A variant's look can depend on the variant before it (4.5,
  fault 4). From e13c on, the harness runs variants in the order given;
  earlier runs used the patches' order, which each run's `result.json`
  records. No comparison in this report is affected.

Raw numbers per run: [notes/results.md](notes/results.md). Critique notes:
[notes/critique.md](notes/critique.md).

## 3. Before: the scene on `main`

| Band | What is there | Finding |
| --- | --- | --- |
| Near, < 15 m | Water, buoys, the hero | Matte grey-blue water. The tiled normal map shows as large sheen patches, and only the probe is reflected: no bank, tower or tree ever appears in the water. |
| Mid, 15 to 60 m | Banks, pontoons, tower, bridge, boards | Uniform lawn and a hard, even shoreline with no wet band. Plain white structures; at Low and Medium (no shadows) nothing has contact darkening, so pontoons and the tower float. |
| Far, 60 to 200 m | Campus, woodland, parkland trees | Single-tone tree blobs from four silhouettes. The woodland belt does not separate from the trees in front of it. |
| Horizon, > 200 m | Far bank, sky | Two-tone smooth hills with no treeline. The fog colour (`#c7cdd1`) is darker than the sky's horizon (`#d8dddc`) and stops at 0.35 beyond 180 m, so hills turn grey-green instead of fading into the sky. The sky is a gradient with no structure: luminance spread 0.8 to 8 in the top 12 % of the frame where nothing intrudes. |

By zone, the campus and finish (8 to 56 degrees of the lap) has the best
composition and suffers most from flat materials. The woodland banks (56 to
300 degrees) are long stretches of empty lawn, the most repetitive part of
the lap. The wetland (300 to 358 degrees) has the only near-bank detail.

At blue hour the sky stays pale (top-of-frame luminance 197 to 200 of 255),
the lawn goes near-black, and nothing is lit: it reads as daylight through a
blue filter.

Frame time on `main` (GPU, 1080p): Low about 3.6 ms, Medium 3.3 to 3.8,
High 5.5 to 6.1, Ultra 5.2 to 6.0. Blue hour: Medium 4.0 to 4.65, Ultra 5.6
to 6.0.

## 4. Experiments

### 4.1 Haze matched to the horizon (E1)

`ExtendedSceneEnvironment`'s fog, retuned: near 10 m, far 700 m, curve 0.6,
density 0.75, colour `#d8dddc` (the probe's horizon radiance in sRGB) instead
of 45 to 180 m, density 0.35, `#c7cdd1`.

- 11 to 16 % of pixels change. The luminance spread of the horizon band
  drops by 3 to 6 at every point (50.9 to 45.9 at 500 m): the far bank moves
  toward the sky.
- Cost: -0.00 ms (Medium), +0.08 ms (Ultra), 5 pairs (E8).
- Near trees keep their colour, far trees fade, the far bank becomes a
  silhouette. A stronger setting (0 to 900 m, curve 0.5, density 0.9) also
  moved the middle third of the frame (5 levels) and was not kept.

![Haze](report-images/e1-haze.jpg)

### 4.2 Cloud sky (E3, E5)

`tools/sky.py` renders a procedural cloud world in Cycles (world nodes
only: noise textures on a cloud plane over the committed sky ramp, and a
broad glow toward the key light; no image input) to a 4096 x 2048
equirectangular image. `tools/skybox.py` cuts 1024 px cube
faces for `SceneEnvironment.SkyBoxCubeMap`. The same world at 512 x 256 is
baked to a replacement probe through balsam, with the committed probes' exact
layout (1,048,436 bytes).

- Sky structure: the luminance spread of the top 12 % goes from 0.9 to 7.9
  to 7.8 to 24 where nothing intrudes.
- Lighting stays put: per channel, the upper-hemisphere mean radiance of the
  new probe is within 2 % of the committed one (overcast) and 6 % (blue
  hour).
- Cost: +0.05 ms (Medium), +0.31 ms (Ultra), 5 pairs. GPU memory: 24 MiB
  per scheme for six 1024 px RGBA8 faces.
- Size: the faces are 4.0 MB per scheme as PNG, which does not fit the
  authored pack: its pinned files take 8,092,112 of 8,388,608 bytes, which
  leaves 296,496. As JPEG (quality 80, optimised Huffman tables) they are
  150,274 bytes (overcast) and 92,948 bytes (blue hour).
- Two Qt quirks, both handled in the generator: Qt samples PNG skybox faces
  as linear (sRGB-encoded faces rendered 23 levels too bright), and
  `CubeMapTexture` faces are mirrored in x against the usual face table
  (checked with a debug sky at five headings).

![Cloud sky](report-images/e3-sky.jpg)

### 4.3 Impostor tree lines (E6)

`tools/impostors.py` renders the four committed tree variants (our own meshes
from `rowing-environment.blend`) orthographically into one 780 x 455 RGBA
atlas (217,646 bytes as PNG). It then scatters cards on the terrain of the
woodland ring (r 112 to 200 m, 639 cards) and on the far bank's ridge
(r 238 to 300 m, 1,584 cards) in noise-clustered woods. Every card faces the
basin centre: the
camera stays within about 35 m of it, so a card is never seen more than about
17 degrees off its normal. Eight instanced draws, 4,446 triangles.

- 5 to 12 % of pixels change, all of it in the far band and the horizon.
- Cost: +0.41 ms (Medium), +0.19 ms (Ultra) alone (E8, 5 pairs); inside
  the combined run's +0.09 / -0.07 ms. The triangles are negligible; the
  cost is most likely alpha-tested fill (not measured apart).
- Tuning left: poplars at 8 % read as spikes above the canopy, and still
  stand out at 3.2 % (about 28 m tall against a 10 to 13 m canopy). Group them
  in rows or drop them from the far ring. The woodland ring hides the far
  hills completely at some headings; thinning it would keep both.

![Impostors](report-images/e6-impostors.jpg)

### 4.4 Wet band and silt lip (E7, E8)

The land's PrincipledMaterial becomes a CustomMaterial (`shaders/land.vert`,
`shaders/land.frag`) that darkens a band 0.45 m above the waterline (wet
ground: darker, smoother, more specular) and draws a thin pale silt lip at
the water's edge.

- 1.4 to 3.6 % of pixels change, along every shoreline.
- Cost: +0.01 ms (Medium), +0.06 ms (Ultra).
- Qt quirk: a shaded CustomMaterial multiplies `BASE_COLOR` by the mesh's
  vertex colour itself, after `MAIN` (the CustomMaterial page documents
  `VAR_COLOR` but not this). The first version also multiplied it and turned
  the lawn from 91.7 to 41.7 (sRGB mean); the shader now leaves the vertex
  colour to Qt and matches `main` exactly away from the band.
- The lip reads slightly too pale and even. It is a direction, not a final
  look.

![Shore](report-images/e7-shore.jpg)

### 4.5 Planar water reflection (E9)

No C++: a second `View3D` (`importScene`) renders the scene from the chase
camera mirrored in the water plane into a texture. The water moves to
`ContentLayer.Layer1` and the mirrored camera renders `Layer0` only, so the
water never samples itself. The water becomes a CustomMaterial
(`shaders/water.frag`) that samples that texture in screen space, distorts
it with the committed normal map, weights it with Schlick Fresnel (F0 0.02)
and, in the version kept (`best3`), weights the water's body colour by
(1 - F).

- 75 to 83 % of the water's pixels change; mirrored banks, tower, bridge,
  buoys, boat and athlete appear. The water brightens toward the sky colour
  at grazing angles, as real water does; the energy-conserving version keeps
  the near water darker (bottom-third difference 15 to 18 levels against 20 to
  24 for the additive one).
- Size: quarter, half and full size differ in less than 1 % of pixels,
  because the distortion hides the resolution. Quarter size is enough.
- Cost (e9d, a true control, 2 pairs): quarter size +0.30 and +0.37 ms at
  Medium; full size +0.65 and +2.26 ms. In the combined run: about +0.35 ms
  at both tiers (6 pairs). The reflection view renders at the main view's
  rate with as many draw calls again (88 at Medium, about 230 at Ultra) and
  repeats the shadow pass at High and Ultra. On a weaker GPU or CPU that is a
  second scene render, not a third of a millisecond.

Four Qt 6.11 faults appeared. Fault 3 blocks adoption on Qt 6.11.2 and does
not reproduce on Qt 6.12.0. Fault 4 has a workaround:

1. **A View3D used as a `Texture.sourceItem` renders every frame even with
   `visible: false`.** Its RenderStats kept updating while hidden, including
   a draw-count change after a tier switch. The first two planar runs
   therefore measured the reflection against itself (their "0 ms" was void);
   binding the source only while the reflection is on fixed the control.
2. **First enable at an unchanged size rendered wrong.** In e9, the half-size
   view, made visible without a size change, gave a wrong reflection at all
   four points (11 to 14 % of pixels against the correct half size of e9b).
   With a size change at the same moment it was correct. Not reproduced since;
   unexplained.
3. **A visibility change reaches only one of the two views.** With the
   reflection view active, switching the impostor Models from visible to
   hidden left them drawn in the main view (e10). The same switch without the
   second view worked (e8), and material and environment switches still
   worked. **Reproduced in isolation** (`tools/visibility_repro`, a 30-line
   scene: a plain cube, an instanced pair, a second View3D with
   `importScene`): in Qt 6.11.2 one of the two views kept drawing the hidden
   cubes in every run, four runs out of four, while a transform change in the
   same frame reached both. Which view misses the change varied: the main
   view when only it was grabbed, the second view when both were. **Qt
   6.12.0 does not reproduce it** (two runs): both views hide and show the
   cubes. Tier changes toggle visibility in this scene, so in 6.11 the
   reflection would show the wrong vegetation tier, or the main view would.
   A related report, [QTBUG-86716](https://bugreports.qt.io/browse/QTBUG-86716)
   (materials shared between views do not always render), describes the
   same per-scene dirty-list mechanism; no report of this exact case was
   found.
4. **The sky's load order changed the main view's sky** (E14 to E16). In
   the light scheme, when the cloud sky's source was set in the same step as
   the reflection view came on, the main view's background rendered 24 to 28
   levels brighter and harder (luminance spread 15.6 to 32.6 against 13.2 to
   25.6). The lit scene stayed identical. The bright sky stayed until the
   sky's source changed, also after the reflection was off. It is
   deterministic: a repeat of the run was identical to the pixel.
   - A separate `CubeMapTexture` for the reflection view did not avoid it.
   - The same tonemap mode in both views did (the reflection view used None,
     the main view Filmic), and so did loading the sky one step before the
     reflection. The same tonemap mode tonemaps the reflected image twice:
     14 to 20 % of pixels change, all but 105 to 498 of them where the
     reflection shows.
   - The blue-hour sky did not show it. Not isolated in a scratch scene, and
     not checked on 6.12.
   - No capture in this report is affected: e10 loaded the sky one step
     before the reflection, and in the dark scheme the order made no
     difference (e13 and e13c are identical).

![Planar reflection](report-images/e9-planar.jpg)

### 4.6 Blue hour (E11 to E13)

On `main` the blue-hour scheme is the overcast scene with a blue key light
and a blue fog: a pale sky, a near-black lawn, nothing lit. Four changes
were tried, on top of the light scheme's set (wet band, impostors, planar
water):

- **A dusk cloud sky and probe**: `tools/sky.py`'s blue-hour world (a blue
  zenith, a warm afterglow toward the key light's azimuth, sparse high cloud
  lit warm toward the key and slate away from it), baked like the overcast
  one.
- **Haze in the dusk horizon colour** (`#c2bec9` instead of the committed
  `#94a8bf`), with the light scheme's haze distances.
- **Lit windows**: the dressing's glass gets an emissive warm white (1.0,
  0.7, 0.38) x 1.6 in the dark scheme only.
- **Glow** (`ExtendedSceneEnvironment`'s bloom).

Findings:

- **The glow does not work for this.** As first configured (bloom 0.15,
  HDR threshold 1.0, E11) it bloomed the whole frame: frame mean 142-149 ->
  191-199, the sky clipped at 250-255, and the scene read as daylight. With
  no bloom and a threshold of 1.2 (E12) the sky stayed put (196-199), but the
  glow saturated the window panes to white: 5,571 to 17,921 pixels at
  255/255/255 per frame, against 0 to 1 without it. It also costs **+1.05 ms
  at Medium** (6 pairs; inside noise at Ultra), more than everything else in
  this report together.
- **Emissive windows alone work**: warm cream panes, 0 to 1 % of pixels,
  no white pixel, no measurable cost (-0.38 ms Medium, +0.02 ms Ultra,
  6 pairs). It is small, but it is the only light in the scene that is
  not the sky.
- **The dusk sky and haze carry the change**: 63 to 68 % of pixels move,
  the sky mean drops from 190-199 to 158-173 and the frame mean slightly
  (142-149 -> 136-144). The top of the frame goes from a pale blue-grey (RGB
  about 190, 198, 210 everywhere) to a violet blue away from the key (159,
  158, 191 at the approved moment) and a warm pink toward it (189, 166, 173
  at 500 m), with cloud structure (luminance spread 1.2 -> 10.9 at 500 m).
  The horizon band turns lighter and less blue (mean RGB about 103, 117, 128
  -> 116 to 131, 125 to 137, 134 to 147): the far bank and the tree lines
  fade into the dusk haze.
- **The set without the glow (`best5-dark`, E13)** is the one worth
  keeping: dusk sky and probe, dusk haze, windows x 1.6, plus the light
  scheme's wet band, impostors and planar water. 63 to 66 % of pixels
  change at Medium, there are no white panes, and the planar water carries
  the afterglow and the lit windows. Cost: **+0.80 ms at Medium** (3 pairs,
  +0.58 to +2.21) and **-0.16 ms at Ultra** (-0.20 to +0.16).
- Medium-tier pairs are wide in every dark run (e12's `windows`, a change
  with no measurable work, spans -1.62 to +1.64 ms); Ultra pairs stay within
  about +-0.5 ms. Read the Medium figures as "about the light set's cost",
  not as more.

![Blue hour, before and after](report-images/e13-blue-hour.jpg)

*Blue hour, Medium: `main` (left) and `best5-dark` (right) at the approved
moment, 500 m and 875 m. Native Qt 6.11.2 captures.*

![Lit windows, with and without glow](report-images/e12-windows.jpg)

*The campus tower at the approved moment, blue hour, Medium: `main`;
windows x 1.6; the same with glow (threshold 1.2, no bloom). The glow turns
the panes white.*

### 4.7 Grade

Colour adjustments in `ExtendedSceneEnvironment` (contrast 1.10, saturation
1.15) change about 25 % of pixels and cost nothing measurable (-0.09 ms).
It is a matter of taste, and it is part of `best2g` and `best3`.

### 4.8 Rejected

| Idea | Cost (Medium) | Why not |
| --- | --- | --- |
| SSR (built in) | +22.2 ms | Streak curtains under the oars and the athlete; on glossy water (roughness 0.12) +25 ms and the same streaks. |
| SSGI (built in) | +7.2 ms | Lifts the whole frame about 5 levels and washes out the sky band (31 to 35 % of pixels). |
| SSAO (60, 1.5 m) | +1.5 ms | Invisible at chase distances (0.3 % of pixels). Strong settings (100, 6 m) darken water and lawn uniformly (70 % of pixels) for +2.2 ms. |
| ReflectionProbe (every frame, box 520 x 80 x 520, parallax) | +0.0 to +0.4 ms | The water turns paler and more uniform, not reflective: the fogged banks reflect as fog colour, and the base water's glint band goes. |

![Rejected screen-space effects](report-images/rejected-screen-space.jpg)

### 4.9 Not tried, and why

- **Geometry-nodes vegetation variants.** More silhouettes would help the
  mid band, but the far band and the horizon, which fill more of the frame,
  gained more from impostors. New variants are modelling work under ADR 0016
  (reviewed `.blend`, deterministic export), not a quick experiment.
- **Vertex-colour AO.** Baked contact darkening under pontoons, legs and
  walls would cost nothing at runtime and address the "floating" structures at
  Low and Medium. It needs the environment and dressing GLBs re-exported,
  which this exploration does not touch; the SSAO results say the effect is
  small at chase distances except right at contacts.
- **Structure materials.** Flat white walls are the campus's main weakness.
  Per-structure colour and roughness variation (vertex colour or 1K textures)
  is a dressing change, not a surroundings experiment.

### 4.10 SkyMaterial in Qt 6.12 (E3b, scratch build)

Qt 6.12's `SkyMaterial` runs a fragment shader for the sky, renders it into
a cube map and filters that into the IBL. It was tried in a scratch scene
with Qt 6.12.0's own `qml` tool (a separate install in `~/Qt/6.12.0`; the
repository stays on 6.11.2), with a GLSL port of `tools/sky.py`'s overcast
clouds. The port matches the cost class, not the look: its clouds are
softer (sky luminance spread 3.8 against 8.7 for the Cycles faces).

| Sky (1920 x 1080, GPU median, 2 rounds) | GPU |
| --- | --- |
| Qt 6.11's way: skybox faces (1024 px) + baked probe | 1.08, 1.09 ms |
| SkyMaterial, static, `Cubemap` mode (1024 px) | 1.06, 1.07 ms |
| SkyMaterial, static, `ScreenSpaceHalf` | 2.7, 3.4 ms |
| SkyMaterial, clouds drifting, `Cubemap`, IBL every frame | 19.8 ms (60 fps) |
| SkyMaterial, clouds drifting, `ScreenSpaceHalf`, IBL over 8 frames | 4.2 ms |

- **What it would replace.** For rowing: the two baked probes
  (`overcast.ktx`, `blue-hour.ktx`, 1,048,436 bytes each), the six skybox
  faces per scheme that section 4.2 needs (150 KB + 93 KB as JPEG), and the
  Blender + balsam bake behind them. For the other sports:
  `ProceduralSkyTextureData`, whose colours and sun would become the
  shader's uniforms. The sky would then be one reviewed shader per scheme in
  the rcc, and the background and the lighting would still come from one
  source, as ADR 0016 requires (the separate faces of section 4.2 do not).
- **What it costs at runtime.** Nothing, static: the cube is rendered once
  and sampled afterwards, like the baked faces. Moving clouds are another
  matter: regenerating the cube and its IBL every frame takes about 19 ms,
  and even the cheapest moving variant tried adds about 3 ms. Neither fits
  next to the venue in 8.33 ms.
- **What it costs to adopt.** A Qt bump from the 6.11 pin (ADR 0001) to
  6.12, the LTS. AGENTS.md requires a Qt bump to be re-packaged and
  launch-checked on all three OSes in the same PR, and the CI Qt cache key
  changes with it. Whether the pinned qtbridge builds against 6.12 was not
  checked. A runtime shader sky replaces the mechanisms that ADR 0004
  (`ProceduralSkyTextureData`) and ADR 0016 (a baked probe) name, so both
  need amending; it keeps their rules (no HDRI, one source for sky and
  lighting, no Blender in an ordinary build).
- **Verdict.** Not a visual step change by itself: the baked faces of
  section 4.2 give the same picture in Qt 6.11 today. It is a simpler
  pipeline with fewer binary assets, and worth taking when the pin moves to
  6.12 for other reasons.

![SkyMaterial against faces and probe](report-images/skymaterial.jpg)

*Scratch scene, Metal, 1920 x 1080. Left: Qt 6.11's way (the Cycles cloud
faces and a baked probe). Right: Qt 6.12 SkyMaterial with the GLSL port.*

### 4.11 Baked lightmaps and instancing (E5b)

Baked contact shadows and bounce light on the banks would cost nothing per
frame. Qt 6.11's lightmapper (a technology preview) was tested in a scratch
scene: a lightmapped ground, a plain cube and an instanced pair of cubes,
baked with `QT_QUICK3D_BAKE_LIGHTMAPS=1` (22 s), against the same scene
with real-time shadows.

- **Instanced models bake wrongly.** The plain cube's baked shadow matches
  the real-time one (2,719 against 2,881 dark pixels). The instanced pair
  casts no baked shadow at all, and a cube that is never drawn casts one at
  the instanced Model's own transform (5,970 dark pixels where the control
  has none). The lightmapper uses the Model without its instance table. The
  venue's vegetation and furniture are instanced, so they would cast phantom
  shadows from their node origins and none from where they stand.
- **Size.** A 1,200 x 1,200 unit plane baked to 1,202 x 1,202 texels in
  32-bit float RGBA: a 23 MB `lightmaps.bin`. At the same density the
  venue's land (the far bank's ridge is 238 to 300 m from the basin centre)
  would need several megabytes, against 289 KiB left in the authored pack.
- Lightmaps stay out until instanced contributors bake correctly, and they
  would need their own budget line. Vertex-colour AO baked in Blender (4.9,
  not tried) would give contact darkening without either problem.

![Lightmaps and instancing](report-images/lightmap-instancing.jpg)

*Left: real-time shadows (all three cubes cast). Right: Qt 6.11.2 baked
lightmap: the plain green cube casts; the instanced red pair does not, and a
phantom shadow appears at the instanced Model's origin.*

## 5. Style frames

`tools/style_frames.py` renders the chase camera in Cycles (96 samples,
denoised, AgX, 1920 x 1080; about 25 s a frame on the M5 after a one-time
3.5-minute Metal kernel compile) at the approved moment, 625 m (overcast) and
875 m (blue hour). It builds the committed environment and dressing through
the repository's `tools/blender/review_environment.py` and applies the
proposed changes at full quality: the cloud skies of `tools/sky.py`, the
horizon-matched haze, glossy water (roughness 0.07, IOR 1.33, body colour
`#33464a`), the wet band, soft key-light shadows, lit windows at blue hour,
real tree variants at the 2,223 impostor positions, and a wider per-plant
tint. The review scene has the shell and oars but no athlete.

![Style frames against Qt](report-images/style-frames.jpg)

*Left: `main`. Middle: the Qt set with the planar reflection (`best3`;
`best5-dark` at blue hour), captured on Qt 6.11.2. Right: the Cycles style
frame. Medium tier for the Qt captures.*

The Qt set reaches the style frames' **structure**: cloud skies, tree lines
on the horizon, banks and buildings mirrored in the water, lit windows. It
does not reach their **tonal balance**. Measured as luminance relative to
the top 12 % of the frame (the sky), which removes most of the difference
between the two tone mappers (horizon band 30 to 45 % of the frame height,
water band the bottom 30 %; truncated to two decimals):

| Frame | Horizon band / sky: main, Qt set, style | Water band / sky: main, Qt set, style |
| --- | --- | --- |
| Overcast, approved | 0.79, 0.84, 0.57 | 0.76, 0.84, 0.50 |
| Overcast, 625 m | 0.69, 0.72, 0.51 | 0.79, 0.83, 0.47 |
| Blue hour, 875 m | 0.61, 0.83, 0.43 | 0.64, 0.79, 0.40 |

The style frames put the ground and the water well below the sky. The Qt
set moves them closer to the sky than `main` does: the haze fades the far
bank toward the sky colour, and the reflection adds sky to the water. In
the water band, the body colour (`#809296` in `RowingStyle`, `#33464a` in
the style frames) is about half to two thirds of the gap (5.1). The horizon
band's gap was not taken apart: it holds the far bank, the tree lines and
the haze, and the style frames' trees are darker than the Qt impostors.

### 5.1 Dark water (E14, E15, E17)

The style frames' water colour, `#33464a`, set in Qt in place of
`RowingStyle.water` (`#809296`). It is one colour constant and adds no work.

| Water band / sky, Medium (truncated) | approved | 625 m |
| --- | --- | --- |
| `main` | 0.76 | 0.79 |
| `main` + dark water | 0.56 | 0.60 |
| The Qt 6.11.2 set (`best2g`: haze, cloud sky, impostors, wet band, grade) | 0.79 | 0.79 |
| The same + dark water (`best2gw`) | 0.56 | 0.59 |
| With the reflection (`best3`, Qt 6.12, 4.5) | 0.84 | 0.83 |
| The same + dark water (`best3w`) | 0.62 | 0.65 |
| Style frame | 0.50 | 0.47 |

- **With the reflection** the water band's ratio goes from 0.84 to 0.62 to
  0.65, about half to two thirds of the way to the style frames. 50 to 51 %
  of pixels change (86 to 87 % of the water band). The water band's
  relative contrast (spread over mean) rises from 0.17 to 0.19 to 0.21 to
  0.25 (style frames 0.25 to 0.26): the boat, the buoys and the reflections
  stand out more against the darker body.
- **Without the reflection** the ratio drops further, to 0.56 to 0.60,
  because nothing bright is mirrored into the water except the probe's
  sheen. 52 to 53 % of pixels change. It sits below the sky as in the style
  frames, but it reads as matte slate rather than water: no bank or tower
  appears in it.
- The horizon band moves a little with it (0.85 to 0.81 at the approved
  moment in the 6.11.2 set), because the basin reaches into that band.
- Ultra: the same picture (with the reflection 0.88 -> 0.64 and 0.87 ->
  0.68; without it 0.83 -> 0.58 and 0.84 -> 0.62).

![Dark water](report-images/dark-water.jpg)

*Medium, at the approved moment and at 625 m. From left: `main`; the Qt
6.11.2 set with water `#33464a`; the same with the planar reflection (a
Qt 6.12 change, 4.5); the Cycles style frame. Native Qt 6.11.2 captures.*

## 6. Measurements

| Change | Pixels changed | GPU Medium | GPU Ultra | Assets |
| --- | --- | --- | --- | --- |
| Haze | 11 to 16 % | -0.00 | +0.08 | none |
| Cloud sky + probe | 6 to 14 % | +0.05 | +0.31 | faces 150 + 93 KB (JPEG), probes same size |
| Impostor tree lines | 5 to 12 % | +0.41 | +0.19 | atlas 217 KB + placements 57 to 96 KB (compact JSON, without and with per-card tint) |
| Wet band + silt lip | 1.4 to 3.6 % | +0.01 | +0.06 | two shader files |
| Grade | about 25 % | -0.09 | n/a | none |
| Planar reflection, quarter | 75 to 83 % of the water | +0.30 to +0.37 | noise | one shader file |
| All but planar (`best2g`) | 42 to 56 % | +0.09 | -0.07 | |
| All (`best3`) | 71 to 81 % | +0.45 | +0.28 | |
| Dark water (`#33464a`): alone; with the reflection | 52 to 53 %; 50 to 51 % | not timed (one colour constant) | | none |
| Blue hour: emissive windows x 1.6 | 0 to 1 % | -0.38 (noise) | +0.02 | none |
| Blue hour: glow (threshold 1.2, no bloom) | windows go white | +1.05 | -0.04 | none |
| Blue hour, all, no glow (`best5-dark`) | 63 to 66 % | +0.80 (pairs +0.58 to +2.21) | -0.16 | dusk faces and probe (in the sky row) |
| Qt 6.12 SkyMaterial, static (scratch scene) | - | same as faces + probe (1.06 against 1.08 ms) | | removes faces and probes |

Single changes: E8 (5 pairs), the planar row e9d (2 pairs). Combined: e10
(6 pairs). Blue hour: e12 (6 pairs), e13 (3 pairs). Dark water: e14b, e15
and e17 (pixels only). The authored pack has 296,496 bytes left (its pinned
files, as `asset_hashes.rs` counts them). The cloud faces and the impostors
together need 518,306 bytes, or 557,820 with per-card tint.

## 7. Not possible, or not sensible, in Qt 6.11

| Want | Qt 6.11.2 | Evidence |
| --- | --- | --- |
| Planar water reflection | No built-in. A second `View3D` in QML works and costs about 0.35 ms here, but with two views over one scene a node's `visible` change reaches only one of them (fault 3). Also, when the views use different tonemap modes, the sky's load order changes the main view's sky (fault 4; equal modes avoid it). Not shippable on 6.11.2; fault 3's repro passes on 6.12.0. | 4.5; fault 3 reproduced in isolation, fault 4 in the app (twice) |
| Screen-space reflection and GI | Built in, but SSR costs 22 to 25 ms and SSGI 7 ms at Medium, with streaks and a washed-out frame. | 4.8 |
| Moving clouds | No sky shader before 6.12: the sky is a texture (a probe, skybox faces or `ProceduralSkyTextureData`). A sky dome Model with an unshaded CustomMaterial could animate clouds, at about the cost of 6.12's screen-space sky (1.6 to 2.4 ms more than static at half resolution); not tried. Static clouds work today (4.2). | 4.10 |
| Baked shadows and bounce light on the banks (lightmaps) | Technology preview. An instanced Model bakes as one copy at its own node transform, not as its instances, and the venue's vegetation and furniture are instanced. | 4.11 |
| Bloom on lit windows only | The glow threshold works on the whole HDR frame. At 1.2 the panes saturate to white, and the glow costs about 1 ms at Medium. | 4.6 |
| Geometry generated at runtime (terrain, reeds, wave meshes) | Needs a `QQuick3DGeometry` subclass, which is C++ (AGENTS.md rules it out). Not a real limit: the venue is baked in Blender anyway (ADR 0005, ADR 0016). | - |

Not a Qt limit, but it binds as hard: the authored pack has 289 KiB left
of its 8 MiB (ADR 0011), and the cloud faces (243 KB as JPEG) and the
impostors (275 KB with their placements) do not both fit.

## 8. Banned sources that would be a step change

None of these was used. Each would move the look further than anything above.

| Source | Step change | Licence situation |
| --- | --- | --- |
| Photographic HDRI skies (for example CC0 sets) | Real cloud detail and light variety with no generator work | CC0 is compatible with ADR 0002, but ADR 0004 and ADR 0016 forbid downloaded or scanned HDRIs, and this brief excludes them. |
| Photo or scanned textures for banks, paths, timber and concrete (CC0 libraries) | Ground and structure detail at mid range, where the scene is flattest | CC0 is compatible; the brief excludes them. The repository already vendors CC0 Poly Haven photo textures from the web app for the other sports' venues (`assets/replay/environments/`, `ASSET_PROVENANCE.md`), so whether the rowing venue may use them is an owner decision, not a licence problem. |
| Photoscanned foliage (marketplace scan libraries) | Photoreal trees and reeds | Their licences allow use inside a shipped product but forbid redistributing the source files, which a public GPL repository does. Not usable. |
| AI-generated meshes or textures | Fast variety | Provenance and licence cannot be stated as ADR 0002 requires. Excluded. |
| Gaussian splats of a real venue | A photoreal backdrop | Needs the venue's capture rights, and Qt 6.11 has no splat renderer: drawing one needs custom geometry or C++, which AGENTS.md rules out. Excluded. |

## 9. Ranked changes worth adopting

Ranked by visible change per unit of cost and risk. Effort: **S** is a QML
or style change; **M** adds a reviewed generator, a committed asset and its
tests; **L** needs an architectural decision. GPU costs are paired deltas at
1080p on the M5 (Medium / Ultra); every 3D gate capture changes with any of
them, so each needs a recapture and a capture-diff note.

| # | Change | What it buys | GPU (ms) | Effort | Assets, budget | Files | ADRs, phases | Before adopting |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Haze matched to the horizon | The far bank dissolves into the sky; 11 to 16 % of pixels | -0.00 / +0.08 | S | none | `ReplayScene.qml` (Fog), `RowingStyle.qml` (fog colours) | ADR 0016 (overcast look) | Pick the dark-scheme colour with #4 |
| 2 | Impostor tree lines | A treeline on the horizon and the woodland ring; 5 to 12 % | +0.41 / +0.19 alone; inside noise combined | M | atlas 217 KB + placements 57 KB fit the 289 KiB left; with per-card tint (96 KB) they do not | new generator under `tools/blender/`, `assets/replay/authored/`, `RowingEnvironment.qml`, `ASSET_PROVENANCE.md`, `asset_hashes.rs`, `MANIFEST.json` | ADR 0016, 0011, 0005, 0002 | Group or drop the poplars; thin the woodland ring where it hides the hills |
| 3 | Cloud sky and re-baked probes | Structure in the empty sky; 6 to 14 % | +0.05 / +0.31 | M | faces 243 KB (JPEG) + probes at today's size; with #2, an ADR 0011 budget raise of 221,810 to 261,324 bytes | `tools/blender/` sky and skybox scripts, `assets/replay/authored/`, `ReplayScene.qml` (skybox + probe), `ASSET_PROVENANCE.md` | ADR 0016 amendment (separate background faces), ADR 0011, ADR 0004 | Check 8-bit banding in the JPEG faces; keep the linear-sampling and mirror fixes. On Qt 6.12, SkyMaterial replaces the faces and probes (4.10) |
| 4 | Blue-hour set: dusk sky and probe, dusk haze colour, emissive windows x 1.6, no glow | A dusk instead of a blue filter; 63 to 66 % of the dark frame | +0.80 (wide pairs) / -0.16 | S after #3 | none beyond #3 | `RowingStyle.qml`, `RowingDressing.qml` (glass emissive in the dark scheme) | ADR 0016 | Do not adopt the glow (4.6) |
| 5 | Wet band and silt lip | A waterline on every bank; 1.4 to 3.6 % | +0.01 / +0.06 | S to M | two shader files in the rcc | `RowingEnvironment.qml` (land CustomMaterial), `qml/` shaders, `rowplay.qrc` | none | Tone the lip down; keep the vertex-colour quirk handled (4.4) |
| 6 | Dark water body colour (`#33464a`, the style frames') | The water sits below the sky as in the style frames: water band / sky 0.76 to 0.79 -> 0.56 to 0.59 in the 6.11.2 set, 0.83 to 0.84 -> 0.62 to 0.65 with #7; 50 to 53 % of pixels | none (one colour) | S | none | `RowingStyle.qml` (`water`) | Phase 7 (water look), ADR 0016 (rowing palette) | Judge it with #7: alone it reads as matte slate (5.1). Tried in the light scheme only |
| 7 | Planar water reflection | Banks, tower, buoys and the athlete in the water; 75 to 83 % of the water | +0.30 to +0.37 / noise (+0.35 combined) | L | one shader file | `ReplayScene.qml` (second View3D), `RowingWater.qml`, a water shader, the Rust replay frame (mirrored camera pose) | new ADR (second view; frame contract), Phase 7 (water), Phase 6 (the hero appears twice) | **Qt 6.12**: on 6.11.2 visibility changes reach only one view (4.5, fault 3). Isolate fault 4 (the sky's load order with unequal tonemap modes) in a scratch scene and check it on 6.12 |
| 8 | Grade (contrast 1.10, saturation 1.15) | Slightly richer colour; about 25 % | -0.09 / n/a | S | none | `ReplayScene.qml` | gate colour checks | Taste; the hero changes too |

**Enabler: Qt 6.12 LTS.** It unblocks #7 (the visibility repro passes on
6.12.0) and lets SkyMaterial replace #3's faces and probes at the same
runtime cost. It is a pin change under ADR 0001, re-packaged and
launch-checked on all three OSes in one PR, and the pinned qtbridge's
support for 6.12 was not checked.

**What Qt 6.11.2 can ship now:** everything but #7. In the light scheme,
#1, #2, #3, #5, #6 and #8 together (`best2gw`) change 81 to 89 % of the
frame at the approved moment and 625 m, at the cost of `best2g` (+0.09 ms
Medium, -0.07 ms Ultra, inside noise); the dark water adds no work.

**Not worth adopting:** glow (+1 ms at Medium and white panes), SSR (+22 ms,
streaks), SSGI (+7 ms, washed out), SSAO (invisible or uniform darkening),
the ReflectionProbe (pale water), baked lightmaps (instanced models bake
wrongly; 23 MB for one plane), moving clouds (+3 to +19 ms).

## 10. Where an idea touches the hero, the camera, the loop or motion truth

Nothing here changed those. Where an idea depends on them:

- **Planar reflection reads the camera every frame.** The patch copies the
  chase camera after `applyFrame()` sets it and mirrors it in y. In the
  product the mirrored pose must come from Rust (AGENTS.md: no per-frame
  arithmetic in QML). That adds to the replay frame (225 floats) or adds a
  derived property next to it, which is a decision to record first.
- **Planar reflection shows the hero twice.** The athlete, boat and oars
  appear in the water, so any pose or contact defect shows twice, and the
  hero's shadow pass runs again at High and Ultra. It belongs with the Phase 6
  hero fit and the Phase 7 water work, which owns the water's look.
- **Planar reflection doubles the draw calls per frame** (88 to 176 at
  Medium), so the render loop's CPU time grows on every frame of the replay.
- **The re-baked probe lights the hero.** Its mean radiance is within 2 %
  (overcast) and 6 % (blue hour) of the committed probe, so the hero's
  shading moves slightly; the gate's hero and equipment checks should be
  re-run against it.
- **The grade changes every colour on screen, the hero's too.** Gate checks
  that read colours may need new reference values.
- The haze starts at 10 m and the chase camera is about 6.6 m from the
  athlete, so the hero stays unfogged. The sky faces, impostors and the shore
  band do not touch the hero, the camera, the loop or motion truth.

## 11. Reproduce

See [README.md](README.md).
