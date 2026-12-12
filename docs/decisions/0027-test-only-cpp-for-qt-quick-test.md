# ADR 0027 — One test-only C++ function for Qt Quick Test

Status: accepted. Amends ADR 0001: the app has no hand-written C++, and the
test code has one C++ function.

## Context

The gate walk tests the full app. It takes a long time, thus a QML change
waits for the full walk before it is tested. Qt Quick Test can test one QML
component in seconds, but it starts through `quick_test_main`, a C++
function with a `char **argv` argument. CXX cannot give C++ a `char **`, and
qtbridge 0.4.1 and cxx-qt-lib 0.10.0 do not bind the function. The
`quicktest` crate of qtbridge-rust has a host for it, but it is not on
crates.io and it is internal to that repository.

The options:

1. `qmltestrunner`: it cannot load the Rust QML types of the app.
2. The `quicktest` crate from Git: its own copy of `qtbridge-type-lib`
   conflicts with the crates.io copy of the app (`links`), thus a `[patch]`
   is necessary. It is not a published dependency.
3. One C++ function in a test-only crate that makes the argument vector
   and calls `quick_test_main`.

## Decision

- `crates/rowplay-quicktest` (`publish = false`) has one C++ function,
  `rowplay::quick_test_main` in `src/quick_test.h`. It is header-only: no
  `.cpp` file, no moc and no `QObject`.
- `cxx-qt-build`, the build of qtbridge, generates the bridge, finds Qt
  through `qmake` and links the `QuickTest` module. The crate has no Qt
  discovery of its own.
- Only `rowplay-app`'s dev-dependencies name the crate. It is not a
  default member of the workspace.
- The crate has its own lint table without `unsafe_code = "forbid"`: the
  CXX bridge declares the C++ function in an `unsafe extern` block.
- The QML tests are `rowplay-app`'s test target `quick`, without the
  libtest harness. Each file runs on the main thread of its own process:
  a process has one `QGuiApplication`, and macOS aborts when a thread
  other than the main thread makes it (libtest runs each test on a thread
  of its own). `libtest-mimic` gives the target libtest's command line.
- To let that target register the singletons, `rowplay-app` is a library
  (`rowplay_app::run`, `rowplay_app::set_up_quick_test`) and a binary whose
  `main` calls `run`.

## Consequences

- QML component tests run under `cargo test` and `cargo nextest run`
  (CONTRIBUTING.md, "QML component tests"). The gate walk keeps the full-app
  checks.
- The release build has no new C++, and no new dependency.
- When qtbridge or cxx-qt-lib supplies `quick_test_main`, or crates.io has
  the `quicktest` crate, this ADR gets a successor and the C++ function is
  removed.
