# ADR 0006 — Rust core first: app → platform → core

Status: accepted

## Context

The fixtures in `tests/fixtures/` are the test oracle of the domain logic.
The tests compare the logic with them directly, not through the user
interface. rowplay-studio has the same layers.

## Decision

The repository is a Cargo workspace. A crate depends only on the crates
below it in this table.

| Crate | Contents |
| --- | --- |
| `rowplay-app` | The application, a library and a thin binary: `qtbridge` objects, the QML shell, the Qt Quick 3D replay and the Qt Graphs charts. |
| `rowplay-viewmodel` | The logic of the user interface: filters, sort orders, chart series, display text and the state of the replay scene. |
| `rowplay-platform` | Services behind traits, each with a mock: `TokenStore`, `WorkoutCache`, `Concept2Client`, `PreferencesStore`, the library load and the log sinks. |
| `rowplay-core` | The domain: models, formats, analytics, the replay engine and the demo library. Its only input and output is the parse of byte slices. |
| `rowplay-qtcore` | The `QtCore` classes that the Rust bindings of Qt do not have (ADR 0001). |
| `rowplay-geometry` | The 3D replay in numbers: the motion and the pose of the athlete, the equipment, the courses and the contracts of the assets. |
| `rowplay-fixtures` | The loader for the fixtures in `tests/fixtures/`. For development only. |

- A crate of any layer can use Qt.
- The build script of `rowplay-app` uses `rowplay-geometry` only. It
  validates the assets and writes the tables and the QML of the scene with
  the code that the application runs.
- [docs/architecture.md](../architecture.md) gives the rules of each layer,
  the privacy invariants and demo mode.

## Consequences

- `cargo build` and `cargo test` at the workspace root use all crates, and
  they must have Qt.
