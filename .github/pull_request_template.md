## Scope

<!-- The roadmap item or the correction. Link the roadmap entry or the issue. -->

## Validation

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets -- -D warnings` (add `--workspace` where Qt is installed)
- [ ] `cargo test --workspace` (or the Qt-free default members; tell which crates ran)
- [ ] `git diff --check`
- [ ] The application builds where Qt is available (`cargo build -p rowplay-app`)
- [ ] For a QML or 3D change: a link to the nightly run on the branch whose artifacts contain the captures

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
