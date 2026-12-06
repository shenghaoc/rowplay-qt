# Baked venues

The RowErg regatta basin, SkiErg alpine stadium and BikeErg velodrome as
static glTF. They were baked from the pinned rowplay checkout (rowplay
`011e830`, ADR 0005, ADR 0010) before ADR 0020 removed the baking tool:
**these are vendored assets with no in-repo generator**. A native venue
builder ported by reading `renderer3dEnvironment.ts` / `renderer3dVenueKit.ts`
is future work (ADR 0020), not started.

## Files

One `.glb` and one `.json` contract per sport per quality tier, plus the
procedural maps:

```
rowplay-venue-<sport>-<tier>.glb    sport = rower | skierg | bike
rowplay-venue-<sport>-<tier>.json   tier  = low | medium | high | ultra
procedural/<map>-<size>.png
MANIFEST.json                       reviewed size + SHA-256 of every file
```

Low/Medium/High/Ultra differ in geometry, so all four exist. Every file is
SHA-256-pinned in `MANIFEST.json` and in
`crates/rowplay-app/tests/asset_hashes.rs`; a change to a venue asset is a
reviewed, hand-made re-pin of both, and of its row in `ASSET_PROVENANCE.md`.
The `"generator"` and `"generatedBy"` fields recorded inside the contracts and
the manifest name the removed baker: they are part of the pinned bytes and
describe how the files were made, not something to run.

## Contract JSON

The sidecar is what the runtime needs beyond geometry:

- `materials`: every material name → type, light/dark base colour,
  roughness/metalness, opacity, alpha mode, vertex-colour and depth-write
  flags, and the texture bindings per slot. Set bindings name the vendored
  Poly Haven derivative under `assets/replay/environments/`; procedural
  bindings name a map under `procedural/`. Texture `repeat` is already
  multiplied into the GLB's UVs (Qt Quick 3D textures carry no UV transform),
  and the value stays recorded here for reference.
- `instancing`: instance transforms (position, quaternion, scale) and optional
  per-instance colour tints, keyed by the archetype node name. three.js would
  write `EXT_mesh_gpu_instancing`, but balsam drops that extension silently
  and Blender expands it, so instances travel here and the GLB holds one
  archetype mesh per group (ADR 0010, superseded by ADR 0020 for the tool).
- `hidden`: names of meshes the web builds but hides (the generic infield
  underlay the RowErg/SkiErg centre replaces); they are not in the GLB.
- `environmentDetail`, `innerR` (22) and `outerR` (34): the web's tier detail
  level and the course radii the venue is placed around.
- `inventory` and `bounds`: structural facts asserted by the build-time drift
  gate and the gate tests.

## Naming convention

Every node and material is named `environment:<sport>:<thing>`, matching the
web builder (`renderer3d.ts` / `renderer3dEnvironment.ts`), so
`docs/source-map.md` stays greppable. The root node is
`venue-<sport>-<tier>`. Instance groups keep the archetype node's name, and
the contract's `instancing` keys are those names.

## Licence and provenance

Baked from rowplay's MIT-licensed venue builders; rows are in
`ASSET_PROVENANCE.md` and the byte pins in
`crates/rowplay-app/tests/asset_hashes.rs`.
