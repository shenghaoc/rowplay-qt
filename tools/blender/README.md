# Blender asset pipeline

The pipeline makes the authored pack in `assets/replay/authored/`. The
outputs are MIT common assets, except the athlete: `rowplay-athlete.blend`
and `rowplay-athlete.glb` are MIT AND CC0-1.0, and their input
`sources/rowplay-human-base-male-v1.4.1.blend` is CC0-1.0 (ADR 0021). The
scripts are GPL-3.0-or-later tooling
([ADR 0002](../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)).
`ASSET_PROVENANCE.md` records each file.
[ADR 0016](../../docs/decisions/0016-authored-overcast-lighting.md) gives each
asset one source:

| Kind | Source | Assets |
| --- | --- | --- |
| Procedural | The script. No `.blend` file is in the tree. | the water normal, the buoy and its placements, the cards of the far plants |
| Modelled | A reviewed `.blend` file. The script only validates and exports it. | The rowing environment, the SkiErg environment, the BikeErg velodrome, the course dressing, the athlete, the SkiErg pole and ski, the bicycle |
| CC0 | A pinned download from Poly Haven or ambientCG in `.cache/cc0/` (ADR 0028). The file is not in the tree. | The material maps of `assets/replay/materials/`, which `cargo xtask assets materials` makes without Blender |

A script that uses a CC0 model imports it from `.cache/cc0/` and makes all
changes itself. Run `cargo xtask assets fetch` before such a script.

Qt draws the rowing sky from `qml/RowPlay/Replay/rowing-sky.frag` and the
SkiErg sky from `qml/RowPlay/Replay/ski-sky.frag`. A `ReflectionProbe`
renders the BikeErg hall into a cube at run time. The pipeline does not
make them.

## Build

Blender 5 is necessary, in any 5.x release. The scripts and
`cargo xtask blender` refuse a different major version. Source `.envrc` for
Qt 6.12.1. Then run one of these commands:

```sh
cargo xtask blender assets        # the full authored pack
cargo xtask blender shell         # the shell and oars
cargo xtask blender ski-pole      # the SkiErg pole
cargo xtask blender bike          # the BikeErg bicycle
cargo xtask blender water         # the water normal
cargo xtask blender environment   # export the rowing environment from its .blend
cargo xtask blender buoys         # the near and the far course buoy
cargo xtask blender impostors     # the cards of the far plants, from the environment's .blend
cargo xtask blender dressing      # export the course dressing from its .blend
cargo xtask blender ski-environment   # export the SkiErg environment from its .blend
cargo xtask blender ski-impostors     # the SkiErg ridge cards, from the same .blend
cargo xtask blender ski-dressing      # export the SkiErg structures from their .blend
cargo xtask blender velodrome         # export the BikeErg velodrome from its .blend
cargo xtask blender athlete --source-sha256 ...   # the athlete from its reviewed .blend
```

The task looks for Blender in this sequence:

1. The `BLENDER` environment variable.
2. `blender` on `PATH`.
3. On Windows, `Blender Foundation\Blender 5*` in Program Files. On macOS,
   `/Applications/Blender.app/Contents/MacOS/Blender`.

Each command runs Blender in the background with factory startup,
`PYTHONHASHSEED=0` and `--python-exit-code 1`. Thus a Python exception fails
the run.

`assets` runs `build_all.py`, which builds all parts but the athlete and
writes `MANIFEST.json`. Each other command builds one part and pins only the
files of that part. The other files keep the bytes of the machine that made
them.

`MANIFEST.json` records the Blender release of each part. The seed is
20260926. Two builds on one platform give the same bytes. Blender on two
operating systems can write a float that differs in its last bits: by
approximately 1e-19 in a shell coordinate near zero, and by 1e-4 in a
vertex normal that Blender averages. Thus `canonical.py` rounds each float
vertex attribute and morph target of a canonical pack to a grid: positions
to 2^-30 m (a no-op beyond 1.6 cm from the origin: it clears the residue near
zero and leaves the pinned grips and poles as they are), normals to 2^-12 (a
length within 2.2e-4 of 1, in the tolerance of glTF), and UVs, colours,
tangents and morph targets to 2^-20. A sparse morph target has its sparse
values rounded, and its bounds are those of the values it gives. The two
exports then give the same bytes, unless a value is within its noise of the
middle between two grid points. The athlete is not rounded: its export gives
the same bytes on each operating system. A check that compares the exported
positions with the open file rounds the file's coordinates to the same grid.
After a change of the Blender release, build the part again and review the
result.

## Shared modules

`common.py` owns the metre units and the conversion from Blender Z-up to
glTF Y-up. One glTF unit is 1 m in the Qt scene. There is no import scale of
100.

`canonical.py` gives each GLB one triangle sequence, because Blender can
write the same mesh with different sequences. It does not change the winding,
and it changes a vertex attribute only by the rounding above. It accepts only opaque primitives with no extensions,
an embedded buffer and separate, tightly packed views. It accepts sparse
accessors for morph targets only.

`canonicalize_pack` applies the same rules to a pack with many meshes.
Blender writes one index accessor for primitives with the same topology.
Each primitive that shares an accessor must have the vertex count that the
accessor addresses. `bound_attributes` writes the minimum and the maximum of
each vertex attribute, because the application refuses an attribute without
finite bounds.

## Shell and oars

`rowing_shell.py` exports `rowing-shell.glb` from `rowing-shell.blend`: the
single scull and its two oars. [rowing-shell.md](rowing-shell.md) gives the
modelling steps, the dimensions and their sources.
`rowing_shell_steps/model.py` makes the `.blend` file again from the steps.

- **Groups.** `row:boat` does not move. `row:seat` has the origin of its
  carriage. Each `row:oar-*` has its origin on its pin, and each
  `row:blade-*` has its origin on the axis of the shaft. Each side has its
  own mesh, thus the scene reflects nothing.
- **Contract.** `build.rs` examines the groups, the parts and the budget
  through `rowing_shell::validate_rowing_shell`. The tests of that module
  measure the span, the gate heights and the oar.
- **Fit.** The cockpit fits the athlete. `cargo xtask hero-fit` measures the
  fit, and `docs/hero-fit.md` records it.
- **Colour.** The livery is in the vertex colours. There is no texture and
  no UV set.

## SkiErg pole

`ski_pole.py` exports `ski-pole.glb` from `ski-equipment.blend`: the three
leaves of the pole and the ski. [ski-equipment.md](ski-equipment.md) gives
the modelling steps.

- The strap is a part of the grip leaf.
- The shaft goes from the channel centre of the hand to the tip.
- The edge of the basket is `POLE_BASKET_RISE` (26 mm) above the tip.
- The origin of each leaf is the channel centre. Thus the scene draws each
  leaf at the pole root with no scale.
- The ski is the template `equipment:ski:ski-assembly`. Its origin is on
  its base, below the toe bar of the binding.

`validate()` refuses an incorrect tip, ski length or ski width. `build.rs`
examines the GLB again through `ski_pole::validate_ski_pole`, which also
measures the strap attachment: the length from the tip to it is 85 % of
the stature of the athlete.

## Bicycle

`bike.py` exports `bike.glb` from `bike.blend`: a generic track bicycle
with one fixed gear, a track handlebar and no brake.
[bike.md](bike.md) gives the modelling steps and the sources.

- **Groups.** `bike:frame` does not move. `bike:wheel-front` and
  `bike:wheel-rear` have their origins on their axles. `bike:crankset` has
  its origin at the centre of the bottom bracket, with the left crank
  down. Each of `bike:pedal-left` and `bike:pedal-right` has its origin on
  its axle. The scene turns the wheels and the crankset, and it gives each
  pedal the position of its axle and the pitch of its shoe.
- **Markers.** Ten nodes without a mesh give the pose its dimensions: the
  bottom bracket, the two axles, the saddle, the two pedal axles, and a
  grip and a thumb marker for each hand. The grip marker is in the hook of
  the drop, and the thumb marker is 50 mm along the tube from it.
  `bike::BikeFit` reads them, and the pose has no bicycle constant.
- **Budget.** 16,000 triangles.

`validate()` refuses an absent group or marker and a part with a name of a
brake or a derailleur. `build.rs` examines the GLB again through
`bike::validate_bike`, which measures the bicycle against the UCI limits,
the crank length and the pedal stance.

## Water

`water.py` computes a periodic height field on a tile of 8 m:

- 360 integer wave vectors from a wind-sea spectrum, 6 cm to 2.8 m
- a wind direction of 28 degrees and a second direction 74 degrees from it
- a seeded amplitude variation of 18 %
- slopes with an RMS of 0.11

`build_all.py` writes the normals to `water-normal.png`. `RowingWater.qml`
repeats the tile each 8 m. The tile has a fixed position in the world and
does not scroll.

## Rowing environment

`assets/replay/authored/rowing-environment.blend` is the source.
`export_environment.py` validates it and writes `rowing-environment.glb` and
one instance table for each vegetation variant,
`instances/vegetation-<variant>.xml`. The docstring of the script gives the
contract of the file. An instance in `vegetation-medium` shows at Medium,
High and Ultra.

The reed mesh has the shape keys `Basis` and `wind`, and the exporter
refuses other shape keys. `wind` is the bent pose: each point moves along
+x by 0.08 m for each square metre of height above the bed, and down so
that a stem keeps its length. The tip moves 0.4 m. The value of the key
in the file is 0. `build.rs` divides the reeds into four groups, and
`RowingEnvironment.qml` animates the weight of each group.

The exporter refuses these conditions:

- a part above its budget, or a tier above its instance count or triangle
  count
- a variant with no Low instance
- land at or above the water in the basin, on each full triangle
- a plant in the footprint of a dressing structure, which the exporter reads
  from the node extras of the dressing GLB
- a face of the terrain that has no area or does not point up (see the SkiErg
  environment)

To change the environment:

1. Change a step or a table in `rowing_environment_steps/` and run
   `model.py` of that directory. [rowing-environment.md](rowing-environment.md)
   gives the sequence.
2. Run `cargo xtask blender environment`.
3. Run `cargo xtask blender impostors`.

The `environment` section of the manifest records the SHA-256 of the file,
the triangle counts, the instance counts and the budgets. The asset tests
examine these values. `build.rs` examines the GLB through
`replay::environment::validate_environment`. The `impostors` section records
the SHA-256 of the `.blend` file and of `rowing-foliage.png` that made the
cards, and the asset tests compare the two with the pins: thus new foliage
without new cards fails the tests.

Three traps:

- **Shared topology.** The exporter of Blender shares index buffers between
  meshes with the same topology, and `canonical.py` refuses that. Thus each
  variant must have its own topology.
- **Two-sided cards.** The exporter drops a face that uses the vertices of a
  different face. Thus the back of a card must have its own vertices. If it
  does not, the triangle count of the manifest is not that of the GLB, and
  the asset test fails.
- **Icosphere subdivisions.** `bmesh.ops.create_icosphere` counts
  subdivisions from 1. A value of 3 gives 320 faces.

### Far plants

`impostors.py` reads the environment file and `rowing-foliage.png`, and draws each vegetation variant
from the side, because a plant at 100 m is a silhouette. It writes
`impostor-<variant>.png` and `impostor-cards.glb`. The script has its own
rasteriser. Thus a second run gives the same bytes. The docstring of the
script gives the details.

`impostor-cards.glb` has two crossed cards for each variant, with the size of
the image in metres. The cards use the instance tables of the variants.
`build.rs` examines the GLB through `replay::environment::validate_cards`.
`write_cards` writes the single rectangles of the SkiErg ridges.

The asset tests compare the SHA-256 in the `impostors` section of the
manifest with the environment file. Thus run the script after each change
to that file.


## SkiErg environment

`assets/replay/authored/ski-environment.blend` is the source.
[ski-environment.md](ski-environment.md) gives the modelling steps.
`export_ski_environment.py` validates it and writes `ski-environment.glb`,
the bough image `ski-bough.png` and one instance table for each conifer
variant, `instances/ski-forest-<variant>.xml`. Run `cargo xtask assets
fetch` first: the file refers to three Poly Haven maps in `.cache/cc0/`. The docstring of the script gives the
contract of the file. The collection `ski-<tier>` holds the terrain mesh and
the snowdrift mesh of that tier. `ski-tree-variants` holds the three conifer
variants, and `ski-forest-<tier>` holds the trees that the tier adds, as
linked duplicates. The mesh checks, the instance checks and the GLB writer
are those of `export_environment.py`.

The course is not in the script. `cargo xtask blender` reads
`piste::environment_contract` (the snow edge, the height of the snow and the
gates of each tier) and gives it to `build_all.py` as `--ski-course`. Thus
run this part through `cargo xtask blender`.

The exporter refuses these conditions:

- a mesh above its budget
- an open edge of a mesh above -0.03 m, where the scene shows it
- a surface at or above the snow of the course inside the snow edge, on each
  full triangle
- a surface above the snow nearer than 0.5 m to a gate
- a snowdrift farther than 6 m from the snow edge
- a face of the terrain or of the drifts that has no area or does not
  point up. The winding of a face sets its normal. A face that points down
  shows its back to the camera: the material culls it, or the sky lights it
  from below and it is dark. The exporter reports each kind of face
  separately, with its repair:
  - Faces with no area (at most 1e-8 m²): remove or reshape them. Blender
    gives such a face the normal +Z, thus the exporter examines the area
    of each face directly.
  - Faces that point down: select them in Edit Mode and use
    Mesh > Normals > Flip.
  - Faces that are vertical (the Z component of the normal is zero):
    reshape or remove them. A flip does not repair them, because the Z
    component stays zero.
- a conifer variant above 600 triangles or with no UV set, a bough image
  that is not 1,024 px, or a tier above its tree count or
  its drawn triangles
- a variant with no Low tree
- a tree nearer to the course than 8 m outside the drift band
- a tree above the ground, or more than 0.8 m below it, on the terrain of a
  tier that shows it (the snow plain of the scene is at -0.02 m beyond the
  terrain). The ground is the terrain triangles of the GLB that the script
  exports, not the quads of the source. The export divides each quad along
  one diagonal, and a quad that is not flat has a different height along
  the other diagonal. The script exports to a temporary directory, reads
  the triangles back, and writes the GLB and the tables only if the forest
  passes
- a tree nearer than 1 m to a structure of the venue of a tier that shows
  it. The script reads the structures from the venue files: each mesh node
  and each instance of a group. A flat node and a node round the centre
  (the ground, the horizon rings) are not structures
- a tree nearer than 1 m, in plan, to a structure or a floodlight of the
  SkiErg dressing at a tier that shows it. The script reads the committed
  `ski-dressing.glb`: the triangles of each structure (shown at every tier)
  and of each floodlight, placed by its row of
  `instances/ski-dressing-floodlight.xml` (shown from the tier of the row).
  The dressing exporter reads `ski-environment.glb` for its ground, thus
  export the dressing first when a structure or a floodlight moves, then
  the environment

To change the environment:

1. Open the file in Blender, change each tier and save it.
2. Run `cargo xtask blender ski-environment`.
3. Run `cargo xtask blender ski-impostors`.

The `skiEnvironment` section of the manifest records the SHA-256 of the
file, the triangle counts, the budgets and the course. The asset tests
examine these values, and a test of `piste.rs` compares the course with the
code. `build.rs` examines the GLB through
`replay::environment::validate_ski_environment`.

The exporter does not examine the terrain and the drifts against the baked
venue. Keep the terrain outside 92 m from the centre and the drifts away
from the course fencing.

### Ridge cards

`impostors.py` (`build_ski`) draws the three conifer variants as cards on
the slopes of the terrain, 120 m to 260 m from the centre, as the
far-bank tree line. It writes `impostor-ski-<variant>.png` and
`instances/impostor-ski-<variant>.xml`.

- **Ground.** A card has one position for all the tiers that show it. The
  rule is the rule of a tree: the foot of the card is at or below the
  ground of each of those tiers, by at most 0.8 m. The foot is 0.3 m below
  the lowest of those grounds. Thus the scatter does not use a site where
  the grounds of the tiers differ by more than 0.5 m. It draws sites from
  its seeded sequence until each tier has its count: 86, 65 and 55 cards
  for Low, Medium and High. The script refuses a table with a card that
  breaks the rule. The ground is the terrain triangles of
  `ski-environment.glb`. The script refuses a GLB whose terrain triangles
  are not the triangles of the open file. Thus run
  `cargo xtask blender ski-environment` first.
- **Rectangles.** The script writes `impostor-ski-cards.glb`: one rectangle
  for each variant, with the size of its image in metres, as the cards of
  the far bank. `build.rs` examines the GLB through
  `replay::environment::validate_ski_cards`.

The `skiImpostors` section of the manifest records the SHA-256 of the
source, thus run the script after each change to the file.

## BikeErg velodrome

`assets/replay/authored/velodrome.blend` is the source (ADR 0029). It was
modelled through the Blender MCP server; the steps are in
`tools/blender/velodrome.md`. `velodrome_track.py` is the geometry
of the track that the steps use: the 250 m lap, the transition curves and
the ruled surface of Stanoev (arXiv 2207.13556). It has no Blender import
and runs alone: `python3 tools/blender/velodrome_track.py` prints its
checks.

The root collection `rowplay-velodrome` holds six collections:
`velodrome-track`, `velodrome-hall`, `velodrome-props`, `velodrome-route`,
`velodrome-guides` (the curve that the bowl follows) and `velodrome-lights`
(the spot lights of the light bake). The script exports nothing from the
last two.

`export_velodrome.py` validates the file and writes `velodrome.glb` and
`velodrome-line.json` (the edges of the track and the box of the hall).
`PARTS` gives the objects that make each mesh of the GLB, and its budget:

| Mesh | Objects | Budget, triangles |
| --- | --- | ---: |
| `velodrome:track` | `velodrome:track` | 5,200 |
| `velodrome:infield` | `velodrome:infield` | 1,600 |
| `velodrome:wall` | `velodrome:wall`, `velodrome:boards` | 3,600 |
| `velodrome:tiers` | `velodrome:tiers` | 17,000 |
| `velodrome:seats` | `velodrome:seats` | 12,000 |
| `velodrome:shell` | `velodrome:shell` | 2,400 |
| `velodrome:steel` | `velodrome:structure`, `velodrome:rig`, `velodrome:rails`, `velodrome:rail` | 17,000 |
| `velodrome:cases` | `velodrome:cases`, `velodrome:doors` | 400 |
| `velodrome:lamps` | `velodrome:lamps` | 400 |

The GLB has 54,183 triangles. The Rust tests (`velodrome.rs`,
`asset_hashes.rs`) limit the total to 60,000.

Each object but `velodrome:lamps` must have the colour attribute `light`:
the baked light of the hall, a grey level. The script writes it as the
vertex colour (`COLOR_0`) of the mesh. The meshes have no materials, and
only the track has texture coordinates.

The script refuses these conditions:

- a collection or an object of the contract that is missing
- an object without the `light` attribute, but `velodrome:lamps`
- a track or a measuring line with a parent, a transform or a modifier:
  the route reads their mesh data, and the GLB has the evaluated mesh in
  world space
- a column of the track without its inner or its outer edge
- a face of the track that does not point up
- a measuring line that is not 250 m long within 5 cm, or that leaves the
  surface by more than 1 cm
- a banking outside 13° and 45° (half a degree each way)
- a mesh above its budget

To change the velodrome:

1. Open the file in Blender, change it and save it. The texture
   coordinates of the track are the lap in metres along the measuring line
   and the distance from the inner edge; keep them, the paint and the route
   use them.
2. After a change to the hall, to a luminaire or to the vertices of a
   mesh, bake the light again: step 22 of `tools/blender/velodrome.md`.
3. Run `cargo xtask blender velodrome`.

`build.rs` examines the GLB through `replay::velodrome::validate`, and the
tests of `velodrome.rs` examine the line against the GLB.

## Course dressing

`assets/replay/authored/rowing-dressing.blend` is the source. The steps in
`rowing_venue_steps/` made it, and [rowing-venue.md](rowing-venue.md)
describes them.
`export_dressing.py` validates it and writes `rowing-dressing.glb` and one
instance table for each furniture variant,
`instances/dressing-<variant>.xml`. The docstring of the script gives the
contract of the file and the limits of the venue: the open water, the terrain
contact, the float depth and the bridge.

The script also writes `rowing-course-line.json`, the centreline of the
course. `rowing_course.py` defines the line, the steps put the start,
the boards and the finish tower on it, and the collection `course-line` of
the source holds it. The export stops if a structure is not on its mark.
[rowing-venue.md](rowing-venue.md) describes the file.

The glTF extras give the material classes of each mesh and the kind of each
node. For a structure, they also give its shadow roles and its footprint.
The environment export reads the footprints from the GLB. Thus the two
sources agree.

After the export, the script reads the GLB again. It identifies the material
slot of each primitive by the sorted centroids of the triangles and records
the classes in primitive sequence. The scene gives one material to each
primitive in that sequence. The script refuses a primitive that it cannot
identify.

To change the dressing:

1. Change the step in `rowing_venue_steps/` and look at its renders.
2. Run `model.py` without `--only`. It writes the `.blend` file.
3. Run `cargo xtask blender dressing`, then `cargo xtask blender environment`.

The `dressing` section of the manifest records the SHA-256 of the file, the
triangle counts, the instance counts and the budgets. The asset tests
examine these values. `build.rs` examines the GLB through
`replay::dressing::validate_dressing`, converts it with balsam for the mesh
files only and generates `DressingScene.qml`:

- one `Model` for each structure, with its shadow roles and one material for
  each primitive
- one `Model` with instancing for each variant

Each instance table is in tier sequence. Thus `instanceCountOverride`
selects a prefix. `RowingDressing.qml` declares the eight class materials.

## SkiErg dressing

`assets/replay/authored/ski-dressing.blend` is the source.
`export_ski_dressing.py` validates it and writes `ski-dressing.glb` and
`instances/ski-dressing-floodlight.xml`. The file has the contract of the
course dressing, under the root collection `rowplay-ski-dressing` and the
prefix `dressing:ski:`. The script uses the mesh checks, the GLB writer, the
class matching and the extras of `export_dressing.py`.

The exporter refuses these conditions:

- a mesh or a tier above its budget
- a face below 4 m in the course or 0.3 m from its edges (the inner
  edge of the venue contract, the snow edge of `piste.rs`). The check cuts
  each triangle at 4 m and examines the part below it, thus it does not
  depend on the vertices or the edges of the face. A flat roof across the
  course at 3 m fails it.
- a span without a connected part that reaches beyond both edges of the
  course with their margins, thus a beam with its legs a half of the way
  across fails
- a base vertex or a floodlight that does not meet the ground of every
  tier. The ground of a tier is the highest of the snow plain at -0.02 m,
  its terrain and its drifts, in the triangles of the exported
  `ski-environment.glb` (as for the forest), not the quads of the `.blend`.
  `cargo xtask blender ski-dressing` reads the GLB in `authored/`.
- a floodlight in the course or in the plan of a structure

To change the dressing:

1. Open the file in Blender, change it and save it.
2. Run `cargo xtask blender ski-dressing`, which gives the course.

The `skiDressing` section of the manifest records the SHA-256 of the file,
the triangle counts, the instance counts, the budgets and the course.
`build.rs` examines the GLB through `replay::dressing::validate_dressing`
with the prefix of the pack and generates `SkiDressingScene.qml`, as for the
course dressing. The generated scene requires a material only for each
class that the pack uses. `SkiDressing.qml` declares the five class
materials.

## Athlete

`assets/replay/authored/rowplay-athlete.blend` is the source.
[docs/athlete.md](../../docs/athlete.md) gives the source, the contents of
the GLB, the measurements and the rules.

- The `.blend` file owns the geometry, UVs, materials, rig and weights.
  There is no script that generates a human.
- The source contains two objects only, `rowplayAthlete` and
  `rowplay-athlete-root`, in the rest pose with no action.
- The one animation is the set of SkiErg reference strokes.
  `skierg_stroke.py` holds their keys, and the exporter writes them into
  the GLB.

### Export

```sh
cargo xtask blender athlete \
  --source-sha256 81a3380ecb966477e6978745d15131d2f6babfb02ca17467a8178929e975e6b4
```

The command does these steps:

1. It exports two times, into `build/athlete-export` and
   `build/athlete-repeat`.
2. It makes sure that the two GLB files have the same bytes.
3. It validates the GLB with the athlete reader and the body solver of the
   replay.
4. It copies the GLB to the tracked path.

Give the SHA-256 of the reviewed source. Do not compute it from a file that
you did not review. To examine the committed GLB, run `export_athlete.py`
with `--output build/athlete-check/rowplay-athlete.glb` and compare the
result with the tracked file with `cmp`.

The `athlete` record of `MANIFEST.json` gives the Blender release of the
committed GLB. A different 5.x release can write different bytes. The export
gives the same bytes on each operating system, and with the `bpy` wheel of
the same release.

The exporter validates the source identity, the units and axes, the joints,
the inverse binds, the topology, the four normalized influences, the
material primitives in slot order and the absence of images and
extensions. It refuses a count above the triangle ceiling of ADR 0021.

### Baked look

`athlete_look.py` multiplies the look into the vertex colours of the export:
ambient occlusion, a skin tone, the brows, the shade of the hairline, the
lips and the irises. The source keeps its plain albedo. Qt multiplies a
vertex colour into the base colour of the material. Thus each feature is a
ratio below 1 against the skin, hair and eye colours of the light scheme.

The `athlete.look` record of `MANIFEST.json` holds those colours, and an
asset test compares them with `Theme.qml`. If the palette changes there,
export the athlete again and look at the face in the two schemes.

The core glTF material has no specular factor. Thus `build.rs` sets
`specularAmount: 0.5` on the skin material.

### Deformation

The committed source has the shoulder helpers and the corrective shapes of
[ADR 0025](../../docs/decisions/0025-deformation-block-in-the-frame.md).
The eight shape keys come after `Basis`, in the order of ADR 0025.

The key of a shape is the `rowplayCorrectiveKey` property of the bone that
the shape corrects, as `x, y, z, w`.

`athlete_correctives.py` derives the shapes from the weights and the keys
and saves them into the source. After each weight change, run the script.
Then export with the SHA-256 that the script prints.

```sh
blender -b --factory-startup --python-exit-code 1   assets/replay/authored/rowplay-athlete.blend   --python tools/blender/athlete_correctives.py
```

`--keys KEYS.json` sets the keys first, as a map from shape name to
quaternion. `--output` saves to a different path. This command prints the
rotation of each joint at its deepest pose:

```sh
cargo test --release -p rowplay-viewmodel --test athlete_deformation -- --ignored --nocapture print_the_deepest_poses
```

Run `print_the_deformation_table` in the same way to print the measurements
of the skin. `ROWPLAY_ATHLETE_GLB` gives it a different export.

The exporter measures the hand and foot constants of
[docs/athlete.md](../../docs/athlete.md) on the source. `digitFlesh`
gives three values in metres for each digit: `intermediate`, `distal` and
`pad`. The validator refuses a value that is absent, extra or not in the
range 2 mm to 30 mm.

## Budgets

The Rust tests examine the hashes, the inventory, the placement radii and
the budgets. [docs/assets.md](../../docs/assets.md) gives the budgets.
`build.rs` examines each instance table in `instances/` with
`replay::instance_table`.

## Limits of the Qt importer

- The run time uses `PrincipledMaterial` for base colour, roughness,
  metalness, normal strength and clearcoat.
- balsam drops emissive strength, sheen, `KHR_materials_specular` and WebP.
  Draco and meshopt fail. Do not use them in this pipeline.
- The pack uses no transmission and no KTX2.
- KTX1 is only the light probe format of Qt.
- The generated material sets back-face culling, because a Blender material
  is double-sided by default.

## Previews

The build renders `buoy-contact-sheet.png`, `shell-contact-sheet.png` and
`shell-details.png` into `build/previews/`, which Git ignores. The previews
are not evidence. The captures of the application come from the gate walk.
