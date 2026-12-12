# Architecture

rowplay-qt is the cross-platform (Linux, macOS, Windows) desktop app for
Concept2 logbook analytics and real-time workout replay. Rust implements all
logic; Qt Bridges for Rust (`qtbridge`) exposes it to QML / Qt Quick; Qt
Quick 3D renders the replay and Qt Graphs the charts. The repository layout
is in the [README](../README.md#layout); the decisions behind this page are
the [ADRs](decisions/README.md).

## Layers

Dependency direction is **app → viewmodel → platform → core** (ADR 0006,
extended by the view-model crate).

- **rowplay-core**: pure domain logic. It uses `serde`, `serde_json`,
  `regex`, `chrono` and `chrono-tz`, and any other crate that meets ADR 0007's
  dependency rule and is pure; it must not depend on Qt, perform file or
  network I/O, or read the clock beyond `datetime::now_*`. Its tests take
  their expectations from hand arithmetic, an invariant or a suite read from
  prior art. `serde_json` is there for the Concept2 payload mapper
  (`concept2`), which takes byte slices.
- **rowplay-platform**: non-UI services as traits with production and mock
  implementations: `TokenStore` (`KeyringTokenStore` over the OS keychain),
  `WorkoutCache` (`SqliteWorkoutCache` over rusqlite), `Concept2Client`
  (`Concept2HttpClient` over ureq), `PreferencesStore`
  (`FilePreferencesStore`, JSON), the sync coordinator and state tracker,
  `load_library`, `paths` and log sinks. No Qt, no tokio. Its I/O crates are
  the ones ADR 0007 names: `ureq`, `keyring`, `rusqlite`, `directories`.
  Prefer a maintained library to hand-written code (ADR 0007's dependency
  rule).
- **rowplay-viewmodel**: all UI logic, Qt-free and unit-testable: filtering,
  sorting, summary tiles, PB lists, display strings (via `rowplay-core`
  formatting), locale date display (`dates`, golden-tested against the web's
  `Intl` output), chart series building, settings validation and the
  `DetailNavigationState` port (`nav`). It may use `serde`, `serde_json`,
  `chrono`/`chrono-tz`, `thiserror` and `gltf` (gltf-rs, the replay
  assets' reader, over byte slices: no file or URI import, no image
  decoding); no Qt, no I/O. All user-visible
  numbers and dates are formatted here or in core, **never in QML** (no
  `toFixed`, `toLocaleString` or JS `Date` for data values).
- **rowplay-app**: the only crate that links Qt. Backend objects are thin
  adapters over the view-model with no logic of their own: the `Library`,
  `Detail`, `Settings` and `Sync` QML singletons (registered under the
  `RowPlay` URI with the qt-bridges-notes #1 workaround). QML drives per-frame
  work with `FrameAnimation` calling one `tick(dt)` slot and reads a compact
  result; measure bridge crossings per frame before adding more. Sync and
  HTTP run on a `std::thread` worker; events come back over `mpsc` plus
  qtbridge's `QThreadHandle` (50 ms QML timer as a safety net).

**No hand-written C++.** If something needs a C++-only Qt API (subclassing
`QQuick3DGeometry`, `QQuick3DTextureData`, …), stop and write an ADR with
options (asset baking, a QML-only alternative, a CXX-Qt island). Qt tooling
invoked from `build.rs` (`rcc`, `balsam`, `instancer`, `lupdate`) is fine.
The one exception is the test-only function in
`crates/rowplay-quicktest/src/quick_test.h` (ADR 0027): it starts Qt Quick
Test, and the app never links it.

**qtbridge is pinned exactly.** It is new and changes between releases:
read the crate sources (`qtbridge`, `qtbridge-runtime`,
`qtbridge-interfaces`, `qtbridge-gen`) and
`github.com/qt/qtbridge-rust-examples` before using an API. Log every
friction point, bug or missing feature in
[qt-bridges-notes.md](qt-bridges-notes.md) with a minimal repro; they are
sent upstream.

## Accepted decisions

The [ADRs](decisions/README.md) are settled. Code follows them; a change of
direction is an edited or new ADR, not a deviation in code. Where a
contract itself encodes a defect, record an architectural decision rather
than compensate in another layer (ADR 0017).

### Replay contracts

- **Rust owns meaning and replay truth; Qt/QML owns the runtime presentation
  object graph; Blender and Qt tooling own the authored and renderable
  assets.** Replay state and timing, the frame, the pose and the contact
  semantics are preserved unless separately decided (ADR 0017).
- **The frame is 241 floats** (ADR 0025): the 225 the header, the 19
  semantic joints and the equipment take, plus a 16-float deformation block
  for eight corrective shape weights and two shoulder helpers' rotations,
  all computed in Rust and assigned by QML.
- **The athlete is posed in Rust from its own proportions** (ADR 0022): the
  trunk mapped through bone roles, analytic two-bone IK with poles and
  joint limits, the grip closure, every step a function of the step alone,
  and targets derived from the athlete's measured reach, never fitted. Its
  GLB says everything about it: roles in the joint names, measured constants
  in their `extras`. Where
  [ADR 0022's amendment](decisions/0022-athlete-posed-in-rust.md#amendment-accepted-2026-12-10-keyframed-reference-strokes-for-the-skierg)
  applies (the SkiErg), a reference clip carried in the GLB is sampled in
  Rust with an IK layer for the contacts; Qt never plays it.
- **The boat is fitted once, around the final athlete.** The hull floats
  where its volume carries its load, and the water is not moved to fit the
  rigging's heights; `cargo xtask hero-fit` measures the posed athlete
  against the shell, rig and cockpit over the stroke, and its release-build
  test fails on a row outside its bound
  ([Phase 6 record](blender-phase6-hero-fit.md),
  [bounds](blender-phase6-references.md#hero-fit-bounds)). A mismatch is
  recorded, never hidden in another layer.
- **The water effects are Qt Quick 3D Particles, declared in QML**
  ([Phase 7 record](blender-phase7-water-effects.md)). Rust keeps meaning
  and timing (a catch has happened, on which side, where the blade is,
  whether it is in the water, how fast the boat is going), with no speed or
  distance model of its own; Qt owns everything a particle does after that,
  and the draws are random, as the web's are. No instance tables of our
  own, no C++. Determinism is kept only where a test needs it: the gate walk
  fixes the particle seed. The effects are off at Low, for the BikeErg,
  under reduce motion and with `ROWPLAY_WATER_EFFECTS=off`, and fit and
  contact evidence is taken with them off, so water never covers a defect.
  Their values are read from the web's source with file:line references
  (ADR 0020), and what diverges is in the [source map](source-map.md).

## Prior art

rowplay-qt is the lead implementation (ADR 0024). rowplay (web) and
rowplay-studio (Swift) are earlier implementations by the same owner that
are not actively developed. They are prior art to read when useful, not
authorities: nothing here needs to match their format, structure, naming or
output, and work here does not wait on them.

- To read them, check them out into the git-ignored `reference/` directory.
  [source-map.md](source-map.md) shows where an existing port was read
  from.
- Behaviour may be taken from reading their source. Their code is never
  run: nothing in this repository exists to run it or holds content produced
  by running it, no script installs or calls Node, and no workflow sets it
  up (ADR 0020).
- Anything copied from them (an asset, a fixture, a table of constants)
  keeps exact licence and provenance facts: source repository, path, commit
  and SHA-256 (ADR 0002).
- Format, structure and naming are Rust's and Qt's, and what Qt and Cargo
  already provide is preferred over a format or mechanism of our own. Rust
  computes what it consumes from the embedded assets at start-up; what only
  QML consumes lives in the asset or in QML properties. A general-purpose
  tool written to move data between two parts of this project is a sign the
  data is in the wrong place.
- Existing code keeps its names and layout: a port that carries the web's
  name (`fmt_time`, `pb_workout_ids`, `workout_local_day_key`) is not
  renamed, and new code is named as idiomatic Rust, for what it does here.
- Tests take their expectations from a route other than the code under
  test: hand arithmetic with the arithmetic shown, an invariant (rigid
  lengths, symmetry, continuity), or a test suite read from prior art.
  Compare floats with a tolerance and state it in the test. A test that
  mirrors the code's own formula agrees with it by construction.
- `tests/fixtures/` holds plain test data: redacted Concept2 payloads and
  small helper files. Each has its SHA-256 in `manifest.json` and its
  source in `PROVENANCE.md`, which the fixture tests verify; a fixture that
  is hand-authored or changed says so there. No fixture is recorded from
  running another implementation.

### Porting a law, not a shape

- When a calibration or a mapping (not just a pure function) is taken from
  prior art, read its whole chain, from the channel it is driven by to the
  value it renders, and write down the channel and the layer order in the
  module docs. A port that matches the shape of the web's architecture but
  not its law can be wrong while every test is green: the rower rig once
  stroked backwards, and its oar rode the wrong channel, because the port's
  reading of the source was never checked against the source's own wiring.
  Re-read the source when a test written from the port's reading passes too
  easily.
- When a defect is attributed to an architecture the port copies, read the
  original's source for the law (what a chain aims at, what it overrides per
  sport) before writing the attribution into a comment or a doc. Issue #40
  looked inherited from the shared contact architecture but was two
  arithmetic errors: the port aimed the chain at the contact point where the
  web aims it at the terminal *origin*, and closed on the authored palm point
  where the web overrides it per sport.
- Residuals cannot validate orientation: a re-solve absorbs an orientation
  error and reports convergence, so a contact residual measures "did the
  solver find *a* solution", not "is the solution anatomically real" (the
  left scull shaft once pointed outboard with green residuals). Orientation
  claims need anatomy assertions (shaft directions, twist budgets, envelope
  checks), not just closed contacts.
- A widened tolerance and a skipped window are the same defect. If a bound
  needs an exception, the exception is a TODO with a date and an issue
  number, and it is deleted with the fix, never quietly widened.
- A large improvement is not parity, and the residual is the next issue.
  When a fix moves a number most of the way, compare the *structure* of the
  remaining error against the reference (its own tests, constants and
  invariants), compare like with like (the same step against the same
  step), and file it by name instead of letting a green assert imply the
  mechanism is gone.

## Privacy and security invariants

- Concept2 tokens live only in the OS keychain via `keyring`, never in files,
  logs, fixtures, preferences or analytics payloads. `SecretToken` has no
  `Display` and is not serialisable.
- All logging of user data goes through `rowplay_core::privacy::redact` /
  `PrivacySafeLogger`. Every line also lands in the user's log file
  (`rowplay_platform::logging`, issue #172), which bug reports attach: log
  no workout or result id, no file path that a redaction would not catch
  (the sink writes the home directory as `~`), and no Concept2 payload.
  Use `logging::logger(category)`, never `eprintln!`, so the line reaches
  the file.
- Parsers bound raw input length before scanning (pace input, day keys,
  logbook timestamps, redaction).
- Share / export strips hardware-identifying metadata (`serial_number`,
  `device`).
- `Concept2HttpClient` (ADR 0007) is HTTPS-only, with an ephemeral session
  and strict timeouts: plain `http` is accepted only for `localhost`,
  `127.0.0.1` and `::1`; automatic redirects are off and at most three
  same-origin ones are followed by hand; a cross-host redirect or an
  HTTPS→HTTP downgrade is a typed `InsecureRedirectBlocked` failure and the
  token is never sent anywhere else; timeouts are 30 s per request and 300 s
  overall; a response body over 25 MiB is rejected. It is
  bring-your-own-token only: there is no OAuth flow.
- keyring's native backend is named explicitly for every target and a test
  fails if the crate's default credential store is keyring's in-memory mock.
- Captures leave this machine only if their contents could be published:
  demo workout data is the bar.

## Deterministic demo mode

Demo mode is first-class. `rowplay_core::demo` generates the web app's seeded
demo workouts, read from its source: the workouts are the behaviour, and
its code is Rust's. The app must be fully explorable with it and no Concept2
token. Cache failures never silently fall back to demo data.
