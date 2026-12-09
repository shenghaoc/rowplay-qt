# rowplay-qt

rowplay-qt is the cross-platform (Linux, macOS, Windows) desktop app for
Concept2 logbook analytics and real-time workout replay for RowErg, SkiErg
and BikeErg athletes, and the lead implementation of RowPlay. Rust
implements all logic; Qt Bridges for Rust exposes it to QML / Qt Quick; Qt
Quick 3D renders the replay and Qt Graphs the charts. It is not affiliated
with Concept2.

The project's rules are in its human documentation:

- [README.md](README.md): what the app does, how to install Qt and run it,
  and the repository layout.
- [CONTRIBUTING.md](CONTRIBUTING.md): build and test commands, the gate
  walk, reading captures, code style, documentation duties and pull
  requests.
- [docs/architecture.md](docs/architecture.md): the crate layers, prior
  art, privacy and security invariants and demo mode.
- [docs/ci-and-releases.md](docs/ci-and-releases.md): CI, the nightly
  legs, caches, packaging and releases.
- [docs/design-system.md](docs/design-system.md): the UI and the rules for
  writing QML.
- [i18n/README.md](i18n/README.md): the translation catalogues.
- [docs/decisions/](docs/decisions/README.md): the accepted architecture
  decisions.
- [docs/roadmap.md](docs/roadmap.md): status and open work, with the
  Blender work in [tools/blender/README.md](tools/blender/README.md) and
  the `docs/blender-*.md` records.
- [docs/qt-bridges-notes.md](docs/qt-bridges-notes.md) and
  [docs/source-map.md](docs/source-map.md): Qt Bridges findings and where
  ported code was read from.

Follow the rules in these documents that apply to your change.
