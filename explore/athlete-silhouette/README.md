# Athlete silhouette exploration: how to reproduce

The findings are in [REPORT.md](REPORT.md). This page lists the commands.
Images, captures, scratch `.blend`/`.glb` files and binaries are git-ignored
(see `.gitignore`); everything here regenerates them from `main` at
`6c43943`.

Run from the repository root in Git Bash on Windows, with Blender 5.3 and
Qt 6.12.1 (msvc2022_64) installed.

```sh
source explore/athlete-silhouette/tools/env.sh       # Qt 6.12.1 first on PATH
X=explore/athlete-silhouette
```

## Variants (Blender, headless)

`tools/variant.py` opens the committed `rowplay-athlete.blend`, applies the
named steps, and saves a scratch copy. `tools/make.sh` then re-derives the
eight correctives with the committed `athlete_correctives.py` and exports
through the committed `export_athlete.py` (every exporter check runs).

```sh
$X/tools/make.sh control ""                        # proves the pipeline: byte-identical GLB
$X/tools/make.sh build build
$X/tools/make.sh lean build,lean
$X/tools/make.sh suit suit
$X/tools/make.sh hair hair
$X/tools/make.sh shoes shoes
$X/tools/make.sh straps straps,suit
$X/tools/make.sh all build,lean,suit,hair,shoes
$X/tools/make.sh all2 build,lean,straps,suit,hair,shoes
python $X/tools/girths_table.py base build lean suit all all2
```

Review renders (Cycles on the GPU; Workbench and EEVEE render nothing
headless on this host): `tools/render_views.py`.

## App builds and captures

`tools/cap.py build` swaps a variant GLB into the tree, builds the release
binary with debug assertions, copies it to `build/bin/NAME.exe`, and
restores the tree. `--lod` converts the athlete with
`balsam --generateMeshLevelsOfDetail` through `tools/balsam-lod.cmd`
(build.rs honours `ROWPLAY_BALSAM`), with no edit to the tree.

```sh
python -X utf8 $X/tools/cap.py build --name base
python -X utf8 $X/tools/cap.py build --name all2 --glb $X/scratch/all2/rowplay-athlete.glb
python -X utf8 $X/tools/cap.py build --name lod025 --lod --lod-bias 0.25
python -X utf8 $X/tools/cap.py run --exe all2 --output $(pwd -W)/$X/captures/all2-light --scheme light
python -X utf8 $X/tools/cap.py run --exe base --output $(pwd -W)/$X/build/bench/1-base --bench
$X/tools/img.sh dirdiff $(pwd -W)/$X/captures/base-light $(pwd -W)/$X/captures/all2-light 4
python $X/tools/difftable.py light build lean suit hair shoes all
python $X/tools/benchtable.py base lod025 all2   # runs under build/bench/<i>-<name>
```

`run` waits while the screen is locked and while another RowPlay window is
open. Don't compile anything (tests included) while `cap.py build` has a
GLB swapped in: the athlete is embedded with `include_bytes!`, and a test
binary built then measures the wrong athlete.

## Deformation

```sh
$X/tools/deform.sh base build lean suit hair all all2 straps
python $X/tools/deform_compare.py base build lean suit hair all all2 straps
```

## Level-of-detail probe

`tools/lodprobe/LodProbe.qml` loads balsam's athlete component outside the
app and logs `View3D.renderStats.drawVertexCount` per distance and bias.

```sh
balsam --generateMeshLevelsOfDetail -o $X/build/lod/lod $X/../../assets/replay/authored/rowplay-athlete.glb
cp $X/tools/lodprobe/LodProbe.qml $X/build/lod/lod/
(cd $X/build/lod/lod && QT_FORCE_STDERR_LOGGING=1 QSG_RHI_BACKEND=d3d11 qml.exe LodProbe.qml -- "$(cygpath -w $(pwd)/../out-lod)")
```
