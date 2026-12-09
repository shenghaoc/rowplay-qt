# Running results (numbers for REPORT.md)

GPU = median of per-window GPU medians (Metal timestamps), 1920x1080, Apple M5.
Windows are interleaved per position (A, B, A, B), 3 s each unless noted.
"changed" = share of pixels whose max channel moved > 8 levels vs base (vdiff.py).

## Baseline (5 s windows, 8 positions)
- light: Low 3.66, Medium 3.83, High 5.78, Ultra 5.85 ms
- dark: Medium 4.56, Ultra 5.85 ms

## E1 atmosphere (captures/e1-light, tiers 1 and 3)
| variant | Medium | Ultra | changed | notes |
| base | 3.33 | 5.19 | — | |
| haze (near 10, far 700, curve 0.6, density 0.75, #d8dddc) | 3.04 | 5.49 | 14-15 % | horizon band luminance spread 41.7 -> 37.8 |
| haze2 (0, 900, 0.5, 0.9) | 3.26 | 5.57 | 13-15 % | spread -> 34.0; mid-frame MAD 5 |
| ao (60, 1.5 m, 40, rate 3) | 5.45 | 5.88 | 0.3 % | invisible at chase distances |
| ssr (built in) | 26.4 | 27.3 | 20 % | streak curtains under oars/athlete |
| ssgi (built in) | 8.31 | 12.54 | 31-35 % | frame +5 levels, washes the sky band |
| combo haze+ao+ssr | 29.7 | 29.3 | 34 % | |

## E2 (captures/e2-light, Medium)
| base 3.22 | grade (contrast 1.10, saturation 1.15) 3.31, 25 % changed |
| ao2 (100, 6 m, 50, rate 4) 5.52, 70 % changed: uniform darkening of water and lawn |
| ssr-gloss (roughness 0.12) 27.2: reflections of buildings, buoys; same streaks |
| ReflectionProbe FirstFrame created hidden: 0.0 % changed (never rendered) |
| second SsrEffect instance (public params: 64 steps): 0.0 % changed, unexplained |

## E3 (captures/e3-light, Medium)
| base 3.23 | sky (1024 faces) 3.14 | skyprobe 3.80 | shore 3.32 | best 3.09 | bestg 3.44 |
- sRGB-encoded PNG faces rendered 23 levels brighter (sky top 212 -> 235):
  Qt samples PNG skybox faces as linear. Faces now stored linear.
- debug faces: Qt samples SkyBoxCubeMap x-mirrored vs the OpenGL face table.
- shore (wet band 0.45 m in a CustomMaterial): whole lawn darker; diagnosis in e5.

## Sky assets
- 4096x2048 equirect (Cycles, 16 spp) -> 1024 px faces, 8-bit linear PNG:
  ~4.0 MB PNG per scheme, 24 MiB RGBA8 on the GPU without mips.
- Probe: same world at 512x256, 256 spp -> balsam -> compact_ktx: 1,048,436 B
  (identical layout to the committed probes).
- Upper-hemisphere mean radiance: overcast new (0.764, 0.805, 0.820) vs
  committed (0.777, 0.821, 0.834); blue hour (0.368, 0.429, 0.590) vs
  (0.361, 0.453, 0.623). Luminance spread 15-54 deg: 0.081 vs 0.028 (overcast),
  0.049 vs 0.030 (blue hour).

## Vegetation budget use (vegetation.json, tris per variant from the GLB)
- Low 76 instances / 22.7k tris (budget 100 / 60k); Medium 152 / 45.2k (200 / 90k);
  High 228 / 67.5k (300 / 120k); Ultra 303 / 89.7k (400 / 150k). 105 trees at Ultra.

## Impostors (build/impostors)
- atlas 780x455 RGBA PNG (217,646 B) from the four committed tree variants (Cycles ortho).
- cards: 639 woodland (r 112-200, on the terrain), 1584 far bank (r 238-300 ridge).
- far-bank faces are wound for Qt: Blender normals point down.

## Correction: starved and shared-GPU timing windows (found during e5)
- Another Claude session (the athlete exploration worktree) ran its own
  rowplay-app captures on this Mac at the same time. Its window covered the
  harness window (a covered window renders a handful of frames: 7-17 frames in
  a 3 s window instead of 330-390), and both apps shared the GPU.
- `tools/paired.py` keeps only windows with >= 100 frames that did not overlap
  a foreign rowplay-app, and reports the median difference against base at
  the same tier and position. Dropped windows: e1 14, e2 3, e3 11, e5 24.
- From e7 on, `xcap.py` polls `pgrep -x rowplay-app` every 250 ms, holds grabs
  and timing windows while another instance runs (`XBUSY_BEGIN/END` in the
  log, up to 30 min per job), and marks any window that overlapped one as
  `contended`. In e7 it held twice, 38 s and 37 s.
- Filtered paired deltas (ms, Medium unless noted): haze -1.73 (4 pairs; Ultra
  +0.28), haze2 +0.41, ao +1.54 (Ultra +0.58), ssr +22.2 (Ultra +22.9), ssgi
  +7.2 (Ultra +7.2), ao2 +2.23, grade -0.09, ssr-gloss +24.95, sky -0.11,
  skyprobe +0.71 (3 pairs), shore -1.38 (2 pairs). Everything within about
  +-0.7 ms is inside run-to-run noise with this few pairs.

## E5 (captures/e5-light, Medium)
- Sky orientation fixed (mirrored faces): the debug sky's top-centre colour
  matches the view direction at all five headings (+X R 233, -X R 5, -Z B 5,
  +X+Z R 248 B 213).
- sky: sky luminance spread (top 12 %) 0.9-7.9 -> 7.8-24 where nothing
  intrudes; sky mean -0.3 to -13.7 levels.
- ReflectionProbe (EveryFrame, IndividualFaces, box 520 x 80 x 520, parallax):
  water 12-27 % changed (gloss 0.12) and 31-37 % (mirror 0.04), but it reads
  paler and more uniform, not reflective: the fogged banks reflect as fog
  colour, and the glint band of the base water goes. Paired cost +0.42 / +0.02
  ms (2 pairs each). Not recommended.
- cards (first scatter, 8 % poplars): 7-13 % changed; poplar columns stood
  above the canopy as spikes and reached the top 12 % of the frame.
  Re-scattered with 2.5 % poplars (`--poplar 0.025`) for e8.
- shore-parity (band width 0) still darkened the lawn 91.7 -> 41.7 (sRGB, lawn
  patch at lap625): the material itself, not the band. See E7.

## E7 diagnosis (captures/e7-diag): the custom land material
| variant | lawn patch lap625 (sRGB mean) |
| --- | --- |
| Principled, tint x vertex colour (committed) | 91.7 98.2 79.9 |
| Principled, white, vertex colour | 91.7 98.2 79.9 |
| Principled, tint only / white only | 217.5 219.9 218.2 |
| Custom, BASE_COLOR = tint or white | 91.7 98.2 79.9 |
| Custom, BASE_COLOR = vertex colour (x tint) | 41.7 44.1 35.9 |
- The light scheme's landTint is white, so tint and white match.
- A shaded CustomMaterial in Qt 6.11.2 multiplies BASE_COLOR by the mesh's
  vertex colour itself, after MAIN. The CustomMaterial page documents
  VAR_COLOR but not this. The wet-band shader now leaves the vertex colour to
  Qt (shaders/land.frag).

## E8 (captures/e8-light): cards re-scattered, wet band fixed, combined
Clean paired GPU deltas against base (ms; Medium base 4.64, Ultra base 5.41):
| variant | Medium | Ultra |
| --- | --- | --- |
| haze | -0.00 | +0.08 |
| skyprobe | +0.05 | +0.31 |
| shore (wet band + silt lip, fixed shader) | +0.01 | +0.06 |
| cards (2.5 % poplars) | +0.41 | +0.19 |
| best2 (haze + skyprobe + shore + cards) | +0.02 | +0.12 |
| best2g (best2 + grade) | +0.08 | +0.02 |
- Lawn patch at lap625 with the fixed land shader: 91.7 (= base).

## E9 planar water reflection (patches/planar.py, shaders/water.frag)
- A second View3D (importScene, mirrored chase camera, water on Layer1)
  rendered into a texture that the water's CustomMaterial samples in screen
  space with Schlick Fresnel. Mirrored tower, buoys, boat and athlete appear
  in the water; no vertical flip was needed on Metal.
- Pixels (e9b, Medium): the water region (rows 55-100 %) changes in 75-83 % of
  pixels, mean luminance 167-175 -> 188-192 (overcast sky reflected at grazing
  angles). Quarter, half and full size differ from each other in < 1 % of
  pixels (the normal-map distortion hides the resolution).
- First-enable fault (e9): the half-size view, made visible with its size
  unchanged, rendered wrong at all four positions (11-14 % of pixels against
  e9b's correct half size). With a size change at enable time (e9b) it was
  right. Not reproduced since; unexplained.
- e9c: a View3D used as a Texture.sourceItem renders every frame even with
  visible: false (its RenderStats renderTime and draw count kept updating,
  e.g. draws 88 -> 233 after a tier change while hidden). So e9/e9b's "base"
  also rendered the reflection, and their ~0 ms deltas are void.
- e9d (control: the water gets the view only when planar is on; hidden-view
  stats then freeze). Paired GPU deltas, 2 pairs per tier:
  | | Medium (base 3.98) | Ultra (base 5.18) |
  | --- | --- | --- |
  | quarter (480x270 px) | +0.30, +0.37 | -0.47, +0.21 |
  | full (1920x1080 px) | +0.65, +2.26 | +0.02, +0.30 |
  The reflection view renders at the main view's rate (120 fps), with 88 draw
  calls at Medium (main 90) and 220-231 at Ultra (main 224-235), and 1 pass at
  Medium / 4 at Ultra (shadow maps again). Apple GPU clock scaling at this
  load keeps Ultra deltas inside noise; on a slower GPU the cost is a second
  scene render: double the draw calls and vertex work.

## E10 combined, light (captures/e10-light; all five patches; 7 positions)
Paired GPU deltas against base, 6 pairs per tier (ms):
| variant | Medium (base 5.05) | Ultra (base 5.36) |
| --- | --- | --- |
| best2g (haze, cloud sky + probe, wet band, impostors, grade) | +0.09 | -0.07 |
| best3 (best2g + planar quarter, calm, energy-conserving) | +0.45 | +0.28 |
| best3n (best2g + planar, additive) | +0.41 | +0.31 |
- Planar on top of best2g: about +0.35 ms at both tiers (matches e9d).
- Pixels: best3 changes 71-81 % of the frame (best2g 42-56 %); sky spread
  0.8-22.7 -> 11.3-27.5; bottom-band MAD vs base: best2g 5.6-7.3, best3
  14.9-17.7, best3n 20.4-24.2 (the energy-conserving water stays darker).
- Leak (unexplained): with the reflection View3D active (xPlanar on in both
  variants), switching xCards 2 -> 0 did not hide the impostor Models in the
  main view; planar-qcalm and planar-qcons were captured and timed with the
  cards still drawn (their sky band differs from base by MAD 1.8-5.8, the
  cards). The same switch without the second view hid them (e8: best2g ->
  skyprobe). Material and environment switches did not leak (the lawn band at
  lap625 equals e9b's planar-qcalm exactly). Planar-only figures come from
  e9b/e9d instead.

## E11 blue hour, first try (captures/e11-dark; all five patches; 7 positions)
Paired GPU deltas against base (ms); 13 windows dropped (they overlapped the
other session's rowplay-app):
| variant | Medium (base 3.94, 6 pairs) | Ultra (base 5.49, 2 pairs) |
| --- | --- | --- |
| glow (glow on, windows x3) | +0.96 | +0.09 |
| best2-dark (haze, dusk fog colour, cloud sky + probe, wet band, impostors, glow, windows x3) | +1.57 | +0.23 |
| best3-dark (best2-dark + planar quarter, calm, conserving) | +1.67 | +0.20 |
- The glow is broken as configured: glowBloom 0.15 feeds every pixel into the
  additive glow and glowHDRMinimumValue 1.0 is below the sky's HDR values.
  Frame mean 142-149 -> 191-199 (Medium), sky mean 190-199 -> 250-255
  (clipped). The windows at emissive x3 tonemap to white, not warm.
  best2-dark/best3-dark therefore read as daylight (frame mean 184-196).
- These deltas are the cost of the broken glow (a full-frame bloom at Medium),
  not of a usable blue hour. E12 repeats the run with bloom 0, threshold 1.2
  and windows x1.6.

## E12 blue hour, glow corrected (captures/e12-dark; all five patches)
Paired GPU deltas against base, 6 pairs per tier, none dropped (ms):
| variant | Medium (base 3.81) | Ultra (base 5.66) |
| --- | --- | --- |
| windows (glass emissive x1.6, dark scheme only) | -0.38 (noise) | +0.02 |
| glow2 (windows x1.6, glow bloom 0, threshold 1.2) | +1.05 | -0.04 |
| best4-dark (haze in #c2bec9, dusk cloud sky + probe, wet band, impostors, planar, glow2) | +1.76 | +0.08 |
- The glow alone costs about 1 ms at Medium (its blur passes at 1080p); at
  Ultra it is inside noise.
- With threshold 1.2 and no bloom the sky no longer blooms (sky mean 196-199
  against base 190-199), but the windows saturate: 5,571-17,921 white pixels
  (R, G, B > 250) at approved, lap000 and lap875, against 0-1 in base and in
  `windows`. The white pixels sit where base had the dark glass (mean 56, 68,
  88): the window panes themselves.
- windows x1.6 without glow: warm panes (cream), 0.0-1.0 % of pixels change,
  1 white pixel. Warm lit pixels (R - B > 40, luminance > 140) at Medium: base
  1,211-2,117, windows 2,137-2,289.
- best4-dark: 63-68 % of pixels change (Medium), sky mean 190-199 ->
  158-173 (the dusk cloud sky: violet blue away from the key light, warm
  pink toward it; RGB in E13c below), frame mean 142-149 -> 136-144.
- Captures: alpha 255 everywhere (checked before reading colours).

## E10 follow-up: the visibility fault in isolation (tools/visibility_repro, Qt 6.11.2, run 1)
A 640x360 window (1280x720 px), a red plain cube and a green instanced pair,
hidden at 1.5 s; the main View3D grabbed at 1.0 s and 2.5 s. Pixels counted
(red: R > 200, G < 60, B < 60; green likewise; "dim red": the red cube seen
through the sampled texture, which the #808080 base colour halves):
| mode | before: red, green | after hiding: red, green | texture's dim red before -> after |
| --- | --- | --- | --- |
| none (one View3D) | 10,769, 21,781 | 0, 0 | - |
| second (a second importScene View3D, visible) | 10,769, 21,781 | **10,806, 21,695** | - |
| source (the same, and sampled as a texture in the scene) | 10,769, 21,781 | 0, 0 | 1,850 -> **1,852** |
- Reproduced in isolation: with two View3Ds over one scene, a Model's
  visible change reached only one of them. In `second` the main view kept
  drawing both the plain cube and the instanced pair; in `source` the main
  view hid them but the second view (seen through the texture) kept the red
  cube. e10 matches `second`: the cards stayed in the main view.

## E3b SkyMaterial (Qt 6.12.0, separate install; tools/skymaterial_test)
Scratch scene (water plane, 24 boxes on a 40 m ring, a chrome sphere,
one directional light, filmic tonemapping, MSAA medium), 960x540 window at
DPR 2 = 1920x1080, camera turning 15 degrees/s. The sky shader is a GLSL
port of tools/sky.py's overcast (6-octave value-noise fBm, two layers): it
matches the cost class, not the look (sky luminance spread 3.8 against the
baked faces' 8.7). GPU frame time (QSG_RHI_PROFILE), median of frames 2-11.5 s,
two interleaved rounds:
| mode | round 1 | round 2 |
| --- | --- | --- |
| cubebox: Qt 6.11's way, skybox faces 1024 px + baked probe | 1.086 | 1.075 |
| cube: SkyMaterial, static, Cubemap mode, radianceMapSize 1024, IBL on | 1.068 | 1.060 |
| screen: SkyMaterial, static, ScreenSpaceHalf, IBL cube 256 | 2.675 | 3.414 |
| cubeanim: clouds drifting, Cubemap 1024, IBL in one frame | 19.808 (601 frames, 60 fps) | 19.781 (contended) |
| screenanim: clouds drifting, ScreenSpaceHalf, IBL over 8 frames | 4.207 | 2.793 (contended) |
- Static, the Cubemap mode costs the same as the baked faces and probe: the
  cube is generated once and sampled afterwards. It would replace the six
  skybox faces, the baked probe (.ktx) per scheme and the Blender/balsam
  bake, with one shader per scheme, generated on the GPU at start-up.
- Screen-space evaluation costs 1.6 to 2.4 ms more at half resolution:
  the fBm runs per pixel every frame.
- Moving clouds: regenerating the 1024 px cube and its IBL every frame costs
  about 19 ms (the scene drops to 60 fps). Screen-space with the IBL spread
  over 8 frames costs about 3 ms more than static. Neither fits the 8.33 ms
  budget next to the venue; a slower drift that regenerates rarely, or a
  screen-space background with a static probe (enableIBL false), was not
  measured.
- No errors or warnings in any run; every run exited 0.

## E13 blue hour without glow (captures/e13-dark; all five patches; 4 positions)
best5-dark = haze in #c2bec9, windows x1.6, dusk cloud sky + probe, wet band,
impostors, planar quarter (calm, conserving); no glow.
- Paired GPU deltas, 3 pairs per tier: Medium +0.80 ms (pairs +0.58 to
  +2.21; base 4.74), Ultra -0.16 ms (-0.20 to +0.16; base 5.74).
- Medium pairs are wide in every dark run (e12 `windows`, a change with no
  measurable work, spans -1.62 to +1.64): the M5 changes clock at these
  loads. Ultra pairs stay within about +-0.5 ms.
- Pixels: 63.0-66.3 % change at Medium (66.0-70.4 % at Ultra); sky mean
  191.9-199.0 -> 157.7-171.5; frame mean 142.1-147.0 -> 136.3-143.8. White
  pixels (R, G, B > 250): 1 -> 1 at approved, 0 -> 0 at lap875 (the glow's
  white panes are gone). Alpha 255 everywhere.

## Visibility fault, runs 2-4 (tools/visibility_repro with both views grabbed and a transform change)
Added: the second view grabbed too (320x180 px), and a blue cube moved up 200
units at the moment the red and green cubes are hidden; cubes shown again at
3.0 s, grabs at 1.0 s (before), 2.5 s (after), 4.0 s (again). Red, green pixels:
| Qt | mode | main: before / after / again | second view: before / after / again |
| --- | --- | --- | --- |
| 6.11.2 (run 2) | none | 10,769, 21,781 / 0, 0 / 10,769, 21,781 | - |
| 6.11.2 (run 2) | second | same as none | 674, 1,279 / **674, 1,279** / 674, 1,279 |
| 6.11.2 (run 2) | source | same as none | 674, 1,279 / **674, 1,279** / 674, 1,279 |
| 6.11.2 (repeat) | second, source | same as none | **unchanged after hiding**, both modes |
| 6.12.0 (two runs) | none, second, source | same as none | 674, 1,279 / 0, 0 / 674, 1,279 |
- The blue cube moved in both views in every run (median row 410 -> 240 in
  the main view, 76 -> 39 in the second): transforms reach both views.
- Qt 6.11.2: a visible change reaches only one of the two View3Ds. In run 1
  (second view not grabbed) the main view missed it; with both views grabbed
  the second view missed it, three times out of three.
- Qt 6.12.0: not reproduced (two runs, both modes): both views hide and show
  the cubes. The app itself was not run under 6.12 (it is pinned to 6.11.2).

## E5b lightmaps and instancing (tools/lightmap_test, Qt 6.11.2)
Scene: a 1,200 x 1,200 unit ground (lightmapped, key "ground"), a plain green
cube at (0, 50, 250) and an instanced red pair at (-250, 50, 0) and
(250, 50, 0) (InstanceList; the Model node itself at the origin), all
usedInBakedLighting; one DirectionalLight, BakeModeAll, castsShadow. Bake:
QT_QUICK3D_BAKE_LIGHTMAPS=1 with Qt's own qml tool, 64 samples, 1 bounce,
22 s; lightmaps.bin 23,118,682 bytes (ground 1,202 x 1,202 texels, 32-bit
float RGBA) plus a 52 MB .raw for denoising. Control: the same scene with
real-time shadow mapping and no lightmap. Dark ground pixels (luminance
< 0.75 x the ground median 183) per region:
| region | real-time | baked |
| --- | --- | --- |
| left of the left red cube (its shadow) | 574 | 0 |
| left of the right red cube (its shadow, plus the cube's dark face) | 2,534 | 249 |
| at the origin (the instanced Model's own node; nothing drawn there) | 0 | 5,970 |
| left of the green cube (its shadow) | 2,881 | 2,719 |
- The plain cube bakes its shadow correctly. The instanced pair casts no
  baked shadow; instead a cube that is never drawn casts one at the Model's
  own transform. The lightmapper used the Model without its instance table.
- The bake log lists three models and unwraps the instanced Model once.

## E14 dark water, and an order effect (captures/e14-light; base, best3, best3w; approved, lap625)
best3w = best3 with the water body colour of the style frames (#33464a
against RowingStyle.water #809296).
- best3 here came straight after base, so the sky source was set in the same
  step as the reflection view came on. Its main-view sky was not e10's:
  sky band (top 12 %) 232.4-245.4 against 208.0-217.3, luminance spread
  15.6-32.6 against 13.2-25.6. The horizon band was identical (0.0-0.1 % of
  pixels > 8): the probe and the lit scene did not change, only the
  background. The water band differed in 17.5-39.3 % of pixels (it mirrors
  the sky). In all, 30.5-39.9 % of pixels > 8 against e10's best3.
- best3w, the next step, kept the bright sky (45.1-47.9 % of pixels against
  e14b's best3w).

## E14b (captures/e14b-light; base, best2g, best3, best3w)
- With the sky loaded one step earlier (best2g, no reflection), best3 is
  pixel-identical to e10's best3 (0 pixels differ; e10 ran best2g first too).
- best3w against best3: 50.3-51.7 % of pixels > 8 (the water band 86-87 %,
  the frame above it 35-37 %, where the basin reaches up the frame). Tonal
  ratios to the sky band (water band = bottom 30 %, horizon band 30-45 %):
  | point, tier | water/sky best3 | best3w | style frame | water RGB best3 -> best3w (style) |
  | --- | --- | --- | --- | --- |
  | approved, Medium | 0.842 | 0.627 | 0.508 | 161, 179, 181 -> 118, 134, 137 (79, 90, 92) |
  | 625 m, Medium | 0.836 | 0.658 | 0.479 | 170, 185, 186 -> 133, 146, 147 (78, 89, 91) |
  | approved, Ultra | 0.883 | 0.645 | - | |
  | 625 m, Ultra | 0.876 | 0.685 | - | |
- Horizon/sky moves slightly (0.847 -> 0.830 at approved, Medium): the
  water inside the horizon band darkens too. A colour constant: not timed.

## E14c (captures/e14c-light): e14's order repeated
- base, best3, best3w again: pixel-identical to e14 in all 12 captures. The
  order effect is deterministic in the light scheme.
- The reflection view's SceneEnvironment shares the main one's
  CubeMapTexture object (`skyBoxCubeMap: scene.environment.skyBoxCubeMap`)
  and has its own tonemap mode (None). One texture object used by two views
  is the setting of fault 3 and of QTBUG-86716; the mechanism here is not
  established. E15 tests an own CubeMapTexture for the reflection view.

## E13b, E13c: is blue hour affected? (captures/e13b-dark, e13c-dark)
- E13b meant to run base, skyprobe, best5-dark, but xcap ran variants in the
  patches' VARIANTS order (base, best5-dark, skyprobe), so best5-dark again
  set the sky with the reflection. It is pixel-identical to e13's. xcap now
  runs variants in the order given and refuses unknown names.
- E13c, base -> skyprobe -> best5-dark: best5-dark is pixel-identical to
  e13's in all 8 captures, and skyprobe to e13b's (taken after best5-dark).
  In the dark scheme the order made no difference: e13's captures, its
  report images and the style-frame comparison stand.
- Top 12 % of the frame, Medium, mean RGB (left, middle, right thirds):
  | point | base | best5-dark |
  | --- | --- | --- |
  | approved | 184, 192, 205 (the tower intrudes) | 159, 158, 191 |
  | 250 m | 191, 199, 210 | 152, 156, 185 (161, 166, 195 / 151, 156, 187 / 144, 148, 175) |
  | 500 m | 192, 200, 211 | 189, 166, 173 (199, 169, 173 / 194, 168, 175 / 174, 161, 172) |
  | 875 m | 190, 198, 210 | 157, 162, 197 |
  Away from the key light the dusk sky is a violet blue; toward it (500 m),
  a warm pink.

## E15 (captures/e15-light; base, best3o, best2g, best2gw, water-dark; approved, lap625)
- best3o = best3 with the reflection view's own CubeMapTexture (same source),
  straight after base: pixel-identical to e14's bright best3 (0 pixels).
  A separate texture object does not avoid the order effect.
- best2g next (reflection off, sky source unchanged) kept the bright sky
  (232.4-245.4; 9.7-15.1 % of pixels > 8 against e14b's best2g, in the sky).
  The state outlives the reflection view and lasts until the source changes.
- water-dark = base with #33464a on the committed water material (no
  reflection; the sky back to the committed probe): 52.8-53.9 % of pixels
  > 8 (water band 86-87 %).
  | point, tier | water/sky main | water-dark | water RGB main -> water-dark |
  | --- | --- | --- | --- |
  | approved, Medium | 0.769 | 0.560 | 150, 164, 166 -> 108, 120, 122 |
  | 625 m, Medium | 0.795 | 0.604 | 160, 172, 173 -> 121, 131, 132 |
  | approved, Ultra | 0.807 | 0.577 | |
  | 625 m, Ultra | 0.834 | 0.632 | |
  Without the reflection it reads as matte slate: only the probe's sheen is
  reflected, no bank or tower.
- best2gw inherited the bright sky here; E17 repeats it.

## E16 (captures/e16-light; base, best3t, best3; tier 1)
- best3t = best3 with the reflection view tonemapped Filmic, as the main view
  is, instead of None; straight after base. Main-view sky 208.0 and 217.3:
  0.0 % of the sky band > 8 against e14b's best3. With matching tonemap
  modes the order made no difference.
- The water changes with it (14.9-20.1 % of all pixels > 8 against best3;
  105 and 498 of them outside the pixels the reflection touches at all): the
  reflected image is tonemapped twice.
- best3 next (None again, sky unchanged): 2 and 64 pixels > 0, none > 8,
  against e14b's best3.
- Summary of E14-E16: with two View3Ds whose environments use different
  tonemap modes, a skybox CubeMapTexture first loaded while both render makes
  the main view's background brighter and harder (sky band +24 to +28,
  spread 15.6-32.6 against 13.2-25.6), until the source changes. Loaded
  while only the main view renders, or with equal tonemap modes, it is
  correct. The mechanism is not established (a cache shared across views
  that ignores the tonemap mode would fit). The blue-hour captures did not
  show it (E13c). Not isolated in a scratch scene; not checked on Qt 6.12.

## E17 (captures/e17-light; base, best2gw, best2g; approved, lap625)
best2gw = best2g (haze, cloud sky + probe, wet band, impostors, grade) with
#33464a on the committed water material: the set Qt 6.11.2 could ship.
- best2gw loaded the sky without the reflection, so its sky is right: best2g
  after it is pixel-identical to e14b's best2g.
  | point, tier | water/sky best2g | best2gw | horizon/sky best2g -> best2gw | water RGB best2gw |
  | --- | --- | --- | --- | --- |
  | approved, Medium | 0.794 | 0.564 | 0.854 -> 0.817 | 105, 120, 123 |
  | 625 m, Medium | 0.799 | 0.596 | 0.740 -> 0.707 | 119, 132, 133 |
  | approved, Ultra | 0.834 | 0.581 | 0.875 -> 0.831 | 108, 125, 128 |
  | 625 m, Ultra | 0.841 | 0.626 | 0.751 -> 0.712 | 125, 139, 140 |
- Pixels > 8: best2gw against best2g 52.8-53.9 % (water band 86-87 %),
  against base 81.0-89.2 %.
- Water band relative contrast (spread / mean), Medium: best2g 0.166 and
  0.204, best2gw 0.207 and 0.263; best3 0.175 and 0.198, best3w 0.214 and
  0.255; style frames 0.270 and 0.258 (approved, 625 m).

## Pack budget, re-measured
The budget test (`asset_hashes.rs`, AUTHORED_PACK_BUDGET 8 MiB) sums the
files pinned in MANIFEST.json, not the manifest itself: 8,092,112 bytes,
296,496 left. (The earlier 8,098,042 included MANIFEST.json, 5,930 bytes.)
Faces as JPEG quality 80 with optimised Huffman tables (PIL `optimize`):
overcast 150,274, blue hour 92,948 (without `optimize`: 203,018 and
159,428). Faces + atlas + placements: 518,306 bytes, 557,820 with tint;
over the budget by 221,810 to 261,324 bytes.

## Style frames (tools/style_frames.py, Blender 5.3.0, Cycles)
- 1920x1080, 96 samples, denoised, AgX view transform. About 25 s a frame on
  the M5 once the Metal kernels are compiled (3.5 minutes, once). Log:
  renders/style-blender.log; outputs renders/style/style-{light-approved,
  light-lap625,dark-lap875}.png.
- The scene is tools/blender/review_environment.py's (committed environment
  and dressing, QML-equivalent materials) with the proposed changes: the
  sky.py cloud world, horizon-matched haze, glossy water (roughness 0.07,
  IOR 1.33, body #33464a), the wet band, soft key-light shadows, lit windows
  at blue hour, 2,223 real tree variants at the impostor card positions and
  wider per-plant tint. Shell and oars; no athlete.
- Tonal ratios to the sky band (4 decimals), Medium Qt captures:
  | frame | horizon/sky main, Qt set, style | water/sky main, Qt set, style |
  | --- | --- | --- |
  | overcast, approved (e10) | 0.7964, 0.8466, 0.5785 | 0.7695, 0.8420, 0.5075 |
  | overcast, 625 m (e10) | 0.6992, 0.7263, 0.5117 | 0.7946, 0.8359, 0.4789 |
  | blue hour, 875 m (e13) | 0.6196, 0.8344, 0.4328 | 0.6465, 0.7979, 0.4018 |
  The Qt set is best3 (light) and best5-dark (dark), both with the planar
  reflection.
