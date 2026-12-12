# Contributing

How to build, test and submit changes to rowplay-qt. The code's layers and
invariants are in [docs/architecture.md](docs/architecture.md), CI and
packaging in [docs/ci-and-releases.md](docs/ci-and-releases.md), and the UI
rules in [docs/design-system.md](docs/design-system.md).

## Build and test

```bash
cargo build                                   # Qt-free default members (core, platform, viewmodel, fixtures, xtask)
cargo test                                    # unit + fixture tests without Qt
cargo test --workspace                        # also the app crate (needs Qt 6.12)
ROWPLAY_KEYRING_TESTS=1 cargo test -p rowplay-platform   # opt-in OS keychain round trip
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings     # add --workspace where Qt is installed
cargo build -p rowplay-app                    # needs qmake on PATH (or QMAKE=/path/to/qmake)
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
tools/package/macos.sh                        # dist/rowplay-qt.app + .dmg (macOS)
tools/package/linux.sh                        # dist/*.AppImage (Linux x86_64; xvfb-run when headless)
pwsh tools/package/windows.ps1                # dist/*-setup.exe + .zip (Windows; Inno Setup 6)
```

Set `LANG=C.UTF-8` when Qt warns about the C locale. `ROWPLAY_RCC`,
`ROWPLAY_LRELEASE`, `ROWPLAY_BALSAM` and `ROWPLAY_INSTANCER` override the
`rcc`, `lrelease`, `balsam` and `instancer` executables found through
`qmake`, and `ROWPLAY_QT_TRANSLATIONS` the directory of Qt's own
`qtbase_<lang>.qm` catalogues (`QT_INSTALL_TRANSLATIONS`; #80). The
repository root has a committed `.envrc` exporting the local Qt 6.12.1
paths (`~/Qt/6.12.1/gcc_64` on Linux, `~/Qt/6.12.1/macos` on macOS, per the
README install recipe); source it (or `direnv allow`) before any
`rowplay-app` command when qmake is not already on `PATH`. macOS needs no
`DYLD_*` variable: `build.rs` emits the Qt lib dir as an `LC_RPATH`
(qt-bridges-notes #10). Windows has no rpath, so the Qt `bin` directory must
be on `PATH` for `cargo run` and `cargo test`.

Replay work (the 3D scene, materials and athlete) needs a local Qt: run it
and look at it by hand (`cargo run -p rowplay-app`, plus the headless
screenshot tests above), never infer it from a green CI job alone. Fix the
environment before 3D work while `cargo build -p rowplay-app` fails locally.

Times below are from a 4-core Linux VM (Xvfb + llvmpipe, 2026-09-24). With
a warm build, the gate walk is minutes and everything else is seconds, and
every push costs a CI round of about five minutes with warm caches.

- **Check that the build is warm before a long run.** A no-op `cargo build
  -p rowplay-app` takes 0.1 s, a cold one about 85 s, most of it
  qtbridge's C++ glue. A new worktree is always cold.
- **Run the Qt-free tests first: `cargo test && cargo test -p
  rowplay-app`.** Those are the same tests as `cargo test --workspace`,
  which runs `rowplay-app`'s first, so a failing Qt-free test only shows up
  after the whole gate walk. Run first, the Qt-free tests report 5 s after
  an edit to `rowplay-core`. The cost: the Qt-free crates build with their
  own feature set (qtbridge's build tooling turns on `proc-macro2`'s
  `span-locations` through the shared dependency graph), so an edit
  compiles twice: 2.0 s + 3.6 s, against 4.4 s for the workspace. The first
  split run also builds that variant once (16.5 s).
- **`.cargo/config.toml` keeps dependencies at line-tables-only debug
  info.** That makes the target directory ~17 % smaller and the app
  binary 30 % smaller. Dev-profile tweaks go there, not in `Cargo.toml`,
  which is a release-workflow trigger.

### Target directories and worktrees

- **Give every worktree its own target directory. Never share
  `CARGO_TARGET_DIR` between worktrees.** Cargo names a workspace crate's
  artifacts after its path relative to the workspace root, so every
  worktree of this repository maps to the same artifacts, and it judges
  freshness by file mtimes. Measured: worktree A, built after worktree B in
  one shared target directory, linked B's `rowplay-core` while Cargo
  reported it fresh. `-Z checksum-freshness` would make sharing safe, but it
  is nightly-only.
- **Validate a stack in one extra worktree and switch it between the
  branches.** A switch rewrites the changed files with fresh mtimes, so
  Cargo rebuilds exactly what changed. That includes files a switch adds:
  `build.rs` also watches the directories it scans (`i18n/`,
  `assets/replay/environments/`, `assets/replay/venues/procedural/`) and
  the Qt tools it runs (#92). Plain `git switch` refuses a branch that
  another worktree has checked out, so switch the validation worktree with
  `git switch --detach <branch>`.
- **To share compiled dependencies between worktrees, use sccache with
  base directories (opt-in).** sccache caches by content, so it cannot
  hand one worktree another's stale artifact. Base directories strip each
  worktree's root from the compiler's paths, so a second worktree hits the
  first one's cache. Measured with sccache 0.18.0: a new worktree's cold
  build took 20.1 s instead of 83.4 s (95 % hits, a 206 MB cache); without
  base directories the hit rate was 0 %.

  ```sh
  export RUSTC_WRAPPER=sccache
  export SCCACHE_BASEDIRS="$(git worktree list --porcelain | sed -n 's/^worktree //p' | paste -sd: -)"
  sccache --stop-server   # the server reads the list when it starts
  ```

  Run it again after adding a worktree. It assumes each worktree keeps its
  default `target/` inside it.
- **What a worktree costs.** A fresh one is a cold build: about 85 s on a
  4-core VM (about 20 s with sccache), and 29 s on an Apple M5. It takes
  ~2.5 GB for debug plus tests, and ~0.6 GB more for a release build. Remove
  a finished one with `git worktree remove <path>`, which deletes its
  `target/` too. Measure what a removal frees with `df`, not `du`: `du`
  counts blocks that APFS clones share in full.

### Test and QA hooks

- `ROWPLAY_SMOKE_GATE=1` walks every screen and exits, and
  `ROWPLAY_SYNC_MOCK=1` runs syncs against the deterministic mock client (no
  token needed) and keeps a saved token in memory, never in the OS keychain
  (whose notice shows what start-up found). Both are compiled out of release
  builds (`backend::test_env`).
- `ROWPLAY_FORCE_COLOR_SCHEME=dark|light` pins the scheme and asks Qt for
  it (the macOS and Windows system palettes follow; under Xvfb the palette
  stays light and so does the walk, so add
  `QT_QPA_PLATFORMTHEME=gtk3 GTK_THEME=Adwaita:dark` there, which needs
  GTK 3). `ROWPLAY_FORCE_CONTRAST=high|normal` pins the contrast preference
  (high draws in the system palette's colours, so on a normal system it
  shows the mapping, not a contrast theme). `ROWPLAY_SMOKE_SCREENSHOT_DIR`
  saves per-screen PNGs during the gate walk. These change nothing but the
  look.
- `ROWPLAY_WATER_EFFECTS=off` is one more: it turns the replay's wake, catch
  spray and drive mist off (Blender Phase 7), for fit and contact evidence
  that water must not cover. The Low tier and reduce motion draw none
  either.
- `ROWPLAY_GATE_NO_WINDOW_MANAGER=1` tells the gate test that the xcb
  display has no window manager (Xvfb), so the keyboard contract's "window
  not active" skip is accepted; without it that skip fails the test, on a
  real X11 desktop too (it is read by the test, not the app). An Xvfb
  display with a window manager (for example `openbox`) activates the
  window, so leave the variable unset there and the whole contract runs,
  ending with the Quit chord.
- `ROWPLAY_GATE_GRAB=window` saves the shell through
  `QQuickWindow::grabWindow` instead of `grabToImage` (issue #102). It needs
  the gate's QtTest helper (`ROWPLAY_GATE_KEYS_QML`, which the gate test
  sets). `ROWPLAY_GATE_GRAB=swap` issues each grab from the next
  `frameSwapped` instead of the gate timer's tick, and `window,swap` does
  both. The walk logs which path and timing ran.
- Two hooks are read in every build. `ROWPLAY_EXIT_AFTER_FRAMES=N` quits
  the app with status 0 after N rendered frames, which is how the packaged
  release bundles are proven to start (`cargo xtask launch-check`); it can
  only shorten a run. `ROWPLAY_REPLAY_TRACE=1` adds the replay-entry trace
  (issue #67, `backend::trace`): `rowplay-trace <ms> <event> [key=value …]`
  lines on stderr from one monotonic clock, for the Replay press, the route
  switch, the load, the scene's setup, material validation, rule and venue
  walks, the sky rebuild, the first eight frames after the route opens (with
  the View3D's sync, prepare and render times and its shader-generation and
  pipeline-creation totals) and any window or scene-graph re-creation. It
  changes nothing but stderr and logs no user data, so a release build can
  be timed by hand; add `QSG_INFO=1 QSG_RENDER_TIMING=1` for Qt's own split
  of each frame.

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

### QML component tests

Qt Quick Test runs each `crates/rowplay-app/tests/quick/tst_*.qml` file
against the real `RowPlay` module and the Rust singletons. Use them to test
one screen or one control in seconds; the gate walk tests the full app.

- `crates/rowplay-quicktest` calls Qt's `quick_test_main` from Rust. Its
  one C++ function is in `src/quick_test.h` (ADR 0027).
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
numbers in `gate::NO_STEP`, which have no step in `Main.qml`; a step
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

### Windows builds

A build without debug assertions is a GUI-subsystem program (#83,
`windows_subsystem` in `main.rs`), so started from a terminal it prints
nothing. That covers `cargo build --release` and the packages.

- Debug builds stay console programs, and so does a release build with
  `--config profile.release.debug-assertions=true` (CI's release gate).
  Redirected output reaches the gate from either subsystem.
- Redirected handles still work: `cmd /c "… 2> file"` and, from PowerShell,
  `Start-Process -Wait -NoNewWindow -PassThru -RedirectStandardError file`,
  whose `.ExitCode` is the app's. PowerShell's `& exe 2>&1` doesn't wait
  for a GUI program and captures nothing.
- `QT_FORCE_STDERR_LOGGING=1` adds Qt's messages.

## The gate walk

### Gate profiles

`ROWPLAY_GATE_PROFILE` picks the runtime-error gate's walk; like the other
test hooks it is compiled out of release builds. `backend::gate::next_step`
holds every profile's sequence.

- `full` (the default) is the whole walk. That covers every screen, all six
  languages, the member check, the three mock syncs and a log out that
  cancels a fourth (issue #77), then the replay: all three sports plus the
  ghost, the SkiErg's two twin grabs (the venue's instanced draws hidden,
  and the athlete's shoulder shapes forced: ADR 0025), the shapes forced on
  the ghost frame too, the athlete's levels of detail counted on both
  (`docs/qt-bridges-notes.md`), tier cycling, the
  water walk (the rower and a rival played into the drive and paused for
  `water-row-middrive`, the check that the paused replay stops presenting
  frames, then the skier paused just after a pole plant for
  `water-ski-plant`, Blender Phase 7) and, with `ROWPLAY_PHASE_SHOTS=1` /
  `ROWPLAY_PHASE_CLOSEUPS=1`, the phase shots, their close-ups (plus a
  blade-lens twin of each rower shot, `phase-row-*-blades`) and the
  step-529 strip.
- `quick` skips the rest of the replay walk after the first replay capture
  (the rower): the other sports, the ghost, tier cycling, the phase shots
  and the strip. It runs the shell, the languages, the member check, the
  syncs and one replay load, then the teardown and the shell's closing
  steps: the application menu, the sidebar toggle, the About dialog, the
  sort menu, settings opened over a replay, and the logout dialog. The same
  forbidden-pattern scan applies, and so do the rower's equipment, grip,
  blade-roll and venue assertions: its venue must load before the first
  sport switch and match its tier inventory. The shadow check needs the tier
  cycle's High pair, so it runs in `full` only.
- `entry` is the replay-entry measurement (issue #67), driven by hand
  (`ROWPLAY_REPLAY_TRACE=1`, whose stderr lines carry the timings) and not
  by the gate test, which refuses it: it asserts nothing. After start-up it
  selects a demo workout, presses Replay, holds until eight frames have
  been presented and closes the route, once per sport named in
  `ROWPLAY_GATE_ENTRY` (`row`, `ski`, `bike`; default `row,ski,bike,row`),
  then quits.
- `captures` runs only what the phase shots, their close-ups and the
  step-529 strip need: start-up (step 1), the workout the replay opens on
  (50), the route push (52), the rower (53), the tier the shots are taken
  at (65), the shots and the strip (66–83) and the teardown (84). It needs
  `ROWPLAY_PHASE_SHOTS=1`. It runs the forbidden-pattern scan, the
  equipment, grip, texture and venue checks on what it loads, and the phase
  shots' assertions. A unit test pins that `full` without phase shots and
  `captures` together run every step of `full` with phase shots.

Which one to run:

- **CI runs the full walk on every pull request**, split across `App walk
  (debug)` and `App captures` ([CI](docs/ci-and-releases.md)). Locally,
  `full` with `ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1` is the
  pre-merge walk: it is both in one run.
- **A single branch:** run `full` before pushing.
- **A stacked series:** run `quick` on the intermediate branches and `full`
  on the top branch, which contains every change below it.
- **A change to bridge or model code, or a qtbridge, CXX or Rust toolchain
  bump, also runs `quick` in release** before pushing. Optimisation changes
  what qtbridge's re-entrant calls see: issue #143 aborted every release
  build while every debug walk passed (bridge notes, entry 22). Debug
  assertions only keep the gate's hooks; the rest is the shipped release
  profile.

  ```bash
  ROWPLAY_GATE_PROFILE=quick QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
    LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 xvfb-run -a cargo test --release \
    --config profile.release.debug-assertions=true \
    -p rowplay-app --test qml_runtime_gate -- --nocapture
  ```

Every gate run prints a timing summary, visible with `-- --nocapture`. It
lists phase durations, the replay entry (step 52 to its first presented
frame, budget 30 s under llvmpipe, warned about but never failed) and any
step whose first frame took over a second. With `ROWPLAY_SMOKE_ARTIFACT_DIR`
set, the whole timestamped app log is kept as `gate-log.txt`. Read those
before guessing why a walk was slow.

### The capture check

Every replay grab is checked once it is saved (issue #102,
`backend/capture_check.rs`). The walk refuses a grab in four cases:

- it is fully transparent;
- one colour covers 60 % of the replay view;
- under 20 % of the view's tiles changed since the last capture at another
  sport;
- the check cannot measure it (its PPM is missing or malformed, or the
  replay view lies outside it).

A refusal is logged as `gate capture REFUSED <name>: <cause>`. The walk
still runs to its end, then exits with status 3, and the gate test fails
with those lines. Every checked grab also logs its statistics
(`gate capture <name> ok: …`). Under llvmpipe correct captures stay far
from the thresholds: over the full walk with phase shots, the `captures`
profile and the `grabWindow` path (2026-12-02), the top colour covered at
most 33.9 %, and a sport switch changed 83.8–94.1 % of the tiles. Where
Qt Quick renders without QRhi (the offscreen platform,
`QT_QUICK_BACKEND=software`), Qt Quick 3D draws nothing and no mesh gets
bounds. The replay scene reads `GraphicsInfo.api` and says once what it
found (#263): `replay 3D: functional`, or `replay 3D checks skipped: Qt
Quick 3D not functional on this platform`, in which case it skips the
checks that need what Quick 3D drew (this one and the wake's hull stern).
The gate test classifies the run from that line, not from the
environment, and requires checked captures wherever Quick 3D draws.
Hardware GL captures on Intel iris (#102) are not trustworthy until that
issue is understood; the recipes above set `LIBGL_ALWAYS_SOFTWARE=1`.

### Native walks

- **The window must be visible, active and frontmost, and the screen
  awake.** A hidden window renders no frames, so every hold runs out its
  bound. Measured on an Apple M5 (Metal, 2026-09-24) with the full walk,
  phase shots and close-ups: frontmost, the walk takes about 100 s and no
  hold runs out its bound; hidden, each 3D capture costs its whole settle
  and grab bounds (18 s + 12 s) and the walk reached step 71 of 213 in
  255 s. App Nap does not throttle the gate timer. On Plasma the screen
  locker engages after five idle minutes and stops frame callbacks to every
  window, and a window KWin maps behind another starves the same way:
  `org.freedesktop.ScreenSaver.Inhibit` holds the locker off for the run.
  Read the "holds that ran out their tick bound" line.
- **Run the walk at 150 % text as well as at the default.** At 150 % text a
  1200 px window is the medium width class and the sidebar is a modal
  drawer, and a modal drawer keeps every shortcut behind it quiet until its
  exit animation ends.
- **A test that moves focus restores it and checks that it did** (the
  keyboard contract's `leaves keyboard focus where it found it`).
  `root.forceActiveFocus()` does not take focus back from a Tab-reached
  list view. Shortcuts fire only in an active window, which a display with
  no window manager (Xvfb) never has: the contract says it was skipped
  there, and a skip anywhere else is a failure.
- The gate defaults to `offscreen` but keeps a caller-provided
  `QT_QPA_PLATFORM`, so local runs depend on the session where CI's clean
  Xvfb does not.

The visual assertions run natively on macOS in either scheme
(`ROWPLAY_FORCE_COLOR_SCHEME=light|dark` picks one):

```bash
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1 \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
```

### Reading captures

- **Capture noise.** Over five pairs of full walks under CI's Linux recipe
  (270 capture comparisons), 3D captures (`replay-*`, `phase-*`, `step5*`)
  differ by at most 150 scattered pixels at a channel delta of at most 3,
  and 2D screens by at most 262 pixels at a delta of at most 6. With
  margin, the bounds are **3D ≤ 250 px, delta ≤ 4; 2D ≤ 400 px, delta ≤
  8**. The gate's own capture assertions derive their thresholds from these
  numbers (`backend/capture_check.rs`, the shadow and tile checks). The
  smoke capture has no bound: its cube turns every frame (20–26 k px on
  CI). With the quality governor running, a 3D capture can also land on
  another tier (4–5 % of pixels, delta ~200): that is content, not noise.
  The `water-*` captures have no bound either: their wake and spray are Qt
  particles, random and timed by the wall clock, so two runs differ even
  with the gate's fixed seed; the gate judges each against its effects-off
  twin instead.
  The bounds hold for Xvfb + llvmpipe. Native hardware captures carry
  delta-1 dithering that Xvfb pairs do not (Fedora KDE, hardware GL: 2D up
  to 450 px, 3D up to 76 px; one macOS pair: 664 px on a 2D screen and
  144 px on a 3D capture), so allow for it before reading a native pair.
- **Measure pixels from the bytes.** State a capture's content from pixel
  statistics (region luminance and variance, tile-wise diffs between
  expected states), not from a description of the image. A flat luminance
  sample does not mean an empty region: sparse text on a plain background
  reads as flat, so confirm with a crop or a glyph-edge count.
- **Check alpha first.** A gate grab stores pixels that nothing opaque
  covers as translucent, and the PPM beside it keeps their bare colour; an
  RGB conversion that drops alpha without compositing once read a 10 % grey
  hairline as pure black (#61). Check that a capture's alpha is 255
  everywhere before reading its colours, and when a colour looks wrong,
  capture the screen as well before blaming the code.
- **Compare a measurement with its threshold unrounded.** WCAG does not
  round: 4.496:1 fails 4.5:1. Assert on the raw value, and state measured
  figures truncated, never rounded up.
- **Check a fix in every configuration.** After fixing one size, scheme or
  language, capture the others, diff them against the head before the fix,
  and look at every difference beyond the run-to-run noise: each is a
  finding until checked.
- **A comparison baseline is a commit, never a branch name.** A check that
  compares with `main` has its baseline only until the first layer of a
  stack merges. Name the baseline commit, prove a checkout by its SHA, and
  record that commit beside the evidence.
- **Recapture only the screens a change touches**, against the base. Shared
  replay code (`ReplayScene.qml`, the replay backend, materials, assets)
  touches every 3D capture. CI uploads every PNG capture on every run (the
  `screenshots`, `screenshots-phase` and `step529-straddle` artifacts):
  link that run instead of re-attaching captures.
- **Captures and screenshots are never committed**, not under `docs/`, not
  as evidence, not in a pull request branch.
- **A failure that does not reproduce is recorded as unexplained**, never
  dismissed as a flake. Name what was checked and the suspected
  interference, keep the failing command's own output, and leave the cause
  open.

## Code style

- Rust 2024 edition, MSRV 1.100.1 (the pinned toolchain: the app ships as
  built packages, so no older compiler is supported); `cargo fmt`; clippy pedantic with the
  workspace allow-list in `Cargo.toml`; `#![forbid(unsafe_code)]`;
  `thiserror` for library errors; `must_use` on pure functions.
- QML follows the [design system](docs/design-system.md#writing-qml).
- Every source file (Rust, QML, scripts, workflows, qrc) starts with
  `SPDX-License-Identifier: GPL-3.0-or-later`. The one exception is
  `tools/blender/sport_skies.py`: it follows Qt's GPL-3.0-only sky
  generator, so it is GPL-3.0-only and carries Qt's copyright notice
  (ADR 0016). Binary assets and JSON carry no SPDX header.

### Asset licensing

- The common assets under `assets/replay/authored/` are MIT (ADR 0002)
  because the owner holds their copyright and their provenance is clean, not
  because a script generated them. The scripts that make them stay GPL.
- The one exception is ADR 0021's athlete. Its two modelled files
  (`rowplay-athlete.blend` and `.glb`) are `MIT AND CC0-1.0`: a CC0
  anatomical base with MIT RowPlay modifications. The unchanged approved
  source snapshot under `authored/sources/` is `CC0-1.0`. No other source
  is authorized.
- Each asset gets a row in `ASSET_PROVENANCE.md` with its licence, which
  the asset tests check: MIT, except those three files, whose rows carry
  the licences above.
- Record there every input taken from elsewhere, with its source and
  licence, and keep any attribution it requires. An input is anything the
  asset takes from outside: a web constant, a vendored pack's names or
  dimensions, a mesh it is measured against.

## Internationalisation

The catalogues and their editing rules are in
[i18n/README.md](i18n/README.md); access keys are in the
[design system](docs/design-system.md#access-keys). Also:

- Every `Tr.t("…")` id in `qml/` exists in the catalogues.
- Concept2, RowErg, SkiErg and BikeErg are Concept2 trademarks and stay
  untranslated in every language.
- The language preference drives `Qt.uiLanguage`, and
  `QQmlApplicationEngine` reloads the catalogues live.
- Qt's own strings follow the same switch (#80, ADR 0013): `build.rs`
  compiles each `qml_<lang>.qm` with a dependency on Qt's
  `qtbase_<lang>.qm`, embedded beside it, plus the macOS application menu's
  Settings title from `crates/rowplay-app/src/macos_app_menu.rs`. That
  title is Qt's `MAC_APPLICATION_MENU` context, not a `Tr.t` id, so it
  lives outside `i18n/`; the QML gate checks it.

## Documentation

A pull request is not ready while its documentation is missing or out of
date. These are must-fix review findings:

- `docs/roadmap.md` for the status of the work, including its open steps;
- `docs/qt-bridges-notes.md` for any bridge friction;
- an ADR under `docs/decisions/` for any architectural decision;
- the provenance files for any vendored asset or fixture.

Also must-fix: a weakened [privacy invariant](docs/architecture.md#privacy-and-security-invariants),
new C++ (other than ADR 0027's test-only function), or a runtime-downloaded
asset.

## Pull requests

### Checklist

1. `cargo fmt --all -- --check` passes.
2. `cargo clippy --all-targets -- -D warnings` passes (with `--workspace`
   where Qt is installed).
3. `cargo test --workspace` passes, or `cargo test && cargo test -p
   rowplay-app`, which runs the same tests (state which crates ran if Qt
   was unavailable). CI runs them with `cargo nextest run`, which also
   works locally.
4. `git diff --check` passes.
5. The app builds wherever Qt is available; for QML / 3D changes link the
   CI run whose artifacts hold the captures.
6. The pull request lists scope, validation commands with results,
   toolchain versions, what was deferred, known gaps and every Qt Bridges
   issue hit.

### Commits and descriptions

- One pull request per phase; commits scoped per logical step with subjects
  in the form `feat: Phase 1 - Core parity foundation`.
- Descriptions link; they don't quote commit SHAs. A restack rewrites every
  SHA in a stack. Link to branches or compare views, name commits by
  subject, and give evidence as links to the CI run or its artifacts.
  Update a description only when its facts change.
- GitHub treats `close` / `fix` / `resolve` in any tense, followed by an
  issue reference, as closing that issue, in commit bodies and descriptions
  alike, in prose, quotation and backticks included. When an issue must
  stay open, write "tracked in", "see" or "refs" before the number.
- Batch review fixes per round: fix every finding of the round in every
  layer it touches, then restack, validate and push once. Each push re-runs
  CI, and in a stack it restacks every branch above.

### Dependent pull request stacks

Work split across several dependent pull requests uses
[GitHub's `gh-stack` workflow](https://github.com/github/gh-stack): `gh stack
init` / `gh stack add`, then `gh stack submit`; maintain it with `gh stack
sync` or `gh stack rebase`, and land it with `gh stack merge`.

`gh stack push` is not itself atomic. `gh stack merge` uses GitHub's atomic
stack merge: all selected pull requests merge or none do (see the
[GitHub stack reference](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests)).
Branch protections, required reviews and required checks still apply to
each selected pull request against the stack base. Do not land a stack by
hand (merge the parent, rebase the child, wait for CI, merge the child).
Ordinary changes with two commits need not become a stack.
