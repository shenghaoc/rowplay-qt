# Baked venues

This directory contains the SkiErg alpine stadium as static glTF. The files come from one bake of
the MIT venue builders of rowplay at `011e830` (ADR 0005). They are vendored
assets, and this repository has no generator for them (ADR 0020).

The SkiErg files do not have the hills, the snowbanks and the trees of the
bake. `assets/replay/authored/ski-environment.blend` supplies that
scenery. They do not have the timing arch, the pavilions, the terrace and
the floodlight poles and panels of the bake.
`assets/replay/authored/ski-dressing.blend` supplies those. The SkiErg Low
file thus has no instance group.

The BikeErg velodrome of the bake is not here. The authored velodrome
(`assets/replay/authored/velodrome.blend`) replaces it, so its files and
the two texture sets that only it used were removed. The last version is
in git history at `63465c4`.

The RowErg regatta basin of the bake is not here. The authored rowing
assets (`rowing-environment.blend`, `rowing-dressing.blend` and the water)
replaced every one of its nodes, so its files, its `water-sheen` maps and
the five texture sets that only it used were removed. The last version is
in git history at `7e60c6c`.

## Files

The SkiErg has one `.glb` file and one `.json` contract for each quality
tier. The four tiers have different geometry.

```
rowplay-venue-<sport>-<tier>.glb    sport = skierg
rowplay-venue-<sport>-<tier>.json   tier  = low | medium | high | ultra
procedural/<map>-<size>.png
```

`crates/rowplay-app/tests/asset_hashes.rs` pins the size and the SHA-256 of
each file, and `ASSET_PROVENANCE.md` has a row for each file. To change a
venue asset, review the change and update the pin and the row manually.

The `source.generator` field of a contract is the name of the web baker. It
is part of the pinned bytes. Do not try to run that baker.

## Contract JSON

The contract holds the data that the scene must have in addition to the
geometry. `build.rs` reads it at build time (ADR 0020). balsam generates the
light materials from the GLB. `build.rs` writes a second component with the
dark colours, the vertex-colour flags and the tier textures. It also writes
one `FileInstancing` table for each instance group. The application does not
read the contract at run time.

| Key | Content |
| --- | --- |
| `materials` | For each material name: type, light and dark base colour, roughness, metalness, opacity, alpha mode, vertex-colour flag, depth-write flag and the texture binding of each slot |
| `instancing` | For each archetype node name: instance transforms (position, quaternion, scale) and optional colour tints |
| `hidden` | Names of meshes that the web builds but hides. They are not in the GLB. |
| `environmentDetail` | The tier detail level of the web |
| `innerR` (22), `outerR` (34) | The course radii that the venue surrounds |
| `inventory` | The counts of the nodes, meshes, instance groups, instances and materials. The venue validation (`venue.rs`) compares them with the GLB, and the gate walk compares them with the venue that it loads. |
| `bounds` | The union of the POSITION bounds of the meshes in the GLB. No code reads it. |

- A `set` texture binding gives a Poly Haven derivative in
  `assets/replay/environments/`. A `procedural` binding gives a map in
  `procedural/`.
- The UVs of the GLB already include the texture `repeat` value. The
  contract keeps the value as a record.
- balsam drops the `EXT_mesh_gpu_instancing` extension with no message, and
  Blender expands it. Thus the contract holds the instances, and the GLB
  holds one archetype mesh for each group.

## Names

- Each node and each material has the name `environment:<sport>:<thing>`,
  from the web builder (`renderer3d.ts`, `renderer3dEnvironment.ts`).
- The root node is `venue-<sport>-<tier>`.
- An instance group has the name of its archetype node. The keys of
  `instancing` are those names.
