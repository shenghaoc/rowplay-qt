# ADR 0001 — Rust for all logic, Qt Bridges for Rust to QML, Qt Quick 3D and Qt Graphs

Status: accepted

## Context

rowplay-qt is the desktop application of RowPlay for Linux, macOS and
Windows. It must have one native code base, a real-time 3D replay and
charts. A second code base in C++ is not acceptable. The web application
and rowplay-studio show that the domain logic fits a typed core.

## Decision

- Rust implements all application logic. The code style is in
  [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Qt Bridges for Rust (the `qtbridge` crate, at an exact version) exposes
  Rust objects to QML and Qt Quick.
- The bridge is thin. QML calls one `tick(dt)` slot for each frame and reads
  compact properties. Rust does the mathematics of each frame.
- Qt Quick 3D renders the replay. Qt Graphs renders the charts. Qt 6.12 is
  the baseline.
- Use the feature of Qt where Qt has it. If `qtbridge` or `cxx-qt-lib` gives
  Rust an interface to it, use that interface. If neither does, a small C++
  header in one of the two crates below gives it to Rust. Qt Bridges is a
  Technology Preview and binds few classes of `QtCore`.
- `rowplay-qtcore` contains the `QtCore` classes of the application. Each
  module has one header and a safe Rust interface:
  - `src/locale.h`: `QLocale`, for the numbers, the dates and the times of
    day that the user sees.
  - `src/standard_paths.h`: `QStandardPaths`, for the directories.
  - `src/settings.h`: `QSettings`, for the preferences.
  - `src/messages.h`: `qInstallMessageHandler`, for the messages of Qt and
    QML in the log.
  - `src/text.h` converts the text of Rust and Qt for the others.
- `rowplay-quicktest` is for the tests only: the application does not link
  it, because only the dev-dependencies of `rowplay-app` name the crate.
  Each of its two headers gives Rust one function:
  - `src/quick_test.h` calls `quick_test_main` of Qt. The bridge cannot give
    that function its `char **argv`
    ([qt-bridges-notes.md](../qt-bridges-notes.md), "No Qt Quick Test entry
    point").
  - `src/qmltypes.h` writes `qml/RowPlay/backend.qmltypes` from the
    `QMetaObject` of each registered singleton
    ([qt-bridges-notes.md](../qt-bridges-notes.md), "An unregistered
    property reads as `undefined`"). The bridge gives Rust no access to a
    `QMetaObject`. Only the private header of `QQmlMetaType` lists the
    registered types, thus a new version of Qt can change it.
- This C++ is header-only, with no `.cpp` file, no moc and no `QObject`
  subclass. It has no logic of the application: a function calls Qt and
  converts the types. `cxx-qt-build` builds it. The two crates have their own
  lint table without `unsafe_code = "forbid"`, because a CXX bridge declares
  the functions in an `unsafe extern` block.
- `rowplay-viewmodel` and `rowplay-core` do not link `rowplay-qtcore`. The
  build script of `rowplay-app` links the two, and on macOS a build script
  gets no rpath, thus it cannot load the Qt frameworks. They use a trait that
  `rowplay-qtcore` implements (`rowplay_core::formatting::Locale`).

## Consequences

- A build of the workspace must have a Qt installation (ADR 0006).
- [docs/architecture.md](../architecture.md) gives the rules for work
  with `qtbridge`.
- Qt Quick 3D and Qt Graphs set the licence (ADR 0002).
- `build.rs` makes the Qt resources with `rcc --binary`. The application
  registers them with `qtbridge::qresource::register_bytes`. This is Qt
  tooling, not C++.
