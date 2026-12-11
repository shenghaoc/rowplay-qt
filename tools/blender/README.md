# Blender asset pipeline

Direction C (overcast championship morning) is canonical. Blue-hour overcast is
the dark companion. Direction A is only a restrained depth reference; B is only
a Low-tier simplification reference. See ADR 0016. The rowing sky is not in
this pipeline: Qt draws it from `qml/RowPlay/Replay/rowing-sky.frag`.

## Build

The pipeline targets Blender 5: any 5.x release, never a named minor or
patch, and never Blender 4 or older. The entry points and `cargo xtask
blender` check the major only and refuse anything else. Where no package
manager offers a 5.x build, use one from blender.org.

Source `.envrc` for Qt 6.12.1, then:

```sh
cargo xtask blender assets        # the whole authored pack
cargo xtask blender shell         # the shell and oars alone (Phase 2)
cargo xtask blender ski-pole      # the SkiErg pole alone (Phase 6)
cargo xtask blender water         # the water normal alone (Phase 3)
cargo xtask blender environment   # export the environment from its .blend (Phase 3)
cargo xtask blender impostors     # the far bank's tree line, from the environment's .blend
cargo xtask blender dressing      # export the course dressing from its .blend (Phase 4)
cargo xtask blender sport-skies   # the SkiErg and BikeErg skies alone (issue #67)
cargo xtask blender athlete --source-sha256 ...   # the athlete from its reviewed .blend (Phase 5)
```

The task finds Blender through the `BLENDER` environment variable, then
`blender` on `PATH`, then the OS's standard install locations (Windows:
`Blender Foundation\Blender 5*` under Program Files; macOS:
`/Applications/Blender.app/Contents/MacOS/Blender`), and accepts any
Blender 5.

Each `--only` mode rebuilds one part and re-pins just its files in
`MANIFEST.json`, so the other assets keep the bytes of the machine that made
them.

Every part runs Blender in the background with factory startup,
`PYTHONHASHSEED=0` and `--python-exit-code 1`, so a Python exception fails
the run. `build_all.py`
rebuilds the entire new authored pack, including the rower's two skies and
the four SkiErg and BikeErg skies, their Qt-prefiltered probes, the water normal map, buoy mesh, placement records and hash manifest.
The pre-existing vendored athlete/equipment/venues remain governed by their
existing vendor scripts; this target does not silently replace them.

MANIFEST.json records the Blender release each part was built with (its
`blender` fields). Qt/balsam: 6.11.2. The original generation run was Linux; subsequent native Mac runtime acceptance
is recorded in `docs/blender-audit.md` (no Blender regeneration on the Mac). Randomness uses seed 20260926; CPU Cycles
and one render thread bound preview variability. Cross-version byte identity
is not assumed: changing Blender, Qt or the probe baker's GPU/backend requires
regeneration and review. The reproducibility check here uses llvmpipe for both
independent builds.

Blender can emit the same opaque mesh with different triangle ordering.
`canonical.py` normalises triangle order and cyclic vertex order without
reversing winding or changing any vertex attribute. It refuses non-opaque
primitives, where draw order could matter. Its supported input is deliberately
one unextended opaque mesh primitive/material with an embedded buffer and
disjoint, tightly packed views. Mixed primitives, transmission/extensions,
index/attribute aliasing and out-of-view indices fail before writing.
The shell pack uses `canonicalize_pack`, the same contract applied to every
primitive of a multi-mesh pack, then `bound_attributes`. Blender writes one
index accessor for primitives of identical topology (the dressing's boxes and
posts, whatever their vertices), so `canonicalize_pack` sorts a shared index
accessor once and requires every primitive sharing it to hold the vertex
count it addresses. That writes min/max
on every vertex attribute: Blender's exporter bounds only POSITION, and the
V3 rules the app enforces require finite bounds on every attribute.

`common.py` owns metre units and the Blender Z-up to glTF Y-up conversion.
One glTF unit is one Qt scene metre; there is no 100x import scale. Qt built-in
Rectangle is 100 units wide, explicitly accounted for by `RowingWater.qml`.

## SkiErg and BikeErg skies (issue #67)

`sport_skies.py` computes the four skies Qt Quick 3D's
`ProceduralSkyTextureData` would generate at run time: SkiErg and BikeErg,
each in the light and the dark scheme (the replay loads these committed
probes instead, issue #67). It reimplements the formula of Qt 6.11.3's
`proceduralskytexturedata.cpp` (the sRGB conversion, the horizon-to-top and
ground curves, the one-degree sun disc and its 100-degree glow, the
generator's defaults) at the replay's Medium size, 1024 by 512, from the
inputs the replay passed: the web venue palette's sky colours and the sun's
elevation and azimuth from the key light's offset. The look is Qt's, not a
redesign.

`build_all.py --only sport-skies` writes each sky through Blender's image API
as a linear Radiance HDR (`sky-<sport>-<scheme>.hdr`), with the image set to
Non-Color: Blender sRGB-encodes a float image saved with its default
"Linear Rec.709" setting. It reads every HDR back and refuses one that
differs from the computed radiance by more than RGBE's 8-bit precision. Then
`probes.py` bakes each with balsam and compacts it into
`sky-<sport>-<scheme>.ktx`, as for the rower, and the run re-pins the eight
files and records the inputs under `sportSkies` in `MANIFEST.json`.
`crates/rowplay-viewmodel/tests/baked_sky_inputs.rs` compares those inputs
with `rowplay_viewmodel::replay::palette`. `sport_skies.py` keeps its own
copy of those inputs in `SKIES`, so regenerating alone records the old values
again. When the palette changes, the test fails until the matching `SKIES`
entries carry the new values and the skies are regenerated:

```sh
cargo xtask blender sport-skies
```

balsam needs a display for its OpenGL context. On a headless Linux machine,
wrap the command in `xvfb-run -a` (with `LIBGL_ALWAYS_SOFTWARE=1`, llvmpipe).
Without the Blender application, PyPI's `bpy` module runs the same script.
Install a Blender 5 wheel, into a Python it supports:

```sh
python3 -m venv /tmp/bpy && /tmp/bpy/bin/pip install "bpy==5.*"
PYTHONHASHSEED=0 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a /tmp/bpy/bin/python \
  tools/blender/build_all.py -- --only sport-skies --balsam "$(qmake -query QT_HOST_BINS)/balsam"
```

The committed skies were made that way on Linux (the `bpy` release
MANIFEST.json records, Qt 6.11.3 balsam, llvmpipe). Two runs gave identical
bytes.

The probes have 128 px faces, where Quick 3D's run-time prefilter makes
512 px ones. So the sky box's horizon line is softer than a run-time sky's,
and the rest of the sky matches within delta 3 (ADR 0016, "The SkiErg and
BikeErg skies").

## Shell and oars (Phase 2)

`shell.py` generates `rowing-shell.glb`, the single scull and its sculls: the
hull, canvases, cockpit, gunwales, riggers, oarlocks, sliding seat and tracks,
foot stretcher, fin, and the oar with its shaft, grip, button, sleeve and
hatchet blade. It is a procedural asset under ADR 0016's source rule, so the
script is its source and no `.blend` is committed. Every dimension that binds
to the rig is named after the Rust constant it must match: the 7.8 m shell,
the oarlock pivots, the grip the hands close on, and the blade leaf's origin.

- **Contract.** The pack carries the V3 pack's three rowing template roots and
  the blade leaf. They use the same node names, material roles and composite
  rules. `build.rs` checks this against the vendored pack on the exact bytes
  balsam converts (`rowing_shell::validate_rowing_shell`), and recounts the
  triangles as drawn: the boat and seat once, the oar rig and blade once per
  side. The app hides the V3 pack's rowing nodes and walks these instead.
  The V3 pack stays vendored and pinned.
- **Fit.** The seat, rails, floor and stretcher were fitted in Phase 2 to
  the athlete the app drew then, skinned
  with the replay's own pose frames over one stroke; the fit is recorded
  in `docs/blender-audit.md`, "Phase 2". Phase 6 fits the boat to the athlete.
  The generator refuses a cockpit part that pokes through the hull at any seat
  position, and a fin that shows above the water at the top of the bob.
- **Left blade.** The blade has a handedness. The app reflects the left leaf
  in its own z and gives it a front-face-culled copy of the paint material.
  `docs/qt-bridges-notes.md` explains why double-sided would be wrong.
- **Wet band.** The hull's vertex colours scale the carbon material's roughness
  (red) and clearcoat roughness (green) toward the waterline. There is no
  texture and no UV set; parts without the colour attribute are unaffected.
- **Budget.** `build_all.py` refuses more than 60,000 triangles as drawn
  before export, and `build.rs` refuses it again from the GLB.

`cargo xtask blender shell` rebuilds only this pack and re-pins it in `MANIFEST.json`
(its `shell` section records the Blender version and the triangle counts). The
other authored assets keep their Linux build. The committed shell was
generated on macOS (Blender 5.3.0, 2026-12-11; `ASSET_PROVENANCE.md` names
the platform); two independent builds on one platform are byte-identical,
and a build on another platform differs in a few floats' last bytes. The
previews are `build/previews/shell-contact-sheet.png` (top, side, front and
three-quarter views, posed as the app clones the oars) and
`build/previews/shell-details.png` (close-ups).

## SkiErg pole (Phase 6)

`ski_pole.py` (procedural) draws the SkiErg pole at the solver's length,
under the V3 pack's three pole leaves' names and roles. The grip is the V3
pack's grip leaf, read from `rowplay-rigs-v3.glb` and carried at the size
the scene used to fit it to, strap ring included; the shaft runs from the
hand's channel centre to the solver's tip, and the basket's plate stands
`POLE_BASKET_RISE` (26 mm) above the tip. Each leaf's origin is the channel
centre, so the scene draws it at the pole's root, unscaled. `validate()`
refuses a pole whose tip, strap top, basket or FIS length (tip to strap
top, 83 % of the athlete's stature) is off, and `build.rs` checks the GLB
again through `ski_pole::validate_ski_pole`. Budget: 2,000 triangles (704
drawn). `cargo xtask blender ski-pole` rebuilds it and re-pins it in
`MANIFEST.json` (`skiPole`).

## Environment and water (Phase 3)

**Water** (`water.py`, procedural). A periodic height field on an 8 m tile:
360 integer wave vectors from a wind-sea spectrum, 6 cm to 2.8 m, spread about
a 28-degree wind with a second direction 74 degrees away, and an 18 % seeded
amplitude variation. The slopes are scaled to an RMS of 0.11, chosen in Qt
(`docs/blender-audit.md`, "Phase 3"). `RowingWater.qml` repeats the tile every
8 m: it is fixed in the world and never scrolls. `build_all.py` writes the
normals through Blender's image API.

**Environment** (a modelled asset: `assets/replay/authored/rowing-environment.blend`
is its source, MIT). `export_environment.py` does not model; it opens the
file, validates it and writes `rowing-environment.glb` (one mesh per part,
vertex colours, no materials) and `instances/vegetation-<variant>.xml`, one
Qt instance table per variant (one instance per line, sorted by tier). The
file's contract:

- a collection `rowplay-environment` holding `land` (`environment:row:terrain`,
  `far-bank`, `woodland`), `vegetation-variants` (the six variants) and
  `vegetation-low` to `vegetation-ultra`;
- every mesh named like its object, unparented, with an identity world
  transform (delta transforms and constraints count) and no modifier, and
  carrying a point colour attribute `Col` (the albedo, linear);
- every instance a linked duplicate of a variant, turned about +Z only, scaled
  uniformly, tinted by its object colour, and in exactly one tier collection.
  An instance shown at Medium sits in `vegetation-medium` and also shows at
  High and Ultra. The placements are read from its location, Z rotation and
  scale, so its world transform must agree with them to 1 mm.

It refuses:

- a part over its budget, or a tier over its instance or triangle count;
- a variant with no Low instance;
- land at or above the water inside 36.2 m, checked on every triangle, not
  only at its vertices (the outer buoy ring is at 33.3 m);
- anything planted inside one of the course dressing's structures. The
  footprints are annular sectors read from the dressing GLB's node extras.

**The far bank's tree line** (`impostors.py`, generated from the same
file). The ridge is 240 to 300 m from the basin's centre, where a tree is a
silhouette, so it is drawn as cards. The script draws three of the file's
tree variants from the side into `impostor-<variant>.png` (16 texels a
metre, vertex colours shaded by how far each surface faces the sky, coverage
as alpha) with its own rasteriser, so no renderer is involved and a rerun
gives the same bytes. It then scatters the cards over the ridge from a
fixed seed, in noise-clustered woods, standing on the far bank's surface and
facing the basin's centre, and writes one tiered instance table per variant
(`instances/impostor-<variant>.xml`). A row's scale is the card's size in
metres over 100, because the scene draws Qt's 100-unit `#Rectangle`. Poplars
are left out: at that distance they read as spikes above the canopy. Run it
again after any change to the environment's file: the asset tests compare
the SHA-256 the manifest's `impostors` section records with the file's.

To edit the environment, open the file in Blender, change it (sculpt the
bank, move or re-tier a tree, retint an instance), save it, and run
`cargo xtask blender environment`. The manifest's `environment` section then records the
file's SHA-256, the triangle counts, the instances per variant and tier, and the
budgets; the asset tests check all of them, recount the triangles from the
GLB and pin every budget. `build.rs` checks the GLB itself
(`replay::environment::validate_environment` in rowplay-viewmodel): the nine
meshes on flat, untransformed nodes, triangle lists with vertex colours, and
no materials. Two things trip the exporter:

- **Shared topology.** Blender's exporter shares identical index buffers
  between meshes, which `canonical.py` refuses, so each variant needs its own
  topology.
- **Icosphere subdivisions.** `bmesh.ops.create_icosphere` counts them from
  one: 3 is 320 faces.

## Course dressing (Phase 4)

**Dressing** (a modelled asset: `assets/replay/authored/rowing-dressing.blend`
is its source, MIT). `export_dressing.py` does not model; it opens the file,
validates it and writes `rowing-dressing.glb` (one mesh per structure and
per furniture variant, its primitives split by material class, vertex
colours, no materials; its glTF extras give each mesh's classes and each
node's kind and, for a structure, its shadow roles and footprint) and
`instances/dressing-<variant>.xml`, one Qt instance table per furniture
variant (one instance per line, sorted by tier). The file's contract:

- a collection `rowplay-dressing` holding `structures` (the fourteen in
  `STRUCTURES`: the finish tower, the start jetty, the launch and coaching
  pontoons, the course bridge, the clubhouse, boathouse and regatta office,
  the wetland boardwalk and hide, the three distance boards, the island),
  `furniture-variants` (the six in `VARIANTS`: bollard, bench, life-ring,
  flagpole, trestle-hull, finish-buoy) and `furniture-low` to
  `furniture-ultra`;
- every structure a mesh named like its object, modelled where it stands,
  unparented at the identity world transform, without modifiers, with a
  point colour attribute `Col` and material slots named `paint`, `timber`,
  `metal`, `glass`, `float` or `ground` (each used by a face); every variant
  the same, modelled at the origin;
- every furniture instance a linked duplicate of a variant, turned about +Z
  only, scaled uniformly (0.5 to 2), tinted by its object colour, in exactly
  one tier collection, and where its own transform channels put it.

It refuses: a structure or variant over its budget, or a tier over its
instance or triangle count; anything solid inside the lane band (r 22.8 to
33.6 m, the buoy rings and the blades' reach) below the bridge's 4.2 m
clearance; a land structure whose base does not meet the Phase 3 terrain
(read from `rowing-environment.blend`) within -0.5 and +0.45 m, or that
reaches deeper than a driven pile; a water structure whose floats are not
0.2 to 0.6 m under the water or that is grounded; a bridge that does not
land on the bank; an island outside 16.5 m; a plant (the vegetation's
instance tables) inside a structure's footprint, or on the island's beach.
The footprints are annular sectors from the structures' vertices, and the
environment's export reads them back from the GLB's extras, so the two
sources agree.

After export it reads the GLB back and matches every primitive to its
material slot by the sorted centroids of its triangles, which survive the
export and the canonicalisation unchanged, and records the classes in
primitive order in the mesh's extras: the scene passes one material per
primitive in that order.
An unmatched or ambiguous primitive refuses the export.

To edit the dressing, open the file in Blender, change it (move a
bollard to another tier, re-plank a deck, reshape the tower), save it, and
run `cargo xtask blender dressing`. The manifest's `dressing` section then records
the file's SHA-256, the triangle counts, the instances per variant and tier,
and the budgets; the asset tests check all of them, recount the triangles
from the GLB and pin every budget. `build.rs` checks the GLB and reads its
extras (`replay::dressing::validate_dressing` in rowplay-viewmodel),
converts it with balsam for its mesh files alone, and generates
`DressingScene.qml`: one Model per structure with its shadow roles and one
material per primitive, one instanced Model per variant whose
`FileInstancing` table is sorted by tier so `instanceCountOverride` selects
a prefix; a variant with no instance at a tier is hidden by a binding.
`RowingDressing.qml` declares the six class materials.

## Outputs and budgets

Committed build outputs live in `assets/replay/authored/`, with their hashes in
`MANIFEST.json`. Every placement set is a Qt Quick 3D instance table under
`instances/` (`common.instance_table`), one instance per line: the buoys
(`course.xml`), each vegetation variant and each furniture variant.
`build.rs` checks each with `replay::instance_table` and converts it with
Qt's `instancer` tool into the binary table `FileInstancing` loads. The
environment's and the dressing's `.blend` sources are pinned there too. The outputs are MIT
common assets and these scripts are GPL-3.0-or-later tooling (ADR 0002). Previews and Qt's full-resolution intermediate probes go under
gitignored `build/`. No downloaded texture or third-party logo is required;
the two `.blend` files are the environment's and the dressing's own sources. Generated source provenance is in `ASSET_PROVENANCE.md`.

| Asset | Limit |
| --- | --- |
| Shell plus oars | 60,000 triangles as drawn; 1K PNG textures (none used) |
| Each new environment prop | 5,000 triangles, 1K textures |
| Environment terrain / far bank / woodland (Phase 3) | 16,000 / 8,000 / 6,000 triangles |
| Each vegetation variant (Phase 3) | 800 triangles; no textures |
| Vegetation instances, Low / Medium / High / Ultra | 100 / 200 / 300 / 400 |
| Vegetation triangles drawn, Low / Medium / High / Ultra | 60k / 90k / 120k / 150k |
| Far-bank cards, Low / Medium / High / Ultra | 500 / 750 / 1,000 / 1,000 cards, two triangles each |
| Far-bank card images, all three | 131,072 texels; 262,144 bytes with their tables |
| Each dressing structure / all structures (Phase 4) | 5,000 / 30,000 triangles; no textures |
| Each furniture variant (Phase 4) | 600 triangles |
| Furniture instances, Low / Medium / High / Ultra | 10 / 40 / 80 / 120 |
| Furniture triangles drawn, Low / Medium / High / Ultra | 4k / 10k / 20k / 30k |
| Water detail | 512 square, periodic tangent-space normal PNG |
| Sky source | 512 x 256 linear HDR (the rower's); 1024 x 512 (SkiErg and BikeErg, Qt's Medium procedural sky) |
| Runtime IBL | 128 square per face, six Qt-prefiltered levels |
| Entire authored pack | 13 MiB (4 MiB before Phase 3, 6 MiB before Phase 4, 8 MiB before the SkiErg and BikeErg skies) |
| Entire replay inventory | 100 MiB (ADR 0011) |

Athlete/contact work is Blender Phase 5
([ADR 0017](../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md),
superseding ADR 0016's athlete consequence).
[ADR 0021](../../docs/decisions/0021-reviewed-cc0-athlete-source.md) records
the accepted Route 3A source exception and **60,000 exported-triangle target /
75,000 hard ceiling** for the entire athlete. Reject exports above 75k;
60,001–75,000 needs measured justification. Regional allocations are guidance,
not independent hard caps or minimums; the old 40k proposal is inactive.
Phase 5 is merged; what remains of it is tracked in
[#259](https://github.com/shenghaoc/rowplay-qt/issues/259). There is one athlete, the modelled
one, and the app draws it (ADR 0022); git history holds the Phase 5.1–5.3
audit input it replaced. Follow the
[Phase 5 rules](../../docs/blender-phase5-athlete-rebuild.md#rules-and-what-remains).
The final reviewed `.blend` owns anatomy, rig/helpers and all new skin weights.
The exporter validates/exports it; no Python body generator or region-scaling
adaptation of the old athlete is authorized. Ordinary builds consume the committed GLB. Native deformation acceptance must precede final actual-skin
contact calibration; keep the corrected Phase 5.0 equipment/reference fixed.
[ADR 0016](../../docs/decisions/0016-authored-overcast-lighting.md) still governs
Blender source-of-truth rules;
[ADR 0002](../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs asset licensing and provenance.

Export checks mesh triangles; generation enforces the
pack size; Rust tests verify hashes, inventory, placement radii and budgets.
The course buoys are 256 instances of one shared mesh, not a combined mesh,
and the furniture 24 instances of six.

`probes.py` validates Qt's exact KTX layout before independently box-reducing
every mip. The little-endian RGBA16F 512-square, six-face/six-level layout,
version-1 Qt baker metadata and complete payload length are pinned explicitly;
new baker output requires review. All supported face sizes are four-byte aligned,
so KTX1 face/mip padding is zero. Simply dropping large mips would relabel
roughness and is wrong. See the source-first closeout in `docs/blender-audit.md`.
Runtime loads the prefiltered KTX directly. PNG normal maps are uncompressed
glTF-compatible inputs; Draco, meshopt and KTX2 are not used.

Low/Medium use key strengths 0.85 (light) / 0.5 (blue hour) with no shadows.
High/Ultra use 1.2 / 1.4 so the shadow signal remains readable above the
unchanged gate floor under the brighter IBL. Exposure and sky assets do not
change across tiers. This is an intentional tier approximation, not a different
time of day; subsequent Apple M5/Metal acceptance is recorded in
`docs/blender-audit.md`.

## Importer compatibility

Importer compatibility was measured with a scratch conversion probe:
Linux balsam 6.11.2 keeps a generated GLB's clearcoat, transmission, IOR
and PNG normal map as Qt material properties. The shipped athlete
also converts to a Qt Skin with joints and is exercised by the gate walk's
replay captures.
The runtime uses PrincipledMaterial for base colour, roughness, metalness,
normal strength and clearcoat; no transmission is needed by this pack.

The previous-machine report says morph targets survive; emissive strength,
sheen, KHR_materials_specular and WebP are dropped; Draco and meshopt fail.
Those optional paths have not been revalidated here and are not permitted
inputs to this pipeline. KTX1 is used only as Qt's own prefiltered light probe,
not as a glTF texture extension; KTX2 is not used or claimed supported.
The generated material explicitly enables back-face culling (Blender defaults
to double-sided materials). No macOS compatibility claim is made by this run.

Qt's [IBL documentation](https://doc.qt.io/qt-6/quick3d-ibl.html) describes
offline probe baking. The [file instancing documentation](https://doc.qt.io/qt-6/qml-qtquick3d-fileinstancing.html)
describes the instance-table XML and binary that the course, vegetation and
dressing load. Blender's
documentation endpoint was unavailable during that session; API names were
checked against runtime RNA and the shipped glTF exporter instead.

## Previews

The build renders preview sheets into gitignored `build/previews/`: a
four-view buoy contact sheet, and the shell's contact sheet and close-ups
("Shell and oars" above). They are for looking at, never evidence: the app's
own captures come from the gate walk, as CI uploads them.

## Phase 5.4 modelled athlete

The authoritative source is `assets/replay/authored/rowplay-athlete.blend`,
with the exact approved CC0 base under `authored/sources/`. See ADR 0021 and
ASSET_PROVENANCE.md for the narrow CC0 + MIT exception. The saved .blend owns
geometry, UVs, materials, rig and weights; **there is no human generator**.
Phase 5 is merged; the final acceptance of its look, the Layer C items
still open and the other remaining defects are tracked in
[#259](https://github.com/shenghaoc/rowplay-qt/issues/259).
`docs/blender-phase5-athlete-rebuild.md` records the measurements and the
rules.

Use the reviewed source SHA recorded in the recipe below. MANIFEST.json's
`athlete` record names
the Blender release the committed GLB was exported with. The
exporter requires Blender 5 (any 5.x release) and refuses anything else;
within Blender 5 another release may still write other bytes, so compare an
export with the committed GLB (below) before replacing it, and the record
notes the release when you do. PyPI's `bpy` wheel of the same release gives
the same bytes as the Blender application: the repeat export below was
byte-identical with either (Linux, 2026-12-07). The export writes the same
bytes on every OS (Windows, 2026-12-09).

The source holds exactly two objects, `rowplayAthlete` and
`rowplay-athlete-root`, saved in the rest pose with no action. The body is
posed in Rust (ADR 0022), so the source carries no animation of its own;
the one exception is the SkiErg's reference strokes, keyframed here and
carried in the GLB as glTF animation that Rust samples and Qt never plays
(ADR 0022's amendment).

The export multiplies the athlete's look into its vertex colours
(`athlete_look.py`, called by the exporter; the source keeps its plain
albedo): short-range ambient occlusion in the rest pose, a skin tone, the
brows, the hairline's shading, the lips and the irises. It adds no
triangle, material, image or shader. Qt multiplies a vertex colour into the
material's base colour, so each feature is a ratio below one, taken against
the light scheme's skin, hair and eye colours. MANIFEST.json's
`athlete.look` records those, and an asset test compares it with
`Theme.qml`: a palette change there means exporting again and looking at
the face in both schemes. The skin's specular is not in the GLB: glTF's
core material has no such factor, so `build.rs` sets `specularAmount: 0.5`
on the skin's material when it binds the athlete's roles.

Pass the source SHA explicitly, rather than hashing arbitrary newly edited
bytes to bless them. The export goes to a staging directory, keeping the
basename: the exporter writes the GLB before it validates it, so a failed
export never replaces the tracked GLB. Without `--output` it writes
`build/athlete-export/rowplay-athlete.glb`.
`cargo xtask blender athlete` runs the whole procedure — two staged exports,
a byte-for-byte repeat check, the replay's own athlete and body-solver
validation of the staged GLB (the reference strokes' pivots and joint ranges
included), then the copy over the tracked GLB:

```sh
cargo xtask blender athlete \
  --source-sha256 c80759d5c39e34e659cce454c94a218773bc42faf51d00e948f02638db6444c5
```

To check the committed GLB instead, export once into a staging directory
(`--output build/athlete-check/rowplay-athlete.glb`) and `cmp` it with the
tracked file.

The exporter accepts the deformation parts of
[ADR 0025](../../docs/decisions/0025-deformation-block-in-the-frame.md),
each optional as a whole; the committed source has both.

- **Shoulder helpers:** bones `athleteLeftShoulderHalf` and
  `athleteRightShoulderHalf`, each a child of its clavicle and resting on
  its upper arm.
- **Corrective shapes:** shape keys `correctiveLeftElbow`,
  `correctiveRightElbow`, `correctiveLeftKnee`, `correctiveRightKnee`,
  `correctiveLeftWrist`, `correctiveRightWrist`, `correctiveLeftShoulder`
  and `correctiveRightShoulder`, in that order after `Basis`: relative to
  it, at value 0, with no vertex group. They are exported as position-only
  sparse morph targets on all eight primitives, named in the mesh's
  `extras.targetNames`. No vertex may move more than 30 mm.
  `canonical.py` accepts sparse accessors for morph targets only.
- **Their keys:** each shape's key is the `rowplayCorrectiveKey` property
  of the bone it corrects (forearm, lower leg, hand, upper arm): that
  joint's rotation relative to its parent at the pose the shape is whole
  at, `x, y, z, w`. The exporter writes the eight beside the shapes' names,
  as the mesh's `extras.correctiveKeys`, and Rust weighs each shape by its
  key.

`athlete_correctives.py` derives the eight shapes from the source's weights
and keys and saves them into the source. The shapes depend on the weights,
so run it after any weight change, then export with the SHA-256 it prints.
A second run on its own output writes the same bytes.

```sh
blender -b --factory-startup --python-exit-code 1   assets/replay/authored/rowplay-athlete.blend   --python tools/blender/athlete_correctives.py
```

`--keys KEYS.json` sets the keys first (shape name to quaternion), and
`--output` saves elsewhere. A key is read off the pose the shape should be
whole at: `cargo test --release -p rowplay-viewmodel --test
athlete_deformation -- --ignored --nocapture print_the_deepest_poses`
prints each joint's rotation at its deepest pose and at the eleven judged
phases. `print_the_deformation_table`, run the same way, prints what the
skin then measures; `ROWPLAY_ATHLETE_GLB` points it at another export.

The exporter validates source identity, metres/axes/root, the 19 semantic
bones and 32 hand helpers and their hierarchy, inverse binds, closed
topology, slivers, four normalized influences, eight material primitives,
UV/albedo and no image dependencies/extensions. It rejects >75,000 triangles
and reports the 60,000 target separately, with the other source
measurements, on standard output. Normal builds use the committed GLB and
need no Blender.

Everything the app needs is in the GLB (`rowplay_viewmodel::replay::athlete`
reads it). Joints, rest transforms, inverse binds and material parameters
are glTF's own. A joint's role is its name: each of the 19 semantic bones
is `athlete` and its role (`athleteLeftForearm`), each of the 32 hand
helpers `athlete` and its hand, digit and segment
(`athleteLeftIndexDistal`, with `athleteLeftFingers` for a hand's finger
carrier). The constants measured on the source are the glTF `extras` of the
joints they belong to:

| Joint | Its `extras` |
| --- | --- |
| `athleteLeftHand`, `athleteRightHand` | `palmContact`, `palmNormal`, `longAxis` and `curlAxis` and the five fingertip lengths (`tipLengths`), measured on the source's bones, and `digitFlesh`: each digit's flesh at its intermediate and distal joints and its pad, measured on the mesh (below) |
| `athleteLeftFoot`, `athleteRightFoot` | `soleContact`, measured on the source's foot bone |

`digitFlesh` is how deep each digit's bone lies under its palm-side skin:
the offset the grip closure keeps between a digit's bone points and a grip
(Layer C step A). Per hand and digit it gives three stations, in metres,
truncated to the micrometre:

- `intermediate` and `distal`: at the head of the digit's intermediate and
  distal helper bones, the distance from the bone's axis to the skin along
  the bone's palm side, its local −Z, the side the helpers flex toward.
- `pad`: the deepest of 65 such distances spaced evenly along the distal
  bone, from its joint to the tip (the fingertip length). The export prints
  where along the bone each pad was found (`digitFleshPadAt`).

Each distance is a ray cast in the rest pose against the triangles of the
digit's own face set, and the first crossing must
leave the flesh, or the export fails. The validator refuses a station
missing, extra or outside 2 to 30 mm. The two hands
agree within 0.5 mm; they differ by 0.24 mm at most (the ring finger's
pad).

The gate walk's own replay captures and assertions are what exercises the
drawn athlete.

### Skin atlas and detail maps (athlete look pilot)

The skin's material takes two maps that `crates/rowplay-app/build.rs` binds
(the GLB stays image-free): `athlete-skin-normal.png` (tangent-space
normal, +Y) and `athlete-skin-surface.png` (ambient occlusion in red, a
roughness factor in green). Neither holds colour, so the theme's skin
colour and the ghost draw as before. They cover the head and the right hand;
the rest of the atlas is flat.

`athlete_uv.py` lays the skin out in one atlas, in the source. It changes
UVs only and refuses any other difference. It is not idempotent (the limbs
keep the base's islands, which it reads), so it runs on the source as it
was before its last run, `git show <commit>:assets/replay/authored/rowplay-athlete.blend`
with SHA-256 `2bb7494e2f50a3027d9deeafc7914b558bdb43f169ce99aa6a7967f17e2b966e`:

```sh
blender -b --factory-startup --python-exit-code 1   assets/replay/authored/rowplay-athlete.blend   --python tools/blender/athlete_uv.py -- --save
```

Then export the athlete with the SHA-256 of the saved source (above), and
bake the maps from it:

```sh
blender -b --factory-startup --python-exit-code 1   assets/replay/authored/rowplay-athlete.blend   --python tools/blender/athlete_detail.py -- --output assets/replay/authored
```

`athlete_detail.py` makes the high-detail head and hand itself, at each
run: the skin's faces subdivided three times, then moved along their
normals by modelled features (brow ridge, lid creases, nasolabial fold,
philtrum, lips, neck tendons; knuckles, joint wrinkles, nails, dorsal
tendons, palm creases). It bakes without a renderer, in the tangent frame
Qt Quick 3D builds for a mesh without tangents, and the same source gives
the same bytes. Pin the two maps in `MANIFEST.json` by hand (`files` and
the athlete record's `skinDetail`); the asset tests check both.

Two things the atlas must keep, which the tool checks: every drawn triangle
of the skin has area in UV (Qt takes the tangent from the UVs'
derivatives, and a triangle without area draws as noise), and on the head
and hands no face reaches across its neighbours' texels.
