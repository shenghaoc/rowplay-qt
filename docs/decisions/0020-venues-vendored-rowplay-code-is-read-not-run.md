# ADR 0020 — rowplay's code is read, never run; venues are vendored assets

Status: accepted.

## Context

rowplay-qt takes behaviour from rowplay and rowplay-studio from their
source text (ADR 0024). A reviewer can examine a source text. A run of
their code makes a toolchain (a Node version, a host, `node_modules`) the
provenance of the expected behaviour, and a reviewer cannot examine that.
A run also makes the build and the tests dependent on a checkout of a
different repository.

## Decision

1. **No tooling runs JavaScript or TypeScript.** No script installs or
   calls Node, and no workflow sets it up. Nothing in the repository runs
   the code of rowplay or rowplay-studio.
2. **No fixture comes from a run of their code.** `tests/fixtures/` holds
   plain data:
   - the redacted Concept2 payloads, with expectations computed by hand
   - the small Studio-semantics files that `PROVENANCE.md` lists, each
     with its source and SHA-256
3. **The `i18n/*.ts` files are the source of the strings.** Edit the
   Linguist catalogues directly. No generator and no regeneration test
   exist. Review keeps the id scheme (dotted keys, empty `<source>`,
   English in `<oldsource>`) and the access-key markers (ADR 0019).
4. **The venues are vendored assets with no generator in the repository.**
   - `crates/rowplay-app/tests/asset_hashes.rs` pins the `.glb` files, the
     contract sidecars and the procedural maps in `assets/replay/venues/`
     by SHA-256.
   - `ASSET_PROVENANCE.md` records their source: a bake of the web builder
     at rowplay `011e830`. The SkiErg files are that bake without its hills,
      snowbanks and trees, which `ski-environment.blend` supplies, and without
      its structures, which `ski-dressing.blend` supplies (ADR 0016). The
      BikeErg files are that bake without its stands, finish gantry,
      scoreboard and roof trusses, which `bike-dressing.blend` supplies. The
      rower files were removed, because the authored rowing assets replace
      all of the rower bake (ADR 0016).
   - A change to a venue asset is a reviewed change of the hash table.
5. **`build.rs` changes each venue contract into the data that Qt reads.**
   - Adjacent to the balsam component, it writes a QML component. The
     properties of that component hold the dark colours of the materials,
     the vertex-colour flags and the tier textures.
   - It writes one `FileInstancing` table for each instanced group. Thus
     each group is one draw with a tint for each instance.
   - balsam supplies the light materials from the GLB.
   - At run time, Rust reads only the shadow roles of the venues
     (`venue_runtime`).

A native venue builder is open work ([roadmap](../roadmap.md)). It can
replace the vendored venues, one sport at a time. Its source is to be Rust,
Blender and QML, written from `renderer3dEnvironment.ts` and
`renderer3dVenueKit.ts`. The authored rowing scene of ADR 0016 is the first
part.

## Consequences

- The venues are not reproducible byte for byte from rowplay, and no test
  makes that claim. The bytes cannot change without a record, because
  SHA-256 pins each file.
- Behaviour with no fixture has unit tests. Their expectations come from
  the source text, hand arithmetic or an invariant.
- Some values in the code were first measured from a run. Examples are the
  per-step budgets of the dense guard, the buried-hull-roll limit of the
  gate, and `SHADOW_CASTERS` and `SHADOW_RECEIVERS` in `venue_runtime`.
  They are recorded numbers of this repository, not oracles.
- Contributors do not install Node. The toolchain is Rust, Qt, Python and
  Blender.
