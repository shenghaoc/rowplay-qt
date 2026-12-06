# Fixture provenance

Every file in this directory (except this note and `manifest.json`) was copied
verbatim from **shenghaoc/rowplay-studio** at commit `3d406a5b7677372de35fb0817c7133a2589c6564`
(`Tests/RowPlayCoreTests/Fixtures/`). `manifest.json` lists the size and SHA-256
of every file and is checked by `crates/rowplay-fixtures` tests, which also fail
on a file the manifest does not list.

**No fixture here was produced by executing rowplay's code** (ADR 0020).
rowplay-qt is ported by reading rowplay's source and writing the Rust / QML
equivalent; it never runs the web app's TypeScript to obtain expected
behaviour. Fixtures that were generated that way, by this repository's own
`tools/gen-*.mjs` generators or by Studio's `export_rowplay_native_parity.mjs`,
were removed together with the tests that asserted against them (the list is in
the pull request that removed them).

Never edit a fixture by hand. To refresh, run
`python3 tools/vendor-fixtures.py <path-to-rowplay-studio-checkout>` and record
the new commit here.

Redaction policy: see `Concept2/REDACTION.md` (copied from Studio). No fixture
contains real athlete data, tokens, cookies, or hardware identifiers.

## What each fixture is

| Fixture | Origin | Notes |
| --- | --- | --- |
| `Concept2/*.fixture.json` | Sanitised Concept2 Logbook API response bodies, copied from the web repo's golden fixtures into Studio | Real API-shaped data; `expected.*` values were computed by hand from the documented wire units (`Concept2/REDACTION.md`). |
| `Concept2/REDACTION.md` | Studio | The redaction policy above. |
| `duration-band-parity.json` | Studio | Boundary cases of `durationBand`, written in Studio's `DurationBandParityTests`. |
| `performance-predictor-parity.json` | Studio | Predictor outputs from Studio's `PerformancePredictorParityTests`; formatted the way Swift's `JSONEncoder` pretty-prints (sorted keys, `" : "`). |
| `replay-race-gap-parity.json`, `replay-race-result-parity.json`, `replay-rival-sources-parity.json` | Studio | Studio-semantics replay helpers (the interpolated finish crossing is a documented deviation, `docs/source-map.md`). |
| `stroke-pose-parity.json` | Studio | Three cases (one per sport) with hand-verified **ranges** for Studio's frame-based `computeAtTime`, not the web's stroke pipeline. |

The origin of the last four rows is stated by Studio's own specs ("verified web
output", "hand-verified") but not shown by any script or metadata in either
repository. Whether a person or a run of rowplay's code produced their expected
values is **unclear**, so they were kept; the removal pull request lists them
for the owner to decide.
