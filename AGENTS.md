# Repository guidelines

## Project purpose

rowplay-qt is the cross-platform (Linux, macOS, Windows) desktop port of
rowplay — Concept2 logbook analytics and real-time workout replay for RowErg,
SkiErg and BikeErg athletes. Rust implements all logic; Qt Bridges for Rust
(`qtbridge`) exposes it to QML / Qt Quick; Qt Quick 3D renders the replay and
Qt Graphs the charts. The only sources of truth are the author's two existing
repositories: **rowplay** (web, canonical behaviour) and **rowplay-studio**
(native macOS, layering and golden parity fixtures). The repository is public;
history, docs and decision records matter as much as the code.

Not affiliated with Concept2. Concept2, RowErg, SkiErg and BikeErg are
Concept2 trademarks and stay untranslated.

## Repository structure

```
crates/rowplay-core/       # pure domain logic; no Qt, no I/O beyond parsing byte slices
crates/rowplay-platform/   # services behind traits with mocks: token store, cache, Concept2 client, preferences, sync, paths
crates/rowplay-viewmodel/  # Qt-free UI logic: navigation state, locale date display, settings options, screen view models
crates/rowplay-app/        # the binary: qtbridge backend objects, QML shell, Qt Quick 3D (build.rs runs rcc + lrelease)
crates/rowplay-fixtures/   # dev-only loader for tests/fixtures
qml/                       # QML modules (RowPlay/qmldir, Main.qml, Theme/Tr singletons, screens) + rowplay.qrc
assets/                    # vendored .glb / textures / icon with provenance (ASSET_PROVENANCE.md)
packaging/                 # Phase 9 manifests: macOS Info.plist, Linux .desktop + AppStream, Windows Inno Setup script
i18n/                      # generated ID-based Qt .ts catalogues (never hand-edited; see "Internationalisation")
tools/                     # asset / locale / fixture pipeline scripts (Python, Node, Blender); tools/package/ builds the installers
tests/fixtures/            # golden parity JSON from rowplay-studio + manifest.json + PROVENANCE.md
docs/                      # roadmap.md, source-map.md, qt-bridges-notes.md, design-system.md, decisions/ (ADRs)
.kiro/specs/               # per-phase requirements / design / tasks
reference/                 # git-ignored checkouts of rowplay and rowplay-studio (never committed)
```

## Agent instructions

`AGENTS.md` is the single canonical guide for coding agents. `CLAUDE.md` and
`GEMINI.md` are import-only shims and must contain only `@AGENTS.md`. Do not
add vendor-specific guides unless a tool cannot read `AGENTS.md`.

Before coding read `docs/roadmap.md`, `docs/source-map.md`,
`docs/qt-bridges-notes.md`, the ADRs in `docs/decisions/` and the phase spec
under `.kiro/specs/`, and before any UI work `docs/design-system.md`. At
session start check out the reference repositories at current `main` into
`reference/` and record both SHAs in `docs/source-map.md`; copy only what you
need, with provenance (source repo, path, commit, SHA-256).

## Build, test and development commands

```bash
cargo build                                   # Qt-free default members (core, platform, viewmodel, fixtures)
cargo test                                    # unit + parity + i18n tests without Qt
cargo test --workspace                        # also the app crate (needs Qt 6.11)
ROWPLAY_KEYRING_TESTS=1 cargo test -p rowplay-platform   # opt-in OS keychain round trip
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings     # add --workspace where Qt is installed
cargo build -p rowplay-app                    # needs qmake on PATH (or QMAKE=/path/to/qmake)
cargo run -p rowplay-app                      # the Phase 4 shell (demo data by default)
cargo test -p rowplay-app --test qml_runtime_gate        # QML runtime-error gate (any QPA)
# headless screenshot + gate test (Linux, Mesa):
QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  ROWPLAY_GATE_NO_WINDOW_MANAGER=1 ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app
# on a Wayland desktop the same tests run without Xvfb:
QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts cargo test -p rowplay-app
# the quick gate profile (intermediate branches of a stack, see "Gate profiles"):
ROWPLAY_GATE_PROFILE=quick QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
  LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
git diff --check
tools/replay-entry.py --help                  # replay press-to-first-frame per sport, cold/warm caches (#67)
tools/kde/acceptance.py --help                # Fedora KDE Plasma native acceptance (ADR 0018; tools/kde/README.md)
python3 -B -m unittest discover -s tools/kde/tests -t tools/kde   # that harness's tests (CI runs them too)
tools/package/macos.sh                        # Phase 9: dist/rowplay-qt.app + .dmg (macOS)
tools/package/linux.sh                        # Phase 9: dist/*.AppImage (Linux x86_64; xvfb-run when headless)
pwsh tools/package/windows.ps1                # Phase 9: dist/*-setup.exe + .zip (Windows; Inno Setup 6)
```

Set `LANG=C.UTF-8` when Qt warns about the C locale. `ROWPLAY_RCC` /
`ROWPLAY_LRELEASE` override the `rcc` / `lrelease` executables found through
`qmake`, and `ROWPLAY_QT_TRANSLATIONS` the directory of Qt's own
`qtbase_<lang>.qm` catalogues (`QT_INSTALL_TRANSLATIONS`; #80). The repo root has a committed `.envrc` exporting the local Qt 6.11.2
paths (`~/Qt/6.11.2/gcc_64` on Linux, `~/Qt/6.11.2/macos` on macOS, per the
README install recipe); source it (or `direnv allow`) before any
`rowplay-app` command when qmake is not already on `PATH`. macOS needs no
`DYLD_*` variable: `build.rs` emits the Qt lib dir as an `LC_RPATH`
(qt-bridges-notes #10).

### Target directories and worktrees

- **Give every worktree its own target directory. Never share
  `CARGO_TARGET_DIR` between worktrees.** Cargo names a workspace crate's
  artifacts after its path relative to the workspace root, so every
  worktree of this repository maps to the same artifacts, and it judges
  freshness by file mtimes.
  - Measured: worktree A, built after worktree B in one shared target
    directory, linked B's `rowplay-core` while Cargo reported it fresh.
  - `rowplay-app` itself rebuilt, but only because `build.rs` prints
    absolute `rerun-if-changed` paths, which differ per worktree.
  - `-Z checksum-freshness` would make sharing safe, but it is
    nightly-only.
- **Validate a stack in one extra worktree and `git switch` it between
  the branches.** A switch rewrites the changed files with fresh mtimes, so
  Cargo rebuilds exactly what changed (verified by switching back and
  forth). That includes files a switch adds: `build.rs` also watches the
  directories it scans (`i18n/`, `assets/replay/environments/`,
  `assets/replay/venues/procedural/`) and the Qt tools it runs, so a new
  catalogue or texture reruns it (#92). Dependencies are built once, and
  there is one target directory instead of one per branch. Keep the primary
  checkout for the branch you are working on. Plain `git switch` refuses a
  branch that another worktree has checked out (the primary checkout's, for
  one), so switch the validation worktree with
  `git switch --detach <branch>`.
- **To share compiled dependencies between worktrees, use sccache with
  base directories (opt-in).** sccache caches by content, so it cannot
  hand one worktree another's stale artifact. Base directories strip each
  worktree's root from the compiler's paths, so a second worktree hits the
  first one's cache. Measured on the 4-core VM with sccache 0.18.0: a new
  worktree's cold build took 20.1 s instead of 83.4 s (95 % hits, 100 % of
  the C++ glue, a 206 MB cache). Without base directories the hit rate was
  0 %, because every compiler call carries its worktree's own target path.
  Filling the cache costs ~9 s on the first build.

  ```sh
  export RUSTC_WRAPPER=sccache
  export SCCACHE_BASEDIRS="$(git worktree list --porcelain | sed -n 's/^worktree //p' | paste -sd: -)"
  sccache --stop-server   # the server reads the list when it starts
  ```

  Run it again after adding a worktree. It assumes each worktree keeps its
  default `target/` inside it.
- **What a worktree costs.** A fresh one is a cold build: about 85 s on a
  4-core VM, most of it qtbridge's C++ glue (about 20 s with the sccache
  recipe above), and 29 s on an Apple M5. It takes ~2.5 GB for debug plus
  tests, and ~0.6 GB more for a release build. Old worktrees grow far past
  that. Remove a finished one with `git worktree remove <path>`, which
  deletes its `target/` too. Measure what a removal frees with `df`, not
  `du`: `du` counts blocks that APFS clones share in full. Removing four
  old worktrees that `du` put at 17 GB each freed 1.5 GB on the MacBook
  (2026-09-24, no local snapshots).
- **`.cargo/config.toml` keeps dependencies at line-tables-only debug
  info.** That makes the target directory ~17 % smaller and the app
  binary 30 % smaller. Dev-profile tweaks go there, not in `Cargo.toml`,
  which is a release-workflow trigger.

Phase 5 onward requires a local Qt: the replay scene, materials and athlete
must be run and looked at by hand on this machine (`cargo run -p rowplay-app`
under Wayland, plus the headless screenshot tests above), never inferred from
a green CI job alone. Do not proceed with 3D work while `cargo build
-p rowplay-app` fails locally — fix the environment first.

Test/QA environment hooks: `ROWPLAY_SMOKE_GATE=1` walks every screen
and exits and `ROWPLAY_SYNC_MOCK=1` runs syncs against the deterministic
mock client (no token needed) and keeps a saved token in memory, never in
the OS keychain (whose notice shows what start-up found); both are compiled
out of release builds (`backend::test_env`).
`ROWPLAY_FORCE_COLOR_SCHEME=dark|light` pins the
scheme and asks Qt for it (the macOS and Windows system palettes follow;
under Xvfb the palette stays light and so does the walk, so add
`QT_QPA_PLATFORMTHEME=gtk3 GTK_THEME=Adwaita:dark` there, which needs GTK 3),
`ROWPLAY_FORCE_CONTRAST=high|normal` pins the contrast preference (high
draws in the system palette's colours, so on a normal system it shows the
mapping, not a contrast theme) and
`ROWPLAY_SMOKE_SCREENSHOT_DIR` saves per-screen PNGs during the gate walk;
these are plain environment reads, documented overrides that change nothing
but the look (the screenshot directory is used only by the gate walk).
`ROWPLAY_GATE_NO_WINDOW_MANAGER=1` tells the gate test that the xcb display has no window
manager (Xvfb), so the keyboard contract's "window not active" skip is accepted; without it
that skip fails the test, on a real X11 desktop too (it is read by the test, not the app).
An Xvfb display with a window manager (for example `openbox`) activates the window, so leave the
variable unset there and the whole contract runs, ending with the Quit chord (24 checks, 2026-09-30).
`ROWPLAY_GATE_GRAB=window` saves the shell through `QQuickWindow::grabWindow`
instead of `grabToImage` (issue #102). It needs the gate's QtTest helper
(`ROWPLAY_GATE_KEYS_QML`, which the gate test sets). `ROWPLAY_GATE_GRAB=swap` issues
each grab from the next `frameSwapped` instead of the gate timer's tick, and
`window,swap` does both. The walk logs which path and timing ran.
Two hooks are read in every build. `ROWPLAY_EXIT_AFTER_FRAMES=N` quits the
shell with status 0 after N rendered frames, which is how the packaged
release bundles are proven to start (`tools/package/launch-check.py`); it can
only shorten a run. `ROWPLAY_REPLAY_TRACE=1` adds the replay-entry trace
(issue #67, `backend::trace`): `rowplay-trace <ms> <event> [key=value …]`
lines on stderr from one monotonic clock, for the Replay press, the route
switch, the load, the scene's setup, material validation, rule and venue
walks, the sky rebuild, the first eight frames after the route opens (with
the View3D's sync, prepare and render times and its shader-generation and
pipeline-creation totals) and any window or scene-graph re-creation. It
changes nothing but stderr and logs no user data, so a release build can be
timed by hand; add `QSG_INFO=1 QSG_RENDER_TIMING=1` for Qt's own split of
each frame (sync, render, swap).

On Windows a build without debug assertions is a GUI-subsystem program
(#83, `windows_subsystem` in `main.rs`, `not(debug_assertions)`), so started
from a terminal it prints nothing. That covers `cargo build --release` and
the packages.
- Debug builds stay console programs. So does a release build with
  `--config profile.release.debug-assertions=true`: CI's release gate
  (`ci.yml`) and `tools/kde/kdeacc/gates.py`. That is fine but not
  required: redirected output reaches the gate from either subsystem, as the
  launch check shows. Keeping the gate builds as console programs mainly
  keeps them behaving like the debug walk.
- Redirected handles still work. The launch check gets the app's own lines,
  and so do `cmd /c "… 2> file"` and, from PowerShell,
  `Start-Process -Wait -NoNewWindow -PassThru -RedirectStandardError file`,
  whose `.ExitCode` is the app's.
- `QT_FORCE_STDERR_LOGGING=1` adds Qt's messages.
- PowerShell's `& exe 2>&1` doesn't wait for a GUI program and captures
  nothing.

Windows has no rpath, so the Qt `bin` directory must be on `PATH` for
`cargo run` and `cargo test`.

### Gate profiles

`ROWPLAY_GATE_PROFILE` picks the runtime-error gate's walk; like the other
hooks it is compiled out of release builds.

- `full` (the default) is the whole walk. That covers every screen, all six
  languages, the member check, the three mock syncs and a log out that
  cancels a fourth (issue #77), then the replay:
  all three sports plus the ghost, tier cycling and, with CI's
  `ROWPLAY_PHASE_SHOTS=1` / `ROWPLAY_PHASE_CLOSEUPS=1`, the phase shots,
  their close-ups (plus a blade-lens twin of each rower shot,
  `phase-row-*-blades`) and the step-529 strip.
- `quick` skips the rest of the replay walk after the first replay
  capture (the rower): the other sports, the ghost, tier cycling, the
  phase shots and the strip. It runs the shell, the languages, the member
  check, the syncs and one replay load, then the teardown and the shell's
  closing steps: the application menu, the sidebar toggle, the About
  dialog, the sort menu, settings opened over a replay, and the logout
  dialog. The same forbidden-pattern scan applies, and so do the rower's
  equipment, grip, blade-roll and venue assertions: its venue must load before the
  first sport switch and match its tier inventory. The shadow check needs
  the tier cycle's High pair, so it runs in `full` only.
- `entry` is the replay-entry measurement (issue #67), run by
  `tools/replay-entry.py` and not by the gate test, which refuses it: it
  asserts nothing. After start-up it selects a demo workout, presses
  Replay, holds until eight frames have been presented and closes the
  route, once per sport named in `ROWPLAY_GATE_ENTRY` (`row`, `ski`,
  `bike`; default `row,ski,bike,row`), then quits.
- `captures` runs only what the phase shots, their close-ups and the
  step-529 strip need: start-up (step 1), the workout the replay opens on
  (50), the route push (52), the rower (53), the tier the shots are taken
  at (65), the shots and the strip (66–83) and the teardown (84). It needs
  `ROWPLAY_PHASE_SHOTS=1`. It runs the forbidden-pattern scan, the
  equipment, grip, texture and venue checks on what it loads, and the phase
  shots' assertions; the shell's assertions are the full walk's.
  `backend::gate::next_step` holds every profile's sequence, and its unit
  test pins that `full` without phase shots and `captures` together run
  every step of `full` with phase shots.

Which one to run:

- **CI runs the full walk on every pull request, split across two jobs in
  parallel:** `App walk (debug)` runs `full` with the phase shots off, and
  `App captures` runs `captures` with the phase shots, close-ups and strip.
  Locally, `full` with `ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1`
  remains the pre-merge walk: it is both in one run. The `App release gate`
  job runs `quick` once more in a release build (below).
- **A change to bridge or model code, or a qtbridge, CXX or Rust toolchain
  bump, also runs `quick` in release** before pushing. Optimisation changes
  what qtbridge's re-entrant calls see: issue #143 aborted every release
  build while every debug walk passed (bridge notes, entry 22).

  ```bash
  ROWPLAY_GATE_PROFILE=quick QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
    LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 xvfb-run -a cargo test --release \
    --config profile.release.debug-assertions=true \
    -p rowplay-app --test qml_runtime_gate -- --nocapture
  ```

  Debug assertions only keep the gate's hooks; the rest is the shipped
  release profile.
- **A stacked series, validated locally:** run `quick` on the intermediate
  branches and `full` on the top branch, which contains every change below
  it. CI still runs `full` on each branch's pull request. This replaces
  running the full walk on every branch, every round.
- **A single branch:** run `full` before pushing.

Every gate run prints a timing summary, visible with `-- --nocapture`. It
lists phase durations, the replay entry (step 52 to its first presented
frame, budget 30 s under llvmpipe, warned about but never failed) and any
step whose first frame took over a second. With `ROWPLAY_SMOKE_ARTIFACT_DIR`
set, the whole timestamped app log is kept as `gate-log.txt`. Read those
before guessing why a walk was slow.

**Every replay grab is checked once it is saved** (issue #102,
`backend/capture_check.rs`). The walk refuses a grab in four cases:
- it is fully transparent;
- one colour covers 60 % of the replay view;
- under 20 % of the view's tiles changed since the last capture at another
  sport;
- the check cannot measure it (its PPM is missing or malformed, or the
  replay view lies outside it).

A refusal is logged as `gate capture REFUSED <name>: <cause>`. The walk
still runs to its end, then exits with status 3, and the gate test fails
with those lines. Every checked grab also logs the issue's statistics
(`gate capture <name> ok: …`). Under llvmpipe correct captures stay far
from the thresholds. Over the full walk with phase shots, the `captures`
profile and the `grabWindow` path (2026-12-02), the top colour covered at
most 33.9 %, and a sport switch changed 83.8–94.1 % of the tiles. On the
offscreen platform the check is
skipped and says so, since that platform draws no Quick 3D. Hardware GL
captures on Intel iris (#102) are not trustworthy until that issue is
understood. The recipes above set `LIBGL_ALWAYS_SOFTWARE=1`.

**Natively on macOS, keep the gate's window visible.** Measured on an Apple
M5 (Metal, 2026-09-24) with the full walk, phase shots and close-ups:
- With the window frontmost, the walk takes about 100 s, and no hold runs
  out its bound. That holds in debug, and in release with the test hooks
  kept (`--config profile.release.debug-assertions=true`): a standard
  release build compiles the gate's hooks out.
- A hidden window renders no frames, so every hold runs out its bound, and
  each 3D capture costs its whole settle and grab bounds (18 s + 12 s). The
  walk reached step 71 of 213 in 255 s, and the timing summary lists every
  starved hold.
- The gate timer kept its 300 ms period while hidden, with and without
  `-NSAppSleepDisabled YES`: App Nap does not throttle it.

The visual assertions run natively in either scheme
(`ROWPLAY_FORCE_COLOR_SCHEME=light|dark` picks one):

```bash
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1 \
  ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
```

## Packaging and releases (Phase 9, ADR 0012; distribution ADR 0014)

`tools/package/{macos.sh,linux.sh,windows.ps1}` build the `.app`/`.dmg`,
the AppImage and the Inno Setup installer + zip from a release build with
Qt's own deployment tools (`macdeployqt`, `windeployqt`) and pinned,
SHA-256-verified `linuxdeploy` tools; each script launch-checks its output
from a clean environment before it keeps it. `.github/workflows/release.yml`
runs all three nightly on `main` (skipped when the commit already packaged
green), on dispatch, and on `v*` tags, where it drafts a GitHub release.
On pull requests touching `packaging/**`, `tools/package/**`,
`assets/icon/**`, the app `build.rs` or the Cargo manifests it packages
Linux only. Rules:

- Release artifacts come only from that workflow. Never upload a hand-built
  package to a release.
- Tag a release only on a commit whose `CI` run and `Nightly (macOS,
  Windows)` run both passed. `ci.yml` doesn't run on tags, and
  `release.yml` doesn't check it yet (ADR 0014); "verified by CI" means
  nothing for a commit CI never passed.
- A Qt bump or a qtbridge bump must be re-packaged and launch-checked on
  all three OSes in the same PR: dispatch `release.yml` (and
  `nightly.yml`) on the branch, since the pull request itself packages
  Linux only, and link the runs in the PR.
- All three platforms are distributed (ADR 0014). The launch check proves
  start / load / render / exit, not pixels.
  - **macOS:** a person looks at the packaged app on a Mac before a release
    is published. The gate walk run in a real window there captures every
    screen, 3D included, and `cargo test` with `QT_QPA_PLATFORM=cocoa
    QSG_RHI_BACKEND=metal` runs its visual assertions too (note #17), in
    either scheme ("Gate profiles").
  - **Windows:** CI builds and tests it. There is no one to look at the
    UI, so it ships verified by CI (#81), and the release notes say so.
    Beyond CI there was one manual build, install and launch check on
    Windows 11 (2026-12-03, #83), covering the subsystem and launch only.
    The release binary opens no console window from Explorer, the
    installer's Start-menu shortcut or a terminal. The UI was not reviewed.

  In CI, the gate's visual assertions run on the Linux leg only. Any
  release PR says what was looked at, where.
- Icons live under `assets/icon/`, pinned like the replay assets; regenerate
  the `.icns`/`.ico` with `tools/package/gen-icons.py` and re-pin.
- `linux.sh` on a Fedora 44 host builds an AppImage that crashes before
  `main`: linuxdeploy corrupts the RELR-packed system libraries it deploys.
  It is a local host limitation, not an app defect. Build local comparison
  packages in `ubuntu:24.04`, the release runner's OS, with the recipe in
  `linux.sh`'s header (ADR 0018).

## Continuous integration

`.github/workflows/ci.yml` gates every pull request, on Linux only. The
ruleset on `main` requires three checks: `Qt-free crates (fmt, clippy,
test)`, `MSRV (Qt-free crates)` and `App (ubuntu-24.04)`. The MSRV check's
name carries no version: raising the minimum (`rust-version` in
`Cargo.toml` and the job's toolchain, together) renames no required check.

The app is checked by three worker jobs and one aggregate job, and none of
them waits for the Qt-free job: everything after `Change scope` starts at
once.

- `App walk (debug)` builds the app, verifies the CXX generator alignment,
  and runs the unit tests and the `qml_runtime_gate`, `asset_hashes` and
  `viewport_assert_selftest` binaries with the full walk and the phase
  shots off. It uploads `gate-log` and `screenshots`.
- `App captures` runs `qml_runtime_gate` with the `captures` profile, the
  phase shots and close-ups on (Gate profiles). It uploads
  `gate-log-captures`, `screenshots-phase` and `step529-straddle`, and
  checks the strip's 21 frames.
- `App release gate` runs `cargo clippy -p rowplay-app --all-targets`, the
  `smoke_screenshot` test (uploaded as `screenshot-smoke`) and the release
  quick walk (`gate-log-release`).
- `App (ubuntu-24.04)`, the required check, compiles nothing. It needs all three
  workers and passes only when all three succeeded; on a docs-only pull request
  it prints a notice and passes. A skipped or cancelled worker on a code
  change fails it.

Every test of `rowplay-app` runs in exactly one of the walk and release
jobs at the debug profile: a new test binary is added to one of their two
lists in `ci.yml`. `App captures` runs `qml_runtime_gate` again, for the
other half of the walk.
The workers may be skipped at job level because they are not required
checks.

Rust caches (`Swatinem/rust-cache`) across the four workflows: `ci.yml`,
`nightly.yml` and `release.yml` use them, and `venue-bake-check.yml` keeps
none. Measured against the repository's 10 GB cache limit:
- **Only `main` saves them** (`save-if: github.ref == 'refs/heads/main'`).
  A pull request, a branch dispatch or a tag run restores `main`'s cache
  and rebuilds what changed; the nightly and release runs on `main` save.
  The Qt and apt caches keep their own rules. When
  every pull request saved its own copy, the repository reached 11.2 GB
  across 30 caches and evicted caches still in use (2026-12-02).
- `App walk (debug)` and `App captures` share one dev-profile cache
  (`shared-key: app-debug`). Only the walk job saves it: it builds every
  target the captures job does. `App release gate` has its own key, and
  the Qt-free and MSRV jobs keep their job keys.
- Every Rust job, on every OS, runs `.github/actions/rust-pin` before
  rust-cache. It
  uninstalls every rustup toolchain but the pinned one. rust-cache keys on
  the rustc release of every installed toolchain, and the runner images'
  preinstalled stable differs between image versions (1.100.0 and 1.100.1
  on 2026-12-02), so the same job's key changed with its image. That holds
  whatever `add-rust-environment-hash-key` says: that flag drops the
  `Cargo.lock`, `Cargo.toml`, `rust-toolchain` and `RUSTFLAGS` hashing
  instead, so leave it on.
- A branch that adds or renames a Rust cache key has nothing to restore
  until it reaches `main`, so its own pull-request runs build cold. Judge
  its timings on the first `main` runs.

All three workers set Qt up with `.github/actions/qt-linux`: it restores the Qt
tree with `actions/cache` and runs `install-qt-action` (no cache, no apt
step) only on a miss, so a hit pays neither aqt's `pip install` nor the
action's apt list. One step exports the environment the action sets
(`PATH`, `LD_LIBRARY_PATH`, `PKG_CONFIG_PATH`, `QT_ROOT_DIR`,
`QT_PLUGIN_PATH`, `QML2_IMPORT_PATH`) on both paths, and one apt step
installs only the packages the build and walk need. A Qt bump changes
the version there and in its cache key.

The same action caches the apt archives (`.deb` files only), keyed on the
runner image and the package list, plus the archives' names when saved.
A slow mirror once held that step for 16 to 19 minutes, in three of four
runs (2026-12-02).
- apt still runs `update` and `install` against a fresh index and
  downloads straight into the cached directory (`Dir::Cache::archives`).
  It uses a cached archive only when the index names that version; nothing
  is installed from the cache by hand.
- `autoclean` then drops archives the index no longer offers. A stale
  cache heals itself: the newer archive is fetched and saved under a new
  key.
- `apt-get install` runs under a three-minute timeout with one retry, so a
  slow mirror on a miss fails fast instead of hanging.

The macOS and Windows App legs run in `.github/workflows/nightly.yml`,
`Nightly (macOS, Windows)`: every night on `main` (skipped when the commit
already passed a nightly), and on dispatch for any branch. They left
per-pull-request CI because macOS arm64 runners queue for minutes and are
sometimes never acquired (#159), and the Windows leg ran 6 to 13 minutes
on every push. A failed night is fixed on `main` like any red check.
Dispatch the nightly on a pull request's branch before merging a change
that is likely to break one platform only: a Qt, qtbridge, CXX or Rust
toolchain bump, `build.rs`, `qml/+windows/`, or the
packaging scripts. Rules:

- A newer push to a pull request cancels the run it supersedes. Runs on
  `main` are never cancelled. A re-run of an older run cancels nothing: it
  waits for the run in progress.
- A docs-only pull request compiles and tests nothing, yet still reports
  all three required checks. `tools/ci/change-scope.sh` decides, and
  `tools/ci/test-change-scope.sh` pins its cases; the `Change scope` job
  runs both.
  - Docs-only means every changed path is under `docs/`, `.kiro/` or
    `LICENSES/`, or is `LICENSE`, the pull request template, a
    repository-root `*.md` other than `ASSET_PROVENANCE.md`, or a
    `README.md` under `tools/`. A rename counts both its old and its new
    path, and an empty change list is code.
  - On such a pull request the Qt-free job checks out the tree and runs
    only `git diff --check`. The MSRV job and the `App (ubuntu-24.04)` check print a notice
    and nothing else: no Rust, no Qt, no apt packages, no gate walk, no
    artifacts. The app workers are skipped.
  - Markdown that something reads stays code. `asset_hashes.rs` reads
    `ASSET_PROVENANCE.md`, and the asset and fixture manifest tests police
    the Markdown under `assets/`, `tests/fixtures/` and `i18n/`. No script
    or test reads a tool README (checked 2026-09-26). Widening the list
    needs the same check against the tests and tools first, and a case in
    the test script.
  - Every push to `main` and every dispatch runs the full CI, whatever the
    paths.
  - The Qt-free and MSRV jobs run even when `Change scope` fails, and then
    fail themselves: a required job skipped because a job it needs failed
    would report success.
- Required check names are load-bearing. Renaming a job or its matrix
  means updating the ruleset. Never skip a required job with a job-level
  `if:`: a matrix job skipped at job level does not report its per-OS
  check names, which blocks merging. Skip its steps instead.
- The Qt-free job also runs the KDE acceptance harness's unit tests
  (`tools/kde/tests`, no desktop needed). The Plasma acceptance run itself is local
  by design: a hosted runner is not a Plasma desktop on a real GPU, and an Xvfb job
  is not Plasma-native evidence (`tools/kde/README.md`).
- The app workers upload the gate's timestamped app log (`gate-log`,
  `gate-log-captures`, `gate-log-release`) whenever the walk writes one, also when it fails.
- `App release gate` runs the quick walk in a release build (debug
  assertions on, for the gate's hooks). Through the aggregate it is part of
  the required `App (ubuntu-24.04)` check: a defect that only optimisation exposes fails the pull request
  (issue #143, bridge notes entry 22).
- The nightly Windows App job also runs four quick walks in a real window
  (the Windows style and FluentWinUI3, light and dark, the replay on D3D11)
  and uploads their captures as `screenshots-windows`. They are
  informational (`continue-on-error`): the walk that counts is the
  offscreen one before it.
- `App walk (debug)` verifies the CXX generator alignment before it builds
  (it ran on the macOS leg until that moved to the nightly; `cargo
  metadata` resolves every target, so Linux reads the same versions).
  CXX-Qt generates its C++ with `cxx-gen`, which Cargo resolves apart from
  CXX, and CXX's macro and generators write their patch number into every
  bridge symbol. The step reads `cargo metadata --locked`, prints every
  CXX, CXX-Qt and qtbridge version, and fails on a package resolved twice,
  a CXX or CXX-Qt family split across versions, or a `cxx-gen` patch that
  is not `cxx`'s. Fix the lockfile (`cargo update -p cxx-gen --precise
  0.7.<patch>`), never delete it (bridge notes, entry 21).

## Architecture boundaries

Dependency direction is **app → viewmodel → platform → core** (ADR 0006,
extended by the Phase 4 view-model crate).

- **rowplay-core** — pure domain logic. It may use `serde`, `serde_json`,
  `regex`, `chrono` and `chrono-tz`; it must not depend on Qt, perform file or
  network I/O, or read the clock beyond `datetime::now_*`. Everything with a
  web equivalent has a parity test. `serde_json` is there for the Concept2
  payload mapper (`concept2`), which takes byte slices.
- **rowplay-platform** — non-UI services as traits with production and mock
  implementations: `TokenStore` (`KeyringTokenStore` over the OS keychain),
  `WorkoutCache` (`SqliteWorkoutCache` over rusqlite), `Concept2Client`
  (`Concept2HttpClient` over ureq), `PreferencesStore`
  (`FilePreferencesStore`, JSON), the sync coordinator and state tracker,
  `load_library`, `paths` and log sinks. No Qt, no tokio. Its only extra crates
  are the ones ADR 0007 names — `ureq`, `keyring`, `rusqlite`, `directories`
  and, for tests, `tempfile`. Do not add a dependency that the platform layer
  does not strictly need (ADR 0007 explains why `url` was left out).
- **rowplay-viewmodel** — all UI logic, Qt-free and unit-testable: filtering,
  sorting, summary tiles, PB lists, display strings (via `rowplay-core`
  formatting), locale date display (`dates`, golden-tested against the web's
  `Intl` output), chart series building, settings validation and the
  `DetailNavigationState` port (`nav`). It may use `serde`, `serde_json`,
  `chrono`/`chrono-tz` and `thiserror`; no Qt, no I/O. All user-visible
  numbers and dates are formatted here or in core — **never in QML** (no
  `toFixed`, `toLocaleString` or JS `Date` for data values).
- **rowplay-app** — the only crate that links Qt. Backend objects are thin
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
invoked from `build.rs` (`rcc`, `balsam`, `lupdate`) is fine.

**qtbridge is newer than any model's training data.** Read the crate sources
(`qtbridge`, `qtbridge-runtime`, `qtbridge-interfaces`, `qtbridge-gen`) and
`github.com/qt/qtbridge-rust-examples` before using an API; never write it from
memory. Keep the version pinned exactly. Log every friction point, bug or
missing feature in `docs/qt-bridges-notes.md` with a minimal repro — they are
sent upstream.

## Decisions already made

Recorded as ADRs in `docs/decisions/`; do not relitigate them: Rust + qtbridge +
Qt Quick 3D + Qt Graphs on Qt 6.11 with no C++ (0001); GPL-3.0-or-later with
SPDX headers and asset provenance, and MIT for the common RowPlay-family assets
we author, with GPL tooling (0002); `.glb` only, Blender authoring, no
USDZ (0003); procedural-sky IBL, no external HDRIs, with script-generated baked
skies allowed (0004, 0016); authored assets from reviewed generation scripts
or, for hand-modelled ones, a reviewed `.blend` plus a deterministic export and
validation script (0016); bake venues rather than
port `renderer3dEnvironment.ts` (0005), except the rowing venue, whose land
and vegetation (Blender Phase 3) and structures, furniture and island (Blender
Phase 4) are authored (0016); Rust core first (0006); Plasma integration
through Qt and freedesktop only, with Fusion in the portable AppImage and
no bundled `org.kde.desktop`, KDE Frameworks, or desktop detection in
product code or tests (0018). Never run host KDE binaries with the app's
Qt on the loader path, or load host KDE QML modules into the bundled Qt.

## Parity is the test oracle

- Every ported web helper gets a golden-fixture test or a test re-expressed
  from the web `*.test.ts` suite. Compare floats with a per-fixture tolerance
  and state it in the test.
- If the web and Swift versions disagree, the web wins unless Studio's source
  map documents a deliberate deviation (for example the interpolated finish
  crossing). Record every divergence in `docs/source-map.md`.
- Fixtures under `tests/fixtures/` are never edited by hand; refresh them with
  `tools/vendor-fixtures.py` and update `PROVENANCE.md`.
- Replay-related fixtures may land early with `#[ignore]` tests that name the
  phase that will enable them.
- Enable the ignored fixture *before* porting to it, not after: three
  geometry defects in Phase 7 (two in slice 1, the palm-normal facing in
  slice 2) all looked correct in isolation with passing unit tests and were
  caught only because a fixture consumed them. Unit tests cannot substitute
  for parity fixtures on geometry code.
- A green parity suite means the *covered surface* agrees, not that the port
  is correct. Phase 7's rower rig stroked backwards against the web for two
  slices because the corpus covered the web's static rig contracts but had
  zero samples of the stroke-phase calibration — Studio (the only source for
  it) was itself inverted, and nothing failed. When porting a calibration or
  a mapping (not just pure functions), ask what fixture consumes it; if the
  answer is nothing, write the web-derived fixture first
  (`tools/gen-row-phase-parity.mjs` is the pattern: evaluate the pinned web
  commit under Node, record source hashes inside the JSON).
- Record what the web *renders*, not how the web *computes*. A generator
  that re-derives the web's formula in JavaScript inherits whatever the
  porter believed at port time and then asserts the port matches itself; it
  can only ever confirm the port's own reading of the source. A generator
  that builds the web's real object and samples its animated output records
  independent observables, so a wrong channel or a missing layer shows up as
  a diff. Phase 7's `replay-row-phase-parity.json` re-implemented
  `OAR_YAW_CATCH + handleTravel·span` in the generator (the port's own
  channel choice) and passed; the audit's `replay-rig-phase-parity.json`
  sampled the avatar's rendered transforms and caught that the web actually
  drives the oar from `armDraw` — a 1.05 rad error, plus the reach solve the
  port never composed. Where a quantity is only reachable as a pure function,
  record that function's *inputs and output* at each sample and feed them to
  the port verbatim; and have the generator assert its reconstruction equals
  the rendered value, so wrong observables cannot be recorded silently.
- Residuals cannot validate orientation: a re-solve absorbs an orientation
  error and reports convergence, so a contact residual measures "did the
  solver find *a* solution", not "is the solution anatomically real" (Phase
  7 slice 3: the left scull shaft pointed outboard with green residuals).
  Orientation claims need anatomy assertions — shaft directions, twist
  budgets, envelope checks — not just closed contacts.
- The harness is a suspect equal to the port. Four parity failures turned
  out to be instrument faults, each presenting as an apparent port defect: a
  corpus that re-derived the web's formula (agreeing with the port by
  construction), a recorder animating the avatar detached from a scene graph
  (an early return collapsed its targets to the pelvis), a recorder that
  mirrored one side's inputs into the other, and — on the Rust side of the
  harness — serde_json's default float parser landing 1 ULP off the
  fixtures' long literals, silently perturbing every float-bearing corpus's
  parsed inputs. The round-trip through the file is part of the instrument:
  every float literal in every fixture must read back bit-identical to its
  nearest double through the parser the tests use
  (`crates/rowplay-fixtures/tests/float_roundtrip.rs` asserts it over the
  whole fixtures directory). When a parity comparison fails, verify the
  recorder and the round-trip before changing port code.

## Blender athlete and contact work

Blender Phases 1–4 are complete. ADR 0017 governs the athlete/contact and
Phase 5–7 sequence; ADR 0016 governs Blender asset sources; ADR 0002 governs
licensing/provenance. Follow
`.kiro/specs/blender-05-athlete-contact/tasks.md`: first correct the seat/pelvis
reference tracked in #130, then audit the full equipment → target → bones/
helpers → skinned hand → Qt contact chain, then audit V4 and run its
material/normal-only experiment. Logical target parity and digit-contact
counts cannot prove contact of the actual deformed skin. Locate and correct
the owning layer; do not hide defects with arbitrary QML-node offsets.

The audit/recommendation owner checkpoint is now satisfied: ADR 0020 records
the 2026-09-27 acceptance of Route 3A using only the exact reviewed CC0 Human
Base Meshes v1.4.1 male snapshot, with a 60,000 exported-triangle target and
75,000 hard ceiling for the whole athlete. Phase 5.4 is authorized, not
complete; Route 4 still requires a further owner decision. Preserve the
governance → authored athlete/runtime → final contact `gh-stack` ancestry.
Calibrate helpers, digit chains and contact assumptions against the final
mesh. Modelled humans use reviewed `.blend` sources with deterministic
export/validation; Phase 2's procedural shell is no Python-geometry precedent.
Apply ADR 0002, including the explicit decision needed before importing a new
human base, and preserve CC0 base + MIT modifications as distinct provenance.

Rust owns meaning and replay truth; Qt/QML owns the runtime presentation object
graph; Blender + Qt tooling owns authored/renderable assets. Preserve replay
state/timing, the 225-float frame and pose/contact semantics unless separately
decided. If a contract encodes the defect, stop and record an architectural
decision rather than compensate elsewhere. Phase 6 fits the hero system only
after the athlete is implemented; Phase 7 owns wake/foam/spray/water polish.
Do not fit the boat twice.

## Privacy and security invariants (from rowplay-studio)

- Concept2 tokens live only in the OS keychain via `keyring` — never in files,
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
- Share / export strips hardware-identifying metadata (`serial_number`, `device`).
- Network clients (Phase 3) are HTTPS-only, allow same-host redirects only,
  use an ephemeral session and strict timeouts. In the Rust port
  (`Concept2HttpClient`, ADR 0007): plain `http` is accepted only for
  `localhost`, `127.0.0.1` and `::1`; automatic redirects are off and at most
  three same-origin ones are followed by hand; a cross-host redirect or an
  HTTPS→HTTP downgrade is a typed `InsecureRedirectBlocked` failure and the
  token is never sent anywhere else; timeouts are 30 s per request and 300 s
  overall; a response body over 25 MiB is rejected. It is bring-your-own-token
  only — there is no OAuth flow.
- keyring's native backend is named explicitly for every target and a test
  fails if the crate's default credential store is keyring's in-memory mock.

## Deterministic demo mode

Demo mode is first-class. `rowplay_core::demo` reproduces the web app's seeded
generator byte for byte; the app must be fully explorable with it and no
Concept2 token. Cache failures never silently fall back to demo data.

## Coding style

- Rust 2024 edition, MSRV 1.88; `cargo fmt`; clippy pedantic with the
  workspace allow-list in `Cargo.toml`; `#![forbid(unsafe_code)]`;
  `thiserror` for library errors; `must_use` on pure functions.
- The Rust toolchain is pinned in `rust-toolchain.toml` and CI; it is bumped
  deliberately, in its own PR (new clippy lints land with each stable).
- Snake-case ports keep the web names (`fmt_time`, `pb_workout_ids`,
  `workout_local_day_key`) so `docs/source-map.md` stays greppable.
- Every source file (Rust, QML, scripts, workflows, qrc) starts with
  `SPDX-License-Identifier: GPL-3.0-or-later`. The one exception is
  `tools/blender/sport_skies.py`: it follows Qt's GPL-3.0-only sky
  generator, so it is GPL-3.0-only and carries Qt's copyright notice
  (ADR 0016).
- The common assets under `assets/replay/authored/` are MIT (ADR 0002)
  because the owner holds their copyright and their provenance is clean, not
  because a script generated them.
  - Each gets an MIT row in `ASSET_PROVENANCE.md`, which the asset tests
    check.
  - Record there every input taken from elsewhere, with its source and
    licence, and keep any attribution it requires. An input is anything the
    asset takes from outside: a web constant, a vendored pack's names or
    dimensions, a mesh it is measured against.
  - Binary assets and JSON carry no SPDX header.
  - The scripts that make these assets stay GPL.
- QML: one module per directory with a `qmldir`; strings through
  `Tr.t("dotted.web.key", { vars })` (never `qsTr` with inline English, never
  hardcoded user-visible text); each platform's own Qt Quick Controls
  style and no palette role set (ADR 0015: macOS and Fusion, Qt's
  defaults, and FluentWinUI3 on Windows, named by
  `qml/+windows/qtquickcontrols2.conf`); `Theme.qml`'s tokens, derived
  from the system palette, for our own content; lengths and type scaled from the system font;
  `Accessible.name` on every control and tile; no metric formatting and no
  inline per-frame arithmetic that belongs in Rust.
- Use native Qt Quick Controls as-is; never override `background`/`contentItem`
  on standard controls; custom components only for content (ADR 0015).
  - The bounded exceptions are ADR 0015's: a list delegate's content, the
    sidebar's split handle, the Drawer's structural content host, and the
    live-mode spinner until the WebP plugin ships. ADR 0019 adds one touch
    that replaces nothing: `AccessKeyCues` binds a dialog button's label
    `mnemonicVisible` to the Alt key.
  - Our own components are content: `AppSlider` (the replay HUD's
    scrubber), `FocusRing`, `Icon`, `MetricTile` and the charts.
    `CommandButton` is a stock tool button configured once: the platform's
    icon, and a tooltip with the shortcut.
  - The macOS and Windows styles lack some controls (tool buttons, tool
    tips, the drawer), and Qt draws those with Basic.
  - Every control in the replay HUD answers within at least 40 px
    (`HitArea`), without moving and with no two hit areas overlapping.
  - New symbols are original path data in `Glyphs.qml`, never image files.
  - Text is in sentence case (no `toUpperCase()`), nothing is conveyed by
    colour alone, and nothing is reachable only by hover.
- Round 2 of the design system (spec T8–T12) added four rules, since
  adjusted to ADR 0015:
  - Focus rings on our own focusables are drawn by `FocusRing`, never by
    hand. The style draws its controls' focus.
  - Type goes through `Theme.fontPx`, never under `Theme.textFloor`.
  - Text, fills, strokes and focus in our own content take their colours
    from `Theme`'s tokens, which derive from the system palette (ADR 0015)
    and are fitted to the contrast floors. The only literal colours outside
    `Theme` are `transparent`, alpha washes of its tokens, the smoke test's
    own, and the rowing scene's palette in `Replay/RowingStyle.qml` (ADR
    0016), which colours only the 3D scene, never text or controls.
  - A layout that depends on the window's width reads `Theme.widthClass`:
    M3's compact, medium, expanded, large and extra-large, scaled with
    the text. A content layout that splits into panes also checks its own
    column against `Theme.paneMinWidth`, since the sidebar takes part of
    the window (round 3's 2d).
- Animations of ours use `Theme`'s motion tokens: `durationShort`,
  `durationMedium` and `durationLong`, with `easingStandard` or
  `easingEmphasized` as an `Easing.BezierSpline`. Reduce motion makes
  these app-owned durations 0; platform-style animations remain under Qt's
  control. No literal duration, except a spinner's period (round 3's 2e).

## Internationalisation

The six web locales are the string source, plus a small desktop
supplement. `tools/convert-locales.mjs` (Node ≥ 23.6, no dependencies)
regenerates the ID-based Qt catalogues in `i18n/` from
`reference/rowplay/src/lib/locales/*.ts` and its own `DESKTOP_SUPPLEMENT`;
the committed `.ts` files are build inputs (`build.rs` runs `lrelease` and
bundles `qml_<lang>.qm` into the rcc at `:/qt/qml/RowPlay/i18n/`). Rules:

- The message id is the web's dotted key; `<source>` must stay **empty** (a
  non-empty source silently breaks `qsTrId` lookup — qt-bridges-notes #12);
  the English text lives in `<oldsource>`.
- Never hand-edit `i18n/*.ts`; re-run the generator and commit the result.
  `cargo test -p rowplay-viewmodel --test i18n_parity` fails on stale files
  (when `reference/` exists), on key-set drift, on extra placeholders, on a
  supplement entry whose placeholder set differs between languages and on
  any `Tr.t("…")` id in `qml/` that is neither a web key nor a supplement id.
  Without `reference/` (CI) it checks the unmarked ids against the web key
  set's pinned count and fingerprint (`WEB_KEYS`); a web pin bump that
  changes the keys updates both, from the test's failure message.
- The language preference drives `Qt.uiLanguage`; `QQmlApplicationEngine`
  reloads the catalogues live.
- New UI strings use a web key first, wherever one fits; a wording
  compromise is recorded as a divergence in `docs/source-map.md`. A string
  the web should carry too belongs upstream in the web's locales.
- The desktop supplement is only for desktop-only concepts the web has no
  use for, and each entry is listed in `docs/source-map.md` ("Desktop
  supplement"). An entry gives the English value and a value per language
  where the translation is known, in the platform's usual UI wording; the
  others fall back to English, like the web. All its values share one
  placeholder set. A PR that adds or changes a translation lists it for a
  native speaker to check. Never invent an id anywhere else.
- Access keys (ADR 0019): a stock control with an access key takes
  `Tr.m("key")` as its text and `Tr.t("key")` as its `Accessible.name`,
  where the key is a web key or a supplement id. `Tr.m` is the plain text on
  macOS. Its letter goes in the supplement's `ACCESS_KEYS` table in
  `tools/convert-locales.mjs`, one per language and never inside a `{name}`
  placeholder, and the key in its context in `i18n_parity`'s
  `access_key_contexts()`. A dialog with access keys gets an
  `AccessKeyCues`. Never mark a letter in a QML string by hand, and never
  bind an Alt+letter `Shortcut`.
- Qt's own strings follow the same switch (#80, ADR 0013): `build.rs`
  compiles each `qml_<lang>.qm` with a dependency on Qt's `qtbase_<lang>.qm`,
  embedded beside it, plus the macOS application menu's Settings title from
  `crates/rowplay-app/src/macos_app_menu.rs`. That title is Qt's
  `MAC_APPLICATION_MENU` context, not a `Tr.t` id or a web key, so it lives
  outside `i18n/` and `i18n_parity` never sees it; the QML gate checks it.

## Review priorities

P1 (must fix before merge):

- Missing or outdated documentation for the change: `docs/source-map.md`
  (including divergences), `docs/roadmap.md` and the phase's `.kiro/specs/`
  tasks, `docs/qt-bridges-notes.md` for any bridge friction, an ADR for any
  architectural decision, provenance files for any vendored asset or fixture.
- A privacy invariant above weakened.
- New C++ or a runtime-downloaded asset.

## PR validation checklist

1. `cargo fmt --all -- --check` passes.
2. `cargo clippy --all-targets -- -D warnings` passes (with `--workspace` where Qt is installed).
3. `cargo test --workspace` passes, or `cargo test && cargo test -p rowplay-app`, which runs the same tests (state which crates ran if Qt was unavailable).
4. `git diff --check` passes.
5. The app builds wherever Qt is available; attach the smoke screenshot for QML / 3D changes.
6. The PR lists scope, validation commands with results, toolchain versions,
   pinned reference SHAs, what was deferred, known gaps and every Qt Bridges issue hit.

## Commit and PR style

One PR per phase; commits scoped per logical step with subjects in the
rowplay-studio style, e.g. `feat: Phase 1 - Core parity foundation`.

### Dependent PR stacks

For future work intentionally split across multiple dependent PRs, use
[GitHub's `gh-stack` workflow](https://github.com/github/gh-stack) rather than
manually maintaining and landing each PR. Use `gh stack init` / `gh stack add`,
then `gh stack submit`; maintain it with `gh stack sync` or `gh stack rebase`
as needed, and land it with `gh stack merge` when merging is authorized.

`gh stack push` is not itself atomic. For direct stack landing, `gh stack merge`
uses GitHub's atomic stack merge: all selected PRs merge or none do (see the
[GitHub stack reference](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests)).
Branch protections, required reviews and required checks still apply to each
selected PR against the stack base.
Do not repeat the manual merge-parent → rebase-child → wait-for-CI →
merge-child cycle when a genuine GitHub stack is appropriate. Ordinary changes
with two commits need not become a stack; this applies to intentionally
organized multiple dependent PRs. Gate-profile and review-batching rules below
still apply.

## Working efficiently

Numbers from a 4-core Linux VM (Xvfb + llvmpipe, 2026-09-24). With a warm
build, the gate walk is minutes and everything else is seconds, and every
push costs a CI round of about five minutes with warm caches.

- **Before a long run, check that the build is warm.** A no-op `cargo
  build -p rowplay-app` takes 0.1 s, a cold one about 85 s, most of it
  qtbridge's C++ glue. A new worktree is always cold: validate in one that
  already holds a build, and switch branches in it ("Target directories
  and worktrees").
- **Run the Qt-free tests first: `cargo test && cargo test -p
  rowplay-app`.** Those are the same tests as `cargo test --workspace`,
  which runs `rowplay-app`'s first, so a failing Qt-free test only shows up
  after the whole gate walk. Run first, the Qt-free tests report 5 s after
  an edit to `rowplay-core`. The cost: the Qt-free crates build with their
  own feature set: qtbridge's build tooling (`qtbridge-gen`, `cxx-build`)
  turns on `proc-macro2`'s `span-locations`, and the app build carries it
  through the shared dependency graph. So an edit compiles twice:
  2.0 s + 3.6 s, against 4.4 s for the workspace. The first split run also
  builds that variant once (16.5 s here).
- **In a stack, run the quick gate on the intermediate branches and the
  full gate on the top one** ("Gate profiles"). CI runs the full walk on
  every pull request either way.
- **Batch review fixes per round.** Fix every finding of the round in
  every layer it touches, then restack once, validate once and push once.
  Each push re-runs CI, and in a stack it restacks every branch above.
- **PR bodies link; they don't quote commit SHAs.** A restack rewrites
  every SHA in the stack, and each SHA quoted in a body or comment then
  goes stale or needs an edit. Link to branches, compare views or the
  `ui/screenshots` branch, name commits by subject, and put evidence in as
  links to the CI run or its artifacts. Update a body only when its facts
  change. Pinned reference SHAs (rowplay, rowplay-studio) are the
  exception: they do not move.
- **Capture noise is defined once, here.** Measured over five pairs of full
  walks under CI's Linux recipe (270 capture comparisons): 3D captures
  (`replay-*`, `phase-*`, `step5*`) differed by at most 150 scattered
  pixels with a channel delta of at most 3, and 2D screens by at most 262
  pixels with a delta of at most 6. The bounds add margin: **3D ≤ 250 px,
  delta ≤ 4; 2D ≤ 400 px, delta ≤ 8.** The smoke test's capture (`smoke`)
  has no bound. Its cube turns every frame, so identical runs differ
  (20–26 k px on CI), and the tool skips it. `tools/capture-diff.py <before-dir>
  <after-dir>` applies them, and reports a capture that only one side has
  as a change. A capture within its bound is unchanged, and a
  PR says so once, not per capture. A capture beyond it changed, and the PR
  says why. With the quality governor running, a 3D capture can also land
  on another tier (4–5 % of pixels, delta ~200): that is content, not
  noise. The bounds hold for Xvfb + llvmpipe; macOS and Windows have none
  yet, since their CI legs take no captures. The one macOS reference is a
  single pair of native walks on the same `main` (cocoa + Metal, spec
  T10.8): at most 664 px on a 2D screen and 144 px on a 3D capture, every
  difference at delta 1. That is one pair, not a bound.
- **Recapture only the screens a change touches.** A change to one screen
  needs that screen's captures compared against the base
  (`tools/capture-diff.py <base> <branch> settings`), not the whole set. CI
  uploads every PNG capture on every run: the `screenshots` artifact, the
  phase shots as `screenshots-phase`, and the step-529 strip as
  `step529-straddle`. Link that run instead of
  re-attaching captures. The PPMs that `tools/capture-diff.py` reads are
  not uploaded, so it compares local walks. Shared replay code
  (`ReplayScene.qml`, the replay backend, materials, assets) touches every
  3D capture.

## Operational lessons

Each rule exists because the failure happened.

- **A port that mirrors an architecture must mirror its law, not just its
  shape.** Issue #40 was filed as "the V4 contact architecture couples a
  wrist snap into hand position" — and the web *does* use that architecture
  (bone-chain IK closing a `target − R·offset` contact), so the coupling
  looked inherited. It was not: the port aimed the chain at the contact
  point while the web aims it at the terminal *origin* and lets the wrist
  bone absorb the offset, and the port closed on the contract's authored
  palm point where the web overrides it per sport. Both differences were
  visible only by **driving the web's own code** — the "the Node harness
  cannot drive the hero chain" assumption in the issue was wrong, and one
  headless install of the real controller turned three weeks of
  architectural explanation into two measured arithmetic errors
  (2026-09-21). When a defect is attributed to an architecture the port
  copies, drive the original and measure it before writing the
  attribution into a comment or a doc.
- **A widened tolerance and a skipped window are the same defect wearing
  different clothes.** The guard's two carved-out cycle windows were the
  record of issue #40 for two phases; the fix deleted them rather than
  re-tuning them. If a bound needs an exception, the exception is a TODO
  with a date and an issue number, and it is deleted with the fix — never
  quietly widened.
- **An 11x improvement is not parity, and the residual is the next issue.**
  The issue #40 fix took the rendered hand's snap from 0.096 m to 0.0405
  (the web's 0.0379) — close enough to read as "fixed". The oracle's own
  residual showed it was not: the web holds its contact point exact
  through its snaps (≤ 9.4e-7) while the port's snap still moved the
  elbow 6.84x further than the web's at the same step (0.041073 vs
  0.006004 at step 532), and the surviving 9 mm grip residual was passing
  under a pre-existing 10 mm budget with ~10 % margin. Both became issues
  (#44) rather than a claim of parity. (The ratio was first written as
  2.1x, against the web's sweep-worst elbow step at another step: compare
  like with like, the same step against the same step.)
  When a fix moves a number most of the way, compare the *structure* of
  the remaining error against the oracle's, and file it by name instead of
  letting a green assert imply the mechanism is gone.
- **A closing keyword is a scope wider than the sentence it sits in.**
  GitHub treats `close` / `fix` / `resolve` in **any tense**, followed by
  an issue reference, as closing that issue — in **commit bodies** and PR
  descriptions alike. A commit body that filed the coupling's residue as
  its own issue and, in the same paragraph, wrote "claimed fixed" beside
  its number closed that issue at the merge: the parser read the phrase as
  a closing keyword, not as prose. (The first attempt to write this lesson
  *quoted* the offending phrase, and closed the same issue a second time —
  quotation is not an escape, and neither are backticks.) When an issue
  must stay open, write "tracked in", "see" or "refs" before the number,
  and never a close/fix/resolve word beside it. Check the issue list after
  a merge that names issues, and write this rule with placeholders rather
  than a live example.

- After any conflict resolution, grep the whole tree for conflict markers
  (`rg -n '^(<{7}|={7}|>{7})'`) before continuing the rebase.
- Inside a fold rebase (`git rebase --onto` + `amend`), stage **explicit
  paths** — never `git add -A` or `git add .`. A fold runs while the working
  tree still carries untracked build output, and `-A` has committed 30 MB of
  linuxdeploy caches and 2,276 `dist/` files including a 64 MB AppImage into
  otherwise-clean histories (2026-09-20, #35 review; the second sweep was
  caught by GitHub's large-file warning at push time, not by any check of
  ours). Run `git status --porcelain` before every commit inside a rebase,
  and confirm `git branch --show-current` (or the intended detached commit)
  before every commit, amend or push.
- A vision model's description of a capture is **not evidence**. Compute
  pixel statistics from the bytes first (region luminance and variance,
  tile-wise diffs between expected states); use a vision model only to
  corroborate what those numbers already show, never as the observation
  that establishes a state. On 2026-09-20 a vision pass produced confident,
  detailed descriptions of detail views and three 3D venues for captures
  that pixel-diffing proved were identical dashboard frames whose only
  variation was a blinking text cursor; every readout was discarded.
- A flat luminance sample does **not** mean an empty region — sparse text
  on a plain background reads as flat. Confirm with a crop or a glyph-edge
  count before concluding a pane is empty (2026-09-20: the first-launch
  main pane, actually the styled "No stroke data" empty state, was recorded
  as blank and the claim had to be corrected in the spec).
- A capture's colours are only as honest as its alpha. A gate grab stores
  pixels that nothing opaque covers as translucent, the PPM beside it keeps
  their bare colour, and `PIL.Image.convert("RGB")` drops alpha without
  compositing — so a 10 % grey hairline read back as pure black
  (2026-09-23, the unmerged HIG pass; an `xwd` capture of the screen
  showed the grey, and painting the grab root cured it; see #61). Check
  that a capture's alpha is 255 everywhere before reading its colours, and
  when a colour looks wrong, capture the screen as well before blaming the
  code.
- Compare a measurement with its threshold **unrounded**. WCAG does not
  round: 4.496:1 fails 4.5:1. The design system's contrast table printed
  two decimals, so the PM5 duration colour on the light grouped surface
  read "4.50" and stood in four stacked PRs before a four-decimal read
  caught it (2026-09-23; the surface moved one step, to `#F4F5F7`). Two of
  the table's passing figures had been rounded up as well. Assert on the
  raw value, and state measured figures truncated, never rounded up.
- A fix aimed at one configuration is checked in all the others. The
  narrow-window fixes of the design-system stack were driven at 150 % text
  in the minimum window and passed every test, yet they changed the
  default size three times (2026-09-23): the settings quality control grew
  16 px, because a `FontMetrics` measure had never depended on its font
  and a new `Layout` binding read it early; a sync button moved a pixel
  off the grid, placed by a `Flow`; and the new splits table clipped its
  last column, because Qt Quick Layouts round fractional widths up. The
  first two surfaced only in a pixel diff of the default-size captures
  against the heads before the fixes, the third only once that view was
  captured at all. After fixing one size, scheme or language, capture the
  others, diff them against the head before the fix, and look at every
  difference, explained ones included: beyond the known run-to-run glyph
  noise, each is a finding until checked.
- `pkill -f <pattern>` matches your own shell's command line, because the
  pattern appears in it — twice this killed the driving script mid-run
  (same family as `git add -A`: a command whose scope is wider than the
  mental model of it). Kill by PID: record `$!` or read it from
  `pgrep -x <process-name>`, then `kill <pid>`.
- A capture handed to a third-party vision/describe service leaves this
  machine and may be retained there. Only send captures whose contents you
  would publish; the 2026-09-20 T9 captures carried demo workout data only,
  and that is the bar.
- A failure that does not reproduce is recorded as **unexplained**, never
  dismissed as "flake" — not reproducing is what flakiness does, so the word
  asserts a mechanism nobody demonstrated. Name what was checked, what the
  suspected interference was, and leave the cause open (2026-09-20: one
  per-commit-gate execution failed once and passed unchanged on re-run;
  recorded in the QML gate's docs together with the gate's real hermeticity
  boundary — it defaults to `offscreen` but keeps a caller-provided
  `QT_QPA_PLATFORM`, so local runs after visual work are session-dependent
  where CI's clean Xvfb is not. The same record shows what checking the
  environment buys: the failing exec had `QT_QPA_PLATFORM` unset (offscreen
  — the session-dependence path excluded as the cause), and because the
  gate chain piped `cargo test` through a counting grep, the failing
  test's name and output were discarded — nothing to compare a recurrence
  against.
- Check **exit codes, not output patterns**. A check that greps a command's
  output for failure markers passes whenever the command never got far
  enough to emit them: a `cargo test` compile error produces no
  `test result: FAILED` lines, so a counting grep reports zero and
  succeeds (2026-09-20: the ad-hoc per-commit rebase gate used exactly
  that idiom). Verified by grep that it appears nowhere in
  `.github/workflows/` or `tools/`; the one output grep in `tools/`
  (`macos.sh`'s `otool | grep -F`) is the safe orientation — it fails the
  build on the *presence* of a leak signature, not on the absence of a
  success marker.
- **A native walk needs a screen that is awake, an active window and a
  frontmost one.** On Plasma the screen locker engages after five idle minutes
  (nobody touches the machine during a gate), and a locked session stops frame
  callbacks to every window: random gates ran out every hold (2026-09-30). A
  window KWin maps behind another starves the same way. `tools/kde/` holds
  `org.freedesktop.ScreenSaver.Inhibit`, raises the window with a KWin script and
  fails a starved or locked run by name. By hand: keep the window frontmost and the
  screen awake, and read the "holds that ran out their tick bound" line.
- **The walk has to be run at large text, not only at the default.** At 150 %
  text a 1200 px window is the medium width class and the sidebar is a modal
  drawer, so the date-range step (which assumed the sidebar beside the content)
  failed, and a modal drawer keeps every shortcut behind it quiet until its exit
  animation ends (still visible 205 ms after Escape). The macOS 150 % matrix
  never met this because it never ran that step there. `tools/kde/`'s appearance
  stage runs the full gate at 150 % on Plasma.
- **`root.forceActiveFocus()` does not take focus back from a Tab-reached list
  view.** A test that moves focus must restore it and check that it did (the
  keyboard contract's `leaves keyboard focus where it found it`): the leak drew the
  selected sidebar row as focused in every later capture, and only the pixel
  contract noticed. Shortcuts also fire only in an active window, which a display
  with no window manager (Xvfb) never has: the contract says it was skipped there,
  and a skip anywhere else is a failure.
- **Native hardware captures carry delta-1 dithering the Xvfb bound was not
  measured on** (two same-tree runs: 2D up to 450 px, 3D up to 76 px, never above
  delta 1). `tools/kde/expected-visual-diff.json` holds a named noise profile for
  them; the global capture-diff bounds are unchanged.
- **A comparison baseline is a commit, never a branch name.** The KDE acceptance
  compared the branch with "the checkout on `main`", which is the acceptance
  baseline only until the first layer of the stack merges; after that `main`
  contains the change, every comparison is against itself, and the visual rules'
  `must_change` fail forty times. `tools/kde/` names `046c2e3`, proves a checkout by
  its SHA (a detached worktree is the intended one) and records the commit on the
  rules and beside the captures, so evidence is judged by what it was taken at.
