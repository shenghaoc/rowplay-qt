# ADR 0020 — rowplay's code is read, never run; venues are vendored assets

Status: accepted (2026-12-07, owner-directed).

## Context

rowplay-qt takes behaviour from rowplay and rowplay-studio by reading their
source (ADR 0024). Running their code to obtain expected behaviour would
make a toolchain (a Node version, a host, `node_modules`) the provenance of
what this repository trusts, where a reading is the provenance a reviewer
can check, and it would need a checkout of the other repository to build or
test this one.

## Decision

1. **No JavaScript or TypeScript execution tooling.** No script installs or
   calls Node, and no workflow sets it up. Nothing in the repository runs
   rowplay's or rowplay-studio's code.
2. **No fixture produced by executing their code.** `tests/fixtures/`
   holds plain data: the redacted Concept2 payloads with hand-computed
   expectations, and the small Studio-semantics files listed in
   `PROVENANCE.md`, each with its source and SHA-256.
3. **`i18n/*.ts` are the strings' source.** The Linguist catalogues are
   edited directly; there is no generator and no regeneration test. The id
   scheme (dotted keys, empty `<source>`, English in `<oldsource>`) and the
   access-key markers (ADR 0019) are kept by hand and by review.
4. **Venues are vendored assets with no in-repo generator.** The `.glb`
   files, contract sidecars and procedural maps under
   `assets/replay/venues/` are pinned by SHA-256 in
   `crates/rowplay-app/tests/asset_hashes.rs`. Their provenance rows in
   `ASSET_PROVENANCE.md` say where they came from (a bake of the web builder
   at rowplay `011e830`) and that nothing in the repository regenerates
   them. A change to a venue asset is a reviewed re-pin of the hash table.

   `build.rs` turns each contract into what Qt reads: beside balsam's
   component it writes a QML component whose properties carry the
   materials' dark colours, vertex-colour flags and tier textures, and one
   `FileInstancing` table per instanced group, so each group is one draw
   with its per-instance tints. balsam supplies the light materials from the
   GLB. Rust reads nothing of the venues at run time but their shadow roles
   (`venue_runtime`).

   A native venue builder, written as Rust, Blender and QML from a reading
   of `renderer3dEnvironment.ts` and `renderer3dVenueKit.ts`, is future work
   (ADR 0016's authored rowing venue is a step in that direction). It would
   replace the vendored venues one sport at a time.

## Consequences

- The venues are not claimed to be byte-reproducible from rowplay, and that
  is not tested. Bytes cannot drift silently: every file is
  SHA-256-pinned.
- Behaviour with no fixture is covered by unit tests whose expectations
  come from a reading of the source, hand arithmetic or an invariant.
- Values in the code that were first measured from a run (the dense guard's
  per-step budgets, `GRIP_CONTACT_BUDGET`, the gate's buried-hull-roll
  limit, `venue_runtime::SHADOW_CASTERS` / `SHADOW_RECEIVERS`) are the
  repository's own recorded numbers, not oracles.
- Contributors need no Node: the toolchain is Rust, Qt, Python and Blender.
