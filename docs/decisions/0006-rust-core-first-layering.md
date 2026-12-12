# ADR 0006 — Rust core first: app → platform → core

Status: accepted

## Context

Qt Bridges is a beta, and a Qt installation makes CI slow. The fixtures in
`tests/fixtures/` are the test oracle. Thus the domain logic must build and
run its tests without Qt. rowplay-studio has the same layers for the same
reason.

## Decision

The repository is a Cargo workspace. A crate depends only on the crates
below it in this table.

| Crate | Uses Qt | Contents |
| --- | --- | --- |
| `rowplay-app` | yes | The application, a library and a thin binary: `qtbridge` objects, the QML shell, the Qt Quick 3D replay and the Qt Graphs charts. |
| `rowplay-viewmodel` | no | The logic of the user interface: filters, sort orders, chart series, display text and the replay data. |
| `rowplay-platform` | no | Services behind traits, each with a mock: `TokenStore`, `WorkoutCache`, `Concept2Client`, `PreferencesStore`, the library load and the log sinks. |
| `rowplay-core` | no | The domain: models, formats, analytics, the replay engine and the demo library. Its only input and output is the parse of byte slices. |
| `rowplay-fixtures` | no | The loader for the fixtures in `tests/fixtures/`. For development only. |

- All code that tests can examine without Qt is in a crate that does not
  use Qt.
- [docs/architecture.md](../architecture.md) gives the rules of each layer,
  the privacy invariants and demo mode.

## Consequences

- `cargo build` and `cargo test` at the workspace root use the crates
  without Qt (`default-members`). `--workspace` and `-p rowplay-app` must
  have Qt.
