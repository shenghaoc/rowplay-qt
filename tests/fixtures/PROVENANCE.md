# Fixture provenance

Each fixture in this directory is a copy from **shenghaoc/rowplay-studio**
at commit `3d406a5b7677372de35fb0817c7133a2589c6564`
(`Tests/RowPlayCoreTests/Fixtures/`). The table shows the one file that
differs from its source.

- `manifest.json` lists the size and the SHA-256 of each file. The tests of
  `crates/rowplay-fixtures` fail on a difference and on a file that the
  manifest does not list.
- Do not make a fixture from a run of rowplay or rowplay-studio code
  (ADR 0020). You can add, change or write a fixture manually. Then update
  `manifest.json` and the table.
- `Concept2/REDACTION.md` gives the redaction policy. No fixture contains
  real athlete data, tokens, cookies or hardware identifiers.

## Fixtures

| Fixture | Origin | Notes |
| --- | --- | --- |
| `Concept2/*.fixture.json` | Sanitised Concept2 Logbook API response bodies, copied from the web repo's golden fixtures into Studio | Data in the shape of the real API. The `expected.*` values were computed by hand from the documented wire units (`Concept2/REDACTION.md`). |
| `Concept2/REDACTION.md` | Studio | The redaction policy. |
| `duration-band-parity.json` | Studio | Boundary cases of `durationBand`, from Studio's `DurationBandParityTests`. |
| `performance-predictor-parity.json` | Studio | Predictor outputs from Studio's `PerformancePredictorParityTests`. The format is that of Swift's `JSONEncoder` (sorted keys, `" : "`). |
| `replay-race-gap-parity.json`, `replay-race-result-parity.json`, `replay-rival-sources-parity.json` | Studio | Replay helpers with Studio semantics. The interpolated finish crossing is a documented deviation (`docs/source-map.md`). |

The specs of Studio give the origin of the last three rows as "verified web
output" and "hand-verified". No script or metadata in the two repositories
shows that origin. It is not known if a person or a run of rowplay code made
their expected values.
