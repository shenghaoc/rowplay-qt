# Asset provenance

This document records the source and the licence of each visual asset of
rowplay-qt. `crates/rowplay-app/tests/asset_hashes.rs` reads the rows of the
authored assets and pins the bytes of each asset file.

[ADR 0002](docs/decisions/0002-gpl-3-licence-and-asset-provenance.md) sets
the licence rule and the source prohibitions.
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
| Third-party inputs: the athlete's Human Base Meshes base mesh, the Poly Haven material maps | CC0-1.0 (`LICENSES/CC0-1.0.txt`) |

ADR 0002 gives the conditions for the MIT licence of a common asset.

## Authored assets

The files in `assets/replay/authored/` are original work, **MIT**, copyright
(c) 2026 shenghaoc (`LICENSES/MIT-rowplay.txt`). The three athlete files are
the exception of ADR 0021, `MIT AND CC0-1.0`. No external image, logo,
branded equipment design or HDRI is an input.

The scripts in `tools/blender/` make the files
([`tools/blender/README.md`](tools/blender/README.md)). `sport_skies.py` is
GPL-3.0-only, because it follows the GPL-3.0-only sky generator of Qt.

| Asset | Licence | Kind | Made from | Tooling |
| --- | --- | --- | --- | --- |
| `assets/replay/authored/sky-ski-light.hdr` | MIT | source radiance | Qt's procedural sky formula, the web's SkiErg light sky palette and sun offset (inputs below) | `sport_skies.py`, `build_all.py` |
| `assets/replay/authored/sky-ski-light.ktx` | MIT | runtime probe (derived) | `sky-ski-light.hdr`, prefiltered by Qt 6.11.3 balsam | `build_all.py`, `probes.py` |
| `assets/replay/authored/sky-ski-dark.hdr` | MIT | source radiance | Qt's procedural sky formula, the web's SkiErg dark sky palette and sun offset (inputs below) | `sport_skies.py`, `build_all.py` |
| `assets/replay/authored/sky-ski-dark.ktx` | MIT | runtime probe (derived) | `sky-ski-dark.hdr`, prefiltered by Qt 6.11.3 balsam | `build_all.py`, `probes.py` |
| `assets/replay/authored/sky-bike-light.hdr` | MIT | source radiance | Qt's procedural sky formula, the web's BikeErg light sky palette and sun offset (inputs below) | `sport_skies.py`, `build_all.py` |
| `assets/replay/authored/sky-bike-light.ktx` | MIT | runtime probe (derived) | `sky-bike-light.hdr`, prefiltered by Qt 6.11.3 balsam | `build_all.py`, `probes.py` |
| `assets/replay/authored/sky-bike-dark.hdr` | MIT | source radiance | Qt's procedural sky formula, the web's BikeErg dark sky palette and sun offset (inputs below) | `sport_skies.py`, `build_all.py` |
| `assets/replay/authored/sky-bike-dark.ktx` | MIT | runtime probe (derived) | `sky-bike-dark.hdr`, prefiltered by Qt 6.11.3 balsam | `build_all.py`, `probes.py` |
| `assets/replay/authored/water-normal.png` | MIT | texture | seeded periodic wind-sea spectrum, 360 wave vectors on an 8 m tile | `water.py`, `build_all.py` |
| `assets/replay/authored/buoy.glb` | MIT | mesh | generated in Blender | `build_all.py`, `common.py`, `canonical.py` |
| `assets/replay/authored/instances/course.xml` | MIT | instance table | generated: two buoy rings just outside the web's two lanes (inputs below), in Qt's instance-table XML | `build_all.py`, `common.py` |
| `assets/replay/authored/rowing-shell.glb` | MIT | mesh | generated in Blender to the V3 pack's rowing contract, fitted to the athlete (inputs below) | `shell.py`, `build_all.py`, `common.py`, `canonical.py` |
| `assets/replay/authored/ski-pole.glb` | MIT | mesh | generated in Blender to the V3 pack's three pole leaves, drawn at the solver's pole length (inputs below) | `ski_pole.py`, `shell.py`, `build_all.py`, `canonical.py` |
| `assets/replay/authored/rowing-environment.blend` | MIT | modelled source | authored in Blender 5: terrain, far bank, woodland masses, six vegetation variants and their placements by tier (inputs below) | none: it is the source |
| `assets/replay/authored/rowing-environment.glb` | MIT | mesh (derived) | exported from `rowing-environment.blend`: terrain, far bank, woodland and the six variants, vertex colours, no materials | `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/ski-environment.blend` | MIT | modelled source | authored in Blender 5: the SkiErg terrain and snowdrifts, one mesh of each for each tier (inputs below) | none: it is the source |
| `assets/replay/authored/ski-environment.glb` | MIT | mesh (derived) | exported from `ski-environment.blend`: the eight meshes, vertex colours, no materials | `export_ski_environment.py`, `export_environment.py`, `canonical.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-reeds.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 126 `reeds` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-shrub.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 137 `shrub` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-broadleaf-a.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 34 `tree-broadleaf-a` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-broadleaf-b.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 40 `tree-broadleaf-b` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-conifer.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 23 `tree-conifer` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
| `assets/replay/authored/instances/vegetation-tree-poplar.xml` | MIT | instance table (derived) | exported from `rowing-environment.blend`: the 8 `tree-poplar` placements by tier, in Qt's instance-table XML | `export_environment.py`, `common.py`, `build_all.py` |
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
`dressing` and `impostors` sections of the manifest record the SHA-256 of
the modelled source of each export.

Notes on the files:

- **`sky-*.hdr`.** Linear equirectangular radiance, 1024 by 512.
  `tools/blender/sport_skies.py` computes it with the formula, the inputs
  and the size of `ProceduralSkyTextureData` of Qt Quick 3D. The `sportSkies`
  section of the manifest records the inputs.
  `crates/rowplay-viewmodel/tests/baked_sky_inputs.rs` compares them with the
  palette of the replay.
- **`sky-*.ktx`.** balsam of Qt 6.11.3 filters each HDR. `probes.py` reduces
  the faces to 128 px and keeps each roughness level.
- **`water-normal.png`.** Seeded periodic wave derivatives from a wind-sea
  spectrum: 360 integer wave vectors on a tile of 8 m, wavelengths from 6 cm
  to 2.8 m. No photo is an input. The `water` section of the manifest
  records the spectrum.
- **`impostor-*.png` and `instances/impostor-*.xml`.** The tree line of the
  far bank. `impostors.py` reads `rowing-environment.blend` and draws three
  of its tree variants from the side at 16 texels for each metre. A fixed
  seed puts 887 cards on the ridge, 240 m to 300 m from the centre of the
  basin. No data comes from a different file.
- **`buoy.glb`.** An original generic buoy of 224 triangles, in metres.
- **`instances/course.xml`.** 256 fixed placements in two rings of 128, at
  the two sides of the two lanes of the web.
- **`rowing-shell.glb`.** The single scull and its two oars. The design is
  generic and original. No brand shape, logo or reference image is an input.
  The committed file comes from Blender 5.3.0 on macOS. A build on a
  different platform has different last bytes in some floats.
- **`ski-pole.glb`.** The SkiErg pole. The shaft and the basket are new. The
  grip is the grip leaf of the V3 rig pack.
- **`rowing-environment.blend`.** The terrain from the near bank to the rim,
  the far bank, the woodland masses, six generic vegetation variants and
  368 placements in four tier collections. The variants are two broadleaves,
  a conifer, a poplar, a shrub and a reed clump. No part is imported, scanned
  or downloaded, and the file contains no image.
- **`rowing-environment.glb` and `instances/vegetation-*.xml`.**
  `export_environment.py` examines the budgets, the waterline, the dressing
  footprints and the tiers before it writes the files.
- **`ski-environment.blend`.** The foothills and the range in two arcs, 93 m
  to 180 m from the centre, and the snowdrifts along the outside of the
  course. Each tier has its own two meshes. No part is imported, scanned or
  downloaded, and the file contains no image.
- **`ski-environment.glb`.** `export_ski_environment.py` examines the
  budgets, the open edges, the course and the gates before it writes the
  file.
- **`rowing-dressing.blend`.** 14 structures in their positions on the loop,
  six furniture variants at the origin and 24 placements in four tier
  collections. Each design is generic and original. No real venue,
  manufacturer shape, logo, sponsor board or reference image is an input,
  and the file contains no image.
- **`rowing-dressing.glb` and `instances/dressing-*.xml`.**
  `export_dressing.py` examines the budgets, the lane band, the terrain
  contact of each structure, the plants and the tiers before it writes the
  files.
- **Vendored packs.** The V3 rig pack stays vendored. The scene draws
  `rowing-shell.glb` and not the rowing templates and the blade leaf of the
  pack. The scene draws `ski-pole.glb` and not the three pole leaves of the
  pack.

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
| `sky-*.hdr` (four) | The sky colours per sport and scheme: the venue's sky top, sky horizon, mid ground band and sun | rowplay `src/lib/replay/renderer.ts` (`VENUES_LIGHT`, `VENUES_DARK`) @ `173c6fa`, through `rowplay_core::replay::theme` and `rowplay_viewmodel::replay::palette::sky_palette` | MIT (rowplay) |
| `sky-*.hdr` (four) | The sun's direction: the key light's offsets, SkiErg `[16, 28, 10]` and BikeErg `[12, 20, -10]`, as elevation and azimuth | rowplay `src/lib/replay/renderer3d.ts` (`SUN_OFFSETS`) @ `173c6fa`, through `palette::{sun_elevation_degrees, sun_azimuth_degrees}` | MIT (rowplay) |
| `sky-*.hdr` (four) | The sky's formula and defaults: the sRGB-to-linear conversion, the horizon-to-top and ground curves, the one-degree sun disc and its 100-degree glow | Qt Quick 3D 6.11.3 `src/helpers/proceduralskytexturedata.cpp` (SHA-256 `da96b6d0dbec9eb68f25e2892f08bf03141115f31ac03e609f0ddfbf9d63bc5d`), reimplemented in `tools/blender/sport_skies.py` | LicenseRef-Qt-Commercial OR GPL-3.0-only. It covers the code, not what the code computes: the HDRs hold radiance computed from the two rowplay inputs above, and no Qt code. `sport_skies.py` is GPL-3.0-only for it, with Qt's copyright notice |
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
| `ski-pole.glb` | The three leaves' node names and material roles; the grip leaf's mesh, carried point for point at the size the scene fitted it to (a box 32 mm across and 150 mm long, centred 42 mm down the shaft from the hand's channel centre), with its strap ring; the shaft's 18 mm and the basket's 56 mm diameters | the vendored V3 rig pack `assets/replay/rowplay-rigs-v3.glb` (rowplay `static/replay-assets/rowplay-rigs-v3.glb`, see "Vendored assets") and the leaf fit of rowplay `src/lib/replay/renderer3dSkiAvatar.ts` @ `173c6fa` as ported to `rowplay_viewmodel::replay::equipment` | MIT (rowplay) |
| `ski-pole.glb` | The pole's length: 83 % of the athlete's stature from the tip to the strap ring's top, and the basket 26 mm up the shaft from the tip | FIS, *International Ski Competition Rules, Book II: Cross-Country*, article 343.8.1, October 2026 edition (`ski_equipment::POLE_STATURE_SHARE`); the basket's rise is the solver's (`ski_equipment::POLE_BASKET_RISE`) | A rule's number only: no rulebook text, table or figure is copied |
| `rowing-environment.blend` and its exports | Constraints: the footprints and base heights of the web rower venue's structures (finish tower, launch dock, pavilion, boathouse, timing tower, course bridge leg, wetland boardwalk and hide). The terrain meets them. No venue geometry is copied. | the vendored baked venue `assets/replay/venues/rowplay-venue-rower-ultra.glb` (rowplay `renderer3dEnvironment.ts` @ `173c6fa`, baked; see "Baked venues") | MIT (rowplay) |
| `rowing-dressing.blend` and its exports | Numbers: where the web venue placed its structures round the loop, kept so that the terrain meets them (the finish tower at 52 degrees on the quay, the launch at 31 degrees, the campus buildings at 17, 32 and 43 degrees, the bridge at 148 degrees, the boardwalk from 304 to 350 degrees and the hide at 335 degrees, the island's 15.5 m radius), and the lane band the structures keep out of (buoy rings at 23.1 and 33.3 m). No venue geometry is copied. | rowplay `src/lib/replay/renderer3dEnvironment.ts` (`addRowerRegattaWorld` and the builders it calls, `ROW_LANDMARKS`) and `renderer3d.ts` @ `173c6fa` | MIT (rowplay) |
| `rowing-dressing.blend` and its exports | Visual reference only: the typology, proportions and construction of generic regatta-course furniture (judges' towers, aligning and launch pontoons, distance boards, footbridges) and of generic club buildings (boathouses, clubhouses, bird hides) as commonly built; no photograph, drawing or measurement of any particular venue was used or copied, and nothing was traced. | general knowledge of rowing courses | none incorporated |
| `ski-environment.blend` and its exports | Numbers: the sectors of the lap where the web venue has its hills (near 38-92 and 213-273 degrees) and its snowbanks (near 41-144 and 195-317 degrees), the radius of the snowbanks (36 m to 37 m) and the limit of the trees (92 m), taken approximately; and the snow edge of the course and its gates, which the exporter examines. No venue geometry is copied. | the instance records of the hills and the snowbanks in the bake of the SkiErg venue (rowplay `renderer3dEnvironment.ts` @ `173c6fa`, baked; see "Baked venues"), which the vendored files do not have and `rowplay_viewmodel::replay::piste` | MIT (rowplay) |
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
| `assets/replay/environments/aerial-grass-rock/aerial-grass-rock-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/aerial-grass-rock/aerial-grass-rock-diffuse-512.jpg` | `011e8303b66b` | `0ba2f50ac5472ea90f9a7110ae8805402592997e0f0c6e5f0ac33c8f3a3e2e34` | CC0-1.0 (Poly Haven Aerial Grass Rock, Rob Tuytel) (99466 B) |
| `assets/replay/environments/aerial-grass-rock/aerial-grass-rock-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/aerial-grass-rock/aerial-grass-rock-normal-gl-512.jpg` | `011e8303b66b` | `7186ea4554c8a657869af2e5441503126b1060d4008798c2526bf229d58af653` | CC0-1.0 (Poly Haven Aerial Grass Rock, Rob Tuytel) (105694 B) |
| `assets/replay/environments/aerial-grass-rock/aerial-grass-rock-roughness-512.jpg` | rowplay | `static/replay-assets/environments/aerial-grass-rock/aerial-grass-rock-roughness-512.jpg` | `011e8303b66b` | `dc7c447546f9b9439b57d1a1ee730f6785c1d6189891ae2d9211949982f4e8fb` | CC0-1.0 (Poly Haven Aerial Grass Rock, Rob Tuytel) (76118 B) |
| `assets/replay/environments/bark-brown-01/bark-brown-01-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/bark-brown-01/bark-brown-01-diffuse-512.jpg` | `011e8303b66b` | `3a5c636bf35244e6bf436b5a5da999f29efffa04882c24d42387f80ec9e21049` | CC0-1.0 (Poly Haven Bark Brown 01, Rob Tuytel) (123431 B) |
| `assets/replay/environments/bark-brown-01/bark-brown-01-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/bark-brown-01/bark-brown-01-normal-gl-512.jpg` | `011e8303b66b` | `572f31a0c68bd0ecd3b1680ae939cb669db901419850525edf0261caf5143170` | CC0-1.0 (Poly Haven Bark Brown 01, Rob Tuytel) (140928 B) |
| `assets/replay/environments/bark-brown-01/bark-brown-01-roughness-512.jpg` | rowplay | `static/replay-assets/environments/bark-brown-01/bark-brown-01-roughness-512.jpg` | `011e8303b66b` | `c8392e995cb7040fc022fba4099dcbced67662a3a52ba99c4b7452c627e4b7c0` | CC0-1.0 (Poly Haven Bark Brown 01, Rob Tuytel) (44822 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-diffuse-512.jpg` | `011e8303b66b` | `3b53a63afb2a1ce6ee1fa45e6c7bab5b0241cb5f03f267e8c223b3e7694b66c2` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (98228 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-normal-gl-512.jpg` | `011e8303b66b` | `6ef4b139a08ef9f0bf75e84c0182176d5866fa2e4364c0ba5685b45e16834f37` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (40437 B) |
| `assets/replay/environments/brown-planks-03/brown-planks-03-roughness-512.jpg` | rowplay | `static/replay-assets/environments/brown-planks-03/brown-planks-03-roughness-512.jpg` | `011e8303b66b` | `edc3f1996678a5d3ba5a306180ff6b4a0d0364b9cbdcf4e2ef0362cafbf0e3ee` | CC0-1.0 (Poly Haven Brown Planks 03, Rob Tuytel) (46319 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | `011e8303b66b` | `e0552acd803f63c2e055aac8c096f5a1dddc4668cd3008017bcdc0f46a2e173f` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (61922 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | `011e8303b66b` | `18a8e69e29c18478b07ac00cdb4ceada80f3be3a5fdfd4a0b3b05824ba2fd7b4` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (68254 B) |
| `assets/replay/environments/brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | rowplay | `static/replay-assets/environments/brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | `011e8303b66b` | `500e543fa6bf4a14a43233352ff6273b326ab63f0e49b5d0af14edb729e43f55` | CC0-1.0 (Poly Haven Brushed Concrete 2, Dimitrios Savva (photography), Dario Barresi (processing)) (41777 B) |
| `assets/replay/environments/cobblestone-floor-03/cobblestone-floor-03-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/cobblestone-floor-03/cobblestone-floor-03-diffuse-512.jpg` | `011e8303b66b` | `999a8745fbf6996860e9c64995728c97185032389201931b29ff6f80691ff0e9` | CC0-1.0 (Poly Haven Cobblestone Floor 03, Rob Tuytel) (100997 B) |
| `assets/replay/environments/cobblestone-floor-03/cobblestone-floor-03-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/cobblestone-floor-03/cobblestone-floor-03-normal-gl-512.jpg` | `011e8303b66b` | `947b46c737dbfe5890e264636ec437be09665a8a227a11c8b8228eec4089c335` | CC0-1.0 (Poly Haven Cobblestone Floor 03, Rob Tuytel) (83551 B) |
| `assets/replay/environments/cobblestone-floor-03/cobblestone-floor-03-roughness-512.jpg` | rowplay | `static/replay-assets/environments/cobblestone-floor-03/cobblestone-floor-03-roughness-512.jpg` | `011e8303b66b` | `daeab61257a199ae69efd7ecd278f7555ed5a68ef0ba4f43fa9f7e8c492e7281` | CC0-1.0 (Poly Haven Cobblestone Floor 03, Rob Tuytel) (49569 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | `011e8303b66b` | `19c89793bd4a07d5f233799a0a372da2faa58b9ecf50d47220e762ba9101dd1e` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (113161 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | `011e8303b66b` | `20253d5ec67097b4ee522afd787e926396add5c55a2565bc40fe3917ccecb66a` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (73925 B) |
| `assets/replay/environments/concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | rowplay | `static/replay-assets/environments/concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | `011e8303b66b` | `0ba04433f0a61569d4e1d19eef1e947364ad43280b92ebb0e4c7bf5cd98cc613` | CC0-1.0 (Poly Haven Concrete Floor Painted, Rob Tuytel) (114214 B) |
| `assets/replay/environments/dry-river-pebbles/dry-river-pebbles-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/dry-river-pebbles/dry-river-pebbles-diffuse-512.jpg` | `011e8303b66b` | `717c0d224a024e72909504dbbe9e26f85914894067b29c909a5241df0b526662` | CC0-1.0 (Poly Haven Dry River Pebbles, Amal Kumar) (116529 B) |
| `assets/replay/environments/dry-river-pebbles/dry-river-pebbles-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/dry-river-pebbles/dry-river-pebbles-normal-gl-512.jpg` | `011e8303b66b` | `a35aeba24d6e3744771053a5e9074d29a89afbee185bfc6917dc87245085db6d` | CC0-1.0 (Poly Haven Dry River Pebbles, Amal Kumar) (146796 B) |
| `assets/replay/environments/dry-river-pebbles/dry-river-pebbles-roughness-512.jpg` | rowplay | `static/replay-assets/environments/dry-river-pebbles/dry-river-pebbles-roughness-512.jpg` | `011e8303b66b` | `cebf7ff77629c6ea308bfc46358314a515aeb59d076153a58712a87159cd1470` | CC0-1.0 (Poly Haven Dry River Pebbles, Amal Kumar) (69869 B) |
| `assets/replay/environments/forest-leaves-04/forest-leaves-04-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/forest-leaves-04/forest-leaves-04-diffuse-512.jpg` | `011e8303b66b` | `0c4a19d3e4f81ac2bd28475d1c0c15e0b951cf68e6b35a72ec48bdd790331b47` | CC0-1.0 (Poly Haven Forest Leaves 04, Rob Tuytel) (146693 B) |
| `assets/replay/environments/forest-leaves-04/forest-leaves-04-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/forest-leaves-04/forest-leaves-04-normal-gl-512.jpg` | `011e8303b66b` | `d3b4bed87b801470ec1567bb582a618883ce06e6051298db38731a28362c4644` | CC0-1.0 (Poly Haven Forest Leaves 04, Rob Tuytel) (173272 B) |
| `assets/replay/environments/forest-leaves-04/forest-leaves-04-roughness-512.jpg` | rowplay | `static/replay-assets/environments/forest-leaves-04/forest-leaves-04-roughness-512.jpg` | `011e8303b66b` | `001bfa94e88d2debe0b3f91c8aa72577a6d4db4e79392ba9d0354b1c86d5b925` | CC0-1.0 (Poly Haven Forest Leaves 04, Rob Tuytel) (121895 B) |
| `assets/replay/environments/forrest-ground-01/forrest-ground-01-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/forrest-ground-01/forrest-ground-01-diffuse-512.jpg` | `011e8303b66b` | `655b2425d9b18d150c4a7854002e9c71ed1c321f72a8b2f929436ea557af0acb` | CC0-1.0 (Poly Haven Forest Ground 01, Rob Tuytel) (130009 B) |
| `assets/replay/environments/forrest-ground-01/forrest-ground-01-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/forrest-ground-01/forrest-ground-01-normal-gl-512.jpg` | `011e8303b66b` | `07b8bb3fa23ceb43b6f5ebdccdb49786f78222ab16a33941597c577b87e25938` | CC0-1.0 (Poly Haven Forest Ground 01, Rob Tuytel) (152007 B) |
| `assets/replay/environments/forrest-ground-01/forrest-ground-01-roughness-512.jpg` | rowplay | `static/replay-assets/environments/forrest-ground-01/forrest-ground-01-roughness-512.jpg` | `011e8303b66b` | `632e6bc9faf39d25afae2af708524e7a30e4daf05eba6eee7f6b66923e79958d` | CC0-1.0 (Poly Haven Forest Ground 01, Rob Tuytel) (63945 B) |
| `assets/replay/environments/leafy-grass/leafy-grass-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/leafy-grass/leafy-grass-diffuse-512.jpg` | `011e8303b66b` | `92cd6d767e9502ab4d8b1aed49b6f40e16d4b9c761020e833681fabe371506d4` | CC0-1.0 (Poly Haven Leafy Grass, Charlotte Baglioni) (130499 B) |
| `assets/replay/environments/leafy-grass/leafy-grass-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/leafy-grass/leafy-grass-normal-gl-512.jpg` | `011e8303b66b` | `946fc165aa732befa8bbfe55073c66d1662c2463998bc24cfeb37afd32f8afaa` | CC0-1.0 (Poly Haven Leafy Grass, Charlotte Baglioni) (150504 B) |
| `assets/replay/environments/leafy-grass/leafy-grass-roughness-512.jpg` | rowplay | `static/replay-assets/environments/leafy-grass/leafy-grass-roughness-512.jpg` | `011e8303b66b` | `6cca720bf619d284bedd2dac4be5a6126a3abfa566fc410312efdb9f0392391d` | CC0-1.0 (Poly Haven Leafy Grass, Charlotte Baglioni) (40551 B) |
| `assets/replay/environments/rock-01/rock-01-diffuse-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-diffuse-512.jpg` | `011e8303b66b` | `1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (120693 B) |
| `assets/replay/environments/rock-01/rock-01-normal-gl-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-normal-gl-512.jpg` | `011e8303b66b` | `6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (110358 B) |
| `assets/replay/environments/rock-01/rock-01-roughness-512.jpg` | rowplay | `static/replay-assets/environments/rock-01/rock-01-roughness-512.jpg` | `011e8303b66b` | `511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0` | CC0-1.0 (Poly Haven Rock 01, Rob Tuytel) (99142 B) |

## Baked venues (vendored)

The venue `.glb` files come from one bake of the pinned rowplay checkout
(ADR 0005). The bake had the seed `20260913`. The files are vendored assets,
and this repository has no generator for them (ADR 0020).

- The SkiErg files do not have the foothills, the mountain peaks, the
  snowcaps and the snowbanks of the bake, nor their materials.
  `ski-environment.blend` supplies that scenery. The counts in the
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
| `assets/replay/venues/procedural/water-sheen-128.png` | rowplay (generated) | vendored as baked: the web builder's `DataTexture` encoded to PNG; no in-repo generator (ADR 0020) | `011e8303b66b` | `f1698cd276a55ed231439e30586ff2925c364c962a3f74d0f48fc73dc84029bf` | MIT (rowplay, generated) (11533 B) |
| `assets/replay/venues/procedural/water-sheen-64.png` | rowplay (generated) | vendored as baked: the web builder's `DataTexture` encoded to PNG; no in-repo generator (ADR 0020) | `011e8303b66b` | `21f08366a14382e5afb0e9aed968ef7e7bb6ab73758eeec578e3e8d3af8c3b51` | MIT (rowplay, generated) (3494 B) |
| `assets/replay/venues/rowplay-venue-bike-high.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `c9d602511d9e8fcec31e9c3ebf631ae52bf5df57827fde6e5e7f1eca03b637b9` | MIT (rowplay, generated) (1257000 B) |
| `assets/replay/venues/rowplay-venue-bike-high.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `fe5431a2090ea89b1901b8c7b8dedec8463c64f8d54d3f08105d504e7704adf5` | MIT (rowplay, generated contract) (17588 B) |
| `assets/replay/venues/rowplay-venue-bike-low.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `72edcdd4f7920f560f64fa8ea23e73fa71fa3eb7af67a30fb59b13506f6de70f` | MIT (rowplay, generated) (52668 B) |
| `assets/replay/venues/rowplay-venue-bike-low.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `2881d536a6f81b28d4c463725b3a9f69a609e3ae195079ed1d7f9d3e1f9fdeda` | MIT (rowplay, generated contract) (7370 B) |
| `assets/replay/venues/rowplay-venue-bike-medium.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `8b6b21bce86f5ec9d2d82086645ba522d2c28bf544abd1327ae79a5f737ad490` | MIT (rowplay, generated) (435412 B) |
| `assets/replay/venues/rowplay-venue-bike-medium.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `e54f0a3f62777d04b0ae05949c881eb57228b8a21ee16419b9151d3dda68d5c3` | MIT (rowplay, generated contract) (10197 B) |
| `assets/replay/venues/rowplay-venue-bike-ultra.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `a41dae5364675539f9e59c667678c728b3724894d029ad94a9ce661e7bcbe958` | MIT (rowplay, generated) (1452864 B) |
| `assets/replay/venues/rowplay-venue-bike-ultra.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `1fee74c1eb748480dd91a4af656b76c84be32f11dc7207d6cea4172666fea827` | MIT (rowplay, generated contract) (20603 B) |
| `assets/replay/venues/rowplay-venue-rower-high.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `964a81298bb38fe54b6c3898a3db2e0cb92afbbe0b3ce2be3bcea89491abc7bb` | MIT (rowplay, generated) (908748 B) |
| `assets/replay/venues/rowplay-venue-rower-high.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `128f7d5f8dacd65a232d56b54e5425545771cc28b7fd15bca3c85b364c1ecdd4` | MIT (rowplay, generated contract) (91750 B) |
| `assets/replay/venues/rowplay-venue-rower-low.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `c609412411136b5029c042ad05ba34dabb866daead0696c7f8bba3b862fa11a7` | MIT (rowplay, generated) (386824 B) |
| `assets/replay/venues/rowplay-venue-rower-low.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `c9b27a7c57e09f042991b30835e96d243b8052a896f1a54aae95e12f0775846a` | MIT (rowplay, generated contract) (22285 B) |
| `assets/replay/venues/rowplay-venue-rower-medium.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `1996bf067bc2a7e9211f936197955f084c8073fa865c8d462be385e46f6adafc` | MIT (rowplay, generated) (747096 B) |
| `assets/replay/venues/rowplay-venue-rower-medium.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `ecb28ed4301e808af1011d19c82a9b3a95af4ef49c214a578375ee5fb28b3893` | MIT (rowplay, generated contract) (47293 B) |
| `assets/replay/venues/rowplay-venue-rower-ultra.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`; no in-repo generator (ADR 0020) | `011e8303b66b` | `3486eed1b6c637f08816c67759b5c7efb010f4c4fda34d43eeabdf8ae8c75c65` | MIT (rowplay, generated) (1122548 B) |
| `assets/replay/venues/rowplay-venue-rower-ultra.json` | rowplay (generated) | vendored as baked (contract sidecar); no in-repo generator (ADR 0020) | `011e8303b66b` | `f5460a5b80f8f30cfb7340b47acff6356d0799df04a7cc9b6951180a63748e75` | MIT (rowplay, generated contract) (135099 B) |
| `assets/replay/venues/rowplay-venue-skierg-high.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `31fa9f06f530a90fc1ff4b6e0a01af25315c8fa98f1fb1e2a0ebe6c57e45387d` | MIT (rowplay, generated) (654964 B) |
| `assets/replay/venues/rowplay-venue-skierg-high.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `e39c3325e9ae12e71f0c1084845562638857c8a64f171dfbd12c95ad63c836a4` | MIT (rowplay, generated contract) (90754 B) |
| `assets/replay/venues/rowplay-venue-skierg-low.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `0ca941707ad3d3c114433263e3ed45468a99d2363e79e85b756c112bed8541f4` | MIT (rowplay, generated) (306512 B) |
| `assets/replay/venues/rowplay-venue-skierg-low.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `aed771f1529e82a8fbdbb2514216ad2a73019e6654b8b9fc03007c0164958889` | MIT (rowplay, generated contract) (13405 B) |
| `assets/replay/venues/rowplay-venue-skierg-medium.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `f3ba63b3e86359f797231d56f65e3fa1b283431a1b0e41933bf260efaa4a9423` | MIT (rowplay, generated) (577396 B) |
| `assets/replay/venues/rowplay-venue-skierg-medium.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `c069da0eb9393ea638fc0ea4be3a291d7ea6ec21a2202f5492969ba6e25cfa2c` | MIT (rowplay, generated contract) (45071 B) |
| `assets/replay/venues/rowplay-venue-skierg-ultra.glb` | rowplay (generated) | vendored as baked from `src/lib/replay/renderer3dEnvironment.ts`, without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `7feb8fd0499caff9ce5e9b1b27586ecb963f6c4071e3a9e5446aa25d5c78afc3` | MIT (rowplay, generated) (971920 B) |
| `assets/replay/venues/rowplay-venue-skierg-ultra.json` | rowplay (generated) | vendored as baked (contract sidecar), without the hills and the snowbanks; no in-repo generator (ADR 0020) | `011e8303b66b` | `64df25282845c376d738d42bc7eaf7eee41592d02783f4f19c6e627589552fa4` | MIT (rowplay, generated contract) (133382 B) |
