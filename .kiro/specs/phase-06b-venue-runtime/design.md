# Phase 6b — Venue runtime: design

## Data flow

```
vendored venue pairs (assets/replay/venues/*.glb + *.json)
        │ build.rs: validate_venue, then per variant
        ├─▶ balsam → Rowplay_venue_<sport>_<tier>.qml (meshes, light materials)
        └─▶ Venue<Sport><Tier>.qml over balsam's component: venueMaterials,
            venueGroups and one FileInstancing per instanced group
            (instances/<i>.xml: position, quaternion, scale, color)
        ▼
ReplayScene.qml: twelve static variants → walk once → materials re-tinted,
                 Model.instancing = the group's table, textures by tier
```

## The venue components

`build.rs` validates every pair (`validate_venue`) and writes, beside
balsam's component, a component that extends it:

- `venueNodes`: the contract's node count.
- `venueMaterials`: per material name, its `light` and `dark` colours,
  `vertexColors` where the contract sets it, the tier's `textures` (slot →
  qrc URL; `build.rs` checks each file exists) and `normalStrength` where a
  normal map is bound.
- `venueGroups`: per instanced archetype, its `FileInstancing` and its
  instance count.

Each instanced group is one XML instance table, which `FileInstancing`
reads as it is: each instance's position, its rotation as the contract's
quaternion (`x y z w`, normalised), its scale and, in a tinted group, its
tint as `color`. Qt multiplies an
instance's colour into the base colour in linear light and cannot exceed 1,
so a tinted group's materials are scaled in linear light by the group's
largest tint channel (1.03–1.18 across the contracts), and each tint is
divided by it; no colour clips. One table and one draw per group. Rust reads
nothing of the venues at run time but their shadow roles
(`venue_runtime::venue_shadow_flags`).

## Balsam packs

`PACKS` grows to 14 rows: the 12 venue GLBs → components
`Rowplay_venue_<sport>_<tier>`, exported as `Venue<Rower|Skierg|Bike><Tier>`,
subdirectory `venues/<sport>-<tier>/`. `--removeComponentAnimations` is
harmless for venues (no animations). The 12 components live in the same
`RowPlay.ReplayAssets` module and rcc blob (~9.6 MB uncompressed; rcc is
`--no-compress` for the module, accepted for a desktop app, recorded in the
PR).

## Scene integration (ReplayScene.qml)

- **All twelve variants instantiate statically** inside
  `Node { id: venueRoot }` beside the Phase 5 ground plane, and exactly the
  (sport, effective tier) match is `visible`. A dynamically created Quick 3D
  component never rasterises (qt-bridges-notes); static instantiation is the
  rigs' own pattern, and a tier swap is an instant visibility flip, which
  matters for governor step-downs (no reload hitch on degradation).
- Each variant is walked once on first show (`syncVenue`): materials,
  instance tables, tier-gated textures. Walk registries (materials, texture
  cache) live for the session, bounded (~350 materials across all twelve
  variants; textures shared by source). Errors call
  `Replay.reportError("venue load failed: …")` (R1.3) and are also a gate
  failure via the log line.
- The walk mirrors `applySceneRules`: for each `Model` found by `objectName`:
  - materials: balsam declares one `PrincipledMaterial` per glTF material,
    named after it and shared by its Models. The walk styles each once:
    `baseColor` from the scheme (the light colour is balsam's, the dark one
    `venueMaterials`'), `vertexColorsEnabled`, and textures. balsam already
    sets metalness, alpha and opacity, `lighting: NoLighting` for unlit
    materials, culling and clearcoat from the GLB.
  - instances: if `venueGroups` names the node, the `Model`'s `instancing`
    is the group's `FileInstancing`, so the bare archetype is never drawn.
  - textures: only when `Replay.tierSettings.normalMaps || textureSets.length`
    says the tier binds them; `Texture { source: qrc path }` created per bound
    slot (also retained), assigned to the material. Low/Medium create none.
- Scheme change re-tints in place (walk the retained materials) without
  reloading the venue — mirroring how the rig materials bind to `Theme`.
- No per-frame venue work: nothing in `applyFrame` touches the venue (static
  world), preserving one-bridge-crossing-per-frame.

## Texture rcc

A fourth generated resource `rowplay_environments.qrc` (build.rs) bundling
`assets/replay/environments/**` (39 JPEGs) and
`assets/replay/venues/procedural/*.png` under `/qt/qml/RowPlay/Environments/`
(~4.6 MB). The tier resolver's `texture_sets` already names the directories;
the contract's `textures` entries carry the file suffix, so `build.rs`
writes `qrc:/qt/qml/RowPlay/Environments/<set>/<file>` for
`kind: "set" path: "/replay-assets/environments/<set>/<file>"` (the web's
`/replay-assets/` prefix maps to the rcc root).

## Gate

- `Main.qml` replay steps already switch sports and grab; `loadVenue()` logs
  `replay venue <sport>: …` on success, `replay venue FAILED <sport>: …` on
  any failure. `qml_runtime_gate.rs` reads the vendored contracts
  (`assets/replay/venues/*.json`, serde_json is already an app dependency)
  and asserts the exact node/group/instance/material counts per sport, and
  that no FAILED line appears.
- Tier cycling steps (62–65) now also exercise venue reloads; the extended
  texture assertion counts venue textures in the scene (logged by
  `replay venue textures <tier>: n`), 0 at Low/Medium.
- `assert_shadows` compares the High-tier rower with its unshadowed
  twin pixel by pixel (#99, R4.2), so there are no region fractions to
  re-derive when the venue moves the luminance regions.

## Performance expectations

The venue adds ~25–80k vertices per sport-tier (contracts' inventory) as
static geometry. Draw calls rise by the meshes: each instanced group is
one draw, its per-instance tints included. Medium (the default) is expected to stay near
the 5c profile; Ultra was already at/over budget and is the likely finding —
R5.2's ladder applies, starting with tier-dependent venue variants that
already exist (the Low bake is ~6× smaller than Ultra).

## Test plan

- app: `build.rs` gate runs in every build and checks each group's tints
  and texture files as it writes the tables; venue contract tests from 6a keep
  covering the vendored bytes.
- gate: venue inventory lines (exact), FAILED never, venue texture counts,
  existing screenshot/shadow/diversity assertions with re-derived regions if
  needed.
- bench: per sport × tier with ghost, `QSG_NO_VSYNC=1`, on hardware GL;
  governor rollback re-check; numbers in the PR and roadmap.
