# ADR 0027 — QML component tests run Qt on the main thread

Status: accepted

## Context

The gate walk tests the full application and takes a long time. Qt Quick
Test can test one QML component in seconds. `qmltestrunner` cannot load the
Rust QML types of the application, thus a Rust test must start Qt Quick
Test (ADR 0001).

A process has one `QGuiApplication`, and macOS aborts if a thread other
than the main thread makes it. libtest runs each test on a thread of its
own.

## Decision

- The QML tests are the test target `quick` of `rowplay-app`, without the
  libtest harness (`harness = false`).
- Each `tests/quick/tst_*.qml` file is one test. It runs in its own process
  of the test binary, on the main thread of that process.
- `libtest-mimic` gives the target the command line of libtest.
- The target must register the QML singletons. Thus `rowplay-app` is a
  library (`rowplay_app::run`, `rowplay_app::set_up_quick_test`) and a
  binary whose `main` calls `run`.

## Consequences

- `cargo test` and `cargo nextest run` run the QML component tests
  ([CONTRIBUTING.md](../../CONTRIBUTING.md#qml-component-tests)).
- The gate walk keeps the checks of the full application.
