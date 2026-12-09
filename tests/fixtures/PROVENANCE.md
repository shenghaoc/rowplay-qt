# Fixture provenance

Every file in this directory (except this note and `manifest.json`) was copied
verbatim from **shenghaoc/rowplay-studio** at commit `3d406a5b7677372de35fb0817c7133a2589c6564`
(`Tests/RowPlayCoreTests/Fixtures/`). `manifest.json` lists the size and SHA-256
of every file and is checked by `crates/rowplay-fixtures` tests, which also fail
on a file the manifest does not list.

**No fixture here was produced by executing rowplay's or rowplay-studio's
code** (ADR 0020).

A fixture is test data like any other: it may be added, edited or
hand-authored. Its size and SHA-256 go in `manifest.json`, and its row below
says where it came from and whether it differs from that source.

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
| `stroke-pose-parity.json` | Studio, edited | Three cases (one per sport) with hand-verified **ranges** for Studio's frame-based `computeAtTime`, not the web's stroke pipeline. Edited on 2026-12-09: the SkiErg case's `driveFracRange` is [0.266, 0.267] in place of Studio's [0.459, 0.461], because the SkiErg's drive share is now the published poling share, (11 × 26.9 + 5 × 26) / 16 = 26.61875 % (`stroke_model::SKIERG_POLING_SHARE`). |

The origin of the last four rows is stated by Studio's own specs ("verified web
output", "hand-verified") but not shown by any script or metadata in either
repository. Whether a person or a run of rowplay's code produced their expected
values is **unclear**, so they were kept; the removal pull request lists them
for the owner to decide.
