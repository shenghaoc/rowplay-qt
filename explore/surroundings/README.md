# Surroundings exploration

Exploration only (no phase, no PR). The findings are in [REPORT.md](REPORT.md).
Nothing here changes the product: the capture harness patches QML in memory
for one run and restores every file afterwards, and no committed asset, gate,
ADR, spec or roadmap file is edited.

| Path | What |
| --- | --- |
| `tools/xcap.py` | Native Qt capture and GPU-timing harness (cocoa + Metal, 1920x1080 View3D grabs, interleaved A/B timing windows). Runs `--variants` in the order given (from e13c on; earlier runs used the patches' `VARIANTS` order, which each run's `result.json` records): a variant's look can depend on the one before it (REPORT.md 4.5, fault 4). |
| `patches/*.py` | Experiments as in-memory QML patches with runtime variants (`VARIANTS`, `DEFAULTS`). |
| `shaders/` | The wet-band land material (E7) and the planar-reflection water (E9, `water.frag`). |
| `tools/sky.py`, `tools/skybox.py` | Procedural cloud skies in Blender, Qt skybox faces and re-baked IBL probes. |
| `tools/impostors.py` | Impostor atlas and card placements from the committed tree variants (E6). |
| `tools/style_frames.py` | Cycles style frames from the chase camera. |
| `tools/skymaterial_test/` | Qt 6.12 SkyMaterial scratch scene (separate Qt install); `run.py` times its modes interleaved with Qt 6.12's `qml` tool. |
| `tools/lightmap_test/` | Qt 6.11 lightmapper probe: do instanced models cast into a bake? `-- bake` bakes, no argument renders the bake, `-- realtime` renders the real-time-shadow control. |
| `tools/sheet.py`, `tools/crops.py`, `tools/vdiff.py` | Contact sheets, 1:1 crops, pixel statistics against a base capture. |
| `tools/paired.py` | Paired GPU deltas against base per tier and point; drops starved (< 100 frames) and contended windows. |
| `tools/tiles.py` | Labelled JPEG grids for the report. |
| `tools/visibility_repro/` | Isolated Qt 6.11 scene for the planar run's visibility fault (one View3D, a second importScene view, and that view as a texture). |
| `notes/` | Inventories, critique, per-run statistics. |
| `report-images/` | Compact JPEGs used by the report. |

Gitignored (regenerable, large): `build/`, `captures/`, `renders/`, `blend/`.
`report-images/` is gitignored as well: the images REPORT.md links to exist
only in the worktree where the exploration ran, and `tools/tiles.py` rebuilds
them from the captures.

Reproduce a run (Qt 6.11.2 from `.envrc`, a visible window, screen awake):

```bash
source .envrc
python3 explore/surroundings/tools/xcap.py --output explore/surroundings/captures/e1-light \
  --scheme light --patch atmosphere --variants base,haze,ao,ssr,ssgi \
  --positions approved,lap000,lap625 --tiers 1,3 --timing-tiers 1,3 --timing-ms 3000
```

Style frames (Blender 5.3.0, needs `build/impostors/cards.json` from `tools/impostors.py`):

```bash
blender -b --factory-startup -P explore/surroundings/tools/style_frames.py -- \
  --output explore/surroundings/renders/style --frames light:approved,light:lap625,dark:lap875
```

Skies (Blender 5.3.0):

```bash
blender -b --factory-startup -P explore/surroundings/tools/sky.py -- \
  --output explore/surroundings/build/sky --scheme light --width 4096
/usr/bin/python3 explore/surroundings/tools/skybox.py --npy explore/surroundings/build/sky/overcast-clouds.npy \
  --size 1024 --output explore/surroundings/build/sky/overcast --name overcast \
  --calib '{"sx": 1, "sy": 1, "u0": 0.25, "du": -1}'
```
