# explore/venue: reproducing the exploration

Exploration only (see [REPORT.md](REPORT.md)): nothing here is a phase, and
nothing here writes the committed assets. Images, captures, renders, scratch
`.blend`/`.glb` copies and binaries stay git-ignored (`.gitignore`); the
scripts below make them again.

Host used: Windows 11, Git Bash, Blender 5.3.0, Qt 6.12.1 (msvc2022_64),
Intel UHD 630 (Direct3D 11) for Qt, GTX 1660 Ti for Cycles. Commands run from
the worktree root.

```sh
B="/c/Program Files/Blender Foundation/Blender 5.3/blender.exe"
W=$(pwd -W)                                   # Windows path for Blender
S="$W/explore/venue/scratch/remodel/authored" # a variant's scratch pack
```

## 1. Build a variant's assets (Blender, headless)

`tools/upgrade.py` opens the committed `rowing-dressing.blend` and
`rowing-environment.blend`, applies the named steps and saves scratch copies;
`tools/export_variant.py` then runs the repository's own exporters
(`export_dressing`, `export_environment`, `impostors`, `export_dressing`
again) on the scratch pack, so every contract and budget the exporters check
holds for the variant too.

```sh
"$B" -b --factory-startup --python-exit-code 1 -P "$W/explore/venue/tools/upgrade.py" -- \
    --src "$W/assets/replay/authored" --out "$S" \
    --steps remodel,infra,struct-ao,conifer,veg,reeds,edge,ground-ao
"$B" -b --factory-startup --python-exit-code 1 -P "$W/explore/venue/tools/export_variant.py" -- "$S"
```

The variants the report compares:

| Variant | Steps |
| --- | --- |
| `scratch/remodel` (the final pack) | remodel, infra, struct-ao, conifer, veg, reeds, edge, ground-ao |
| `scratch/struct` (structures alone) | remodel, infra, struct-ao |
| `scratch/veg` (an earlier step: vegetation alone) | struct-ao, conifer, veg, reeds, edge, ground-ao |

`scratch/struct`'s environment GLB and impostor cards come out identical to
the committed ones (the GLB's binary chunk byte for byte; only the glTF
generator's version string differs, 5.3 against 5.2), which checks that the
export path itself changes nothing.

Every step is deterministic (seeded randomness, fixed ray sets). The steps
live in `tools/upgrade.py` (vegetation, AO bakes), `tools/remodel.py`
(buildings) and `tools/infra.py` (pontoons); `tools/vkit.py` holds the shared
helpers (mesh builder with outward winding, hemisphere AO, frames).

## 2. Review renders (Blender, Cycles)

```sh
"$B" -b --factory-startup --python-exit-code 1 -P "$W/explore/venue/tools/review.py" -- \
    --dressing "$S/rowing-dressing.blend" --environment "$S/rowing-environment.blend" \
    --cards "$S" --views "$W/explore/venue/notes/views.json" \
    --only review-boathouse,chase-lap875 --out "$W/explore/venue/renders/remodel-review" \
    --engine cycles --samples 32 --res 800x450 --gpu
```

`notes/views.json` (from `tools/views.py`) holds 19 cameras: the chase camera
at the approved shot and every eighth of a lap, plus close review cameras at
each structure. EEVEE draws nothing in background mode on this host, so the
review renders use Cycles.

## 3. Qt builds and captures (what counts)

```sh
source explore/venue/env.sh
python -X utf8 explore/venue/tools/vcap.py build --name base
python -X utf8 explore/venue/tools/vcap.py build --name final --patch remodel
python -X utf8 explore/venue/tools/vcap.py build --name struct --patch struct
SWAY_SCALE=1 python -X utf8 explore/venue/tools/vcap.py build --name swayf --patch sway
SWAY_SCALE=1 SWAY_CLOCK=0 python -X utf8 explore/venue/tools/vcap.py build --name swaystill --patch sway
SWAY_SCALE=0 python -X utf8 explore/venue/tools/vcap.py build --name sway0 --patch sway
python -X utf8 explore/venue/tools/vcap.py run --exe final \
    --output explore/venue/captures/final-light --tiers 0,1,3
python -X utf8 explore/venue/tools/vcap.py run --exe final \
    --output explore/venue/captures/final-dark --tiers 3 --scheme dark
```

The sway patch reads `SWAY_SCALE` (amplitude; 0 draws the plants with the
sway material standing still, to compare it with the stock materials),
`SWAY_CLOCK` (0 holds the wind's time at 0 and drops its `FrameAnimation`:
the material without a per-frame change) and `SWAY_ASSETS` (the scratch
variant under it, `remodel` by default); the build records them in
`build/bin/<name>.json`.

`vcap.py build` refuses a dirty `qml/`, `assets/` or `crates/`, patches and
swaps files in memory and on disk (`patches/<name>.py`: QML/`build.rs`
substitutions, asset swaps from a scratch pack, new shader files from
`patches/files/`), builds release with debug assertions (the gate's hooks
stay), keeps the binary under `build/bin/` and restores the tree from git.
`run` drives the captures gate profile in a native D3D11 window with a job
list: View3D-only grabs at lap positions per tier, and timing windows.

Timing, binaries in a balanced order (A B C, C B A, ...: a steady drift of
the machine cancels in the mean of the per-round differences), uncapped:

```sh
python -X utf8 explore/venue/tools/vcap.py run --exe base,struct,final,swayf,swaystill \
    --rounds 4 --balanced --output explore/venue/captures/timing3 --tiers "" \
    --timing-tiers 0,1,2,3 --timing-positions lap875,lap500 --frames 300 --novsync
python -X utf8 explore/venue/tools/timing.py explore/venue/captures/timing3 \
    --pairs base:struct,struct:final,base:final,final:swayf,final:swaystill
python -X utf8 explore/venue/tools/timing.py explore/venue/captures/timing3 --metric wall \
    --pairs base:struct,struct:final,base:final,final:swayf,final:swaystill
```

Before each run `vcap.py` waits until no other rowplay window (a Qt window
titled `rowplay` whose program is not under `build/bin/`, such as another
session's bench) has been open for `--quiet` seconds (60), and it records
in `result.json` any that opens during the run: two benches on one GPU spoil
each other. `timing.py` lists those runs first, with every window that lost
frames over 100 ms or whose 95th percentile sits far above its median.
`--start-round N` appends rounds to an earlier run's directory (keep the
parity: start on an even round), and `timing.py --rounds 2-5` reports a
subset of rounds (drop them in pairs, an even round and the odd one after
it).

Two earlier runs are kept as warnings, not results: `captures/timing`
(base, remodel and sway in the order A B C A B C, without `--balanced`)
drifted by as much as the effects it measured, and
`captures/timing2-overlap` ran into another session's bench. The report
says how. In `captures/timing3` round 1 was run twice: its first attempt
wedged in an Ultra window for an hour (kept as
`captures/timing3-swayf-r1-wedged`), so rounds 1–3 were re-run whole with
`--start-round 1`. Each run is now killed after `--run-timeout` seconds
(900).

## 4. Looking at the pixels

`tools/img.sh` runs `tools/img.py` inside Blender's Python (numpy, PNG
read/write) for contact sheets, crops, diffs, diff maps and region statistics:

```sh
explore/venue/tools/img.sh sheet OUT.png --cols 2 --scale 0.5 A.png B.png
explore/venue/tools/img.sh crop IN.png OUT.png x y w h
explore/venue/tools/img.sh diff A.png B.png
explore/venue/tools/img.sh diffmap A.png B.png OUT.png [threshold]
explore/venue/tools/img.sh stats IN.png x y w h
explore/venue/tools/img.sh profile x y w h A.png [B.png ...]   # mean luminance per row
```

`img.sh` makes relative `.png` paths absolute before handing them to
Blender, which would resolve them from its own directory.

Triangle and primitive counts per mesh of a GLB:

```sh
python -X utf8 explore/venue/tools/glbstat.py explore/venue/scratch/remodel/authored/rowing-dressing.glb
```

## Notes

`notes/` holds the measured inputs the scripts use: the structures' plan
frames (`frames.json`, from `tools/frames.py`), their parts in local frames
(`local-parts*.json`, from `tools/local_parts.py`), the parts and colours of
the buildings and plants (`parts-*.json`, from `tools/parts.py`), and the
inventories of both sources (`inspect-*.json`, from `tools/inspect_blend.py`).

## 5. What the surroundings stack adopted (`author/`)

`author/` holds the scripts that changed the committed sources for the
surroundings stack's layers 5 (#265) and 6 (#266). They re-implement the
adopted steps with the changes that stack made: one campus palette, the
clubhouse's and the hide's colours, and no ground bake. They are the record
of how `rowing-dressing.blend` and `rowing-environment.blend` were changed;
the `.blend` files, not these scripts, are the sources (ADR 0016). Run on
layer 4's sources, in this order, they reproduce the committed layer 5 and
6 sources' meshes, colours and placements exactly:

```sh
"$B" -b --factory-startup --python-exit-code 1 rowing-dressing.blend \
    -P explore/venue/author/author_dressing.py -- rowing-environment.blend
"$B" -b --factory-startup --python-exit-code 1 rowing-environment.blend \
    -P explore/venue/author/author_env.py -- rowing-dressing.blend
```

Each saves its file in place; the repository's exporters then export them
(`cargo xtask blender dressing`, `environment`, `impostors`).
