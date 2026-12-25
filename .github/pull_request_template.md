## Scope

<!-- The roadmap item or the correction. Link the roadmap entry or the issue. -->

## Validation

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test` (or tell which crates ran)
- [ ] `git diff --check`
- [ ] `cargo build`
- [ ] For a QML or 3D change: a link to the CI run whose artifacts contain the captures

## Toolchain

<!-- rustc, cargo, Qt (`qmake -query QT_VERSION`), OS. -->

## Documentation (a reviewer must reject a pull request without it)

- [ ] `docs/roadmap.md` shows the open work
- [ ] `docs/qt-bridges-notes.md` records each Qt Bridges problem, defect or missing function, with a minimal example
- [ ] An ADR in `docs/decisions/` records each architectural decision, and each task for which C++ is necessary
- [ ] `ASSET_PROVENANCE.md` and `tests/fixtures/PROVENANCE.md` record each vendored asset or fixture
- [ ] Each new source file has the SPDX header

## Deferred work, known gaps, Qt Bridges problems

<!-- The work that you did not do, and the reason. Each qtbridge problem. -->
