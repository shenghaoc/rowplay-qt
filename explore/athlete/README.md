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
- `variants.py`: every variant (`baseline`, shaders, SSAO, vertex-colour GLBs,
  weights GLBs, morph correctives, hairline).
- `shaders/`: the `CustomMaterial` fragment shaders (`skin-identity` is the
  control that reproduces `PrincipledMaterial`).
- `pixel_diff.py`, `skin_stats.py`, `make_panels.py`: pixel statistics and
  review panels.

Blender (headless, `--factory-startup --python-exit-code 1`, scratch copies):

- `inspect_blend.py`: prints a `.blend`'s structure.
- `bake_vertex_look.py`: vertex AO and face features into the existing
  `Albedo` colour attribute.
- `weights_pass.py`: smooths or sharpens the elbow and knee weight share.
- `hairline_smooth.py`: slides the hair/skin boundary vertices.
- `apply_shape_keys.py`: adds corrective shapes as shape keys.
- `export_variant.py`: runs the committed exporter on a scratch `.blend`
  (with `--allow-morph`, the three shape-key checks relaxed, dense targets).
- `heat_render.py`: renders the heat-map meshes (Workbench).

CPU instruments (numpy, fed with Qt's joint matrices):

- `deform_metrics.py`: hinge thickness and region area metrics, morph weights
  included.
- `make_correctives.py`, `eval_correctives.py`: derive corrective shapes from
  a native pose and estimate them before Qt draws them.
- `hand_metrics.py`: digit contact per phase and finger flesh radius.
- `heat_sheet.py`: exports the posed heat-map meshes and composes the sheet.
