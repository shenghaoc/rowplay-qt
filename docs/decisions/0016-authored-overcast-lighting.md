# ADR 0016 - Script-authored overcast lighting

Status: accepted.

## Context

The rowing replay has its own look: an overcast championship morning, with
blue-hour overcast as the dark scheme. ADR 0004 prohibits all HDR files,
and thus prevents a sky that a script in the repository generates.

## Decision

### Asset sources and licences

This ADR supersedes only that restriction of ADR 0004. A downloaded,
imported or scanned HDRI, mesh or texture stays prohibited, with two
exceptions: [ADR 0021](0021-reviewed-cc0-athlete-source.md) permits the
reviewed Human Base Meshes snapshot as the source of the athlete, and
[ADR 0028](0028-cc0-assets-from-poly-haven-and-ambientcg.md) permits CC0
assets from Poly Haven and ambientCG.

- A procedural asset has a reviewed, seeded script as its source and no
  `.blend` file. The water normals, the course buoy, the
  far-bank cards, the shell and the oars are procedural.
- A modelled asset has a reviewed `.blend` source in the repository. A
  deterministic script exports it and does the budget and contract checks.
  Each new hero asset is a modelled asset.
- A CC0 asset has a pinned download as its source (ADR 0028). The source
  is not in the repository. `cargo xtask assets fetch` puts it into a
  cache, and a reviewed script or task makes the output from it.
- A rebuild gives each committed output byte for byte. An application
  build uses the committed outputs and does not run Blender.
- `ASSET_PROVENANCE.md` records each output and its source type. The
  authored pack has a limit of 20 MiB and the CC0 material maps have a
  limit of 32 MiB (`asset_hashes.rs`, ADR 0011).
- An asset and its `.blend` source are MIT (ADR 0002) when the owner holds
  the copyright and each outside input has a recorded licence that permits
  MIT. The source type does not change the licence.
- The generation, export and validation scripts are GPL-3.0-or-later. A
  GPL script does not make its output GPL.
- `qml/RowPlay/Replay/ski-sky.frag` is GPL-3.0-only, with the copyright
  notice of Qt. It follows `proceduralskytexturedata.cpp`, which Qt
  licenses as `LicenseRef-Qt-Commercial OR GPL-3.0-only`.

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
- The BikeErg has no sky and no committed probe. The background is the
  haze colour of `palette::hall_haze`. The section "The BikeErg hall"
  gives its light.

### The rowing scene

- `rowing-environment.blend` and `rowing-dressing.blend` replace the land,
  vegetation, structures and island of the baked rowing venue (ADR 0020).
  They replaced every node of it, so the rower venue files were removed.
- The dressing shows no real venue, brand, logo or sponsor.
- `build.rs` writes a declarative scene with one instanced draw for each
  variant. `FileInstancing` loads the instance tables
  (`assets/replay/authored/instances/`). Each tier is a prefix of its
  table.
- The far-bank tree line is cards from `tools/blender/impostors.py`. Each
  card is a rectangle of the size of its image, with a uniform scale. The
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

- `ski-environment.blend` is the hills, the snowdrifts and the conifer
  forest of the SkiErg scene. The vendored SkiErg venue does not have the
  foothills, the mountain peaks, the snowcaps, the snowbanks and the trees
  of its bake.
- Each tier has one terrain mesh and one snowdrift mesh. The scene draws
  the two meshes of the tier, with no instancing.
- `tools/blender/export_ski_environment.py` examines the meshes against the
  course of `rowplay_viewmodel::replay::piste`, which `cargo xtask blender`
  gives to it.
- The terrain casts and receives no shadow. The snowdrifts receive the
  key-light shadow at High and Ultra.
- The forest is three conifer variants, drawn with instancing from one
  table each, in tier order. The exporter keeps each tree on the ground of
  each tier that shows it and 1 m out of the structures of the venue and of
  the SkiErg dressing (its exported GLB and floodlight table). The
  ground is the terrain triangles of the exported GLB. Cards of the
  variants (`impostors.py`) cover the upper slopes. Each card is a
  rectangle of the size of its image, with a uniform scale. The forest
  casts and receives no shadow, as the rowing vegetation.
- `ski-dressing.blend` is the structures and the floodlights of the SkiErg
  scene, with the contract of the rowing dressing. They replace the timing
  arch, the pavilions, the terrace and the floodlights of the vendored
  venue. The structures cast and receive the key-light shadow at High and
  Ultra. The floodlights do not. The dressing shows no real venue, brand,
  timing company, logo, emblem or sponsor.

### The BikeErg scene

- `bike-dressing.blend` is the stands, the finish gantry, the scoreboard
  and the roof trusses of the BikeErg scene, with the contract of the
  rowing dressing and no furniture. They replace those of the vendored
  venue. The stands, the gantry and the scoreboard cast and receive the
  key-light shadow, and the trusses do neither. The stands also cast,
  unlike those of the venue, so that the shadow of the key light covers
  at least 1 % of the high-tier capture that the walk checks. The scoreboard shows no text, brand or sponsor.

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
| SkiErg conifer triangles, each variant | 400 |
| SkiErg trees, Low to Ultra | 60, 140, 220, 300 |
| SkiErg tree triangles drawn, Low to Ultra | 15,000, 35,000, 55,000, 75,000 |
| SkiErg cards, Low to Ultra | 150, 260, 360, 360 |
| SkiErg card images and tables | 65,536 texels and 131,072 bytes |

### The BikeErg hall

- One `ReflectionProbe` (`hallProbe` in `ReplayScene.qml`) is at the centre
  of its box, above the centre of the track. It renders the hall into a
  cube one time.
- The cube has three light inputs: the lamps and the skylights of the
  vendored venue, the surfaces that the key light illuminates, and the
  clear colour that shows through the open side of the hall.
- The clear colour of the probe, the background of the view and the fog
  are one faint warm grey (`palette::hall_haze`). The open side of the
  hall fades into the haze. One flat colour keeps the background, its
  light and the fog equal, and it has no sun and no ground band that the
  roof must hide.
- The lamps and the skylights have an emission. The bake gives them unlit
  materials, and an unlit material in Qt draws a colour of 1.0 at most.
  Thus `build.rs` makes them lit, black materials whose colour is their
  emission (`venue_qml::style_venue`), in the generated venue component.
  The vendored files do not change.
- The glow panel of a lamp points up in the bake, thus it does not show
  from the track. The scene draws its two sides.
- The emission of a lamp at Ultra is 71 times the white of the scene
  (`hall::lamp_emission`). The panel is 0.35 m by 1.5 m, the size of a
  1 ft by 4 ft linear LED high bay, which gives approximately 28,000 lm at
  200 W. A diffuse panel with that flux has a luminance of Φ / (π A),
  17,000 cd/m². The white of the scene is a white diffuse surface in the
  light of the hall, E / π. With E = 750 lx, an assumed level for a
  competition hall, that is 240 cd/m². The ratio is Φ / (A E) = 71. A
  wall with a reflectance of 0.5 is 140 times darker than a lamp.
- The filmic tonemap of the view makes a lamp white on the screen.
- The 14 lamps of Ultra give approximately 9 % of that illuminance on the
  floor (14 × 28,000 lm on approximately 6,000 m²). The key light stays the
  largest source: it stands for the fixtures that the venue does not model.
- The emission of a skylight is its colour (`hall::SKYLIGHT_EMISSION`).
- Medium, High and Ultra have the same light sources: the 14 lamps and
  the 4 skylights of Ultra, each with one emission. The bake has 6 lamps
  and 2 skylights at Medium and 10 and 3 at High, at different positions:
  Medium has no skylight near the middle of the roof, and High has one
  directly above the probe. With its own sources, a tier had a different
  light. `build.rs` (`use_ultra_emitters`) replaces the `Model` blocks of
  the lamps and the skylights in the balsam component of Medium and of
  High with the blocks of Ultra. Each block keeps the mesh file of its
  tier, which must be the mesh of Ultra byte for byte. A tier can remove
  detail, but not light.
- From the probe, the 14 glow panels cover 0.019 % of the sphere and the
  4 skylights cover 10.1 %, at each of the three tiers.
- A model that receives the probe takes its diffuse, specular and clearcoat
  light from the cube, in place of image-based lighting. The venue, the
  track, the athletes and the equipment receive it.
- `parallaxCorrection` is on. The box is the hall, and `build.rs`
  calculates it from the GLB (`VenuePackage::hall_box`). It is centred on
  the track. Its half width is the largest distance of the wall bays from
  the centre (61.5 m), and it goes from the base of the walls to the roof
  shell (0 m to 13.7 m). The walls, and not the edge of the roof at 72 m,
  are the surfaces that a reflection shows. The contract's `bounds` are
  the bounds of each mesh in its own space, thus they are not the hall.
- The key light of the hall is the light of the roof: almost vertical
  (approximately 80°, `palette::sun_offset`) and warm white, thus the
  shadow falls below the rider. Its brightness (1.15) is balanced against
  the emissive lamps: the lamps and the key light together keep the mean
  level of the track and the rider at the level of the lamps and a key
  light at 52° with 1.2.
- The hall has a faint depth fog with the depths of the venue contract
  (72 m to 165 m), the same at each tier. Its curve keeps the track, the
  rider and the ghost clear, and the far walls and the roof fade.
- The athletes and the equipment have `castsReflections: false`. They
  move, and the cube does not change. Thus the cube does not contain them.
- `build.rs` writes `receivesReflections` and `castsReflections` into the
  generated venue, athlete and equipment components, and into the models
  of the BikeErg dressing scene (`build_dressing`), which stand in the
  hall. `BikeCourse.qml` sets `receivesReflections` on the track.
- `refreshMode` is `FirstFrame` and `timeSlicing` is `IndividualFaces`. In
  Qt 6.12.1, that pair renders and filters one face for each scheduled
  update, and the filter of a face reads the six faces. Thus the scene
  calls `scheduleUpdate()` in 12 successive frames: the second turn filters
  each face from a complete cube. The scene does this when the venue
  loads and when the tier or the colour scheme changes.
- `ReplayScene.lightingReady` is false during those frames. The gate
  captures and the bench measure only when it is true.
- The face size is a tier setting (`TierSettings.hall_probe_size`): 128,
  256, 256 and 512 px from Low to Ultra. The specular level of a material
  is `5 × roughness`, to a maximum of 4, and the diffuse light is level 5.
  The walls, the stands, the timber and the floor have a roughness of 0.78
  to 0.9, thus they read levels 4 and 5, which are 8 px and 4 px at 128 px.
  The larger sizes are for the smooth materials near the camera: the frame
  paint (0.35) and metal (0.25) of the equipment, and the glass (0.14 to
  0.18) that only High and Ultra have.
- Each tier has the same mean albedo and roughness. A colour map and a
  roughness map multiply the colour and the roughness of a material, thus
  High and Ultra, which bind the maps, were darker and glossier than Low
  and Medium: the mean linear albedo of the plank map is 0.14, and the
  mean of its roughness map is 0.52. A Qt colour cannot be more than 1,
  thus the textured tiers cannot take the albedo of the others. Instead,
  at a tier without a map of Ultra, `build.rs` multiplies the colour by
  the mean colour of that map and the roughness by the mean of the
  roughness map. The track (`BikeCourse.qml`) does the same with
  `timberPlain`, `blueBandPlain` and `plankRoughness`.
- The Low venue has no lamps and no skylights. That is the vendored bake
  (ADR 0020).
- The research for the rowing water rejected a `ReflectionProbe`. That
  rejection does not apply here: the hall is static, and the probe captures
  it one time.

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
