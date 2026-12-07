# Blender asset pipeline

Direction C (overcast championship morning) is canonical. Blue-hour overcast is
the dark companion. Direction A is only a restrained depth reference; B is only
a Low-tier simplification reference. See ADR 0016.

## Build

Source `.envrc` for Qt 6.11.2, then:

```sh
make blender-assets BLENDER="$HOME/opt/blender-5.2.1-linux-x64/blender"
# macOS: BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
make blender-shell BLENDER=...   # the shell and oars alone (Phase 2)
make blender-water BLENDER=...   # the water normal alone (Phase 3)
make blender-environment BLENDER=...   # export the environment from its .blend (Phase 3)
make blender-dressing BLENDER=...   # export the course dressing from its .blend (Phase 4)
make blender-sport-skies BLENDER=...   # the SkiErg and BikeErg skies alone (issue #67)
```

Each `--only` mode rebuilds one part and re-pins just its files in
`MANIFEST.json`, so the other assets keep the bytes of the machine that made
them.

The target uses factory startup and `--python-exit-code 1`. `build_all.py`
rebuilds the entire new authored pack, including the rower's two skies and
the four SkiErg and BikeErg skies, their Qt-prefiltered probes, the water normal map, buoy mesh, placement records and hash manifest.
The pre-existing vendored athlete/equipment/venues remain governed by their
existing vendor scripts; this target does not silently replace them.

Blender tested here: 5.2.1 LTS, Linux, build `9e2066aef7ef`. Qt/balsam: 6.11.2.
The original generation run was Linux; subsequent native Mac runtime acceptance
is recorded in `docs/blender-audit.md` (no Blender regeneration on the Mac). Randomness uses seed 20260926; CPU Cycles
and one render thread bound preview variability. Cross-version byte identity
is not assumed: changing Blender, Qt or the probe baker's GPU/backend requires
regeneration and review. The reproducibility check here uses llvmpipe for both
independent builds.

Blender 5.2.1 can emit the same opaque mesh with different triangle ordering.
`canonical.py` normalises triangle order and cyclic vertex order without
reversing winding or changing any vertex attribute. It refuses non-opaque
primitives, where draw order could matter. Its supported input is deliberately
one unextended opaque mesh primitive/material with an embedded buffer and
disjoint, tightly packed views. Mixed primitives, transmission/extensions,
index/attribute aliasing and out-of-view indices fail before writing. Regression
tests check winding, idempotence, these refusals and the committed buoy's bytes.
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

`sport_skies.py` computes the four skies the replay used to generate at run
time with Qt Quick 3D's `ProceduralSkyTextureData`: SkiErg and BikeErg, each
in the light and the dark scheme. It reimplements the formula of Qt 6.11.3's
`proceduralskytexturedata.cpp` (the sRGB conversion, the horizon-to-top and
ground curves, the one-degree sun disc and its 100-degree glow, the
generator's defaults) at the replay's Medium size, 1024 by 512, from the
inputs the replay passed: the web venue palette's sky colours and the sun's
elevation and azimuth from the key light's offset. The look is Qt's, not a
redesign.

`build_all.py --only sport-skies` writes each sky through Blender's image API
as a linear Radiance HDR (`sky-<sport>-<scheme>.hdr`), with the image set to
Non-Color: Blender 5.2.1 sRGB-encodes a float image saved with its default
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
make blender-sport-skies BLENDER="$HOME/opt/blender-5.2.1-linux-x64/blender"
```

balsam needs a display for its OpenGL context. On a headless Linux machine,
wrap the command in `xvfb-run -a` (with `LIBGL_ALWAYS_SOFTWARE=1`, llvmpipe).
Without the Blender application, PyPI's `bpy` 5.2.1 module (the same build,
`9e2066aef7ef`) runs the same script:

```sh
python3.13 -m venv /tmp/bpy && /tmp/bpy/bin/pip install bpy==5.2.1
PYTHONHASHSEED=0 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a /tmp/bpy/bin/python \
  tools/blender/build_all.py -- --only sport-skies --balsam "$(qmake -query QT_HOST_BINS)/balsam"
```

The committed skies were made that way on Linux (bpy 5.2.1, Qt 6.11.3
balsam, llvmpipe). Two runs gave identical bytes, and that balsam
reproduces the committed `overcast.ktx` from `overcast.hdr` byte for byte.

The probes have the rower's 128 px faces, where Quick 3D's run-time
prefilter made 512 px ones. So the sky box's horizon line is softer than it
was, and the rest of the sky matches within delta 3 (ADR 0016, "The SkiErg
and BikeErg skies").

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
- **Fit.** The seat, rails, floor and stretcher are fitted to the athlete the
  app draws. The V4 athlete was skinned with the replay's own pose frames over
  one stroke, and the fit is recorded in `docs/blender-audit.md`, "Phase 2".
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

`make blender-shell` rebuilds only this pack and re-pins it in `MANIFEST.json`
(its `shell` section records the Blender version and the triangle counts). The
other authored assets keep their Linux build. The shell was generated on macOS
with Blender 5.2.2 LTS; two independent builds there were byte-identical. The
previews are `build/previews/shell-contact-sheet.png` (top, side, front and
three-quarter views, posed as the app clones the oars) and
`build/previews/shell-details.png` (close-ups).

## Environment and water (Phase 3)

**Water** (`water.py`, procedural). A periodic height field on an 8 m tile:
360 integer wave vectors from a wind-sea spectrum, 6 cm to 2.8 m, spread about
a 28-degree wind with a second direction 74 degrees away, and an 18 % seeded
amplitude variation. The slopes are scaled to an RMS of 0.11, chosen in Qt
(`docs/blender-audit.md`, "Phase 3"). `RowingWater.qml` repeats the tile every
8 m: it is fixed in the world and never scrolls. `build_all.py` writes the
normals through Blender's image API. `test_water.py` checks that the field
tiles, its RMS, its spectrum, and that no component or direction dominates.

**Environment** (a modelled asset: `assets/replay/authored/rowing-environment.blend`
is its source, MIT). `export_environment.py` does not model; it opens the
file, validates it and writes `rowing-environment.glb` (one mesh per part,
vertex colours, no materials) and `vegetation.json` (one instance per line,
sorted by variant and tier). The file's contract:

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
- anything planted inside a retained web venue structure, or ground at a
  structure's middle outside its range. The footprints are annular sectors
  read from the vendored Ultra venue.

To edit the environment, open the file in Blender 5.2, change it (sculpt the
bank, move or re-tier a tree, retint an instance), save it, and run `make
blender-environment`. The manifest's `environment` section then records the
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

**Review renders** (`review_environment.py`, Blender only, not acceptance
evidence). They put the committed `.blend` in the context the replay draws it
in: the Phase 2 shell at the approved moment, the buoys, the web venue's
retained structures, the water, the authored sky, and Qt's depth fog
reproduced in every material. Views: `chase`, `lap` (eight chase views round
the loop), `wide`, `top`, `bank` and `water`.

```sh
blender -b --factory-startup -P tools/blender/review_environment.py -- \
    --output build/previews/environment-light --scheme light
```

## Course dressing (Phase 4)

**Dressing** (a modelled asset: `assets/replay/authored/rowing-dressing.blend`
is its source, MIT). `export_dressing.py` does not model; it opens the file,
validates it and writes `rowing-dressing.glb` (one mesh per structure and
per furniture variant, its primitives split by material class, vertex
colours, no materials) and `dressing.json` (the structures' classes, shadow
roles and footprints, the variants' classes, and every furniture instance,
one per line, sorted by variant and tier). The file's contract:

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
land on the bank; an island outside 16.5 m; a plant (`vegetation.json`)
inside a structure's footprint, or on the island's beach. The footprints
are annular sectors from the structures' vertices, and the environment's
export reads them back from `dressing.json`, so the two sources agree.

After export it reads the GLB back and matches every primitive to its
material slot by the sorted centroids of its triangles, which survive the
export and the canonicalisation unchanged, and records the classes in
primitive order: the scene passes one material per primitive in that order.
An unmatched or ambiguous primitive refuses the export.

To edit the dressing, open the file in Blender 5.2, change it (move a
bollard to another tier, re-plank a deck, reshape the tower), save it, and
run `make blender-dressing`. The manifest's `dressing` section then records
the file's SHA-256, the triangle counts, the instances per variant and tier,
and the budgets; the asset tests check all of them, recount the triangles
from the GLB against the placements and pin every budget. `build.rs` checks
the GLB against the placements (`replay::dressing::validate_dressing` in
rowplay-viewmodel), converts it with balsam for its mesh files alone, and
generates `DressingScene.qml`: one Model per structure with its shadow
roles and one material per primitive, one instanced Model per variant
whose `InstanceList` is sorted by tier so `instanceCountOverride` selects a
prefix; a variant with no instance at a tier is hidden by a binding.
`RowingDressing.qml` declares the six class materials.

**Review renders** (`review_environment.py`) draw the dressing in place of
the web venue's structures since Phase 4, with a `zones` view set (launch,
finish, bridge, far bank, coaching pontoon, wetland) beside the Phase 3 ones.

## Outputs and budgets

Committed build outputs live in `assets/replay/authored/`, with their hashes in
`MANIFEST.json`; `course.json` holds one buoy per line, `vegetation.json` one
plant per line and `dressing.json` one furniture instance per line. The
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
| Each dressing structure / all structures (Phase 4) | 5,000 / 30,000 triangles; no textures |
| Each furniture variant (Phase 4) | 600 triangles |
| Furniture instances, Low / Medium / High / Ultra | 10 / 40 / 80 / 120 |
| Furniture triangles drawn, Low / Medium / High / Ultra | 4k / 10k / 20k / 30k |
| Water detail | 512 square, periodic tangent-space normal PNG |
| Sky source | 512 x 256 linear HDR (the rower's); 1024 x 512 (SkiErg and BikeErg, Qt's Medium procedural sky) |
| Runtime IBL | 128 square per face, six Qt-prefiltered levels |
| Entire authored pack | 13 MiB (4 MiB before Phase 3, 6 MiB before Phase 4, 8 MiB before the SkiErg and BikeErg skies) |
| Entire replay inventory | 100 MiB (ADR 0011) |

The earlier retained-athlete / dropped-replacement decision is historical:
[ADR 0017](../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
supersedes it and restores athlete/contact work as Blender Phase 5.
[ADR 0021](../../docs/decisions/0021-reviewed-cc0-athlete-source.md) records
the accepted Route 3A source exception and **60,000 exported-triangle target /
75,000 hard ceiling** for the entire athlete. Reject exports above 75k;
60,001–75,000 needs measured justification. Regional allocations are guidance,
not independent hard caps or minimums; the old 40k proposal is inactive.
Phase 5.4 is authorized, not complete. V4 remains active until replacement
integration/acceptance and stays an immutable audit input afterwards. Follow the
[Phase 5 work order](../../.kiro/specs/blender-05-athlete-contact/tasks.md).
The final reviewed `.blend` owns anatomy, rig/helpers and all new skin weights.
The exporter validates/exports it; no Python body generator or V4 region-scaling
adaptation is authorized. Ordinary builds consume committed GLB/contract data
through Balsam. Native deformation acceptance must precede final actual-skin
contact calibration; keep the corrected Phase 5.0 equipment/reference fixed.
[ADR 0016](../../docs/decisions/0016-authored-overcast-lighting.md) still governs
Blender source-of-truth rules;
[ADR 0002](../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs asset licensing and provenance.

Export checks mesh triangles; generation enforces the
pack size; Rust tests verify hashes, inventory, placement radii and budgets.
The course buoys are 256 instances of one shared mesh, not a combined mesh,
and the furniture 24 instances of six.

Run `python3 tools/blender/audit.py --output docs/blender-asset-inventory.md`
to inventory every model/texture and count exported triangles. The pipeline
tests (canonicalisation, KTX layout, the water field, the sport skies, the
environment and dressing exports' helpers) run with Blender's bundled Python, which supplies
NumPy:
`<blender-dir>/5.2/python/bin/python3.13 -m unittest discover -s tools/blender`.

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

`python3 tools/blender/probe_import.py` converts a generated GLB with clearcoat,
transmission, IOR and a PNG normal map, then fails if their Qt material
properties disappear. Passed on Linux balsam 6.11.2. The shipped athlete also
converts to a Qt Skin with joints and is exercised by the replay captures.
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
offline probe baking. The [instance list documentation](https://doc.qt.io/qt-6/qml-qtquick3d-instancelist.html)
requires InstanceListEntry, used by the generated course component. Blender's
5.2 documentation endpoint was unavailable during this session; API names
were checked against runtime RNA and the shipped glTF exporter instead.

## Review

The build renders a four-view buoy contact sheet to
`build/previews/buoy-contact-sheet.png`. The approved local reference page is
`build/blender-scratch/rowplay-style-frames.html`; its generated files are not
source assets and are not committed.

```sh
source .envrc
QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  python3 tools/blender/capture.py --output build/previews/c-light --scheme light
```

Use `--scheme dark` for blue hour. `--baseline` uses the scene at `main`;
`--baseline-ref <ref>` selects another comparison base. Each output directory
must be new. Do not edit Main.qml or ReplayScene.qml while a capture
is running: the script instruments their in-memory snapshots and restores them
in `finally`. Rebuild the app afterwards to remove the instrumented binary.

The capture uses the existing gate to load demo 1001, dismiss the ghost and
seek to 0.50091 (208.829 s, approximately 4.83 m/s), matching the approved
mid-drive frame. It captures Low through Ultra and 13 quarter-second samples
of real replay time. ART_FRAME records pose, grip and tier for comparison.
Check pixel variance, opaque alpha and inter-frame differences before viewing.
Do not infer visibility from successful file creation or from a green test.

The historical scratch speed proof advanced its orbit at speed/radius,
whereas the app uses distance/1000 turns. It is not evidence for unchanged app
motion. Only same-renderer, runtime-driven sequences qualify for acceptance.

`python3 tools/blender/compare.py <before-dir> <after-dir> --output <comparison-dir>`
checks all 18 runtime states (excluding only the sequence counter), opaque
alpha, nonblank pixels, tier/grip equality and water-band differences. It also
checks that the same replay state renders the same pixels at two wall-clock
times (`style-medium` and `motion-000`), so nothing moves on its own clock. It
creates side-by-side stills and a 4 fps comparison clip. It reads pixels with
Pillow and numpy where they are installed and with ImageMagick otherwise
(the same-state pair is then decoded through FFmpeg), and needs FFmpeg for
the clip; none of these is required by generation or the app build. Ask
before installing them. The water band is a fixed 250 x 230 patch of near
water at (0, 1150); Phase 1's (0, 420) lies across the far bank in the
current layout.

## Phase 5.2 athlete audit

Audit-only tools; see [the report](../../docs/blender-phase5-athlete-audit.md).
The pinned `reference/rowplay` checkout supplies the actual reviewed base and
builder. No `.blend`, GLB, production weight or material is saved. Blender
5.2.2 LTS and Python with numpy/Pillow were used. The figure publisher uses
DejaVu Sans at `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf` on Linux.

```sh
blender -b -noaudio --factory-startup --python-exit-code 1 \
  -P tools/blender/audit_athlete_base.py -- --output build/phase52/base
python3 tools/blender/audit_athlete.py \
  --base build/phase52/base --output build/phase52/metrics
source .envrc
QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  python3 tools/blender/capture_athlete.py --output build/phase52/native
QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  python3 tools/blender/capture_athlete_lower.py --output build/phase52/lower
python3 tools/blender/publish_athlete_audit.py --base build/phase52/base \
  --metrics build/phase52/metrics --capture build/phase52/native \
  --lower build/phase52/lower --output build/phase52/evidence
cargo build -p rowplay-app  # restore the production binary after temporary captures
python3 -m unittest discover -s tools/blender
```

Commit capture/publisher tooling and tests **before** capturing. Both capture
entry points refuse a dirty worktree and pin that clean HEAD plus exact hashes
of their seven shared instrument/dependency files. Keep those files unchanged
through publishing; the publisher requires the pinned commit to be an ancestor
of HEAD and historical/HEAD/working bytes to agree. Commit generated evidence
and documentation separately afterwards. A later tool edit requires recapture.

The palette source is checked against the web pin in `docs/source-map.md`:
reference HEAD must match and the palette's working bytes must equal `git show`
at that pin. Its commit/path/hash are verified again at publication. Unrelated
reference changes are allowed. Capture consumes the executable and OUT_DIR
from its own Cargo JSON, using package ID and binary target metadata. It never
searches old target directories and preserves a caller's `CARGO_TARGET_DIR`.
For the custom-target smoke used in this repair:

```sh
CARGO_TARGET_DIR=/tmp/rowplay-pr138-target \
  QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  python3 tools/blender/capture_athlete.py --smoke --output build/phase52/custom-smoke
```

The full and lower captures can use that same target. Artifact paths, hashes,
launched executable and verified mesh are recorded in each manifest. During
an evidence refresh, add `--previous-capture <old-native> --previous-lower
<old-lower>` to the publisher command. This compares every raw PNG numerically
and refuses frame/pose/camera/equipment drift. Explain content changes in the
report before treating the regenerated images as evidence.

Run captures alone, with no concurrent app builds or QML edits. Each output
capture directory must be new. Both scripts restore the two production QML
files in `finally`; the lower-body supplement deliberately hides equipment
and is **not** part of the fixed-equipment material experiment. `--smoke`
on the main capture takes one face comparison for instrument diagnosis.

The base inspector imports the real canonical builder and checks preserved
polygon connectivity. Added-object join ordering is normalized by sorting
the detail-position multiset, while retaining the body prefix. For a repeat,
use another output directory and compare every `.npz` array with
`numpy.array_equal` and `base-source.json` byte-for-byte. Do not compare the
ZIP container timestamp as geometry. The metric JSON must match byte-for-byte
on repeated analysis of fixed inputs. The analysis reuses Phase 5.1's
immutable final palette archive; it never re-derives animation transforms.

The material-map baker includes the complete tiled UV domain and verifies
Balsam’s V flip against every imported position/UV tuple. `meshdebug` from
Qt must be on PATH. The atlas test catches dropped fabric tiles and records
remaining overlap; this is not a production material-role implementation.

The material recorder freezes untouched production state before intervention,
including QColor as an immutable literal (a live value reference leaks B into
later variants). `athlete_evidence.py` defines the explicit 54-field contract,
all material-bearing nodes/instances, texture identities/sources/hashes and
transforms. Exact A/B/C/D/L/A0 deltas are checked on every instance; extra or
missing nodes, wrong maps and unlisted state changes refuse publication.
L must equal C materially; A0 changes only the normal fields. The compressed
experiment records retain baseline and actual state for independent checking,
while `validation.json` carries compact per-variant counts and baseline hashes.

The publisher also refuses mismatched poses/cameras/equipment/lighting in A–D,
allows only the deliberately changed key light in L, checks all ten native
whole-athlete silhouettes against CPU skinning (4× coverage rasterization,
IoU ≥.97), refuses blank/saturated frames, and requires A/A0 pixel identity.
It also checks that isolated anatomy has the original joint and recorded
equipment transforms; that capture hides the equipment’s parent nodes,
whose children retain local `visible` values in the transform recorder. Numeric differences use raw PNGs, not review JPEGs.
The committed evidence is bounded: compressed matrices/metrics, native
lossless masks, labelled JPEG panels, diagnostic maps and input hashes.
Original full-size PNG/PPM captures and large inspection arrays stay in
`build/`. Old Phase 5.1 evidence must not be regenerated for this audit.

## Phase 5.4 modelled athlete

The authoritative source is `assets/replay/authored/rowplay-athlete.blend`,
with the exact approved CC0 base under `authored/sources/`. See ADR 0021 and
ASSET_PROVENANCE.md for the narrow CC0 + MIT exception. The saved .blend owns
geometry, UVs, materials, rig and weights; **there is no human generator**.
Its contact and native deformation are not accepted: do not mark Phase 5
complete, and do not begin Layer C before deformation refinement.
`docs/blender-phase5-athlete-rebuild.md` records the open items and the
remaining visual defects.

Use the reviewed source SHA from MANIFEST.json. Its `athlete` record names
the Blender release the committed GLB and contract were exported with. The
exporter accepts any release, but another one may write other bytes: compare
its export with the committed pair (below) before replacing them, and record
the release there when you do. PyPI's `bpy` wheel of the same release gives
the same bytes as the Blender application: the repeat export below was
byte-identical for both files with either (Linux, 2026-12-07). The export
writes the same bytes on every OS; the contract is UTF-8 with LF line
endings (Windows, 2026-12-07).

The source holds exactly two objects, `rowplayAthlete` and
`rowplay-athlete-root`, saved in the rest pose with no action. The body is
posed in Rust (ADR 0022), so the source carries no animation and the export
none either.

Pass the source SHA explicitly, rather than hashing arbitrary newly edited
bytes to bless them. Export into a staging directory, keeping the basename:
the exporter writes the GLB before it validates it, so a failed export never
leaves the tracked GLB beside a contract from another export. Replace the
tracked pair only once the export has validated and its repeat is
byte-identical:

```sh
export_to() {
  blender --background -noaudio --python-exit-code 1 \
    --python tools/blender/export_athlete.py -- \
    --source-sha256 38394be6c6a9506aa940ca24ee34f55f191c8928d0204661c71beb8501f783e9 \
    --output "$1/rowplay-athlete.glb"
}
rm -rf build/athlete-export build/athlete-repeat
export_to build/athlete-export && export_to build/athlete-repeat &&
cmp build/athlete-export/rowplay-athlete.glb build/athlete-repeat/rowplay-athlete.glb &&
cmp build/athlete-export/rowplay-athlete.contract.json build/athlete-repeat/rowplay-athlete.contract.json &&
cp build/athlete-export/rowplay-athlete.glb build/athlete-export/rowplay-athlete.contract.json \
  assets/replay/authored/
```

To check the committed pair instead, export once into a staging directory
and `cmp` it with the tracked files.

The exporter validates source identity, metres/axes/root, the 19 semantic
bones and 32 hand helpers and their hierarchy, inverse binds, closed
topology, slivers, four normalized influences, eight material primitives,
UV/albedo and no image dependencies/extensions. It rejects >75,000 triangles
and reports the 60,000 target separately, with the other source
measurements, on standard output. Normal builds use the committed GLB and
contract and need no Blender.

The contract, `rowplay-athlete.contract.json` (schema
`rowplay.replay.athlete`), holds only what the GLB does not say, one record
per line:

| Key | What it holds |
| --- | --- |
| `glb` | the exported GLB's file name, byte length and SHA-256 |
| `bones` | the 19 semantic roles in frame order, each with its joint |
| `helpers` | the 32 hand helpers: joint, hand, digit and segment |
| `hands` | per hand, the palm contact, palm normal, long and curl axes and the five fingertip lengths, measured on the source's bones |
| `feet` | per foot, the sole contact measured on the source's foot bone |

Joints, rest transforms, inverse binds and material parameters are read from
the GLB (`rowplay_viewmodel::replay::athlete`).

The output validator's fault-injection tests run under Blender's Python:

```sh
blender --background -noaudio --python-exit-code 1 \
  --python tools/blender/test_athlete_export_blender.py
```
