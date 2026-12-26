# Architecture

Rust contains all the logic of rowplay-qt. Qt Bridges for Rust (`qtbridge`)
shows the logic to QML and Qt Quick. The [README](../README.md) gives the
repository layout. The [ADRs](decisions/README.md) give the reasons for the
decisions.

## Layers

The dependency direction is app → viewmodel → platform → core → geometry
(ADR 0006). `rowplay-core` and the crates above it use `rowplay-qtcore`.

`rowplay-geometry` contains the 3D replay in numbers: the motion and the
pose of the athlete, the equipment, the courses and the contracts of the
assets.

- No I/O. A reader gets a byte slice.
- The build script of `rowplay-app` uses it, and no other crate of the
  workspace, to validate the assets and to write the tables and the QML of
  the scene.
- `glam` gives its vector and quaternion types. `gltf` reads the assets
  with no file import, no URI import and no image decode.

`rowplay-core` contains the domain logic.

- No file or network I/O. It reads the clock only through
  `datetime::now_*`.
- ADR 0007 gives the crates that it can use.

`rowplay-platform` contains the services. Each service is a trait with a
production implementation and a mock.

- No tokio.
- The services are `TokenStore` (`KeyringTokenStore`), `WorkoutCache`
  (`SqliteWorkoutCache`), `Concept2Client` (`Concept2HttpClient`) and
  `PreferencesStore` (`SettingsPreferencesStore`, `QSettings`). The crate also
  contains the sync coordinator, `load_library`, `paths` and the log.
- ADR 0007 gives its I/O crates.

`rowplay-viewmodel` contains all the UI logic: filters, sorts, tiles,
display strings, date display, chart series, settings validation and
navigation state.

- No I/O.
- It can use `serde_json`, `chrono`, `chrono-tz`, `thiserror`, `strum`,
  `glam` and `noise`. `strum` derives the variant tables and string ids of
  the enums.
- Format all numbers and dates that the user sees in this crate or in
  `rowplay-core`, with `rowplay_qtcore::Locale`, the `QLocale` of the UI
  language: the decimal sign, the date and the clock. The time zones stay in
  Rust (`chrono-tz`). Do not format data values in QML: no `toFixed`, no
  `toLocaleString` and no JS `Date`.

`rowplay-qtcore` is the safe Rust interface to the `QtCore` classes that
`qtbridge` and `cxx-qt-lib` do not bind (ADR 0001).

`rowplay-app` is the application: a library and a thin binary, whose `main`
calls `rowplay_app::run`. `rowplay-quicktest` starts Qt Quick Test, for the
tests only.

- The backend objects (the `Library`, `Detail`, `Settings` and `Sync` QML
  singletons, with the `RowPlay` URI) are adapters for the view model. They
  contain no logic.
- For work in each frame, a QML `FrameAnimation` calls one `tick(dt)` slot
  and reads a compact result (ADR 0001). Measure the bridge calls for each
  frame before you add one.
- Sync and HTTP run on a `std::thread` worker
  ([qt-bridges-notes.md](qt-bridges-notes.md), "Worker threads").

Rules for all layers:

- A crate of any layer can use Qt (ADR 0006).
- Use the feature of Qt where Qt has it, through its Rust interface. If it
  has none, write a small C++ header in `rowplay-qtcore` (ADR 0001).
  `build.rs` can run the Qt tools `rcc`, `balsam`, `instancer` and `lupdate`.
- The C++ of `rowplay-quicktest` is for the tests only (ADR 0001). It starts
  Qt Quick Test and writes the type description of the QML singletons. The
  application does not link it.
- qtbridge has an exact version pin. Before you use an API, read the crate
  sources (`qtbridge`, `qtbridge-runtime`, `qtbridge-interfaces`,
  `qtbridge-gen`) and `github.com/qt/qtbridge-rust-examples`.
- Record each problem, defect or missing function of the bridge in
  [qt-bridges-notes.md](qt-bridges-notes.md) with a minimal example. The
  owner sends the records upstream.

## Accepted decisions

The code obeys the [ADRs](decisions/README.md). To change a direction, edit
an ADR or write a new ADR. Do not deviate in the code. If a contract
contains a defect, record a decision. Do not compensate in a different
layer (ADR 0017).

### Replay contracts

- Rust owns the meaning and the replay truth. Qt and QML own the object
  graph at run time. Blender and the Qt tools own the assets. Do not change
  the replay state, the timing, the frame, the pose or the contacts without
  a decision (ADR 0017).
- Rust calculates all values of the replay frame and QML assigns them
  (ADR 0025).
- Rust poses the athlete from the proportions of the athlete (ADR 0022,
  [athlete.md](athlete.md), [athlete-motion.md](athlete-motion.md)).
- The boat fits the athlete. `just hero-fit` measures the fit
  ([hero-fit.md](hero-fit.md)).
- Rust supplies the meaning and the timing of the water effects, and Qt
  Quick 3D Particles draws them
  ([water-effects.md](water-effects.md)).

## Prior art

rowplay-qt is the lead implementation, and rowplay (web) and
rowplay-studio (Swift) are prior art (ADR 0024). Read their source, and do
not run their code (ADR 0020).

- To read them, put their checkouts into the git-ignored `reference/`
  directory. [source-map.md](source-map.md) shows the source of each port.
- A copied asset, fixture or table of constants keeps its licence and its
  provenance (ADR 0002).
- Do not rename a port that has the name from the web (`fmt_time`,
  `pb_workout_ids`, `workout_local_day_key`). Give new code idiomatic Rust
  names.
- A test must get its expected values from a source that is not the code
  under test. Use manual arithmetic (and show it), an invariant (rigid
  lengths, symmetry, continuity) or a test suite from the prior art.
- Compare floats with a tolerance and give the tolerance in the test.
- `tests/fixtures/` contains test data: redacted Concept2 payloads and
  small helper files. `manifest.json` gives the SHA-256 of each file and
  `PROVENANCE.md` gives its source. The fixture tests examine the two.

### Rules for a port

- When you port a calibration or a mapping, read its full chain, from the
  input channel to the rendered value. Write the channel and the layer
  order in the module docs. A port can have the structure of the source but
  not its law, while all tests pass.
- Before you blame a defect on the architecture of the source, read the
  source to find the law. Find what a chain aims at and what each sport
  overrides.
- A contact residual does not prove an orientation. A solver can absorb an
  orientation error and report convergence. Use anatomy assertions for
  orientation: shaft directions, twist budgets and envelope checks.
- Do not increase a tolerance or skip a window to make a test pass. If a
  bound must have an exception, write a TODO with an issue number, and
  delete the exception with the correction.
- A large improvement is not parity. Compare the error that stays with the
  reference, step for step, and record it as a new issue.

## Privacy and security invariants

- Concept2 tokens stay only in the OS keychain (`keyring`). They do not go
  into files, logs, fixtures, preferences or analytics payloads.
  `SecretToken` has no `Display` and is not serialisable.
- Log with the macros of `tracing`, not with `eprintln!`, thus the line gets
  to the log file. The log (`rowplay_platform::logging`) applies
  `rowplay_core::privacy::redact` to each line and writes the home directory
  as `~`. This includes the messages of Qt and QML.
- The user attaches the log file to a bug report. Do not log a workout id, a
  result id or a Concept2 payload. Do not log a file path that the redaction
  does not catch.
- The log accepts the events of the application and of Qt only. An event of a
  different crate can contain user data, for example a D-Bus message of the
  keychain.
- Parsers limit the length of raw input before a scan (day keys, logbook
  timestamps, redaction).
- Share and export remove the metadata that identifies hardware
  (`serial_number`, `device`).
- `Concept2HttpClient` has these rules (ADR 0007):
  - It uses HTTPS only. It accepts plain `http` only for `localhost`,
    `127.0.0.1` and `::1`.
  - Automatic redirects are off. The client follows a maximum of three
    same-origin redirects.
  - A redirect to a different host, or from HTTPS to HTTP, is an
    `InsecureRedirectBlocked` failure. The client does not send the token
    to a different host.
  - The timeouts are 30 s for each request and 300 s in total.
  - The client rejects a response body larger than 25 MiB.
  - The user supplies the token. There is no OAuth flow.
- A sign-out stops all writers, then deletes the workout cache, then
  deletes the token. The order and the state after each failure are in
  `crates/rowplay-platform/src/account.rs`.
- A capture can go off this machine only if its content is safe to
  publish. Demo workout data is the standard.

## Deterministic demo mode

`rowplay_core::demo` generates the seeded demo workouts. The user must be
able to use the full application with demo data and no Concept2 token. A
cache failure must not silently change the application to demo data.
