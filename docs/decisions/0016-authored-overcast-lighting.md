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
  cards of the far plants, the shell and the oars are procedural.
- A modelled asset has a reviewed `.blend` source in the repository. A
  deterministic script exports it and does the budget and contract checks.
  Each new hero asset is a modelled asset.
- A CC0 asset has a pinned download as its source (ADR 0028). The source
  is not in the repository. `cargo xtask assets fetch` puts it into a
  cache, and a reviewed script or task makes the output from it.
- A rebuild gives each committed output byte for byte. An application
  build uses the committed outputs and does not run Blender.
- `ASSET_PROVENANCE.md` records each output and its source type. The
  authored pack has a limit of 26 MiB and the CC0 material maps have a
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
  which goes past the far clip plane (3,000 m).
- The fog has the horizon colour of the sky, and the same values at each
  tier. Rowing: it starts at 10 m and gets a density of 0.9 at 2,400 m,
  thus the course fades in the haze and has no end. The exponent of the
  curve is 1: the hills, 200 m to 900 m from the boats, keep their green.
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
- The dimensions of the venue come from the rowing rules
  (`tools/blender/rowing-venue.md`). The positions of the web application
  are not a contract.
- The course is a straight 2,000 m at its true scale: 1 m of course is 1 m of
  the scene. `rowing-course-line.json` has its centreline and its lanes. A
  loop of 30 m radius drew 1,000 m on 176 m of line, thus no landing, lane or
  tower could have its real size or place.
- The water is 95 m wide: the standard course of the rules, with six lanes of
  12.5 m, 5 m of free water and 15 m for the crews that go to the start. The
  first version was the championship width of 150 m, with eight lanes. The
  boats were 69 m from each bank and looked lost. The warm-up water is a
  second channel behind an island, as the rules recommend.
- The live boat and the ghost have lanes 2 and 1, next to the near bank. The
  chase camera sees this bank behind the boats, thus the bank and its line of
  buoys give the scale.
- The chase camera has the lens of a race broadcast: 20° from the stern
  quarter, 10.4 m behind and 1.5 m above the water. The lens of the web (40°
  at 5.4 m) showed a large area of empty water and cut the stern off. The
  comparison used the same seeks for four rigs. The pair of boats keeps the
  rig and the 40° lens of the web, because a 20° lens for the pair puts the
  camera on the bank of the loop. ADR 0030 replaces this: on the straight
  line of the course the pair has the 20° lens.
- The replay rows its loop in the clear water after the finish until it reads
  the line. The pack must look correct from the two places. ADR 0030
  replaces this: the replay rows the exported line.
- A structure has texture coordinates in metres, and four CC0 sets
  (ADR 0028) give the grain of its timber, concrete and roofs. The sets are
  2.7 MiB of texture memory and do not increase with the number of
  buildings.
- A window is one flat pane. `rowing-window.frag` draws the room behind it.
  At blue hour the lamps are on in three rooms of four.
- A structure can have 8,000 triangles, and not 5,000: the boathouse is four
  bays with balconies, railings and an open bay. The limit of all structures
  is 42,000.
- `build.rs` writes a declarative scene with one instanced draw for each
  variant. `FileInstancing` loads the instance tables
  (`assets/replay/authored/instances/`). Each tier is a prefix of its
  table.
- Objects that repeat along 2 km are instanced: the buoys, the boards, the
  furniture and the plants. A plant is its mesh near the camera and a card of
  `tools/blender/impostors.py` beyond the reach of its tier. The two models
  use one table, and `instancingLodMin` and `instancingLodMax` select one for
  each plant. Thus the drawn triangles depend on the place and not on the
  length of the course. A lane buoy has a near and a far mesh in the same
  way, and it is not drawn beyond 500 m.
- The plants are trunks with leaf cards. Near the camera they share one
  image and two materials (one for the trees and the shrubs, one for the
  reeds), thus the mesh of a new species adds no texture and no material. Its
  card beyond the reach adds one image and one card material. The leaves come
  from CC0 photographs (ADR 0028). A variant can have 1,400 triangles, and
  not 800, because fewer cards show as flat sheets near the camera. The reach
  of a tree mesh is at most 113 m, and not 125 m: thus the limits of the
  triangles drawn do not change.
- A bed of reeds has three rows of stands, with tussocks between the beds.
  Thus High and Ultra can have 6,500 plants, and not 5,000. At most places,
  a plant is a card of eight triangles.
- A card of the reeds has a front face and a back face with the same normal.
  Qt turns the normal at the back of a face, thus the back of a card is dark.
- A card beyond the reach is two crossed rectangles. It does not turn, because a boat passes
  it along the full course.
- Only High and Ultra draw the key-light shadow. The structures cast and
  receive it. The terrain receives it. The far bank, the plants and the
  furniture do not cast or receive it.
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

- The BikeErg scene is the velodrome of ADR 0029: `velodrome.blend` is
  the track, the infield and the hall. The BikeErg has no baked venue and
  no dressing pack.
- The track and the infield receive the key-light shadow of the riders at
  High and Ultra. No mesh of the velodrome casts a shadow.
- The hall shows no real venue, brand, logo or sponsor. The scoreboards
  show no text.
- The section "The BikeErg hall" gives the light.

The exporters and `asset_hashes.rs` enforce these budgets:

| Budget | Limit |
| --- | --- |
| Vegetation triangles, each variant | 800 |
| Vegetation instances, Low to Ultra | 2,000, 4,000, 5,000, 5,000 |
| Vegetation triangles drawn at one place, Low to Ultra | 60,000, 90,000, 120,000, 150,000 |
| Structure triangles, each and total | 8,000 and 42,000 |
| Furniture triangles, each variant | 600 |
| Furniture instances, Low to Ultra | 40, 80, 100, 120 |
| Furniture triangles drawn, Low to Ultra | 6,000, 10,000, 20,000, 30,000 |
| Card images and cards | 196,608 texels and 262,144 bytes |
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
- The light of the hall itself is baked into the vertices of the
  velodrome (ADR 0029). The hall materials are unlit.
- The cube holds the hall in its baked light and the lenses of the
  floodlights.
- The clear colour of the probe, the background of the view and the fog
  are one faint warm grey (`palette::hall_haze`). The hall is closed, thus
  the clear colour shows only through the gaps of the mesh.
- The lenses (`velodrome:lamps`) are lit, black materials whose emission
  is their colour times `hall::lamp_emission`. An unlit material in Qt
  draws a colour of 1.0 at most.
- The emission of a lens is 118.5 times the white of the scene. A lens is
  0.7 m by 0.45 m, and its floodlight gives an estimated 28,000 lm at
  200 W. A diffuse panel with the flux Φ and the area A has a luminance of
  Φ / (π A). The white of the scene is a white diffuse surface in the
  light of the hall, E / π. With E = 750 lx, an assumed level for a
  competition hall, the ratio is Φ / (A E) = 118.5.
- The filmic tonemap of the view makes a lens white on the screen.
- Each tier has the same hall: the velodrome is one asset for every tier.
- A model that receives the probe takes its diffuse, specular and clearcoat
  light from the cube, in place of image-based lighting. The athletes and
  the equipment receive it. No mesh of the velodrome receives it. The key
  light also lights the track and the infield, and the riders cast their
  shadows on them.
- `parallaxCorrection` is on. The box is the hall: the bounds of the
  walls and the roof (`velodrome:shell`) that `export_velodrome.py`
  writes into `velodrome-line.json` (`velodrome::hall_box`). It goes from
  −71 m to 71 m along the straights, from −46 m to 46 m across them and
  from 0 m to 24 m in height. The walls, and not the props inside them,
  are the surfaces that a reflection shows.
- The key light of the hall is the light of the roof: almost vertical
  (approximately 80°, `palette::sun_offset`) and warm white, thus the
  shadow falls below the rider. Its brightness is 1.15.
- The hall has a faint depth fog from 72 m to 165 m
  (`velodrome::FOG_NEAR`, `velodrome::FOG_FAR`), the same at each tier.
  Its curve keeps the track, the rider and the ghost clear, and the far
  walls and the roof fade.
- The athletes and the equipment have `castsReflections: false`. They
  move, and the cube does not change. Thus the cube does not contain them.
- `build.rs` writes `receivesReflections` and `castsReflections` into the
  generated athlete and equipment components. `BikeCourse.qml` sets
  `receivesReflections: false` on each model of the velodrome.
- `refreshMode` is `FirstFrame` and `timeSlicing` is `IndividualFaces`. In
  Qt 6.12.1, that pair renders and filters one face for each scheduled
  update, and the filter of a face reads the six faces. Thus the scene
  calls `scheduleUpdate()` in 12 successive frames: the second turn filters
  each face from a complete cube. The scene does this when the velodrome
  loads and when the tier or the colour scheme changes.
- `ReplayScene.lightingReady` is false during those frames. The gate
  captures and the bench measure only when it is true.
- The face size is a tier setting (`TierSettings.hall_probe_size`): 128,
  256, 256 and 512 px from Low to Ultra. The specular level of a material
  is `5 × roughness`, to a maximum of 4, and the diffuse light is level 5.
  The receivers are the athletes and the equipment. The larger sizes are
  for the smooth materials near the camera: the frame paint (0.35) and
  the metal (0.25) of the equipment.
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

- The replay mechanics do not change: the circular replay (the BikeErg
  rides the velodrome, ADR 0029), the
  athlete and equipment contracts, the 7.8 m shell and the oarlock pivots.
- ADR 0021 gives the budget of the athlete.
- Qt is the renderer for visual acceptance. A comparison uses the same
  renderer, scheme, tier and replay moment on the two sides. A capture on
  one platform does not show the appearance on a different platform.
