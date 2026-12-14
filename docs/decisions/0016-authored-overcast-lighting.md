# ADR 0016 - Script-authored overcast lighting

Status: accepted.

## Context

The rowing replay has its own look: an overcast championship morning, with
blue-hour overcast as the dark scheme. ADR 0004 prohibits all HDR files,
and thus prevents a sky that a script in the repository generates.

## Decision

### Asset sources and licences

This ADR supersedes only that restriction of ADR 0004. Downloaded, imported
and scanned HDRIs stay prohibited, whatever their licence.

- A procedural asset has a reviewed, seeded script as its source and no
  `.blend` file. The baked BikeErg skies, the water normals, the course buoy, the
  far-bank cards, the shell and the oars are procedural.
- A modelled asset has a reviewed `.blend` source in the repository. A
  deterministic script exports it and does the budget and contract checks.
  Each new hero asset is a modelled asset.
- A rebuild gives each committed output byte for byte. An application
  build uses the committed outputs and does not run Blender.
- `ASSET_PROVENANCE.md` records each output and its source type. The
  authored pack has a limit of 20 MiB (`asset_hashes.rs`, ADR 0011).
- An asset and its `.blend` source are MIT (ADR 0002) when the owner holds
  the copyright and each outside input has a recorded licence that permits
  MIT. The source type does not change the licence.
- The generation, export and validation scripts are GPL-3.0-or-later. A
  GPL script does not make its output GPL.
- `tools/blender/sport_skies.py` and `qml/RowPlay/Replay/ski-sky.frag`
  are GPL-3.0-only, with the copyright notice of Qt. They follow
  `proceduralskytexturedata.cpp`, which Qt licenses as
  `LicenseRef-Qt-Commercial OR GPL-3.0-only`. The skies of the script are
  MIT, because they contain radiance and no Qt code.

### Lighting and skies

- The light palette and the blue-hour palette are independent. The
  exposure is the same in the two schemes. The water keeps its albedo.
- Low and Medium must look like diffuse daylight without dynamic shadows.
- Qt draws the rowing sky: `RowingSky.qml`, a `SkyMaterial` with
  `rowing-sky.frag`. The sky is a function of the direction only. Qt
  renders it into a 512 px cube, which is the background and the source of
  the image-based lighting.
- Qt draws the SkiErg sky: `SkiSky.qml`, a `SkyMaterial` with
  `ski-sky.frag`. It is a clear winter sky with the gradient, the sun disc
  and the glow of the Qt procedural sky, from `palette::sky_colors`, and
  scattered cloud. The sky is a function of the direction only. Qt renders
  it into a 512 px cube, which is the background and the source of the
  image-based lighting.
- The clouds light the scene. Thus they cover approximately an eighth of
  the sky between 3° and 35° elevation, and the sky overhead and within
  30° of the sun stays clear. Against the clear sky, this cover changes
  the light on the snow and the athlete by 1.5 % to 4 % in the light scheme
  and by less than 1 % in the dark scheme.
- The sun of `ski-sky.frag` has the direction of the key light: the scene
  gives `sunOffset` minus the light target to the sky and the light.
- The horizon of the SkiErg is the terrain of `ski-environment.blend`,
  from 93 m to 180 m from the centre of the course, and the snow plane,
  which goes past the far clip plane (1,000 m).
- The fog has the horizon colour of the sky, and the same values at each
  tier. Rowing: it starts at 10 m and gets a density of 0.75 at 700 m.
  SkiErg: it starts at 70 m, beyond the far side of the course, and gets
  its full density at 220 m. The track, the gates and the athlete stay
  clear. The terrain is 62 m to 211 m from the chase camera, thus it fades,
  and the snow merges into the horizon of the sky.
- The BikeErg loads one of two committed probes with 128 px faces.
  `sport_skies.py` computes them with the formula of the Qt 6.11.3
  generator, from `palette::sky_palette`, `sun_elevation_degrees` and
  `sun_azimuth_degrees`. balsam prefilters them and keeps all roughness
  levels.
- These skies are baked because their inputs are constants. At run time,
  `ProceduralSkyTextureData` takes approximately 14 s on llvmpipe.

### The rowing scene

- `rowing-environment.blend` and `rowing-dressing.blend` replace the land,
  vegetation, structures and island of the baked rowing venue (ADR 0020).
  They replaced every node of it, so the rower venue files were removed.
- The dressing shows no real venue, brand, logo or sponsor.
- `build.rs` writes a declarative scene with one instanced draw for each
  variant. `FileInstancing` loads the instance tables
  (`assets/replay/authored/instances/`). Each tier is a prefix of its
  table.
- The far-bank tree line is cards from `tools/blender/impostors.py`. The
  cards do not turn, because the camera stays near the basin centre.
- Only High and Ultra draw the key-light shadow. The structures cast and
  receive it, with two exceptions: the distance boards cast it only, and
  the island receives it only. The terrain receives it. The far bank, the
  woodland, the plants and the furniture do not cast or receive it.
  `tools/blender/export_dressing.py` (`STRUCTURES`) and
  `crates/rowplay-app/build.rs` set these roles. The plants and the
  structures have occlusion in their vertex colours, because Low and Medium
  draw no shadows.
- Do not increase the speed of the water texture to compensate for the
  compressed course distance. A change to that mapping is a new decision.

### The SkiErg scene

- `ski-environment.blend` is the hills and the snowdrifts of the SkiErg
  scene. The vendored SkiErg venue does not have the foothills, the
  mountain peaks, the snowcaps and the snowbanks of its bake.
- Each tier has one terrain mesh and one snowdrift mesh. The scene draws
  the two meshes of the tier, with no instancing.
- `tools/blender/export_ski_environment.py` examines the meshes against the
  course of `rowplay_viewmodel::replay::piste`, which `cargo xtask blender`
  gives to it.
- The terrain casts and receives no shadow. The snowdrifts receive the
  key-light shadow at High and Ultra.

The exporters and `asset_hashes.rs` enforce these budgets:

| Budget | Limit |
| --- | --- |
| Vegetation triangles, each variant | 800 |
| Vegetation instances, Low to Ultra | 100, 200, 300, 400 |
| Vegetation triangles drawn, Low to Ultra | 60,000, 90,000, 120,000, 150,000 |
| Structure triangles, each and total | 5,000 and 30,000 |
| Furniture triangles, each variant | 600 |
| Furniture instances, Low to Ultra | 10, 40, 80, 120 |
| Furniture triangles drawn, Low to Ultra | 4,000, 10,000, 20,000, 30,000 |
| Cards, Low to Ultra | 500, 750, 1,000, 1,000 |
| Card images and tables | 131,072 texels and 262,144 bytes |
| SkiErg terrain triangles, Low to Ultra | 1,200, 3,200, 7,000, 12,000 |
| SkiErg snowdrift triangles, Low to Ultra | 500, 1,200, 2,400, 4,000 |

### The rowing water

- From Medium up, a second `View3D` (`importScene`) draws the scene from a
  camera mirrored in the water plane, at half size. `rowing-water.frag`
  samples that picture. Low has no second view.
- With the Schlick Fresnel term F (0.02 at normal incidence), the body
  keeps `1 - F` of its colour, `#33464a`. The picture is emission at
  `0.85 F`.
- `camera::mirror_view` in Rust gives the mirror camera. Its near plane is
  the water plane, thus the picture contains nothing below the surface. It
  crosses the bridge as 22 numbers, apart from the frame (ADR 0025).
- The mirror view does not draw the water, the water effects or a shadow
  pass (content layers 1 and 2).
- The mirror view uses `TonemapModeLinear`, and the water shader inverts
  the sRGB approximation of Qt. Thus the reflected light gets one tonemap.
- The mirror view has its own `RowingSky` with 256 px faces. On OpenGL, a
  `SkyMaterial` that two views share is drawn incorrectly
  (`docs/qt-bridges-notes.md`).
- `RowingLandMaterial` makes the banks wet below 0.45 m above the water.
  The wet band has 0.6 of the colour, roughness 0.45 (dry 0.95) and
  specular amount 0.5 (dry 0.2).

## Consequences

- The replay mechanics do not change: the circular replay, the camera, the
  athlete and equipment contracts, the 7.8 m shell and the oarlock pivots.
- ADR 0021 gives the budget of the athlete.
- Qt is the renderer for visual acceptance. A comparison uses the same
  renderer, scheme, tier and replay moment on the two sides. A capture on
  one platform does not show the appearance on a different platform.
