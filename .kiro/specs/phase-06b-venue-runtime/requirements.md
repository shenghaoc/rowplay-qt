# Phase 6b — Venue runtime: requirements

Loads the Phase 6a baked venues into the replay scene, binds the quality-tier
texture sets to them, extends the gate, and re-measures performance with the
venues present. Layered on Phase 6a, the venue bake.

## R1 — Loading

- R1.1 `build.rs` converts all 12 venue GLBs with `balsam` into the existing
  `RowPlay.ReplayAssets` module (one component per sport per tier, meshes
  bundled in the rcc), after the 6a drift gate has validated the bytes.
- R1.2 Exactly one venue component is visible at a time: the active sport's
  tier variant, selected by the effective quality's `environmentDetail`
  (low→low … ultra→ultra, matching the web's `cfg.environmentDetail`). All
  twelve are instantiated statically under the scene root, since a
  dynamically created Quick 3D component never renders (qt-bridges-notes),
  so a sport or tier change is a visibility flip.
- R1.3 A venue that fails to load or fails its material/instance walk is a
  visible error state (`Replay.loadState = "error"`), never a silent fallback
  to the Phase 5 ground plane.
- R1.4 The venue renders relative to the course loop: the GLBs are authored in
  the web's course space (`innerR` 22 / `outerR` 34, y-up, metres) so the
  component sits at the scene origin with no offset; the Phase 5 ground plane
  remains the course surface beneath the lanes.

## R2 — Materials and instances

- R2.1 After load, the scene walks the venue subtree by `objectName` and
  styles balsam's materials, which carry the GLB's light colour, roughness,
  metalness, opacity/alpha mode, culling, unlit (the web's
  `MeshBasicMaterial`) and clearcoat: the scheme's base colour (live re-tint
  on scheme change), vertex colours and tier textures, from the properties
  of the component `build.rs` writes for the variant.
- R2.2 Per-instance colour tints are applied without custom shaders: each
  instance group is one `FileInstancing` table that carries every
  instance's tint as its colour, and one draw. Qt multiplies the colour into
  the base colour in linear light and cannot exceed 1, so `build.rs` scales a
  tinted group's material colours by its largest tint channel and divides
  each tint by it.
- R2.3 Instance groups come from the contract (`instancing`, keyed by
  archetype node name): the scene sets each archetype `Model`'s
  `instancing` to its group's table, replacing the single instance. The
  contract's transforms are world-space already (the baker premultiplied the
  node transform).

## R3 — Quality tiers and textures

- R3.1 The environments JPEGs and the procedural PNGs ship in the rcc
  (bundled by `build.rs`). At Low and Medium **no venue texture is
  instantiated at all** (the environments README rule, extended from the 5c
  tier resolver). High binds the sport's `textureSets` diffuse + roughness;
  Ultra adds the normal maps (`normalMaps`) and the SkiErg terrace set —
  exactly `tier_settings(quality, sport)`.
- R3.2 Texture bindings come from the contract per material and slot; the
  `kind: "set"` entries resolve to `assets/replay/environments/...` paths in
  the rcc, `kind: "procedural"` to `venues/procedural/...`. `normalScale`
  from the contract applies where a normal map is bound.
- R3.3 The 5c per-tier texture gate assertion is extended to count venue
  texture bindings actually instantiated in the scene (0 / 0 / N / N+normals),
  not just the resolver's table.
- R3.4 Tier swaps (Settings or governor step-down) rebuild the venue
  instance: new tier's component, materials, and texture set. The governor's
  5c payoff-rollback behaviour is re-verified against the venue-era frame
  profile (R5.2).

## R4 — Gate

- R4.1 The scene logs `replay venue <sport>: <nodes> nodes, <groups> instanced
  groups, <instances> instances, <materials> materials` after each successful
  load. The gate test parses these lines and requires an **exact match**
  against the vendored contracts (read from `assets/replay/venues/`), per
  sport — a missing line, a wrong count, or a `replay venue FAILED` line
  fails the walk. There is no fallback path.
- R4.2 The per-sport gate screenshots (`replay-row/-ski/-bike`) contain
  the venue; the existing render assertions (size, colour diversity) stay.
  A per-sport region margin would measure albedo, not a shadow, because the
  per-sport captures are Medium,
  where nothing casts shadows (#99). The shadow check compares the rower at
  High (`replay-row-high`) with its twin captured with the key light's
  shadow off (`replay-row-high-unshadowed`), after checking that both
  twins' 3D viewports rendered: the shadow must darken at least 1 % of the
  capture by more than the 3D noise delta, and lose more than 5 % of its
  luminance there.
- R4.3 New gate steps capture one venue-specific assertion per sport (the
  inventory line above); no new screenshots are needed beyond the existing
  three, which now cover venue rendering.
- R4.4 After each load the scene also logs `replay venue <sport> draws
  <tier>:`, read back from the live objects: the groups and instances drawn
  (each group's `Model` instances its table, and every node above it in the
  variant is visible), the groups and instances replaced by the rowing
  venue's authored assets (ADR 0016), and the groups that are neither
  (broken). The gate requires, per
  sport and tier: no broken group, drawn plus replaced equal to the
  contract's groups and instances, and the rower's groups all replaced and
  the other sports' all drawn. The full walk must draw every sport at all
  four tiers, the captures walk each sport at Medium and the quick walk the
  rower at Medium. The SkiErg capture is grabbed again with every instanced
  `Model` hidden (`replay-ski-uninstanced`), and the instanced draws must
  change at least 2,000 px of it by more than delta 8. The gate also fails
  on Quick 3D's `Failed to find file` and `Failed to load mesh`, and on a
  `FileInstancing` that cannot read its table.

## R5 — Measurements

- R5.1 Frame times re-measured per sport per tier with the venue present,
  ghost on, `QSG_NO_VSYNC=1`, on the 5c reference machine, reporting median,
  p95 (renderStats) and wall-clock stall counts — the 5c methodology and
  table format.
- R5.2 If the default tier (Medium) now exceeds the governor budget at p95,
  that is acted on, not documented away: in order, (a) venue geometry
  reduction at lower tiers, (b) culling, (c) changing the default tier. The
  choice and its evidence go in the PR and roadmap.
- R5.3 The governor payoff-rollback is re-checked with venues present (step
  down once → no improvement → rollback + lock); deviations are documented
  with numbers.

## R6 — Documentation and rules

- R6.1 `docs/roadmap.md` 6b entry, `docs/source-map.md` runtime rows,
  `docs/qt-bridges-notes.md` for any new bridge friction (dynamic component
  creation inside `View3D`, instancing behaviour).
- R6.2 All user-visible strings come from the locale pipeline; the venue adds
  no new user-visible strings (load errors reuse `replay.view3dError`).
- R6.3 No hand-written C++; no new replay maths outside `rowplay-core`/the
  view-model; one bridge crossing per frame (the venue is static — no
  per-frame venue traffic); the gate and QML member check stay green.
