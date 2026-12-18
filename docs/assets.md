# Replay assets

Related documents:

- [ASSET_PROVENANCE.md](../ASSET_PROVENANCE.md) gives the source and the
  licence of each file.
- [tools/blender/README.md](../tools/blender/README.md) gives the pipeline
  and the contract of each source file.
- ADR 0016 gives the art direction and the source rule. ADR 0002 and
  ADR 0021 give the licences. ADR 0011 gives the storage decision.
- ADR 0028 permits CC0 assets from Poly Haven and ambientCG, and gives the
  format of the material maps.

## Asset groups

| Directory | Contents | Origin |
| --- | --- | --- |
| `authored/` | The rowing venue, the shell, the athlete, the SkiErg pole, the bicycle, the skis and the water normal map | Made for this application with Blender |
| `rowplay-rigs-v3.glb` | The equipment rigs, 29,292 triangles, no textures | Vendored |
| `venues/` | 4 baked venues (the SkiErg, four tiers), each a GLB with a contract JSON, and two procedural PNG maps. The rower and the BikeErg have none: `authored/` draws their scenes. | Vendored |
| `environments/` | 6 material sets, each with a diffuse, a normal and a roughness JPEG of 512 px | Vendored |
| `materials/` | The CC0 material sets, each with a colour, a normal and an occlusion-roughness-metalness KTX map | Made by `cargo xtask assets materials` from pinned downloads |

`assets/replay/venues/README.md` and `assets/replay/environments/README.md`
describe the vendored groups. `assets/replay/materials/README.md` describes
the CC0 material sets. The remaining sections describe `authored/`.

## Authored assets

`authored/MANIFEST.json` holds the byte count and the SHA-256 of each file.
It also holds the triangle counts, the instance counts and the budgets.
This document gives no byte counts. The triangle counts below are those of
the manifest.

No authored GLB contains a texture. The athlete has one material for each
of its sixteen slots: eight roles and eight outfit regions (ADR 0026).
`build.rs` binds them to the colours of the scene, and `export_athlete.py`
refuses an athlete without them. The shell, the ski pole, the bicycle and
the buoy each have one placeholder material, and QML replaces it with the material of its
role. The environments and the dressing have no material. Vertex colours
carry the albedo of the meshes that have them. One glTF unit is 1 m in the
scene.

### Meshes

| File | Triangles | Contents |
| --- | ---: | --- |
| `rowing-shell.blend` | — | The source of the single scull and its oars |
| `rowing-shell.glb` | 48,044 | The single scull: hull, cockpit, rigger, oarlocks, seat, foot stretcher, fin and the two oars (26 meshes) |
| `rowplay-athlete.glb` | 48,632 | The athlete: one skinned mesh |
| `ski-pole.glb` | 1,964 | One SkiErg pole (shaft, grip and basket) and one ski (base, painted top deck, binding plate, toe and heel) |
| `bike.blend` | — | The source of the bicycle |
| `bike.glb` | 10,452 | The BikeErg track bicycle: the frame, two wheels, the crankset, two pedals and ten marker nodes |
| `buoy.glb` | 144 | One course buoy, drawn as 1,463 instances |
| `buoy-far.glb` | 20 | The same buoy for the far distance |
| `rowing-environment.glb` | 18,818 | The land and six vegetation variants (eight meshes) |
| `ski-environment.glb` | 28,798 | The SkiErg terrain and snowdrifts, one mesh of each for each tier, and three conifer variants (eleven meshes) |
| `rowing-dressing.glb` | 40,843 | 11 structures and 16 furniture variants (27 meshes) |
| `ski-dressing.glb` | 628 | Five SkiErg structures and one floodlight variant (six meshes) |
| `velodrome.glb` | 54,187 | The BikeErg velodrome: track, infield, wall, tiers, seats, shell, steel, cases and lamps (nine meshes) |

The athlete has these triangles for each region:

| Region | Triangles |
| --- | ---: |
| Legs | 11,392 |
| Hands | 10,992 |
| Arms | 9,608 |
| Torso | 7,236 |
| Head and neck | 6,984 |
| Feet | 1,058 |
| Hair | 766 |
| Eyes | 596 |

### Rowing environment

| Part | Triangles |
| --- | ---: |
| `terrain` | 12,474 |
| `far-bank` | 4,752 |
| `tree-willow` | 1,370 |
| `tree-alder` | 924 |
| `tree-birch` | 916 |
| `tree-poplar` | 608 |
| `shrub` | 224 |
| `reeds` | 176 |

The scene draws each land part as one model. It draws each vegetation
variant as two instanced models with one instance table: the mesh near the
camera, and a card of eight triangles beyond it. `instancingLodMin` and
`instancingLodMax` select the model for each plant. The environment casts no
shadow.

A plant is a trunk with limbs and cards with leaves. All plants use one
image, `rowing-foliage.png`, with alpha test. It has seven cells with
branches, shoots and reeds, and one cell with two strips of bark. The land
has the CC0 set `grass004` on the green of the mesh and `grass_path_2` on
each other colour.
[rowing-environment.md](../tools/blender/rowing-environment.md) gives the
steps.

| | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Vegetation instances on the 2 km course | 1,933 | 3,596 | 4,935 | 4,935 |
| Vegetation triangles drawn, the most at one place of the course | 20,000 | 59,294 | 113,130 | 146,770 |
| Distance of the change to a card, trees | 60 m | 90 m | 102 m | 113 m |
| Distance of the change to a card, shrubs | 60 m | 85 m | 100 m | 110 m |
| Distance of the change to a card, reeds | 60 m | 70 m | 75 m | 80 m |

The six card images are `impostor-<variant>.png`, at 16 px for each metre.
`impostor-cards.glb` has two crossed cards for each image, with the size of
the image in metres. Each card has a front and a back face.

### SkiErg environment

| Part | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| `terrain` | 1,000 | 3,000 | 5,400 | 10,800 |
| `drifts` | 360 | 1,056 | 2,200 | 3,840 |

The terrain is a ring from 90 m to 640 m from the centre: foothills, then
summits to 172 m. Its vertex colours are snow in sun and in shade, rock on
the steep slopes and the dark of the forest below the tree line. The drifts
are the snowdrifts along the outside of the course. The scene draws the two
meshes of the tier. The scene hides the two horizon rings of the vendored
SkiErg venue (`venue_qml::REPLACED`), because the terrain replaces them. The terrain casts and receives no shadow. The
drifts receive the shadow of the key light.

| Conifer variant | Triangles |
| --- | ---: |
| `spruce` | 478 |
| `fir` | 398 |
| `young-spruce` | 266 |

A variant is a trunk and bough cards. The cards use `ski-bough.png`
(1,024 x 1,024 px, alpha test), which has two boughs, the same boughs with
snow and a strip of bark. The forest stands in 28 groves, 52 m to 158 m
from the centre. It keeps 1 m from the structures and the floodlights of
the SkiErg dressing, at each tier that shows them. The scene draws each
variant as one instanced model. The forest casts and receives no shadow.

| | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Trees | 59 | 140 | 220 | 300 |
| Tree triangles drawn | 24,170 | 54,376 | 83,044 | 111,524 |
| Ridge cards | 150 | 260 | 360 | 360 |

The ridge cards stand on the slopes, 120 m to 260 m from the centre.
Each faces the centre. The foot of a card is at or below the ground of each
tier that shows it, by at most 0.8 m. The three card images are `impostor-ski-spruce.png`
(87 x 247 px), `impostor-ski-fir.png` (74 x 193 px) and
`impostor-ski-young-spruce.png` (55 x 110 px), at 16 px for each metre.
`impostor-ski-cards.glb` has one rectangle for each image, with the size of
the image in metres. Thus each card has one scale for its three axes.

### BikeErg velodrome

`velodrome.blend` is the source of the velodrome (ADR 0029). It was
modelled in Blender through the Blender MCP server; the steps are in
[tools/blender/velodrome.md](../tools/blender/velodrome.md).
`export_velodrome.py` writes `velodrome.glb` (nine meshes, no materials)
and `velodrome-line.json` (the edges of the track at each of its 493
columns, and the box of the hall). `rowplay_viewmodel::replay::velodrome` reads the line at build
time: the riders ride it. `velodrome-track.frag` paints the track from its
texture coordinates. The colours are in `TrackPalette`
(`rowplay_core::replay::theme`).

| Value | In the scene | Source |
| --- | --- | --- |
| Lap | 250 m on the measuring line; four laps in a kilometre of the workout | UCI page "What is track cycling?"; Art. 3.6.068 |
| Form | Two straights and two 180° bends, joined by transition curves with a linear curvature; bend radius 21.5 m, transition 31.56 m | Stanoev, arXiv 2207.13556 (the symmetric design; Table 1 gives 19 m to 25 m for 250 m). The radius and the transition are estimates |
| Width | 7.5 m, constant | UCI page; Art. 3.6.070 |
| Banking | 13° on the straights, 45° in the bends, a sinusoidal change in the transitions | UCI page; Stanoev |
| Blue band | 0.75 m (10 % of the width), at 12° | Art. 3.6.071; Stanoev |
| Safety zone | 3.25 m, level; with the blue band 4 m | Art. 3.6.072 |
| Lines | Black measuring line at 20 cm, red sprinters' line at 85 cm, blue stayers' line at 2.5 m, 5 cm wide, measured across the slope; finish line on a 72 cm white band, 200 m line and pursuit lines | Arts. 3.6.078 to 3.6.084. The finish 8 m before the end of the home straight is an estimate |
| Riders | The live rider on the measuring line, the ghost on the stayers' line | ADR 0029 |
| Timber | Boards 4 cm wide along the lap, drawn by the shader from Medium up | Wikipedia, "Velodrome": pine boards |
| Hall | Barrier 1.1 m above the top of the track, a walkway, twelve rows of tip-up seats with stair aisles and vomitories, an upper concourse with doors, a vault to 24 m, 15 fish-belly trusses at each 9 m with purlins, a catwalk ring at 14.5 m, a scoreboard with no text over each bend. No spectators | Estimates |
| Floodlights | 87 over the track and 45 over the infield, and 30 house lights | Estimates |
| Infield | A stair to the tunnel, boards, team pens and a judges' stand. From Medium up, the floor has the CC0 set `concrete_floor_painted` | Estimates |

Each mesh has one budget in `PARTS` of `export_velodrome.py`:

| Mesh | Contents | Triangles | Budget |
| --- | --- | ---: | ---: |
| `velodrome:track` | The track, with its texture coordinates | 4,920 | 5,200 |
| `velodrome:infield` | The floor of the infield | 1,264 | 1,600 |
| `velodrome:wall` | The barrier, and the boards of the infield | 3,320 | 3,600 |
| `velodrome:tiers` | The steps of the bowl | 15,892 | 17,000 |
| `velodrome:seats` | The seats, one quad for each seat | 10,872 | 12,000 |
| `velodrome:shell` | The walls and the roof | 1,537 | 2,400 |
| `velodrome:steel` | The trusses, the purlins, the catwalk, the housings of the floodlights and the rails | 15,892 | 17,000 |
| `velodrome:cases` | The scoreboards and the doors | 166 | 400 |
| `velodrome:lamps` | The lenses of the floodlights | 324 | 400 |
| Total | | 54,187 | |

The light of the hall is baked. Cycles bakes the light of the spot lights
of the source into the `light` colour attribute of each mesh but the
lamps, and the export writes it as the vertex colour. The hall materials
are unlit and draw their colour times that level. The track and the
infield also take the key light and the shadows of the riders. The lamps
are emissive. To bake the light again, do step 22 of
[tools/blender/velodrome.md](../tools/blender/velodrome.md).

### Course dressing

The structures are in the scene at all tiers:

- The boathouse, with one open bay
- The landing: the apron and three pontoons along the bank
- The finish tower, on the finish line
- The clubhouse
- The start bridge with its six fingers, and the start tower behind it
- The aligner's hut, on the start line
- The footbridge to the island, over the cut after the finish
- The umpires' jetty with the moored coaching launch
- The boardwalk through the reeds, with its shelter
- The stand

[tools/blender/rowing-venue.md](../tools/blender/rowing-venue.md) gives the
dimensions and the modelling steps. The largest structure, the boathouse,
has 7,534 triangles. All structures together have 38,899 triangles in 56
draws. The eight material classes are `paint`, `metal`, `float`, `deck`, `cladding`, `concrete`, `roof` and `window`. The classes `deck`,
`cladding`, `concrete` and `roof` have CC0 maps from Medium up. A shader
draws a room behind each `window` pane. The structures cast and receive shadows at
High and Ultra, as the extras of the GLB record for each structure. The
furniture has no shadows.

| Furniture variant | Triangles | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bench` | 180 | 0 | 3 | 9 | 12 |
| `life-ring` | 214 | 0 | 2 | 4 | 4 |
| `flagpole` | 208 | 0 | 3 | 5 | 5 |
| `trestle-hull` | 340 | 0 | 2 | 3 | 4 |
| `finish-buoy` | 172 | 1 | 1 | 1 | 1 |
| `lane-marker` | 108 | 10 | 20 | 40 | 40 |
| `turning-buoy` | 136 | 4 | 6 | 6 | 6 |
| `line-mark` | 44 | 2 | 2 | 2 | 2 |
| `timing-hut` | 104 | 3 | 3 | 3 | 3 |
| `distance-board-<metres>`, seven variants | 180 to 212 | 2 | 2 | 2 | 2 |
| Triangles drawn | | 5,020 | 8,644 | 13,068 | 13,948 |

### SkiErg dressing

`ski-dressing.glb` has the contract of the rowing dressing and replaces the
structures of the vendored SkiErg venue. The structures are in the scene at
all tiers:

- The timing arch across the course, with its legs outside the course and
  its beam 4.2 m above the snow
- The timing lodge, the wax hut and the rescue shelter: timber pavilions
  with a glazed front to the course and a red gable roof
- The spectator terrace: three timber steps and a canopy

The structures have 584 triangles together, and the arch has the most
(192). The material classes are `paint`, `timber`, `metal`, `glass` and
`lamp`. The lamp class is lit in both schemes. The structures cast and
receive shadows at High and Ultra. The floodlights have no shadows.

| Furniture variant | Triangles | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: | ---: |
| `floodlight` | 44 | 0 | 4 | 6 | 8 |

### Textures

| File | Contents |
| --- | --- |
| `water-normal.png` | A periodic normal map, 512 px square, for an 8 m tile. It has 360 wave components from 6 cm to 2.8 m and an RMS slope of 0.11 |
| `rowing-foliage.png` | The leaves, the reeds and the bark of the rowing plants, 1,024 px square, 8-bit RGBA. It uses 5.3 MiB of texture memory with its mip levels |
| The `impostor-*.png` files of the six rowing variants | The far plants of the rowing course (above), 8-bit RGBA |
| The three `impostor-ski-*.png` files | The SkiErg ridge cards (above), 8-bit RGBA |
| `impostor-cards.glb` | The crossed cards of the far plants, one pair for each image (48 triangles) |
| `impostor-ski-cards.glb` | The rectangles of the SkiErg ridge cards, one for each image (6 triangles) |

Qt draws the rowing sky from `qml/RowPlay/Replay/rowing-sky.frag` and the
SkiErg sky from `qml/RowPlay/Replay/ski-sky.frag`. A `ReflectionProbe`
renders the BikeErg hall into a cube at run time, which lights the
athletes and the equipment. They have no file.

### Sources and instance tables

| File | Contents |
| --- | --- |
| `rowing-environment.blend` | The source of the rowing environment and of the cards of its plants |
| `ski-environment.blend` | The source of the SkiErg environment and of the ridge cards |
| `ski-environment.blend` | The source of the SkiErg environment |
| `velodrome.blend` | The source of the BikeErg velodrome |
| `velodrome-line.json` | The edges of the track at each column of its mesh, for the route (`export_velodrome.py`) |
| `rowing-dressing.blend` | The source of the course dressing |
| `rowing-course-line.json` | The centreline of the 2,000 m rowing course at its true scale, the offset of each lane, the distances of the boards, and the return lane with the two turns of a boat that rows on after the finish (`export_dressing.py`). The replay reads the centreline, the length and the lanes (`Course::rowing`). It does not read the return lane and the turns yet |
| `ski-dressing.blend` | The source of the SkiErg dressing |
| `rowplay-athlete.blend` | The source of the athlete: geometry, UVs, materials, rig and weights |
| `sources/rowplay-human-base-male-v1.4.1.blend` | The CC0 base of the athlete, kept as approved (ADR 0021) |
| `instances/course.xml` | 1,463 lane buoys |
| `instances/vegetation-*.xml` | Six tables, one for each vegetation variant |
| `instances/impostor-ski-*.xml` | Three tables, one for each SkiErg card image |
| `instances/ski-forest-*.xml` | Three tables, one for each conifer variant |
| `instances/dressing-*.xml` | 16 tables, one for each furniture variant |
| `instances/ski-dressing-floodlight.xml` | The eight SkiErg floodlights |

Each table is a Qt Quick 3D instance table, with one instance on each
line. `build.rs` converts it with the `instancer` tool of Qt to the binary
table that `FileInstancing` loads.

## Budgets

`crates/rowplay-app/tests/asset_hashes.rs` holds these budgets. Where the
table says "manifest value", the test also makes sure that the budget in
`MANIFEST.json` is equal to the value. If you change such a budget, change
the test, the exporter and this document together.

| Item | Limit | Manifest value |
| --- | --- | --- |
| All files under `assets/replay/`, and the authored pack | The ceilings of ADR 0011 | No |
| Buoy near and far | 150 and 20 triangles | No |
| Largest texture dimension (`textureMax`) | 1,024 px | No |
| Shell and two oars, as drawn | 60,000 triangles | Yes |
| One SkiErg pole | 2,000 triangles | Yes |
| Bicycle | 16,000 triangles | Yes |
| Terrain | 16,000 triangles | Yes |
| Far bank | 8,000 triangles | Yes |
| Each vegetation variant | 1,400 triangles | Yes |
| Foliage image | 1,024 px, 1.5 MiB | Yes |
| Vegetation instances, Low / Medium / High / Ultra | 2,000 / 4,000 / 6,500 / 6,500 | Yes |
| Vegetation triangles drawn at one place of the course, Low / Medium / High / Ultra | 60,000 / 90,000 / 120,000 / 150,000 | Yes |
| Rowing card images, all six | 196,608 texels | Yes |
| Rowing card images and their cards | 262,144 bytes | Yes |
| Each structure | 8,000 triangles | Yes |
| All structures together | 42,000 triangles | Yes |
| Each furniture variant | 600 triangles | Yes |
| Furniture instances, Low / Medium / High / Ultra | 40 / 80 / 100 / 120 | Yes |
| Furniture triangles drawn, Low / Medium / High / Ultra | 6,000 / 10,000 / 20,000 / 30,000 | Yes |
| SkiErg terrain, Low / Medium / High / Ultra | 1,200 / 3,200 / 7,000 / 12,000 triangles | Yes |
| SkiErg snowdrifts, Low / Medium / High / Ultra | 500 / 1,200 / 2,400 / 4,000 triangles | Yes |
| Each SkiErg conifer variant | 600 triangles | Yes |
| SkiErg bough image | 1,024 px, 1 MiB | Yes |
| SkiErg trees, Low / Medium / High / Ultra | 60 / 140 / 220 / 300 | Yes |
| SkiErg tree triangles drawn, Low / Medium / High / Ultra | 30,000 / 70,000 / 110,000 / 150,000 | Yes |
| SkiErg ridge cards, Low / Medium / High / Ultra | 200 / 300 / 400 / 400 | Yes |
| SkiErg ridge card images, all three | 65,536 texels | Yes |
| SkiErg ridge card images and their tables | 131,072 bytes | Yes |
| Each SkiErg structure, and all together | 600 and 2,000 triangles | Yes |
| Each SkiErg furniture variant | 120 triangles | Yes |
| SkiErg furniture instances, Low / Medium / High / Ultra | 0 / 4 / 6 / 8 | Yes |
| SkiErg furniture triangles drawn, Low / Medium / High / Ultra | 0 / 500 / 750 / 1,000 | Yes |
| Velodrome, all nine meshes (`velodrome.rs`, `asset_hashes.rs`; `export_velodrome.py` holds one budget for each mesh) | 60,000 triangles | No |

The files of `authored/` use 99.7 % of the 26 MiB budget: 0.07 MiB is free. Before you add
a modelled asset, get a decision on the budget.

ADR 0021 gives the triangle budget of the athlete. `export_athlete.py` and
`athlete::TRIANGLE_CEILING` in `rowplay-viewmodel` hold the ceiling. The
numbers for each region are a guide, not limits.

The same test file also holds these facts:

- The rowing course has its length, its lanes, its buoys and its boards from
  the rules of World Rowing (`tools/blender/rowing-venue.md`).
- No vegetation instance is in the water or in the footprint of a structure.
  No tree is nearer than 60 m to the lanes. The scale is 0.3 to 2.0.
- No furniture instance is in the lanes. Its scale is 0.5 to 2.0. The buoys
  and the markers float at a height of 0.
- The far plants and the scene use the same distances.
- The tile of `water-normal.png` is the tile that `RowingWater.qml`
  repeats.
- The skin, hair and eye colours in the manifest are the light colours in
  `Theme.qml` and the palette in `athlete_look.py`. If one of them changes,
  export the athlete again.

## Rules for an authored asset

### Source

- [tools/blender/README.md](../tools/blender/README.md) lists the
  procedural and the modelled assets.
- A modelled asset has a `.blend` file as its source. Its exporter makes no
  geometry. Do not scale or generate the body of the athlete with Python.
- A build of the application uses the outputs in the repository. Blender is
  not necessary for a build.

### Licence and content

- Each file has one row in `ASSET_PROVENANCE.md`. The test fails for a file
  without a row and for a row without a file.
- A downloaded model, texture or HDRI comes only from Poly Haven or
  ambientCG, as a pinned source of `assets/cc0-sources.json` (ADR 0028).
  The source file stays out of the repository. The one other downloaded
  source is the reviewed Human Base Meshes snapshot, the base of the
  athlete (ADR 0021). The repository keeps it as
  `authored/sources/rowplay-human-base-male-v1.4.1.blend`.
- Do not show a brand: no shape of a manufacturer, no logo, no sponsor
  board and no club colours. The flags and the finish board are plain.

### Pins

- Each file under `assets/replay/` is in a list in `asset_hashes.rs`. The
  test fails for an unknown file.
- `MANIFEST.json` pins the byte count and the SHA-256 of each authored
  file.
- The manifest records the SHA-256 of each `.blend` source. If a source
  changes and its outputs do not, the test fails.
- The tests and `build.rs` count the triangles again from each GLB and
  compare them with the manifest.

### Geometry and placement

- Each environment mesh and each dressing mesh has one flat node with no
  transform, triangle lists and vertex colours. `build.rs` refuses a GLB
  that does not obey its contract (`validate_environment`,
  `validate_ski_environment`, `validate_dressing`, `validate_rowing_shell`,
  `validate_ski_pole`, `validate_bike`).
- The dimensions of the shell that connect to the rig are equal to the Rust
  constants in `rowing_shell.rs`. The hull is 7.8 m long.
- The land is below the water surface in the 95 m of the basin.
- The SkiErg terrain and snowdrifts are below the snow of the course inside
  its snow edge, and 0.5 m or more from each gate. The exporter gets the
  course from `piste::environment_contract`.
- No structure is in the lanes or in the loop of the replay. The exporter of
  the dressing refuses a structure that does not stand on the terrain or float
  correctly.
- No face of a SkiErg structure is in the course or 0.3 m from its edges
  below 4 m. The exporter cuts each triangle at 4 m and examines the part
  below it, thus a flat roof across the course at 3 m is refused though its
  corners are outside. The arch crosses the course above that height, and a
  span has a connected part that reaches beyond both edges, with their
  margins. Each SkiErg structure and floodlight stands on the ground of
  every tier. The ground of a tier is the highest of the snow plain, its
  terrain and its drifts, in the triangles of the exported
  `ski-environment.glb`.
- No plant is in the footprint of a structure.
- An instance turns around the vertical axis only and has a uniform scale.
- An instance table has one instance for each line, so a moved object
  changes one line. A table with tiers is in tier order. The scene draws
  the first rows of the table for each tier.
- Each vegetation variant and each card image has an instance at Low. An
  empty instance table does not draw.
- All assets are stationary. No asset has its own clock, and the water
  texture does not scroll.

### Repeatability

- `canonical.py` puts the triangles of each mesh in one fixed order. Thus
  two exports on one machine give the same bytes.
- Different versions of Blender or Qt can give different bytes. If you
  change one of them, build the assets again and examine the results.

## Build the assets again

1. Build the part with the command in
   [tools/blender/README.md](../tools/blender/README.md).
2. Run the asset tests: `cargo test -p rowplay-app --test asset_hashes`.
3. If a file is new or its source changed, update its row in
   `ASSET_PROVENANCE.md`.
