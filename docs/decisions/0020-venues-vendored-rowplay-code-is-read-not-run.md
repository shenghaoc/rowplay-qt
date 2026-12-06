# ADR 0020 — rowplay's code is read, never run; venues are vendored assets

Status: accepted (2026-12-07, owner-directed). Supersedes ADR 0010 (the venue
baking route). Amends ADR 0005 (its "bake with the web exporter" half), ADR
0011 (the `tools/vendor-venues.py` consequence) and ADR 0019 (the generated
catalogues and the `i18n_parity` test).

## Context

rowplay-qt grew a set of Node tools that execute rowplay's TypeScript to
produce things this repository then trusts:

- `tools/bake-venues/` ran the web's `renderer3dEnvironment.ts` headless under
  Node and baked the venues to `.glb` (ADR 0010), checked nightly by
  `venue-bake-check.yml`;
- thirteen `tools/*.mjs` generators and Studio's
  `export_rowplay_native_parity.mjs` evaluated the web's avatar, motion graph,
  stroke model and renderer and recorded what they returned as parity fixtures;
- `tools/convert-locales.mjs` imported the web's locale modules and wrote the
  Qt `.ts` catalogues, which `i18n_parity.rs` regenerated and compared.

The owner's principle: **rowplay-qt is ported by reading rowplay's source and
writing the idiomatic Rust / QML equivalent**, as a port of one language to
another is normally done. It never runs rowplay's code to obtain expected
behaviour. Anything that exists to run rowplay's TypeScript, or whose content
was produced by running it, does not belong here. A fixture recorded from
running the web is a second copy of the web's behaviour whose provenance is a
toolchain (Node version, host, `node_modules`) rather than a reading, and the
pinned reference checkout it needs is not part of the repository.

## Decision

1. **No JavaScript or TypeScript execution tooling.** `tools/*.mjs`,
   `tools/bake-venues/` and `.github/workflows/venue-bake-check.yml` are
   removed, with `tools/vendor-venues.py` (its only input was the bake's
   staging directory) and the Blender hygiene pass `tools/bake-venues/cleanup.py`
   (its only caller was `bake.sh`). No workflow installs Node.
2. **No fixture produced by executing rowplay's code.** `tests/fixtures/`
   keeps only what Studio holds as plain data: the redacted Concept2 payloads
   with hand-computed expectations, and the small Studio-semantics files whose
   provenance cannot be shown to be a run (listed in `PROVENANCE.md`). The
   fixtures recorded from the running web, the tests that asserted only against
   them, and their harness are removed. `tools/vendor-fixtures.py` only copies
   Studio's files.
3. **`i18n/*.ts` are the source of truth.** The Linguist catalogues are edited
   directly; there is no generator and no regeneration test. The id scheme (the
   web's dotted keys, empty `<source>`, English in `<oldsource>`) and the
   access-key markers (ADR 0019) are unchanged and are kept by hand and by
   review.
4. **Venues are vendored assets with no in-repo generator.** The `.glb` files,
   contract sidecars and procedural maps under `assets/replay/venues/` stay as
   they are, pinned by `venues/MANIFEST.json` and by SHA-256 in
   `crates/rowplay-app/tests/asset_hashes.rs`. Their provenance rows in
   `ASSET_PROVENANCE.md` say where they came from (a bake of the web builder at
   rowplay `011e830`, run before this decision) and that nothing in the
   repository regenerates them. A change to a venue asset is a reviewed,
   hand-made re-pin of the manifest and the hash table.

   **Future work, not started here:** a native venue builder ported from the
   web's `renderer3dEnvironment.ts` and `renderer3dVenueKit.ts` by reading
   their source and writing the Rust / Blender / QML equivalent (ADR 0016's
   authored rowing venue is already a step in that direction). It would
   replace the vendored venues one sport at a time; until a decision records
   it, ADR 0005's "do not port" is unchanged in effect and the vendored files
   are what ships.

## Consequences

- The claim ADR 0010 made, that the venues are byte-reproducible from the
  pinned reference, no longer exists and is not tested. Bytes still cannot
  drift silently: every file stays SHA-256-pinned.
- Parity coverage shrinks where it rested on run-derived corpora: the motion
  graph, the 2D kinematics projections, the equipment and grip closures, the
  rig-phase calibrations, the stroke-model pipeline and the V4 / athlete oar /
  hull roll / venue shadow oracles no longer have a fixture. The pull request
  that removed them lists every deleted test and the behaviour it covered, so
  coverage can be rebuilt from the source (by reading it) test by test. The
  ports' own unit tests, which re-express `*.test.ts` suites, remain.
- Values already in the code that were first measured from a run (the dense
  guard's per-step budgets, `GRIP_CONTACT_BUDGET`, the gate's buried-hull-roll
  limit, `venue_runtime::SHADOW_CASTERS` / `SHADOW_RECEIVERS`) stay as the
  port's own recorded numbers. They are not oracles; a future review of each
  against the web's source is open work.
- Contributors without Node lose nothing: the toolchain is Rust, Qt, Python
  and Blender.
