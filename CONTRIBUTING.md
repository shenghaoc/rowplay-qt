# Contributing

This document gives the rules to build, test and submit a change. Related
documents:

- [docs/architecture.md](docs/architecture.md): the layers and the
  invariants of the code.
- [docs/ci-and-releases.md](docs/ci-and-releases.md): CI and the packages.
- [docs/design-system.md](docs/design-system.md): the rules for the user
  interface.

## Build and test

```bash
cargo build                                   # Qt-free default members (core, platform, viewmodel, fixtures, xtask)
cargo test                                    # unit + fixture tests without Qt
cargo test --workspace                        # also the app crate (needs Qt 6.12)
ROWPLAY_KEYRING_TESTS=1 cargo test -p rowplay-platform   # opt-in OS keychain round trip
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings     # add --workspace where Qt is installed
cargo build -p rowplay-app                    # needs qmake on PATH (or QMAKE=/path/to/qmake)
cargo xtask qmllint                           # qmllint over qml/, after the app build
cargo xtask qmltypes                          # after a change to a Rust QML singleton
cargo run -p rowplay-app                      # the app (demo data by default)
cargo test -p rowplay-app --test qml_runtime_gate        # QML runtime-error gate (any QPA)
cargo test -p rowplay-app --test quick                   # QML component tests ("QML component tests")
# headless screenshot + gate test (Linux, Mesa):
QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  ROWPLAY_GATE_NO_WINDOW_MANAGER=1 ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app
# on a Wayland desktop the same tests run without Xvfb:
QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts cargo test -p rowplay-app
# the quick gate profile (see "Gate profiles"):
ROWPLAY_GATE_PROFILE=quick QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
  LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
git diff --check
```

The [README](README.md) gives the Qt installation, the `PATH` and
`.envrc`, and the package commands.

Environment:

- If Qt gives a warning about the C locale, set `LANG=C.UTF-8`.
- `ROWPLAY_RCC`, `ROWPLAY_LRELEASE`, `ROWPLAY_BALSAM` and
  `ROWPLAY_INSTANCER` override the `rcc`, `lrelease`, `balsam` and
  `instancer` executables that `build.rs` finds through `qmake`.
- `ROWPLAY_QT_TRANSLATIONS` overrides the directory of the Qt
  `qtbase_<lang>.qm` catalogues (`QT_INSTALL_TRANSLATIONS`).

Rules:

- Verification uses framework and language tooling, and an AI agent with
  computer use. No person inspects a build.
- For work on the replay (the 3D scene, the materials, the athlete), a CI
  pass is not sufficient. Run the application locally, and let an agent
  with computer use examine the result.
- If `cargo build -p rowplay-app` fails locally, repair the environment
  before you start 3D work.
- Run `cargo test && cargo test -p rowplay-app` for a fast result. These
  are the same tests as `cargo test --workspace`, but the Qt-free tests
  run first.
- Put changes to the dev profile in `.cargo/config.toml`, not in
  `Cargo.toml`. A change to `Cargo.toml` starts the release workflow.

A cold build of `rowplay-app` takes approximately 85 s on a 4-core Linux
VM. A new worktree always starts with a cold build.

### Target directories and worktrees

- Give each worktree its own target directory. Do not share
  `CARGO_TARGET_DIR` between worktrees. Cargo gives the same artifact names
  to all worktrees and uses file times to find changes. Thus one worktree
  can link the stale crate of a different worktree.
- To validate a stack, use one more worktree and switch it between the
  branches with `git switch --detach <branch>`. Cargo then builds only the
  changed files.
- To share compiled dependencies between worktrees, use sccache with base
  directories (optional). Without base directories, a second worktree gets
  no cache hits.

  ```sh
  export RUSTC_WRAPPER=sccache
  export SCCACHE_BASEDIRS="$(git worktree list --porcelain | sed -n 's/^worktree //p' | paste -sd: -)"
  sccache --stop-server   # the server reads the list when it starts
  ```

  Run these commands again after you add a worktree. Each worktree must
  keep its default `target/` directory.
- A worktree uses approximately 2.5 GB for the debug and test builds, and
  0.6 GB more for a release build. `git worktree remove <path>` also
  deletes its `target/` directory.

### Test runner

`cargo test` and `cargo nextest run` run the same tests. nextest runs each
test in its own process. `.config/nextest.toml` has two profiles:

- `local` (`cargo nextest run --profile local`) runs as many tests at a
  time as the machine has CPUs;
- `ci` (`cargo nextest run --profile ci`), which CI and the nightly legs
  use, runs four at a time.

Both mark a test slow at 60 s and end it at 120 s; the gate walk is slow
at 120 s and ended at 360 s. The config file gives the measured times
behind these limits. A test that ends this way fails.

### Property tests

Some tests of `rowplay-core` and `rowplay-viewmodel` are property tests
(`proptest`): each run makes random cases.

- Set the number of cases with the environment variable `PROPTEST_CASES`:
  `PROPTEST_CASES=4000 cargo test -p rowplay-core --lib`. A test that
  needs a count of its own takes it from `replay::property::cases`, which
  reads the variable. Do not write `ProptestConfig::with_cases`: it does
  not read the variable.
- CI runs the property tests again with 1,000 cases for each test, with
  the nextest profile `properties`, which has longer time limits.
- A failing case is written to a file in `proptest-regressions/`, and each
  later run starts with the cases of that file. Commit the file, correct
  the cause, and add a test with a name for the case.

### QML component tests

Qt Quick Test runs each `crates/rowplay-app/tests/quick/tst_*.qml` file
against the real `RowPlay` module and the Rust singletons. Use them to test
one screen or one control in seconds. The gate walk tests the full
application.

- `crates/rowplay-quicktest` calls Qt's `quick_test_main` from Rust. Its
  one C++ function is in `src/quick_test.h` (ADR 0001).
- `crates/rowplay-app/tests/quick.rs` is a test target without the libtest
  harness (`harness = false`). Its `main` is `rowplay_quicktest::main`,
  which makes one test for each file, with the name of the file, and
  gives the target libtest's command line through `libtest-mimic`.
- Each test runs its file in its own process of the test binary, on the
  main thread: `quick_test_main` makes the one `QGuiApplication` of a
  process, and macOS lets only the main thread start it. Thus `cargo test`
  and `cargo nextest run` both work.
- Before Qt Quick Test starts, `rowplay_app::set_up_quick_test` opens the
  services of `AppState` in memory, thus no test reads or writes the real
  profile, and registers the singletons with `QmlElement::register()`.
  The unit tests of `rowplay-app` also keep the services in memory.
- `set_up_quick_test` is there only with the `quick-test` feature.
  `rowplay-app`'s dev-dependency on itself turns the feature on for test
  builds, thus the app never contains it.
- `QUICK_TEST_ARGS` takes Qt Test's options, separated by spaces.
  `.cargo/config.toml` sets `QT_FORCE_STDERR_LOGGING=1`: without it, Qt on
  Windows sends Qt Test's report to the debugger when a test runner reads
  the output.

A check of one screen's logic (bindings, signals and state changes, not
how the screen looks) is a QML test, not a gate step. The gate walk keeps
what needs the full app in a real window: the 3D scene, the captures,
native rendering and the shortcut contract. The walk passes over the step
numbers in `gate::NO_STEP`, which have no step in `GateHarness.qml`; a step
removed from the walk adds its numbers there.

To add a test, add `tests/quick/tst_<name>.qml`. Register in
`set_up_quick_test` each singleton that the tested QML uses. Do not end a
test function's name with `_data`: Qt Quick Test treats a function named
`*_data` as data for another test and does not run it.

`tests/sqlite_sync.rs` runs `tests/sqlite/tst_*.qml` the same way, but the
workout cache is a SQLite file in a new temporary directory, not the
real profile: a mock sync writes the file and a log out empties it. Its
`SqliteFile` singleton reads the file through its own connection.

```bash
cargo test -p rowplay-app --test quick                   # all QML component tests
cargo nextest run -p rowplay-app --test quick            # the same, with nextest
cargo test -p rowplay-app --test sqlite_sync             # the sync into a SQLite file
QT_QPA_PLATFORM=offscreen cargo test -p rowplay-app --test quick tst_settings_screen   # one file, no window
QUICK_TEST_ARGS=-functions cargo test -p rowplay-app --test quick tst_settings_screen
QUICK_TEST_ARGS=SettingsScreen::test_demo_switch_click_reaches_rust \
  cargo test -p rowplay-app --test quick tst_settings_screen   # one function
QUICK_TEST_ARGS="-o qml.xml,junitxml" cargo test -p rowplay-app --test quick tst_settings_screen
```

### Test hooks

Release builds do not contain the hooks in this table. The gate test
reads `ROWPLAY_GATE_NO_WINDOW_MANAGER`, and the application does not.

| Variable | Effect |
| --- | --- |
| `ROWPLAY_SMOKE_GATE=1` | The application does the gate walk through all screens, then stops. |
| `ROWPLAY_SYNC_MOCK=1` | Sync uses the mock client. A token is not necessary. A saved token stays in memory and does not go to the OS keychain. The gate walk and the QML component tests set it. |
| `ROWPLAY_GATE_NO_WINDOW_MANAGER=1` | Tells the gate test that the xcb display has no window manager (Xvfb). The test then accepts the "window not active" skip of the keyboard contract. |
| `ROWPLAY_GATE_GRAB=window` | Saves the shell with `QQuickWindow::grabWindow`, not `grabToImage`. The helper `ROWPLAY_GATE_KEYS_QML` is necessary, and the gate test sets it. |
| `ROWPLAY_GATE_GRAB=swap` | Does each grab from the subsequent `frameSwapped` signal. `window,swap` does the two. |
| `ROWPLAY_GATE_PROFILE` | Selects the gate profile. See [Gate profiles](#gate-profiles). |
| `ROWPLAY_BENCH` | Selects the cases of the `bench` profile. See [The replay bench](#the-replay-bench). |
| `ROWPLAY_REPLAY_HIDE` | Turns parts of the replay scene off. See [The replay bench](#the-replay-bench). |
| `ROWPLAY_BENCH_SHADOWS` | Replaces the key-light shadow settings in the `bench` profile. See [The replay bench](#the-replay-bench). |

Notes:

- With Xvfb, the palette stays light when you set
  `ROWPLAY_FORCE_COLOR_SCHEME=dark`. Add
  `QT_QPA_PLATFORMTHEME=gtk3 GTK_THEME=Adwaita:dark`, for which GTK 3 is
  necessary.
- An Xvfb display with a window manager (for example `openbox`) makes the
  window active. Do not set `ROWPLAY_GATE_NO_WINDOW_MANAGER` there. The
  full keyboard contract then runs.
- Without `ROWPLAY_GATE_NO_WINDOW_MANAGER`, the "window not active" skip is
  a test failure on all displays.

All builds read these variables:

- `ROWPLAY_FORCE_COLOR_SCHEME=dark|light` sets the colour scheme.
- `ROWPLAY_FORCE_CONTRAST=high|normal` sets the contrast preference.
  `high` draws with the colours of the system palette.
- `ROWPLAY_WATER_EFFECTS=off` stops the water effects
  ([water-effects.md](docs/water-effects.md)).
- `ROWPLAY_SMOKE_SCREENSHOT_DIR`: the gate walk saves a PNG of each screen
  in this directory.

- `ROWPLAY_EXIT_AFTER_FRAMES=N` stops the application with status 0 after N
  rendered frames. `cargo xtask launch-check` uses it to make sure that a
  package starts.
- `ROWPLAY_REPLAY_TRACE=1` writes `rowplay-trace <ms> <event> [key=value …]`
  lines to stderr (`backend::trace`). The lines give the times of the
  replay entry: the Replay press, the route switch, the load, the scene
  setup and the first eight frames. The lines contain no user data. Add
  `QSG_INFO=1 QSG_RENDER_TIMING=1` for the Qt frame times.

## The gate walk

The walk is `qml/RowPlay/GateHarness.qml`. `Main.qml` does not name
`GateHarness` as a type, and `qmldir` does not list it. When
`Settings.gateMode` is on, the `Loader` `gateHarness` of `Main.qml` loads
the file by its URL (`setSource`). Thus a normal start does not read,
compile or create it, and an error in the file cannot stop a normal start.
The harness reaches the window through its `shell` property and the items
of `Main.qml` that it drives through `ui`, a map of their ids. The walk
refers to an item by its name in that map, not by its position in a
layout. A new item that the walk must reach gets an `id` and an entry in
the map in `Main.qml`.

### Gate profiles

`ROWPLAY_GATE_PROFILE` selects the walk of the runtime-error gate.
`backend::gate::next_step` contains the sequence of each profile.

| Profile | Content |
| --- | --- |
| `full` (default) | All screens, all six languages and the member check. Then the replay: all three sports, the ghost, the SkiErg twin grabs, the shoulder shapes forced on the two chase frames, the counts of the athlete's levels of detail, the tier cycle and the water walk. |
| `quick` | The shell, the languages, the member check and one replay load (the rower). Then the teardown and the last steps of the shell. |
| `captures` | Only the steps that the phase shots and their close-ups use. `ROWPLAY_PHASE_SHOTS=1` is necessary. |
| `entry` | The replay-entry measurement. It makes no assertions, and the gate test refuses it. |
| `bench` | Start-up and the replay bench, without the other steps of the walk. See [The replay bench](#the-replay-bench). |

- `full` adds the phase shots with `ROWPLAY_PHASE_SHOTS=1` and their
  close-ups with `ROWPLAY_PHASE_CLOSEUPS=1`. The phase shots include the
  standing start at 0 s and the finish glide 3 s after the last row of each
  sport (`phase-<sport>-start`, `phase-<sport>-glide`, ADR 0034), and the
  RowErg 30 s into the first rest of the interval demo (`phase-row-rest`,
  ADR 0036).
- `quick` and `captures` do the forbidden-pattern scan and the equipment,
  grip and venue checks on the content that they load.
- The shadow check runs in `full` only. It uses a pair of grabs of each
  sport at High and at Ultra: the frame, and the same frame in which the
  athlete and the equipment do not cast. Thus it measures the shadow of the
  athlete only. The bike pair is some seconds into the ride, because the
  shadow of the finish gantry hides the shadow of the rider at the start.
- `full` without phase shots and `captures` together run each step of
  `full` with phase shots. A unit test makes sure of this.
- Run `entry` manually with `ROWPLAY_REPLAY_TRACE=1`. For each sport in
  `ROWPLAY_GATE_ENTRY` (`row`, `ski`, `bike`; default `row,ski,bike,row`),
  it opens the replay, waits for eight frames and closes the route.

Which profile to run:

- CI runs the full walk offscreen on each pull request, which draws no 3D
  scene. The nightly runs the full walk with Mesa and the quick walk in a
  release build
  ([CI and releases](docs/ci-and-releases.md#what-the-nightly-linux-job-adds)).
- Before a merge, run `full` locally with
  `ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1`.
- For one branch, run `full` before you push.
- For a stack, run `quick` on the intermediate branches and `full` on the
  top branch.
- For a change to bridge code or model code, or a new version of qtbridge,
  CXX or the Rust toolchain, also run `quick` in a release build.
  Optimisation changes what the re-entrant calls of qtbridge see (see
  [docs/qt-bridges-notes.md](docs/qt-bridges-notes.md)).

  ```bash
  ROWPLAY_GATE_PROFILE=quick QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
    LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 xvfb-run -a cargo test --release \
    --config profile.release.debug-assertions=true \
    -p rowplay-app --test qml_runtime_gate -- --nocapture
  ```

Each gate run prints a timing summary. Use `-- --nocapture` to see it. The
summary gives the phase durations, the replay entry time and each step
whose first frame took more than 1 s. The budget for the replay entry is
30 s with llvmpipe. A longer time causes a warning, not a failure. With
`ROWPLAY_SMOKE_ARTIFACT_DIR` set, the run keeps the application log as
`gate-log.txt`. If a walk is slow, read the summary and the log first.

### The capture check

`backend/capture_check.rs` examines each replay grab after the save. The
walk refuses a grab in these cases:

- The grab is fully transparent.
- One colour covers 60 % of the replay view.
- Less than 20 % of the tiles of the view changed since the last capture of
  a different sport.
- The check cannot measure the grab. Its PPM is missing or malformed, or
  the replay view is not in it.

The log shows a refusal as `gate capture REFUSED <name>: <cause>`. The walk
continues to its end, then exits with status 3, and the gate test fails.
The log shows an accepted grab as `gate capture <name> ok: …` with its
statistics.

Without QRhi, Qt Quick 3D draws nothing. This occurs on the offscreen
platform and with `QT_QUICK_BACKEND=software`. The replay scene reads
`GraphicsInfo.api` and logs one of these lines:

- `replay 3D: functional`
- `replay 3D checks skipped: Qt Quick 3D not functional on this platform`

With the second line, the scene skips the capture check and the hull-stern
check of the wake. The gate test uses this line to classify the run. Where
Quick 3D draws, the test requires checked captures.

Do not trust hardware GL captures on Intel iris (tracked in #102). Use
`LIBGL_ALWAYS_SOFTWARE=1`.

### The sRGB probe

`full` and `quick` draw one probe at steps 20 and 21 (`SrgbProbe.qml`). The
backend writes a 4 by 4 KTX set with one known BC1 texel (`srgb_probe.rs`).
The left half draws it through `MapMaterial`, the right half draws the
same colour, decoded by Qt, through a `PrincipledMaterial`. The walk grabs
the probe and refuses it if a channel of the two halves differs by more
than 3. A missing or a double sRGB decode moves a channel by 40 or more.
The log line `gate srgb probe: ok: ...` gives the two colours.

### Native walks

- Keep the window visible, active and at the front, and keep the screen
  on. A hidden window renders no frames, thus each hold continues to its
  time limit.
- On Plasma, the screen locker starts after 5 minutes without input and
  stops the frame callbacks. Use `org.freedesktop.ScreenSaver.Inhibit`
  during the run.
- On native Wayland, close each other application that renders during a
  capture walk or a bench walk. If the `gateRenderedFrames` counter stops,
  the walk is contaminated. This is not a scene defect.
- Read the "holds that ran out their tick bound" line of the summary.
- Run the walk at 150 % text and at the default size. At 150 % text, a
  1200 px window has the medium width class, and the sidebar is a modal
  drawer.
- A test that moves the focus must restore the focus and make sure that
  the focus is back. `root.forceActiveFocus()` does not take the focus from
  a list view that Tab reached.
- The gate uses `offscreen` by default, but it keeps a `QT_QPA_PLATFORM`
  that the caller sets. Thus a local run depends on the session.

On macOS, the visual assertions run in a real window.
`ROWPLAY_FORCE_COLOR_SCHEME=light|dark` selects the scheme.

```bash
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1 \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
```

### Reading captures

Two runs of the same commit give captures with small differences. These
are the noise limits for Xvfb with llvmpipe:

| Capture | Changed pixels | Channel delta |
| --- | --- | --- |
| 3D (`replay-*`, `phase-*`, `step5*`) | ≤ 250 px | ≤ 4 |
| 2D screens | ≤ 400 px | ≤ 8 |

- The capture assertions of the gate get their thresholds from these
  limits (`backend/capture_check.rs`).
- The smoke capture has no limit, because its cube turns in each frame.
- The `water-*` captures have no limit, because the Qt particles are
  random. The gate compares each with its capture without effects.
- With the quality governor on, a 3D capture can use a different tier.
  This difference is content, not noise.
- Native hardware captures also have dither of delta 1. On hardware, 2D
  screens differ by a maximum of 664 px and 3D captures by a maximum of
  144 px.

Rules:

- Get the content of a capture from pixel statistics, not from a
  description of the image. A flat luminance sample does not show that a
  region is empty. Use a crop or an edge count to make sure.
- Make sure that the alpha of a capture is 255 in all pixels before you
  read its colours. A gate grab stores a pixel without opaque content as
  translucent.
- Compare a measurement with its threshold without rounding. 4.496:1 fails
  4.5:1. Truncate a measured value when you write it. Do not round it up.
- After you correct one size, scheme or language, capture the others and
  compare them with the commit before the correction. Examine each
  difference that is larger than the noise.
- Use a commit as the baseline of a comparison, not a branch name. Record
  the commit with the result.
- Capture again only the screens that a change touches. A change to the
  shared replay code (`ReplayScene.qml`, the replay backend, the materials,
  the assets) touches all 3D captures.
- The nightly uploads the PNG captures of the full walk (the
  `gate-walks-linux` artifact). A pull request run uploads none. For a
  change to a screen or to the scene, dispatch `nightly.yml` on the branch
  and link the run. Make the phase shots locally.
- Do not commit captures or screenshots.
- If a failure does not occur again, record it as not explained. Give what
  you examined, the possible cause and the output of the command.

## Performance

### Performance evidence

This is the controlling rule for all performance work.

- Read the code and the scene first, and argue the cost from them: for
  example the draw calls, the passes, the shaded area and the samples of
  each fragment.
- Measure only for a concrete open question that affects a decision.
- Before a measurement, name the question, the arms (the builds or settings
  that you compare) and the decision rule.
- Use the cheapest sufficient measurement. For the replay, this is the
  frame time of the Ultra case or of the affected case.
- Attribute a gap to its cause only after a measurement shows the gap. Do
  this once, on the case that shows it.
- Stop as soon as the answer cannot change the decision.
- No number of runs and no order of alternation is mandatory.

### The replay bench

The `bench` gate profile plays the demo replays and measures 600 frames of
each case, after 120 frames of warm-up. The counts of frames are defaults
of the tool, not a required sample. The cases are
`<row|ski|bike>-<low|medium|high|ultra>`, each with a rival, and
`bike-switch`. `bike-switch` plays the BikeErg at Ultra and switches the
colour scheme two times. For each switch it logs the longest frame of the
60 frames that follow it, in which the hall probe renders its new cube.
The samples of each case start after the hall probe has its cube.

```bash
ROWPLAY_GATE_PROFILE=bench ROWPLAY_BENCH=ski-ultra cargo test --release \
  --config profile.release.debug-assertions=true \
  -p rowplay-app --test qml_runtime_gate shell_walk -- --nocapture
```

- `ROWPLAY_BENCH` is a list of cases with commas. Without it, all 13 cases
  run.
- `ROWPLAY_REPLAY_HIDE` is a list of parts with commas, to attribute a cost
  without a rebuild: `venue`, `course`, `environment` (the rowing scenery
  and the SkiErg terrain, snowdrifts and forest), `dressing` (the rowing
  structures and the SkiErg structures and floodlights), `water` (the
  surface and the well below the rival),
  `mirror` (the second view for the reflection and its light), `shadows`,
  `athlete` (both athletes) and `ghost` (the rival). The mirror view draws
  also with `water` hidden, thus hide the two to remove the water and its
  cost. `ROWPLAY_WATER_EFFECTS=off` stops the particles.
- `ROWPLAY_BENCH_SHADOWS` is a list of `key=value` with commas. It replaces
  settings of the key-light shadow, to compare them with one build. A
  setting that is not in the list stays as the tier has it. Only the
  `bench` profile reads the variable.

  | Key | Values | Setting |
  | --- | --- | --- |
  | `splits` | `0` to `3` | `csmNumSplits`. The light has one cascade more. |
  | `far` | a distance in m | `shadowMapFar` |
  | `soft` | `hard`, `pcf4`, `pcf8`, `pcf16`, `pcf32`, `pcf64` | `softShadowQuality` |
  | `map` | `256`, `512`, `1024`, `2048`, `4096` | `shadowMapQuality`, as the size of the map |
  | `depth` | `16`, `32` | `use32BitShadowmap` |
  | `casters` | `all`, `structures`, `none` | The meshes of the baked venue that cast (`venue_runtime::VenueCasters`). `structures` removes the instanced posts, and no other baked mesh casts, because the dressing packs hold the structures (`ROWPLAY_REPLAY_HIDE=dressing` removes those). |

  The athlete, the equipment and the authored dressing keep their shadow
  roles.
- An unknown name or value in one of the three lists stops the run with an
  error.
- The test sets `QSG_NO_VSYNC=1` and uses the platform of the session. Keep
  the window visible and the screen on (see [Native walks](#native-walks)).
- Run it on the GPU that the question is about. `QSG_INFO=1` logs the
  adapter.

Each case prints one `replay bench <case>:` line:

- `median` and `p95` are `renderStats.frameTime`, and `wall` is the interval
  between frames. The render loop holds the two at the display interval
  when the scene is lighter than that, thus they do not show the cost of a
  light case.
- `gpu` is `renderStats.lastCompletedGpuTime`: the time of the GPU for the
  window. The display interval does not limit it. The test sets
  `QSG_RHI_PROFILE=1` for it. The line has `gpu n/a` when the timestamps
  are off (`QSG_RHI_PROFILE=0`).
- The figure assumes desktop drivers, which support timestamps.
- Give a cost as a ratio to the Low case of the same sport in the same
  run, and name the machine as context. A budget does not name a device.
- `draws` and `vertices` are the draw calls and the vertices of the main
  view and of the mirror view, as Qt Quick 3D counts them. The bench reads
  them from one paused frame at the middle of the workout, thus they do not
  change with the speed of the machine. Compare them first: they can answer
  a question without a timing.

## Code style

- Rust 2024 edition. The MSRV is the pinned toolchain
  ([CI and releases](docs/ci-and-releases.md)). `cargo fmt`, and clippy
  pedantic with the allow-list in `Cargo.toml`.
- `#![forbid(unsafe_code)]`, `thiserror` for library errors, and `must_use`
  on pure functions.
- QML obeys the [design system](docs/design-system.md#writing-qml).
- Each source file (Rust, QML, scripts, workflows, qrc) starts with
  `SPDX-License-Identifier: GPL-3.0-or-later` (ADR 0002).
- The exception is `qml/RowPlay/Replay/ski-sky.frag`. It is GPL-3.0-only
  and has the Qt copyright notice (ADR 0016).

### Asset licensing

ADR 0002 and ADR 0021 give the licences of the assets.

- Give each asset a row in `ASSET_PROVENANCE.md` with its licence. The
  asset tests examine the rows.
- Record there each input from a different source, with its source and
  licence, and keep the attribution that it requires. An input is, for
  example, a constant from the web, a name or dimension from a vendored
  pack, or a reference mesh.

## Internationalisation

[i18n/README.md](i18n/README.md) gives the catalogues and their rules. The
[design system](docs/design-system.md#access-keys) gives the access keys.

- Each `Tr.t("…")` id in `qml/` must be in the catalogues.
- Do not translate Concept2, RowErg, SkiErg and BikeErg. They are Concept2
  trademarks.
- The Qt strings follow the same language (ADR 0013).
- The Settings title of the macOS application menu is in
  `crates/rowplay-app/src/macos_app_menu.rs`, not in `i18n/`. It is in the
  Qt `MAC_APPLICATION_MENU` context and is not a `Tr.t` id. The QML gate
  examines it.

## Documentation

A pull request is not ready if its documentation is missing or not
correct. A reviewer must reject it. Update these documents:

- `docs/roadmap.md`, for the open work.
- `docs/qt-bridges-notes.md`, for each problem with the bridge.
- An ADR in `docs/decisions/`, for each architectural decision.
- The provenance files, for each vendored asset or fixture.

A reviewer must also reject:

- A weaker
  [privacy invariant](docs/architecture.md#privacy-and-security-invariants).
- New C++, other than the test-only function of ADR 0001.
- An asset that the application downloads at run time.

## Pull requests

### Checklist

Fill in the
[pull request template](.github/pull_request_template.md). Its checklist
must pass, and each of its sections must have the results.
CI runs the tests with `cargo nextest run`, which also works locally
([test runner](#test-runner)).

### A red `main` stops all merges

If the last CI run or the last nightly run of `main` failed, correct `main`
or revert the commit before you merge a different pull request. Look at the
two runs before each merge. A pull request does not run the walk that draws
or the walk of a release build, thus only the nightly shows their defects.
This rule applies to persons and to agents.

### Commits and descriptions

- Make each commit one logical step. Write the subject in the form
  `<type>: <topic> - <summary>`, for example
  `feat: surroundings - a tree line on the far bank`.
- Do not write commit SHAs in a description, because a restack changes
  them. Link to branches or compare views, and give the subject of a
  commit. Link to the CI run or its artifacts as evidence.
- Change a description only when its facts change.
- GitHub closes an issue when `close`, `fix` or `resolve` (in all tenses)
  comes before the issue number. This applies to commit bodies and
  descriptions, and also to quoted text and code spans. If the issue must
  stay open, write "tracked in", "see" or "refs" before the number.
- Correct all the findings of one review together, in each layer that they
  touch. Then restack, validate and push one time. Each push starts CI
  again.

### Dependent pull request stacks

Use the [`gh-stack` workflow](https://github.com/github/gh-stack) for work
in dependent pull requests:

1. Make the stack with `gh stack init` and `gh stack add`.
2. Submit it with `gh stack submit`.
3. Maintain it with `gh stack sync` or `gh stack rebase`.
4. Merge it with `gh stack merge`.

`gh stack merge` is atomic: GitHub merges all the selected pull requests or
none (see the
[GitHub stack reference](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests)).
`gh stack push` is not atomic. The branch protections, the required reviews
and the required checks apply to each selected pull request.

Do not merge a stack manually, one pull request after the other. A change
with two commits does not have to be a stack.
