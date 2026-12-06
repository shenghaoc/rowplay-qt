# Phase 6b — Venue runtime: tasks

- [x] T1 `build.rs`: 12 venue rows in `PACKS` (balsam), full runtime-plan
  embedding (materials, bucketed instance groups, bounds) via the view-model
  bucketing (R1.1, R2.2, R2.3).
- [x] T2 View-model `replay::venue_runtime`: deterministic shade bucketing
  from the contract tints + unit tests cross-checked against the vendored
  contracts (R2.2).
- [x] T3 `ReplayBackend`: venue plan exposure (component URL per sport and
  effective tier, materials/instances/texture JSON), venue revision notify,
  error reporting (R1.2, R1.3, R3.4).
- [x] T4 `ReplayScene.qml`: `venueRoot` + dynamic component load, material
  walk with live scheme re-tint, bucketed `InstanceList`s, tier-gated texture
  binding from the rcc (R1.2–R2.3, R3.1–R3.3).
- [x] T5 Environments + procedural rcc bundling in `build.rs` (R3.1).
- [x] T6 Gate: exact venue inventory lines, FAILED-is-fatal, venue texture
  counts, screenshot + shadow-region recheck (R4.1–R4.3). The region
  recheck was replaced on 2026-09-25 (#99) by the High-tier twin
  comparison (R4.2's note).
- [x] T7 Measurements per sport × tier with ghost, `QSG_NO_VSYNC=1`,
  governor rollback re-check, R5.2 ladder if Medium exceeds budget (R5.1–R5.3).
- [x] T8 Docs: roadmap 6b, source-map runtime rows, qt-bridges-notes entries;
  full validation; stacked PR (R6.1–R6.3).

## Follow-ups

- [x] T9 (#96) The venue casts and receives the key light's shadow as the
  web flags it. `tools/gen-venue-shadow-parity.mjs` reads the web's flags
  off the scene its production renderer builds, for every mesh of the High
  and Ultra variants, under the GLBs' names;
  `venue_runtime::venue_shadow_flags` is checked against it, and the scene
  applies it in the venue walk. The athlete, the equipment and the ghost
  take the web's roles, Ultra's map is 2048, and the bias, depth and PCF
  settings clear the athlete's speckle. The shadow check (T6) still passes,
  on the rower's own shadow now: 1.62 % in light, 1.49 % in dark (Apple
  M5).
- [x] T10 (#121) Venue instancing runs. The walk looked the plan's
  `instanceGroups` list up by node name, which never matched, and the
  branch it guarded named a type Qt Quick 3D does not have (`Instance`), so
  every archetype drew once at the venue origin with its untinted material.
  The walk keys the groups by node, emits `InstanceListEntry`s, binds each
  bucket's tinted material from the archetype's placeholder name and counts
  each contract material's bindings once per variant. The gate holds a draw
  inventory read from the live objects against the contracts at every
  sport's four tiers (R4.4): the rower's legacy groups are all replaced by
  the authored assets, the SkiErg's and BikeErg's all drawn. The SkiErg
  twin (`replay-ski-uninstanced`) proves the draws render: 161,707 px
  change under Xvfb and llvmpipe. Captures across Low, Medium, High and
  Ultra in `docs/evidence/issue121/`. The hardware re-bench is T11.
- [ ] T11 Re-bench with venue instancing on (R5.1–R5.3). T7's table and the
  post-Phase 7.5 re-measurement in the roadmap were both taken while no
  group was instanced; SkiErg now draws 32 / 146 / 304 / 461 instances and
  BikeErg 8 / 12 / 16 / 20 (Low to Ultra). Measure per sport and tier on
  the 5c reference machine (Intel UHD 630, native Wayland, 144 Hz,
  `QSG_NO_VSYNC=1`, ghost on), and apply the R5.2 ladder if Medium exceeds
  the governor budget at p95. It needs that machine: llvmpipe under Xvfb is
  no stand-in for its budget.
- [x] T12 (2026-12-06) Every bucket draws its mesh. From T10 on, only bucket
  0 rendered. Every further bucket cloned the archetype `Model` with
  `Qt.createQmlObject` and copied its `source`, which balsam writes relative
  to its component (`meshes/mesh_N_mesh.mesh`). A url property keeps a
  relative URL as written, and Quick 3D resolves a Model's `source` in the
  Model's own QML context. The clone's context is `ReplayScene.qml`'s, so it
  looked under `:/qt/qml/RowPlay/Replay/meshes/`, found nothing, logged
  `Failed to find file` and `Failed to load mesh`, and drew nothing: its
  bounds stayed empty while its archetype's were the mesh's. SkiErg drew 20
  of 32, 101 of 146, 186 of 304 and 287 of 461 instances at Low, Medium,
  High and Ultra; the rower's clones are hidden by design and BikeErg has
  one bucket per group. The walk now copies the URL resolved in the
  archetype's context (`Qt.resolvedUrl(node.source, node)`). R4.4's draw
  inventory requires every bucket's mesh to resolve to its archetype's
  file, which fails the walk on any platform, offscreen included, and the
  gate fails on either Quick 3D message, where Quick 3D renders. T10's twin
  had measured bucket 0's draws alone. T11's re-bench now has more to
  draw. The diagnostics, log excerpts and captures are in
  `docs/evidence/venue-bucket-meshes/`.
