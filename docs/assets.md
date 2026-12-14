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
| `venues/` | 8 baked venues (the SkiErg and the BikeErg, four tiers), each a GLB with a contract JSON, and two procedural PNG maps. The rower has none: `authored/` draws its whole scene. | Vendored |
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
| `rowing-shell.glb` | 46,488 as drawn | The single scull: hull, cockpit, riggers, oarlocks, seat, foot stretcher, fin and one oar. The scene draws the oar two times |
| `rowplay-athlete.glb` | 48,632 | The athlete: one skinned mesh |
| `ski-pole.glb` | 1,964 | One SkiErg pole (shaft, grip and basket) and one ski (base, painted top deck, binding plate, toe and heel) |
| `bike.blend` | — | The source of the bicycle |
| `bike.glb` | 10,452 | The BikeErg track bicycle: the frame, two wheels, the crankset, two pedals and ten marker nodes |
| `buoy.glb` | 224 | One course buoy, drawn as 256 instances |
| `rowing-environment.glb` | 24,669 | The land and six vegetation variants (nine meshes) |
| `ski-environment.glb` | 28,798 | The SkiErg terrain and snowdrifts, one mesh of each for each tier, and three conifer variants (eleven meshes) |
| `rowing-dressing.glb` | 16,254 | 14 structures and six furniture variants (20 meshes) |
| `ski-dressing.glb` | 628 | Five SkiErg structures and one floodlight variant (six meshes) |
| `bike-dressing.glb` | 1,162 | Five BikeErg structures (five meshes) |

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
| `terrain` | 13,350 |
| `far-bank` | 6,480 |
| `woodland` | 2,436 |
| `tree-broadleaf-a` | 559 |
| `tree-broadleaf-b` | 599 |
| `tree-conifer` | 408 |
| `tree-poplar` | 379 |
| `shrub` | 300 |
| `reeds` | 158 |

The scene draws each land part as one model and each variant as one
instanced model. The environment casts no shadow.

| | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Vegetation instances | 89 | 179 | 273 | 368 |
| Vegetation triangles drawn | 29,419 | 58,144 | 87,134 | 116,390 |
| Tree-line cards | 438 | 654 | 887 | 887 |

The tree line on the far bank is a ring of flat cards, 240 m to 300 m from
the centre of the basin. Each card is two triangles and faces the centre.
The three card images are `impostor-tree-broadleaf-a.png` (213 x 164 px),
`impostor-tree-broadleaf-b.png` (220 x 214 px) and
`impostor-tree-conifer.png` (92 x 236 px), at 16 px for each metre.
`impostor-cards.glb` has one rectangle for each image, with the size of
the image in metres. Thus each card has one scale for its three axes.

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

### Course dressing

The structures are in the scene at all tiers:

- The finish tower
- The start jetty
- The launch pontoon and the coaching pontoon
- The course bridge
- The clubhouse, the boathouse and the regatta office
- The wetland boardwalk and the wetland hide
- Three distance boards (250 m, 500 m and 750 m), with numerals in
  geometry
- The island

The largest structure has 2,274 triangles. All structures together have
15,186 triangles. The six material classes are `paint`, `timber`, `metal`,
`glass`, `float` and `ground`. The structures cast and receive shadows at
High and Ultra, as the extras of the GLB record for each structure. The
furniture has no shadows.

| Furniture variant | Triangles | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bollard` | 88 | 0 | 4 | 6 | 8 |
| `bench` | 108 | 0 | 0 | 3 | 6 |
| `life-ring` | 168 | 0 | 1 | 3 | 4 |
| `flagpole` | 120 | 0 | 2 | 2 | 2 |
| `trestle-hull` | 440 | 0 | 1 | 2 | 2 |
| `finish-buoy` | 144 | 2 | 2 | 2 | 2 |
| Triangles drawn | | 288 | 1,488 | 2,764 | 3,432 |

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

### BikeErg dressing

`bike-dressing.glb` has the contract of the rowing dressing, with no
furniture, and replaces the structures of the vendored BikeErg venue. The
structures are in the scene at all tiers:

| Structure | Triangles | Kind | Shadow |
| --- | ---: | --- | --- |
| `stands-east`, `stands-west`: five stepped tiers with risers and a back wall, at the venue's tier radii and heights | 240, 174 | land | Casts and receives |
| `finish-gantry`: over the finish line, its legs off the track, its deck 3.9 m above it | 104 | span | Casts and receives |
| `scoreboard`: on the top tier of the east stand, facing the centre, with no text | 56 | land | Casts and receives |
| `roof-trusses`: seven Warren trusses under the roof shell | 588 | roof | None |

The material classes are `paint`, `metal`, `glass` and `lamp`. The venue
showed two to five stand tiers and two to seven trusses by tier. The pack
draws all of them at every tier.

### Textures

| File | Contents |
| --- | --- |
| `water-normal.png` | A periodic normal map, 512 px square, for an 8 m tile. It has 360 wave components from 6 cm to 2.8 m and an RMS slope of 0.11 |
| The three `impostor-tree-*.png` files | The tree-line cards (above), 8-bit RGBA |
| The three `impostor-ski-*.png` files | The SkiErg ridge cards (above), 8-bit RGBA |
| `impostor-cards.glb` | The rectangles of the tree-line cards, one for each image (6 triangles) |
| `impostor-ski-cards.glb` | The rectangles of the SkiErg ridge cards, one for each image (6 triangles) |

Qt draws the rowing sky from `qml/RowPlay/Replay/rowing-sky.frag` and the
SkiErg sky from `qml/RowPlay/Replay/ski-sky.frag`. A `ReflectionProbe`
renders the light of the BikeErg hall from the hall at run time. They have
no file.

### Sources and instance tables

| File | Contents |
| --- | --- |
| `rowing-environment.blend` | The source of the rowing environment and of the tree-line cards |
| `ski-environment.blend` | The source of the SkiErg environment and of the ridge cards |
| `rowing-dressing.blend` | The source of the course dressing |
| `ski-dressing.blend` | The source of the SkiErg dressing |
| `bike-dressing.blend` | The source of the BikeErg dressing |
| `rowplay-athlete.blend` | The source of the athlete: geometry, UVs, materials, rig and weights |
| `sources/rowplay-human-base-male-v1.4.1.blend` | The CC0 base of the athlete, kept as approved (ADR 0021) |
| `instances/course.xml` | 256 buoys |
| `instances/vegetation-*.xml` | Six tables, one for each vegetation variant |
| `instances/impostor-*.xml` | Six tables, one for each card image |
| `instances/ski-forest-*.xml` | Three tables, one for each conifer variant |
| `instances/dressing-*.xml` | Six tables, one for each furniture variant |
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
| Buoy | 5,000 triangles | No |
| Largest texture dimension (`textureMax`) | 1,024 px | No |
| Shell and two oars, as drawn | 60,000 triangles | Yes |
| One SkiErg pole | 2,000 triangles | Yes |
| Bicycle | 16,000 triangles | Yes |
| Terrain | 16,000 triangles | Yes |
| Far bank | 8,000 triangles | Yes |
| Woodland | 6,000 triangles | Yes |
| Each vegetation variant | 800 triangles | Yes |
| Vegetation instances, Low / Medium / High / Ultra | 100 / 200 / 300 / 400 | Yes |
| Vegetation triangles drawn, Low / Medium / High / Ultra | 60,000 / 90,000 / 120,000 / 150,000 | Yes |
| Tree-line cards, Low / Medium / High / Ultra | 500 / 750 / 1,000 / 1,000 | Yes |
| Tree-line card images, all three | 131,072 texels | Yes |
| Tree-line card images, their rectangles and their tables | 262,144 bytes | Yes |
| Each structure | 5,000 triangles | Yes |
| All structures together | 30,000 triangles | Yes |
| Each furniture variant | 600 triangles | Yes |
| Furniture instances, Low / Medium / High / Ultra | 10 / 40 / 80 / 120 | Yes |
| Furniture triangles drawn, Low / Medium / High / Ultra | 4,000 / 10,000 / 20,000 / 30,000 | Yes |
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
| Each BikeErg structure, and all together | 800 and 2,000 triangles | Yes |

The files of `authored/` use approximately 76 % of the 20 MiB budget. Before you add
a modelled asset, get a decision on the budget.

ADR 0021 gives the triangle budget of the athlete. `export_athlete.py` and
`athlete::TRIANGLE_CEILING` in `rowplay-viewmodel` hold the ceiling. The
numbers for each region are a guide, not limits.

The same test file also holds these facts:

- The course has 256 buoys at a height of 0, on rings of radius 23.1 m and
  33.3 m.
- A vegetation instance is 38.2 m or more from the centre (reeds: 35.0 m),
  or on the island in 12.4 m. Its scale is 0.3 to 2.0.
- No furniture instance is in the lane band, 22.8 m to 33.6 m. Its scale is
  0.5 to 2.0. A finish buoy floats at a height of 0.
- Each card is on the ring, faces the centre in 0.02 degrees and has one
  scale on its three axes.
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
- The land is below the water surface in 36.2 m of the centre.
- The SkiErg terrain and snowdrifts are below the snow of the course inside
  its snow edge, and 0.5 m or more from each gate. The exporter gets the
  course from `piste::environment_contract`.
- No solid object is in the lane band below the bridge. The exporter of the
  dressing refuses a structure that does not stand on the terrain or float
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
- No face of a BikeErg structure is on the track or 0.3 m from its edges
  below 3.5 m (the same face test), and a span or a roof structure has a
  connected part that reaches beyond both edges, with their margins. Each
  BikeErg structure stands on the floor or a stand, but the roof trusses,
  which end within 0.6 m below the roof shell (13.7 m).
- No plant is in the footprint of a structure, but the lawn of the island
  can have plants.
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
