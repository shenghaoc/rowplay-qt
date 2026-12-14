# Asset provenance

This document records the source and the licence of each visual asset of
rowplay-qt. `crates/rowplay-app/tests/asset_hashes.rs` reads the rows of the
authored assets and pins the bytes of each asset file.

[ADR 0002](docs/decisions/0002-gpl-3-licence-and-asset-provenance.md) sets
the licence rule and the source prohibitions.
[ADR 0028](docs/decisions/0028-cc0-assets-from-poly-haven-and-ambientcg.md)
permits CC0 assets from Poly Haven and ambientCG.
[ADR 0021](docs/decisions/0021-reviewed-cc0-athlete-source.md) gives the
one human source. ADR 0003, ADR 0004 and ADR 0016 give the formats and the
lighting sources.

## Licences

| What | Licence |
| --- | --- |
| Application source: Rust, QML, build scripts and `tools/`, including the Blender generation, export and validation tooling | GPL-3.0-or-later (`LICENSE`) |
| Original common RowPlay-family assets authored here | MIT (`LICENSES/MIT-rowplay.txt`) |
| The athlete (ADR 0021) | CC0 anatomical base + MIT RowPlay modifications (`MIT AND CC0-1.0`); file-level rows below |
| Assets vendored from rowplay: the V3 rig pack, the baked venues, the icon | MIT (rowplay) |
| Third-party inputs: the athlete's Human Base Meshes base mesh, the Poly Haven material maps, the material maps of `assets/replay/materials/` | CC0-1.0 (`LICENSES/CC0-1.0.txt`) |

ADR 0002 gives the conditions for the MIT licence of a common asset.

## Authored assets

The files in `assets/replay/authored/` are original work, **MIT**, copyright
(c) 2026 shenghaoc (`LICENSES/MIT-rowplay.txt`). The three athlete files are
the exception of ADR 0021, `MIT AND CC0-1.0`. No external image, logo,
branded equipment design or HDRI is an input.

The scripts in `tools/blender/` make the files
([`tools/blender/README.md`](tools/blender/README.md)).

| Asset | Licence | Kind | Made from | Tooling |
| --- | --- | --- | --- | --- |
| `assets/replay/authored/water-normal.png` | MIT | texture | seeded periodic wind-sea spectrum, 360 wave vectors on an 8 m tile | `water.py`, `build_all.py` |
| `assets/replay/authored/buoy.glb` | MIT | mesh | generated in Blender | `build_all.py`, `common.py`, `canonical.py` |
| `assets/replay/authored/instances/course.xml` | MIT | instance table | generated: two buoy rings just outside the web's two lanes (inputs below), in Qt's instance-table XML | `build_all.py`, `common.py` |
| `assets/replay/authored/rowing-shell.glb` | MIT | mesh | generated in Blender to the V3 pack's rowing contract, fitted to the athlete (inputs below) | `shell.py`, `build_all.py`, `common.py`, `canonical.py` |
| `assets/replay/authored/ski-equipment.blend` | MIT | modelled source | authored in Blender 5: the SkiErg pole with its grip, strap and basket, and the classic ski with its binding (inputs below) | none: it is the source |
| `assets/replay/authored/ski-pole.glb` | MIT | mesh (derived) | exported from `ski-equipment.blend`: the three leaves of the pole (the strap is a part of the grip) and the ski with its binding (inputs below) | `ski_pole.py`, `shell.py`, `build_all.py`, `canonical.py` |
| `assets/replay/authored/bike.blend` | MIT | modelled source | authored in Blender 5: the track bicycle of the BikeErg, with its marker nodes (inputs below) | none: it is the source |
| `assets/replay/authored/bike.glb` | MIT | mesh (derived) | exported from `bike.blend`: the frame, the two wheels, the crankset, the two pedals and the marker nodes (inputs below) | `bike.py`, `build_all.py`, `canonical.py` |
| `assets/replay/authored/rowing-environment.blend` | MIT | modelled source | authored in Blender 5: terrain, far bank, woodland masses, six vegetation variants and their placements by tier (inputs below) | none: it is the source |
| `assets/replay/authored/rowing-environment.glb` | MIT | mesh (derived) | exported from `rowing-environment.blend`: terrain, far bank, woodland and the six variants, vertex colours, no materials | `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/ski-environment.blend` | MIT AND CC0-1.0 | modelled source | authored in Blender 5: the SkiErg terrain and snowdrifts, one mesh of each for each tier, three conifer variants, their placements by tier, and the bough image with the boughs that it is rendered from (inputs below) | none: it is the source |
| `assets/replay/authored/ski-bough.png` | MIT AND CC0-1.0 | texture (derived) | the packed image `ski-bough` of `ski-environment.blend`: two boughs, the same two boughs with snow, and a strip of bark, with coverage as alpha; rendered in Blender from twig planes with the Poly Haven `fir_tree_01` twig and bark maps and from our snow meshes | `export_ski_environment.py`, `build_all.py` |
| `assets/replay/authored/ski-environment.glb` | MIT | mesh (derived) | exported from `ski-environment.blend`: the eight terrain and snowdrift meshes and the three conifer variants, vertex colours, one UV set on the conifers, no materials | `export_ski_environment.py`, `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/instances/ski-forest-fir.xml` | MIT | instance table (derived) | exported from `ski-environment.blend`: the 46 `fir` placements by tier, in Qt's instance-table XML | `export_ski_environment.py`, `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/ski-forest-spruce.xml` | MIT | instance table (derived) | exported from `ski-environment.blend`: the 121 `spruce` placements by tier, in Qt's instance-table XML | `export_ski_environment.py`, `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/ski-forest-young-spruce.xml` | MIT | instance table (derived) | exported from `ski-environment.blend`: the 133 `young-spruce` placements by tier, in Qt's instance-table XML | `export_ski_environment.py`, `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/impostor-ski-cards.glb` | MIT | mesh (generated) | one rectangle for each card of the SkiErg ridges, with the size of its image in metres and one UV set; no materials | `impostors.py`, `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/impostor-ski-fir.png` | MIT AND CC0-1.0 | texture (derived) | the `fir` variant of `ski-environment.blend` seen from the side: the texels of its bough image and its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer | `impostors.py`, `build_all.py` |
| `assets/replay/authored/impostor-ski-spruce.png` | MIT AND CC0-1.0 | texture (derived) | the `spruce` variant of `ski-environment.blend` seen from the side: the texels of its bough image and its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer | `impostors.py`, `build_all.py` |
| `assets/replay/authored/impostor-ski-young-spruce.png` | MIT AND CC0-1.0 | texture (derived) | the `young-spruce` variant of `ski-environment.blend` seen from the side: the texels of its bough image and its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer | `impostors.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-ski-fir.xml` | MIT | instance table (generated) | a seeded scatter of the 89 `fir` cards over the slopes of the terrain of `ski-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `export_ski_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-ski-spruce.xml` | MIT | instance table (generated) | a seeded scatter of the 192 `spruce` cards over the slopes of the terrain of `ski-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `export_ski_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-ski-young-spruce.xml` | MIT | instance table (generated) | a seeded scatter of the 79 `young-spruce` cards over the slopes of the terrain of `ski-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `export_ski_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/ski-dressing.blend` | MIT | modelled source | authored in Blender 5: the SkiErg timing arch, timing lodge, wax hut, rescue shelter and spectator terrace, one floodlight variant and its eight placements by tier (inputs below); boxes and gable prisms in point colours | none: it is the source |
| `assets/replay/authored/ski-dressing.glb` | MIT | mesh (derived) | exported from `ski-dressing.blend`: five structures and one variant, one mesh each with its primitives split by material class, vertex colours, no materials; glTF extras as in `rowing-dressing.glb` | `export_ski_dressing.py`, `export_dressing.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/instances/ski-dressing-floodlight.xml` | MIT | instance table (derived) | exported from `ski-dressing.blend`: the 8 `floodlight` placements by tier, in Qt's instance-table XML | `export_ski_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/bike-dressing.blend` | MIT | modelled source | authored in Blender 5: the BikeErg east and west stands (five stepped tiers each), the finish gantry, the scoreboard and seven roof trusses (inputs below); boxes and stepped ring sectors in point colours | none: it is the source |
| `assets/replay/authored/bike-dressing.glb` | MIT | mesh (derived) | exported from `bike-dressing.blend`: five structures, one mesh each with its primitives split by material class, vertex colours, no materials; glTF extras as in `rowing-dressing.glb` | `export_bike_dressing.py`, `export_dressing.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-reeds.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 126 `reeds` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-shrub.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 137 `shrub` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-broadleaf-a.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 34 `tree-broadleaf-a` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-broadleaf-b.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 40 `tree-broadleaf-b` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-conifer.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 23 `tree-conifer` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-poplar.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 8 `tree-poplar` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/impostor-cards.glb` | MIT | mesh (generated) | one rectangle for each card of the tree line of the far bank, with the size of its image in metres and one UV set; no materials | `impostors.py`, `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/impostor-tree-broadleaf-a.png` | MIT | texture (derived) | the `tree-broadleaf-a` variant of `rowing-environment.blend` seen from the side: its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer and no photo input | `impostors.py`, `build_all.py` |
| `assets/replay/authored/impostor-tree-broadleaf-b.png` | MIT | texture (derived) | the `tree-broadleaf-b` variant of `rowing-environment.blend` seen from the side: its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer and no photo input | `impostors.py`, `build_all.py` |
| `assets/replay/authored/impostor-tree-conifer.png` | MIT | texture (derived) | the `tree-conifer` variant of `rowing-environment.blend` seen from the side: its vertex colours, shaded by how far each surface faces the sky, with its coverage as alpha; rasterised by the script, no renderer and no photo input | `impostors.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-tree-broadleaf-a.xml` | MIT | instance table (generated) | a seeded scatter of the 366 `tree-broadleaf-a` cards over the far bank's ridge of `rowing-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-tree-broadleaf-b.xml` | MIT | instance table (generated) | a seeded scatter of the 344 `tree-broadleaf-b` cards over the far bank's ridge of `rowing-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/impostor-tree-conifer.xml` | MIT | instance table (generated) | a seeded scatter of the 177 `tree-conifer` cards over the far bank's ridge of `rowing-environment.blend`, by tier, in Qt's instance-table XML | `impostors.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/rowing-dressing.blend` | MIT | modelled source | authored in Blender 5: the finish tower, the start jetty, the launch and coaching pontoons and the coaching launch, the course bridge, the clubhouse, boathouse and regatta office, the wetland boardwalk and hide, three distance boards, the island, six furniture variants and their placements by tier (inputs below). The campus buildings, the tower's cabin, the hide and the pontoons are modelled in parts at the camera's scale, in point colours with baked ambient occlusion | none: it is the source |
| `assets/replay/authored/rowing-dressing.glb` | MIT | mesh (derived) | exported from `rowing-dressing.blend`: fourteen structures and six variants, one mesh each with its primitives split by material class, vertex colours, no materials; glTF extras give each mesh's classes and each node's kind and, for a structure, its shadow roles and footprint | `export_dressing.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-bench.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 6 `bench` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-bollard.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 8 `bollard` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-finish-buoy.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 2 `finish-buoy` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-flagpole.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 2 `flagpole` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-life-ring.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 4 `life-ring` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/dressing-trestle-hull.xml` | MIT | instance table (derived) | exported from `rowing-dressing.blend`: the 2 `trestle-hull` placements by tier, in Qt's instance-table XML | `export_dressing.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/sources/rowplay-human-base-male-v1.4.1.blend` | CC0-1.0 | approved anatomical source snapshot | exact 2,246,454-byte male extraction from the pinned web reference; Dan Ulrich / Blender Studio, Human Base Meshes v1.4.1; hash and upstream below | none; immutable source copy |
| `assets/replay/authored/rowplay-athlete.blend` | MIT AND CC0-1.0 | modelled source | CC0 base above; MIT RowPlay uniform scale, topology edits, generic kit/hair/footwear, anatomical rig, helpers, weights, corrective shapes, UV/material regions and original iris albedo | none for the model: a saved modelling source, no regeneration script; `athlete_correctives.py` derives its eight shape keys from its weights |
| `assets/replay/authored/rowplay-athlete.glb` | MIT AND CC0-1.0 | runtime athlete (derived) | the reviewed `.blend` in its rest pose: one skinned mesh of eight authored material primitives and its 53-joint skin; eight position-only corrective shapes on every primitive, with their names and keys as the mesh's `extras`; four glTF animations, the SkiErg's reference strokes at 5.7, 6.5, 8.0 and 9.4 m a stroke (`SkiErgStroke 5.7 m` …), each with its distance and the pole's pivot in each hand as `extras`; as the glTF `extras` of each hand and foot joint, the hand frames, fingertip lengths and sole contacts measured on the source's bones and each digit's flesh at its intermediate and distal joints and its pad measured on the source's mesh; its vertex colours are the source's albedo with the baked look multiplied in (shading, skin tone, brows, hairline, lips, irises) | `export_athlete.py`, `athlete_look.py`, `skierg_stroke.py`, `canonical.py` |
| `assets/replay/authored/MANIFEST.json` | MIT | pack manifest | byte sizes and SHA-256 of the files above | `build_all.py` |

`MANIFEST.json` records the full output inventory, the byte sizes, the
SHA-256 pins, the Blender version and the seed. The asset tests compare the
pins with the files and refuse a file that has no row. The files stay in
plain Git (ADR 0011).

ADR 0016 gives each file one source, procedural or modelled
([`tools/blender/README.md`](tools/blender/README.md)). The `environment`,
`dressing`, `impostors`, `skiEnvironment`, `skiImpostors`, `skiDressing` and
`bikeDressing`
sections of the manifest record the SHA-256 of the modelled source of each
export.

Notes on the files:

- **`water-normal.png`.** Seeded periodic wave derivatives from a wind-sea
  spectrum: 360 integer wave vectors on a tile of 8 m, wavelengths from 6 cm
  to 2.8 m. No photo is an input. The `water` section of the manifest
  records the spectrum.
- **`impostor-*.png`, `impostor-cards.glb` and `instances/impostor-*.xml`.**
  The tree line of the far bank. `impostors.py` reads
  `rowing-environment.blend` and draws three of its tree variants from the
  side at 16 texels for each metre. The GLB has one rectangle of the size
  of each image. A fixed seed puts 887 cards on the ridge, 240 m to 300 m
  from the centre of the basin. No data comes from a different file.
- **`impostor-ski-*.png`, `impostor-ski-cards.glb` and
  `instances/impostor-ski-*.xml`.** The SkiErg ridges. `impostors.py` reads
  `ski-environment.blend` and draws its three conifer variants from the
  side at 16 texels for each metre. The GLB has one rectangle of the size
  of each image. A fixed seed puts 360 cards on the terrain, 120 m to 260 m
  from the centre, at sites where the foot of the card is at or below the
  ground of each tier that shows it, by at most 0.8 m. The height of the
  ground comes from the terrain triangles of `ski-environment.glb`. No data comes from a different file.
- **`buoy.glb`.** An original generic buoy of 224 triangles, in metres.
- **`instances/course.xml`.** 256 fixed placements in two rings of 128, at
  the two sides of the two lanes of the web.
- **`rowing-shell.glb`.** The single scull and its two oars. The design is
  generic and original. No brand shape, logo or reference image is an input.
  The committed file comes from Blender 5.3.0 on macOS. A build on a
  different platform has different last bytes in some floats.
- **`ski-equipment.blend` and `ski-pole.glb`.** The SkiErg pole and ski.
  The design is generic and original: a tapered shaft, a cork grip that is
  thick at the index finger and thin at the little finger, a strap loop, a
  half basket, and a classic ski with a plate binding. No brand shape, logo
  or reference image is an input, and the file contains no image.
  `tools/blender/ski-equipment.md` gives the steps.
- **`bike.blend` and `bike.glb`.** The BikeErg bicycle. The design is a
  generic track bicycle and is original: one fixed gear, a track handlebar
  with drops, no brake and no derailleur. No brand shape, logo or reference
  image is an input, and the file contains no image.
  `tools/blender/bike.md` gives the steps.
- **`rowing-environment.blend`.** The terrain from the near bank to the rim,
  the far bank, the woodland masses, six generic vegetation variants and
  368 placements in four tier collections. The variants are two broadleaves,
  a conifer, a poplar, a shrub and a reed clump. No part is imported, scanned
  or downloaded, and the file contains no image.
- **`rowing-environment.glb` and `instances/vegetation-*.xml`.**
  `export_environment.py` examines the budgets, the waterline, the dressing
  footprints, the tiers and the faces of the terrain before it writes the
  files.
- **`ski-environment.blend`.** The terrain: a ring from 90 m to 640 m from
  the centre, with eight foothills and ten summits put by hand, and the
  snowdrifts along the outside of the course. Each tier has its own two
  meshes. Three conifer variants (a spruce, a fir and a young spruce: a
  trunk and bough cards) and 300 placements in 28 groves, in four tier
  collections. The bough image is rendered in the file from the twig and
  bark maps of the Poly Haven model `fir_tree_01` (CC0-1.0, the table of
  sources below), which the file refers to in `.cache/cc0/` and does not
  contain. No mesh is imported, scanned or downloaded.
  `tools/blender/ski-environment.md` gives the steps.
- **`ski-environment.glb` and `instances/ski-forest-*.xml`.**
  `export_ski_environment.py` examines the budgets, the open edges, the
  course, the gates and the faces of each mesh before it writes the GLB.
  Each face points up. Then it examines the ground of each tier under each
  tree, on the terrain triangles of the GLB, and the structures of the
  venue before it writes the tables.
- **`rowing-dressing.blend`.** 14 structures in their positions on the loop,
  six furniture variants at the origin and 24 placements in four tier
  collections. Each design is generic and original. No real venue,
  manufacturer shape, logo, sponsor board or reference image is an input,
  and the file contains no image.
- **`rowing-dressing.glb` and `instances/dressing-*.xml`.**
  `export_dressing.py` examines the budgets, the lane band, the terrain
  contact of each structure, the plants and the tiers before it writes the
  files.
- **`ski-dressing.blend`.** Five structures where the SkiErg venue had
  them, one floodlight variant at the origin and eight placements in four
  tier collections. Each design is generic and original. No real venue,
  manufacturer, timing company, logo, sponsor board, emblem or reference
  image is an input, and the file contains no image.
- **`ski-dressing.glb` and `instances/ski-dressing-floodlight.xml`.**
  `export_ski_dressing.py` examines the budgets, the faces in the course,
  the reach of the spans, the ground of every tier under each structure and
  floodlight, and the tiers before it writes the files.
- **`bike-dressing.blend`.** Five structures where the BikeErg venue had
  them, and no furniture. Each design is generic and original. No real
  velodrome, manufacturer, timing company, logo, sponsor board or reference
  image is an input, the scoreboard shows no text, and the file contains no
  image.
- **`bike-dressing.glb`.** `export_bike_dressing.py` examines the budgets,
  the faces on the track, the reach of the span and the roof trusses, the floor and the stands under each structure,
  and the roof trusses against the roof shell before it writes the file.
- **Vendored packs.** The V3 rig pack stays vendored. The scene draws
  `rowing-shell.glb` and not the rowing templates and the blade leaf of the
  pack. The scene draws `ski-pole.glb` and not the three pole leaves and the
  ski template of the pack. The scene draws `bike.glb` and not the three bike templates of the
  pack, and `bike.glb` has no name of the pack.

### Inputs from other sources

The table lists each item in the pack that comes from a different source.
All other content is original work. Each input keeps its own licence. No
input restricts the MIT licence of the environment and equipment files. The
three athlete files contain the CC0 anatomical base, thus they are
`MIT AND CC0-1.0`. CC0 puts no condition on that combination.

- **rowplay** is the MIT project of the owner. Its notice is
  `LICENSES/MIT-rowplay.txt`, with the same text and copyright holder as
  this pack. Thus the MIT notice of the pack also gives the attribution to
  rowplay.
- **CC0** does not make attribution necessary. The record of the base mesh
  here is for provenance.
- **rowplay-studio** has grip contracts with the same numbers, but the shell
  takes the numbers from the web.

| Asset | Input | Source | Licence |
| --- | --- | --- | --- |
| `rowplay-athlete.blend`, `rowplay-athlete.glb` | The anatomical base mesh: the male figure of Human Base Meshes v1.4.1 (Dan Ulrich / Blender Studio), scaled uniformly by 1.1064884850315604 and then modelled on | `authored/sources/rowplay-human-base-male-v1.4.1.blend`, SHA-256 `1defdfb22b53ce3bd779acfa96278ccfdff17f0e1178fa94967d600a9e27c457`; the exact bytes of rowplay `static/replay-assets/source/rowplay-human-base-male-v1.4.1.blend` @ `173c6fa`; upstream bundle and licence check under "Athlete source" | CC0-1.0 (`LICENSES/CC0-1.0.txt`): no attribution required; the credit is kept for provenance |
| `rowplay-athlete.blend`, `rowplay-athlete.glb` | The parent hierarchy of the 19 semantic bones and 32 helpers, and the body-part words of their names. No bone position, helper geometry, weight, motion or mesh of the web's athlete is taken. | rowplay's hero athlete contract, `static/replay-assets/rowplay-athlete-v4.contract.json` @ `011e8303b66b`, SHA-256 `62dd814ba6113ca57419aac42905233f8e07589846be5c3a25bbadcf55d63dd3` | MIT (rowplay) |
| `rowplay-athlete.blend`, `rowplay-athlete.glb` | The eight material role names | rowplay's athlete role vocabulary, as ported in `crates/rowplay-viewmodel/src/replay/materials.rs` | MIT (rowplay) |
| `rowplay-athlete.blend`, `rowplay-athlete.glb` | The build that the vertex moves of the soft tissue aim at: the stature, mass and the chest, waist, gluteal, upper-arm, forearm, thigh and calf girths of open-class male Olympic rowers, scaled to the stature of the athlete (187.6 / 193.3). Only the values are used. No vertex position is calculated from them | Kerr, Ross, Norton, Hume, Kagawa and Ackland 2007, "Olympic lightweight and open-class rowers possess distinctive physical and proportionality characteristics", *Journal of Sports Sciences* 25(1):43–53, doi:10.1080/02640410600812179 (Tables 1–3) | Published measurements, cited: values only, no text, table or figure is copied |
| `rowplay-athlete.glb` | The light scheme's skin, hair and eye colours, which the baked look's brow, hairline and iris ratios are taken against | `qml/RowPlay/Theme.qml` (`replaySkin`, `replayHair`, `replayEye`), this repository's own; recorded in MANIFEST.json's `athlete.look` | GPL-3.0-or-later source values; three colours, no expression is copied |
| `rowplay-athlete.glb` | The SkiErg reference strokes' keys: the published joint angles of double poling (elbow, hip, knee, ankle, thorax), the pole's angle to the ground at the plant and at pole-off, and the tip's distance from the toe at both, as means and standard deviations; the least elbow flexion out of contact, 20° ([H]'s elbow at pole-off, 160 ± 10° included), which Concept2's SkiErg technique page agrees with (the arms do not fully extend); the 2:1 scapulohumeral rhythm the clavicle follows; and the head's counter-tilt against the thorax's inclination, `HEAD_COUNTER_TILT = 0.38` | Stöggl and Holmberg 2016, Holmberg et al. 2005, Zhu et al. 2024 and Concept2's [SkiErg technique](https://www.concept2.com/training/skierg-technique) page, cited in full in `docs/athlete-motion.md`; typed into `tools/blender/skierg_stroke.py`; the rhythm from Inman, Saunders and Abbott 1944, cited in the same document; the counter-tilt is rowplay's `SKI_HEAD_GAZE_COUNTER_TILT` (`src/lib/replay/renderer3dSkiAvatar.ts` @ `173c6fa`) | Published measurements, cited: values only, no text, table or figure is copied. The counter-tilt: MIT (rowplay) |
| `rowplay-athlete.glb` | The SkiErg pole's length in the reference strokes, which places the grip: 83 % of the athlete's stature, from the tip to the strap's highest attachment | FIS, *International Ski Competition Rules, Book II: Cross-Country*, article 343.8.1, October 2026 edition; typed into `crates/rowplay-core/src/replay/ski_equipment.rs` (`POLE_STATURE_SHARE`) and, as the resulting length, into `tools/blender/skierg_stroke.py` (`POLE`) | A rule's number only: no rulebook text, table or figure is copied |
| `instances/course.xml` | The lane radii the buoy rings sit just outside of: 30 m (live) and 26 m (comparison) | rowplay `src/lib/replay/renderer3d.ts` (`loopRadius`, `ghostRadius`) @ `173c6fa` | MIT (rowplay) |
| `rowing-shell.glb` | Node names, material roles and composite rules; the 7.8 m length; where the grip sits on the oar | the vendored V3 rig pack `assets/replay/rowplay-rigs-v3.glb` (rowplay `static/replay-assets/rowplay-rigs-v3.glb`, see "Vendored assets") and its anchor table in rowplay `static/replay-assets/README.md` @ `173c6fa` | MIT (rowplay) |
| `rowing-shell.glb` | The scull grip (radius 0.023 m, length 0.32 m, palm anchor 0.04 m from the end) and the oarlock's fore-aft station (z 0.28) | rowplay `src/lib/replay/rowRig.ts` (`ROWER_SCULL_GRIP`, `ROWER_OARLOCK`) @ `173c6fa` | MIT (rowplay) |
| `rowing-shell.glb` | The grip's drop below the pin line (−0.04 m) and the blade leaf's height below it (−0.06 m) | rowplay `src/lib/replay/renderer3dRowAvatar.ts` @ `173c6fa` | MIT (rowplay) |
| `rowing-shell.glb` | The rig's span (1.60 m), gate height (0.17 m), inboard (0.88 m) and oar length (2.89 m), each chosen inside a published range for a man's single scull; only the numbers are taken | British Rowing, "Rigging for success" (standard rigging table), and Concept2, "Sculls: length and rigging" (both linked in `docs/hero-fit.md`) | facts (numerical ranges), no licensed content |
| `rowing-shell.glb` | The cockpit's heights: the seat's crest 0.155 m above the heel cups and the gate 0.17 m above the seat's sitting surface (10 mm under the crest, this project's reading of Basic Rigging's lowest point of the seat), the slide rails 165 mm apart, the footboard at 42° from horizontal and the heel cups at shoes 13 cm apart, centre to centre; each chosen inside a published range for a sculler. The hull's mid-body sections: waterline beam 0.2755 m, greatest breadth 0.346 m, depth 0.2225 m and gunwale breadth 0.4275 m, the middle of Falcon's 7.8 m single-scull moulds, checked against the Maas 27; the bottom's fullness, which Falcon does not publish, is ours (the finest that holds the athlete's feet). The water level: where the hull's volume carries 14 kg of boat (World Rowing's minimum for a single, unverified against the current bye-law) and an 88.8 kg athlete (Busta et al. 2023's heavyweight men scaled to this athlete's stature, an estimate). Only the numbers are taken | the sculling ergonomics table, Angus Rowboats and Rowing Chat's rigging basics (seat above the heels), World Rowing's coaching manual (swivel height), the matched Wikimedia Commons photographs (freeboard), all linked in `docs/hero-fit.md`; Carl Douglas's Lo-Glide rail spacing and World Rowing's *Basic Rigging* (foot stretcher angle 38–42°) and Postiglione and Draper's *Practical boat rigging* (World Rowing, 2020: shoes 13 cm apart in a single), linked in the same document; Falcon Racing America's and Maas Boat's single-scull pages, Rowing Australia's 2025 boat-weights appendix and Busta et al. 2023 (Frontiers in Sports and Active Living), linked in the same document | facts (numerical ranges, measurements), no licensed content |
| `rowing-shell.glb` | The bob (±1.94 cm) and roll (4.5°) that the floor and the fin clear | rowplay `src/lib/replay/renderer3d.ts` (`SPORT_PROFILES`, `placeAvatar`) @ `173c6fa`, as ported to `rowplay_viewmodel::replay::course` | MIT (rowplay) |
| `rowing-shell.glb` | The cockpit fit (the floor and footboard under the soles, the heel cups at the heels, the rails' height and length clear of the calves and under the seat's rollers over its whole travel, the carriage's z offset included), measured on the athlete skinned with the replay's frames by `cargo xtask hero-fit`. Only measurements are taken; no athlete geometry enters the shell. | this repository's athlete, `authored/rowplay-athlete.glb` (ADR 0021; its row above) | MIT AND CC0-1.0 (the athlete's licence; only measurements are taken) |
| `ski-pole.glb` | The node names and the material roles of the three pole leaves and of the ski template | the vendored V3 rig pack `assets/replay/rowplay-rigs-v3.glb` (see "Vendored assets"), which is the role table of the scene | MIT (rowplay) |
| `ski-pole.glb` | The pole: 85 % of the stature of the athlete from the tip to the highest attachment of the strap (an owner decision: the top of the band of 83 % to 85 %); the FIS maximum for a classic race is 83 % between the same two points; the 16 mm shaft at the grip and the 10 mm shaft at the basket | FIS, *Specifications for Competition Equipment*, edition 2025/26, cross-country, B 5.2.2 (<https://assets.fis-ski.com/f/252177/x/378627bb31/merged-specifications-for-cc_jp_nc_competiton-equipment_2025_26-marked-up.pdf>); the shaft diameters from the maker's listing of a racing pole (<https://swixsport.com/eu/triac-5-0-pole--XCT50-00-90000>) | Numbers only: no text, table, figure or shape is copied |
| `ski-pole.glb` | The ski: 2.07 m long, 44 mm wide at the waist and the tail and 41 mm at the shoulder of the tip; the binding plate 296 mm long and 56 mm wide at the toe | the sidecut (41-44-44 mm) and the lengths (1.87 m to 2.07 m) of a racing classic ski in a retailer's listing (<https://www.sport-conrad.com/en/products/fischer-speedmax-3d-plus-902-medium-classic-skis/71404013-187>); the rule of the stature plus 0.20 m to 0.30 m (<https://www.scheels.com/size-chart/cross-country-skis-size-chart.html>); the FIS minimum of the stature less 0.10 m (the FIS document above, B 2.2.1); the binding from a retailer's listing (<https://www.skatepro.com/en-us/751-16103.htm>) | Numbers only: no shape, graphic or logo is copied |
| `ski-pole.glb` | The two tracks 0.22 m apart, which is the distance between the two skis | FIS, *International Ski Competition Rules, Book II: Cross-Country*, article 311 ("Preparation for Classical Technique": 17 cm to 30 cm between the centres) (<https://assets.fis-ski.com/f/252177/6702ae8b12/icr-crosscountry-2024_clean.pdf>) | A number only |
| `bike.glb` | The type of the bicycle: one fixed gear, no freewheel, no brake; the limits on the length (1.85 m), the width (0.50 m), the wheel diameter (0.55 m to 0.70 m) and the handlebar width (0.35 m minimum) | UCI regulations, part 1, articles 1.3.012, 1.3.018 and 1.3.025, in the *Clarification Guide of the UCI Technical Regulation* of 2023-01-01 (<https://pyoraily.fi/wp-content/uploads/Clarification_Guide_of_the_UCI_Technical_Regulation_-_20230101_-_ENG.pdf>) | Numbers and rules only: no text or figure is copied |
| `bike.glb` | The frame: head angle 74.0°, seat angle 74.5°, wheelbase 0.967 m, bottom-bracket drop 60 mm, chainstay 380 mm | the geometry table of a track frame in a maker's listing (<https://dolan-bikes.com/dolan-df4-carbon-track-frameset>) | Numbers only: no shape, graphic or logo is copied |
| `bike.glb` | The handlebar: drop 170 mm, reach 106 mm, 380 mm between the centres of the drops | the dimensions of a steel track handlebar in a retailer's listing (drop 170 mm, reach 108 mm, widths 340 mm to 420 mm) (<https://www.bike-components.de/en/NITTO/B123Steel-25-4-Handlebars-p73382/>) | Numbers only |
| `bike.glb` | The cranks: 165 mm long, with 136.3 mm between their outer faces and a 42.5 mm chainline; each pedal centre 52 mm outside its crank, thus 120.15 mm from the centre plane | the specifications of a track crankset (lengths 165 mm to 175 mm) (<https://bike.shimano.com/en-EU/product/component/duraacetrack-7710/FC-7710.html>); the pedal-axle lengths of two road pedals (<https://road.cc/content/feature/270843-what-q-factor-and-how-does-it-affect-your-cycling>). The 165 mm length is an owner decision in the range of the product | Numbers only |
| `bike.glb` | The fork rake: 32 mm with a head tube of 74°, a trail of approximately 63 mm | the geometries of two track frames with a head tube of 74°, 28 mm to 35 mm of rake (MASH Steel, <https://bikeinsights.com/bikes/5bec6f6357561b00162e1233-mash-steel>; A-Frame Cycles Track, <https://bikeinsights.com/bikes/65d3d10419859d001bb0dd53-a-frame-cycles-track>) | Numbers only |
| `bike.glb` | The saddle height, the handlebar height and the stem length (the fit): the values at which the athlete has a knee flexion of 27° at the bottom of the stroke, a torso at 22° or more above the horizontal and each joint in its normal range | this repository's athlete, `authored/rowplay-athlete.glb`, posed by `rowplay_viewmodel::replay::body` (`cargo test -p rowplay-viewmodel --test athlete_checks -- --ignored print_the_measurements`) | MIT AND CC0-1.0 (the athlete's licence; only measurements are taken) |
| `rowing-environment.blend` and its exports | Constraints: the footprints and base heights of the web rower venue's structures (finish tower, launch dock, pavilion, boathouse, timing tower, course bridge leg, wetland boardwalk and hide). The terrain meets them. No venue geometry is copied. | the baked rower venue `rowplay-venue-rower-ultra.glb` that this repository vendored until the authored rowing assets replaced all of it (in git history at `7e60c6c`; rowplay `renderer3dEnvironment.ts` @ `173c6fa`, baked; see "Baked venues") | MIT (rowplay) |
| `rowing-dressing.blend` and its exports | Numbers: where the web venue placed its structures round the loop, kept so that the terrain meets them (the finish tower at 52 degrees on the quay, the launch at 31 degrees, the campus buildings at 17, 32 and 43 degrees, the bridge at 148 degrees, the boardwalk from 304 to 350 degrees and the hide at 335 degrees, the island's 15.5 m radius), and the lane band the structures keep out of (buoy rings at 23.1 and 33.3 m). No venue geometry is copied. | rowplay `src/lib/replay/renderer3dEnvironment.ts` (`addRowerRegattaWorld` and the builders it calls, `ROW_LANDMARKS`) and `renderer3d.ts` @ `173c6fa` | MIT (rowplay) |
| `rowing-dressing.blend` and its exports | Visual reference only: the typology, proportions and construction of generic regatta-course furniture (judges' towers, aligning and launch pontoons, distance boards, footbridges) and of generic club buildings (boathouses, clubhouses, bird hides) as commonly built; no photograph, drawing or measurement of any particular venue was used or copied, and nothing was traced. | general knowledge of rowing courses | none incorporated |
| `ski-environment.blend` and its exports | Numbers: the sectors of the lap where the web venue has its hills (near 38-92 and 213-273 degrees) and its snowbanks (near 41-144 and 195-317 degrees), the radius of the snowbanks (36 m to 37 m) and the limit of the trees (92 m), taken approximately; the snow edge of the course and its gates, which the exporter examines; and the footprints of the venue's structures, which the exporter keeps the trees out of. No venue geometry is copied. | the instance records of the hills, the snowbanks and the trees in the bake of the SkiErg venue (rowplay `renderer3dEnvironment.ts` @ `173c6fa`, baked; see "Baked venues"), which the vendored files do not have, the vendored SkiErg venue files and `rowplay_viewmodel::replay::piste` | MIT (rowplay) |
| `ski-dressing.blend` and its exports | Numbers: where the web venue placed its SkiErg structures and how large they were, kept so that the scene keeps its layout (the timing arch across the course at -8 degrees, the timing lodge, the wax hut and the rescue shelter with their turns, the terrace's three step heights 0.28, 0.66 and 1.04 m and its canopy at 3.55 m, the eight floodlight poles at 53 to 55.5 m, 8 m tall). The arch's legs moved out of the course. No venue geometry is copied. | rowplay `src/lib/replay/renderer3dEnvironment.ts` @ `173c6fa`, read from the baked venue contract and GLB | MIT (rowplay) |
| `bike-dressing.blend` and its exports | Numbers: where the web venue placed its BikeErg structures and how large they were, kept so that the scene keeps its layout (the stands' two sectors at 55-140 and 220-280 degrees, their five tier radii from 44.5 m to 60.2 m and heights 0.42, 0.92, 1.62, 2.46 and 3.35 m; the gantry over the finish line at 2 degrees, its deck at 3.9-4.4 m; the scoreboard at 95.8 degrees and 58 m; the seven roof trusses at z -30 to 30 m, x ±59 m, 11.6-13.3 m, under the roof shell at 13.7 m). The gantry's legs moved off the track, and the scoreboard stands on the top tier. No venue geometry is copied. | rowplay `src/lib/replay/renderer3dEnvironment.ts` @ `173c6fa`, read from the baked venue contract and GLB | MIT (rowplay) |
| `rowing-environment.blend` and its exports | Numbers: the land-use sectors round the basin (campus near 8-56 degrees, open vista near 300-358 degrees, woodland between), taken approximately; and the basin they surround (loop radius 30 m, `outerR` 34 m) | rowplay `src/lib/replay/renderer3dEnvironment.ts` (`ROW_CAMPUS_SECTOR`, `ROW_VISTA_SECTOR`, `ROW_WOODLAND_SECTORS`) and `renderer3d.ts` @ `173c6fa` | MIT (rowplay) |

No mesh, texture, scan, photograph or HDRI from a different source goes
into the environment, the water or the dressing. Their rows above are number
inputs, constraint inputs and one visual-reference note only.

## Athlete source

The approved input is the file in `authored/sources/`. Its bytes are the
bytes of the pinned Git object of rowplay. The extraction records Dan Ulrich
/ Blender Studio as its source.

| Approved input | Source | Version / commit | SHA-256 | Licence / scope |
| --- | --- | --- | --- | --- |
| Reviewed male anatomical source, 2,246,454 bytes | `rowplay:static/replay-assets/source/rowplay-human-base-male-v1.4.1.blend`; [official bundle](https://download.blender.org/demo/asset-bundles/human-base-meshes/human-base-meshes-bundle-v1.4.1.zip) | Human Base Meshes v1.4.1; web `173c6facbcedef419ad39168c5e3e642abb7e57e` | `1defdfb22b53ce3bd779acfa96278ccfdff17f0e1178fa94967d600a9e27c457` | CC0-1.0 (`LICENSES/CC0-1.0.txt`); only this snapshot under ADR 0021 |

- ADR 0021 gives the identity of the input and its scope.
- The official
  [Blender demo listing](https://www.blender.org/download/demo-files/)
  distributes Human Base Meshes v1.4.1 as CC0. The date of this statement
  is 2026-09-27.
- The licence text of the snapshot is CC0 1.0 Universal, in
  `LICENSES/CC0-1.0.txt`. A CC0 dedication is irrevocable. Thus a change to
  the listing cannot remove the dedication from these bytes.
- `assets/replay/authored/MANIFEST.json` pins the byte counts and the
  SHA-256 of the modelled source and of the exported GLB.
- If the modelled source changes, review the change. Then record the new
  SHA-256 in `MANIFEST.json` and in the export command of
  [`tools/blender/README.md`](tools/blender/README.md), and export the
  athlete again.

`docs/athlete.md` describes the RowPlay modifications of the base.

## CC0 material maps

`cargo xtask assets materials` makes the files in `assets/replay/materials/`
from the downloads that `assets/cc0-sources.json` pins (ADR 0028). The
sources are not in the repository. Each map keeps the CC0-1.0 licence of its
source, because the task changes only the encoding and the channel layout.
`crates/rowplay-app/tests/asset_hashes.rs` pins the same sizes and SHA-256
values.

| Source | Site | Asset | Page | Resolution | Download | SHA-256 of the download | Licence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `ambientcg-grass004-1k` | ambientcg.com | Grass004 | <https://ambientcg.com/a/Grass004> | 1K, JPEG | `https://ambientcg.com/get?file=Grass004_1K-JPG.zip` (11003149 B), retrieved 2026-12-14 | `4b63495f459db8481f4d5144e4e9069345c81cf898cc71f2216f5dd3bb344469` | CC0-1.0 |
| `ambientcg-leather037-1k` | ambientcg.com | Leather037 | <https://ambientcg.com/a/Leather037> | 1K, JPEG | `https://ambientcg.com/get?file=Leather037_1K-JPG.zip` (7323418 B), retrieved 2026-12-15 | `7ec86a1e5e4a1a8ddf1db9bf999dd3f495eaa109b72406d7ff2eb65f1b6775fc` | CC0-1.0 |
| `ambientcg-rubber004-1k` | ambientcg.com | Rubber004 | <https://ambientcg.com/a/Rubber004> | 1K, JPEG | `https://ambientcg.com/get?file=Rubber004_1K-JPG.zip` (8419107 B), retrieved 2026-12-15 | `d8933e73c3b983892209bb143ca4bc13a48e4d55720ab12f6e6a303c96c84a31` | CC0-1.0 |
| `ambientcg-snow005-1k` | ambientcg.com | Snow005 | <https://ambientcg.com/a/Snow005> | 1K, JPEG | `https://ambientcg.com/get?file=Snow005_1K-JPG.zip` (7239557 B), retrieved 2026-12-15 | `ebf266890e826d40a14c929a14233327acd8145138232049d9bf2348ff94108a` | CC0-1.0 |
| `ambientcg-snow010a-1k` | ambientcg.com | Snow010A | <https://ambientcg.com/a/Snow010A> | 1K, JPEG | `https://ambientcg.com/get?file=Snow010A_1K-JPG.zip` (6581401 B), retrieved 2026-12-15 | `06852017cc69c885b4ee375f4dc8cf16184456b7f6f02de821fb7d2f3cbe8768` | CC0-1.0 |
| `polyhaven-fir-tree-01-bark-diff-1k` | polyhaven.com | fir_tree_01 | <https://polyhaven.com/a/fir_tree_01> | 1K, PNG | `https://dl.polyhaven.org/file/ph-assets/Models/png/1k/fir_tree_01/fir_tree_01_bark_diff_1k.png` (5652976 B), retrieved 2026-12-16 | `508ca0a40d118beec98e8375b4611e8a16123eec94b5d2b4870617cf4d24e6fa` | CC0-1.0 |
| `polyhaven-fir-tree-01-twig-alpha-1k` | polyhaven.com | fir_tree_01 | <https://polyhaven.com/a/fir_tree_01> | 1K, PNG | `https://dl.polyhaven.org/file/ph-assets/Models/png/1k/fir_tree_01/fir_tree_01_twig_alpha_1k.png` (371026 B), retrieved 2026-12-16 | `3f399629337e7ac3af27a01b08ffb9c0d60224a9dd374a1427761a5c2eea9d6e` | CC0-1.0 |
| `polyhaven-fir-tree-01-twig-diff-1k` | polyhaven.com | fir_tree_01 | <https://polyhaven.com/a/fir_tree_01> | 1K, PNG | `https://dl.polyhaven.org/file/ph-assets/Models/png/1k/fir_tree_01/fir_tree_01_twig_diff_1k.png` (3411459 B), retrieved 2026-12-16 | `76f6d0c0044d76bac08fbbd3d2ac1c9b66bb046de7d0b1a22aa9b319308f3833` | CC0-1.0 |

| Asset | Licence | Source | Changes | SHA-256 |
| --- | --- | --- | --- | --- |
| `assets/replay/materials/grass004/grass004-color-1k.ktx` | CC0-1.0 | `ambientcg-grass004-1k` | the colour map as BC1 with its mip levels, 1,024 px (699172 B) | `e5e4b2dc22631b86d4b52a3ca72d8bb6acfcc80f9710e1626f4f43a285504e46` |
| `assets/replay/materials/grass004/grass004-normal-1k.ktx` | CC0-1.0 | `ambientcg-grass004-1k` | the OpenGL normal map as BC3 (x in alpha, y in green) with its mip levels, 1,024 px (1398236 B) | `6745f9d02cd9fb7ddf2f6ffa79b2d82e6e574cc0d7a2bd503ba5b98d64337c2a` |
| `assets/replay/materials/grass004/grass004-orm-1k.ktx` | CC0-1.0 | `ambientcg-grass004-1k` | the ambient occlusion (red) and the roughness (green) as BC1 with their mip levels, 1,024 px (699172 B) | `9130333b0f32c57739ddbcd9a464a44acc0251bb990fa98f67c652c41b6d8a0d` |
| `assets/replay/materials/leather037/leather037-normal-512.ktx` | CC0-1.0 | `ambientcg-leather037-1k` | the OpenGL normal map as BC3 (x in alpha, y in green) with its mip levels, 512 px, the mip tail of the 1,024 px chain (349656 B) | `fec3a7b64b2b7bd0daf9ae641d23b886df4a98b89f6d67c195fb1d7a96099b06` |
| `assets/replay/materials/leather037/leather037-orm-512.ktx` | CC0-1.0 | `ambientcg-leather037-1k` | the roughness (green) as BC1 with its mip levels. The source has no occlusion map, thus red is 1, 512 px, the mip tail of the 1,024 px chain (174880 B) | `5706d07ae219e789cd64d96f660064495a867ba060e0c942a5d86d5783e603eb` |
| `assets/replay/materials/rubber004/rubber004-normal-512.ktx` | CC0-1.0 | `ambientcg-rubber004-1k` | the OpenGL normal map as BC3 (x in alpha, y in green) with its mip levels, 512 px, the mip tail of the 1,024 px chain (349656 B) | `f83160ee8e66be202ca19ca1eb0d086f9b25d8648fff0d1fe49d66a919b1a408` |
| `assets/replay/materials/rubber004/rubber004-orm-512.ktx` | CC0-1.0 | `ambientcg-rubber004-1k` | the roughness (green) as BC1 with its mip levels. The source has no occlusion map, thus red is 1, 512 px, the mip tail of the 1,024 px chain (174880 B) | `46845c2b6cd9363492da6230f9c74f8f9b8dfab4308aaa7eb24aac131d20fbe9` |
| `assets/replay/materials/snow005/snow005-normal-1k.ktx` | CC0-1.0 | `ambientcg-snow005-1k` | the OpenGL normal map as BC3 (x in alpha, y in green) with its mip levels, 1,024 px (1398236 B) | `884f13ecee29fd97c86540712f1428ed765b0719998a063854e57cecfefc0108` |
| `assets/replay/materials/snow005/snow005-orm-1k.ktx` | CC0-1.0 | `ambientcg-snow005-1k` | the roughness (green) as BC1 with its mip levels. The source has no occlusion map, thus red is 1, 1,024 px (699172 B) | `316539354400291344da14fadba5cb93ca7cb5bd5d55743efca8b6769b0e646b` |
| `assets/replay/materials/snow010a/snow010a-normal-1k.ktx` | CC0-1.0 | `ambientcg-snow010a-1k` | the OpenGL normal map as BC3 (x in alpha, y in green) with its mip levels, 1,024 px (1398236 B) | `b396682e42afd461e791f9392a0b9f07f30e2f62d7ee61d97d0c057d94b5d1e2` |
| `assets/replay/materials/snow010a/snow010a-orm-1k.ktx` | CC0-1.0 | `ambientcg-snow010a-1k` | the ambient occlusion (red) and the roughness (green) as BC1 with their mip levels, 1,024 px (699172 B) | `cd9f2a99c8728f9b7ebe0664ff9d52d173c4a18bf6e217d71ff87920ad9b7d9c` |

## Application icon

The desktop icon is the icon of the web application: `static/icon-512.png`
and `static/favicon.svg` of rowplay at the pinned commit
`173c6facbcedef419ad39168c5e3e642abb7e57e` (MIT). The icon files have their
last change in `53421b575c41a56331192ebfb4485a71baeba494`. The `.icns` and
`.ico` files come from the 512 px PNG. To change the icon, convert the new
PNG with the tools of each platform and pin the files here.
`crates/rowplay-app/tests/asset_hashes.rs` (`ICON_EXPECTED`) pins the four
files and refuses a file in `assets/icon/` that has no pin.

| Asset | Source | SHA-256 | Licence |
| --- | --- | --- | --- |
| `assets/icon/rowplay-icon-512.png` | rowplay `static/icon-512.png` @ `173c6fa` | `d1f7f39db9793d207f776523a3b070179f23c281d17bba8e437be4f7ba9c2f85` | MIT (rowplay) (11671 B) |
| `assets/icon/rowplay-icon.svg` | rowplay `static/favicon.svg` @ `173c6fa` | `e311af0126c298efe7a58a0baab82275fd5a18b36400163ef4b7ab240bd5e1e1` | MIT (rowplay) (235 B) |
| `assets/icon/rowplay-qt.icns` | derived from the PNG above | `4d3fbb81d605bca9c89cb82e78efd70a7143c9f606fefc5064bb0caaa72cfb14` | MIT (rowplay) (27268 B) |
| `assets/icon/rowplay-qt.ico` | derived from the PNG above | `fedf66ddcea7d3de40c0ea8a126e1a0fb10674991e036271d16fbdee88ba9d14` | MIT (rowplay) (109905 B) |

## Vendored assets

Each file below is a byte-for-byte copy of its source.
`crates/rowplay-app/tests/asset_hashes.rs` pins the same sizes and SHA-256
values. The V3 rig pack is MIT from rowplay. The environment maps are 512 px
derivatives of Poly Haven 1K JPEG files, CC0-1.0. Each row gives the creator.

| Asset | Source repository | Source path | Commit | SHA-256 | Licence |
| --- | --- | --- | --- | --- | --- |
| `assets/replay/rowplay-rigs-v3.glb` | rowplay | `static/replay-assets/rowplay-rigs-v3.glb` | `011e8303b66b` | `31418f4808b30fa786830129b0b637fc025b6e5ddbb539d848fc8cab74806925` | MIT (rowplay) (733864 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-diffuse-512.jpg` | `011e8303b66b` | `3b53a63afb2a1ce6ee1fa45e6c7bab5b0241cb5f03f267e8c223b3e7694b66c2` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (98228 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-normal-gl-512.jpg` | `011e8303b66b` | `6ef4b139a08ef9f0bf75e84c0182176d5866fa2e4364c0ba5685b45e16834f37` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (40437 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-roughness-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-roughness-512.jpg` | `011e8303b66b` | `edc3f1996678a5d3ba5a306180ff6b4a0d0364b9cbdcf4e2ef0362cafbf0e3ee` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (46319 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | `011e8303b66b` | `e0552acd803f63c2e055aac8c096f5a1dddc4668cd3008017bcdc0f46a2e173f` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (61922 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | `011e8303b66b` | `18a8e69e29c18478b07ac00cdb4ceada80f3be3a5fdfd4a0b3b05824ba2fd7b4` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (68254 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | `011e8303b66b` | `500e543fa6bf4a14a43233352ff6273b326ab63f0e49b5d0af14edb729e43f55` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (41777 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | `011e8303b66b` | `19c89793bd4a07d5f233799a0a372da2faa58b9ecf50d47220e762ba9101dd1e` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (113161 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | `011e8303b66b` | `20253d5ec67097b4ee522afd787e926396add5c55a2565bc40fe3917ccecb66a` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (73925 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | `011e8303b66b` | `0ba04433f0a61569d4e1d19eef1e947364ad43280b92ebb0e4c7bf5cd98cc613` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (114214 B) |
| `assets/replay/environments/rock-01/rock-01-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-diffuse-512.jpg` | `011e8303b66b` | `1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (120693 B) |
| `assets/replay/environments/rock-01/rock-01-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-normal-gl-512.jpg` | `011e8303b66b` | `6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (110358 B) |
| `assets/replay/environments/rock-01/rock-01-roughness-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-roughness-512.jpg` | `011e8303b66b` | `511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (99142 B) |

## Baked venues (vendored)

The venue `.glb` files come from one bake of the pinned rowplay checkout
(ADR 0005). The bake had the seed `20260913`. The files are vendored assets,
and this repository has no generator for them (ADR 0020).

- The rower has no files: `rowing-environment.blend`,
  `rowing-dressing.blend` and the water replace every node of its bake, and
  its files, its water-sheen maps and the five texture sets that only it
  used were removed (in git history at `7e60c6c`).
- The SkiErg files do not have the foothills, the mountain peaks, the
  snowcaps, the snowbanks, the pines, the pine trunks, the broadleaves, the
  timing arch, the timing lodge, the wax hut, the mountain rescue shelter,
  the spectator terrace and the floodlight poles and panels of the bake, nor
  their materials. `ski-environment.blend` supplies the scenery and
  `ski-dressing.blend` the structures.
- The BikeErg files do not have the stands, the finish gantry, the
  scoreboard and the roof trusses of the bake, nor their materials.
  `bike-dressing.blend` supplies those. The counts in the
  `inventory` of each contract are the counts of the file.
- Each `.glb` file has a contract JSON. The contract describes the
  materials, the texture bindings of the tier and the instance transforms.
- The maps in `procedural/` are the water and snow `DataTexture` data of the
  web builder as PNG files.
- `crates/rowplay-app/tests/asset_hashes.rs` pins the hashes below. To change
  a venue asset, review the change and pin the file there manually.

| Asset | Source repository | Source | Commit | SHA-256 | Licence |
| --- | --- | --- | --- | --- | --- |
| `assets/replay/venues/procedural/snow-groomed-128.png` | rowplay (generated) | vendored as baked: the web builder's `DataTexture` encoded to PNG; no in-repo generator (ADR 0020) | `011e8303b66b` | `ec67239ff29c551d3f9386850f2a8d7cf4f9012bc78350111cb63afd6c7eb14a` | MIT (rowplay, generated) (10630 B) |
| `assets/replay/venues/procedural/snow-groomed-64.png` | rowplay (generated) | vendored as baked: the web builder's `DataTexture` encoded to PNG; no in-repo generator (ADR 0020) | `011e8303b66b` | `3aac39a5ee7135b57f587a530d4168d566f716581b71ed9e0dcf81d5c827d067` | MIT (rowplay, generated) (3044 B) |
| `assets/replay/venues/rowplay-venue-bike-high.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `db8e26514aa30face925648dede8512c651287e995298b24f1411ebb9de3c387` | MIT (rowplay, generated) (930828 B) |
| `assets/replay/venues/rowplay-venue-bike-high.json` | rowplay (generated) | vendored as baked (contract sidecar), without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `7229b6ab54026af485fad54b69a2911f35e2419553cdbdf082143d45f8dd2179` | MIT (rowplay, generated contract) (14795 B) |
| `assets/replay/venues/rowplay-venue-bike-low.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `e7da2ad56abcea4aab69b566d1be837b599098d4dcfb27fd6036e50314bfdc72` | MIT (rowplay, generated) (39292 B) |
| `assets/replay/venues/rowplay-venue-bike-low.json` | rowplay (generated) | vendored as baked (contract sidecar), without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `8c6c611003bb964adbc7c15208cb7df18b1070f8bfcf2112f2cdf4e2ae6d3675` | MIT (rowplay, generated contract) (6544 B) |
| `assets/replay/venues/rowplay-venue-bike-medium.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `9913191a1d2ee909c579312aef6c47564dfb5c262815438128e801c152cf4a5b` | MIT (rowplay, generated) (408956 B) |
| `assets/replay/venues/rowplay-venue-bike-medium.json` | rowplay (generated) | vendored as baked (contract sidecar), without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `5ad78157c245ff0bcc8603354c7e0fb5c74b3ae98f5b6e3093da967aa74f6de4` | MIT (rowplay, generated contract) (9372 B) |
| `assets/replay/venues/rowplay-venue-bike-ultra.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `83569da5332c4b3c2dbb0d8bf9a3b1f1d44dfb3aa08514f4f31172b573f2be24` | MIT (rowplay, generated) (1097624 B) |
| `assets/replay/venues/rowplay-venue-bike-ultra.json` | rowplay (generated) | vendored as baked (contract sidecar), without the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `5852a0b70df0559f6b6ae655639b91d0156c66d394758d52712392284e9e9118` | MIT (rowplay, generated contract) (17809 B) |
| `assets/replay/venues/rowplay-venue-skierg-high.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `2674dc93241f4168da97648595ed025e07a8364aa694095890f4c3ef09a3be22` | MIT (rowplay, generated) (304592 B) |
| `assets/replay/venues/rowplay-venue-skierg-high.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `2bf3ed997c91476caa09f9fe5021acaeed3695845242368b20a79141db264f7e` | MIT (rowplay, generated contract) (21205 B) |
| `assets/replay/venues/rowplay-venue-skierg-low.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `c326dd01a86d7c228379ccdad9ea4bed647da52608b785e5a634e568953d440f` | MIT (rowplay, generated) (29252 B) |
| `assets/replay/venues/rowplay-venue-skierg-low.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `e94abe6d116dc133b3f2bf91a623306ca0ba4644f1a636df17ac374e512a5777` | MIT (rowplay, generated contract) (3775 B) |
| `assets/replay/venues/rowplay-venue-skierg-medium.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `8f3528b2707dbbdb78ebee2305777cd79bbbc0a99848423864059707f1d0b684` | MIT (rowplay, generated) (232528 B) |
| `assets/replay/venues/rowplay-venue-skierg-medium.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `6ce101e444fc31a276125f5e897b4e319f91a5f87dbed47bbb65f3ff86a40583` | MIT (rowplay, generated contract) (14329 B) |
| `assets/replay/venues/rowplay-venue-skierg-ultra.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `423b18216b73cf888790e71ddbfeb2c5272a78285355e92f1f90214d7dd27fed` | MIT (rowplay, generated) (335204 B) |
| `assets/replay/venues/rowplay-venue-skierg-ultra.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills, the snowbanks, the trees and the structures; no in-repo generator (ADR 0020) | `011e8303b66b` | `6865e19bb72c956ee5dd2840e08c6c44c8b2532f52cf35e112e913452c21cece` | MIT (rowplay, generated contract) (29789 B) |
