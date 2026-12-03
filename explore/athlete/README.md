# Athlete refinement exploration

Exploration only, not a phase. Branch `explore/athlete`, cut from the head
of `blender/05b-athlete-rebuild` (483da9b, "docs: close Layer B by owner
decision") and treated as a frozen snapshot. Nothing here changes the
committed athlete, its contract, the gates, the roadmap, the specs or the
ADRs. Nothing here is pushed unless the owner asks.

- `REPORT.md`: the findings and the ranked list of changes.
- `tools/`: the scripts that produced every figure (GPL-3.0-or-later).
- `notes/`: measurement records the report quotes (JSON).
- `panels/`: review images that the report shows (small JPG).
- `build/`, `captures/`, `renders/`, `scratch/`: local outputs, ignored.

## Tools

Native Qt captures (system Python, a throwaway worktree, `source .envrc`):

- `capture_variant.py`: instruments a throwaway worktree, applies one variant,
  builds, runs the gate walk on to the exploration steps, saves the grabs,
  Qt's joint matrices (`frames.json`) and GPU timings (`bench.json`), then
  restores the worktree. It fails on any runtime or shader error in the log.
  `--views closeup` frames the left elbow, knee and shoulder; `--views faces`
  the face and front cameras.
- `variants.py`: every variant (`baseline`, shaders, SSAO, vertex-colour GLBs,
  weights GLBs, morph correctives, hairline, the like-for-like `ll-*` set and
  the `look-v1`..`look-v3` face bakes). The morph probe's QML drivers are
  `drivers.py`'s arithmetic.
- `shaders/`: the `CustomMaterial` fragment shaders (`skin-identity` is the
  control that reproduces `PrincipledMaterial`).
- `pixel_diff.py`, `skin_stats.py`, `make_panels.py`: pixel statistics and
  review panels (`--wrap N` for a grid, `--bare-labels` for narrow tiles).
- `lip_contrast.py`: lip-to-skin contrast in CIELAB from face captures.

Blender (headless, `--factory-startup --python-exit-code 1`, scratch copies):

- `inspect_blend.py`: prints a `.blend`'s structure.
- `bake_vertex_look.py`: vertex AO and face features into the existing
  `Albedo` colour attribute; `--profile v1|v2|v3` picks the brow and lip
  shape (v1 is the first report's bake; v3 is the tuned one).
- `weights_pass.py`: smooths or sharpens the share between a joint's two bones
  (elbows and knees by default; shoulders and wrists with `--joints`).
- `hairline_smooth.py`: slides the hair/skin boundary vertices.
- `apply_shape_keys.py`: adds corrective shapes as shape keys.
- `export_variant.py`: runs the committed exporter on a scratch `.blend`
  (with `--allow-morph`, the three shape-key checks relaxed, dense targets).
- `heat_render.py`: renders the heat-map meshes (Workbench): the athlete's
  right side and a three-quarter front by default, `--views shoulder` and
  `--scale` for joint-centred tiles.

CPU instruments (numpy, fed with Qt's joint matrices):

- `deform_metrics.py`: hinge thickness and region area metrics, morph weights
  included.
- `make_correctives.py`, `eval_correctives.py`: derive corrective shapes from
  a native pose and estimate them before Qt draws them.
- `drivers.py`: the corrective drivers (included angle for elbows and knees,
  rotation from the key pose for shoulders and wrists).
- `joint_rotations.py`: swing and twist of each joint, from Qt's matrices.
- `likeforlike.py`: the like-for-like table (thin, stretched, folded) for
  every variant, joint and phase; `--helpers` adds the CPU-only shoulder
  helper and twist prototypes, `--log` checks the native driver weights.
- `report_tables.py`: prints REPORT.md's deformation tables and figures
  from `notes/`, truncated to the decimals shown.
- `hand_metrics.py`: digit contact per phase and finger flesh radius.
- `heat_sheet.py`: exports the posed heat-map meshes and composes the sheet
  (`--glob` picks one view).
