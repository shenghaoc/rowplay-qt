# CI and releases

How the workflows under `.github/workflows/` check and package the app. The
local commands and the gate walk they run are in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Continuous integration

`.github/workflows/ci.yml` gates every pull request, on Linux only. The
ruleset on `main` requires two checks: `Qt-free crates (fmt, clippy,
test)` and `App (ubuntu-24.04)`. There is no separate minimum-version job:
the MSRV is the pinned toolchain, so `rust-toolchain.toml`, `rust-version`
in `Cargo.toml` and the workflows' `dtolnay/rust-toolchain` refs move
together.

CI and the nightly legs run the tests with `cargo nextest run --profile
ci`, which runs each test in its own process, four at a time.
`taiki-e/install-action` installs nextest; `.config/nextest.toml` sets the
lowest nextest version, the profiles and the time limits
([test runner](../CONTRIBUTING.md#test-runner)).
nextest runs no doctests, and the crates have none: each code block in a
doc comment is `text` or `sh`. Locally, `cargo test` and `cargo nextest
run` run the same tests.

The Qt-free job also runs two tests in a release build, after the debug
test run, which skips both: the pose solve's budget (posing the athlete and
the ghost takes under 1 ms a frame on every sport, as the mean per frame of
the fastest of three sweeps; it is not a cap on any one frame;
`crates/rowplay-viewmodel/tests/pose_budget.rs`) and hero-fit's bounds
(`the_athlete_fits_the_boat_inside_every_bound` in `crates/xtask`: every
row of `cargo xtask hero-fit` inside its bound, which poses and skins the
athlete over the whole stroke and takes minutes in debug).

The app is checked by three worker jobs and one aggregate job, and none of
them waits for the Qt-free job: everything after `Change scope` starts at
once.

- `App walk (debug)` builds the app and runs the unit tests (with the QML
  component tests, on Qt's offscreen platform) and the `qml_runtime_gate`, `asset_hashes` and `viewport_assert_selftest`
  binaries with the full walk and the phase shots off. It uploads
  `gate-log` and `screenshots`.
- `App captures` runs `qml_runtime_gate` with the `captures` profile, the
  phase shots and close-ups on
  ([gate profiles](../CONTRIBUTING.md#gate-profiles)). It uploads
  `gate-log-captures`, `screenshots-phase` and `step529-straddle`, and
  checks the strip's 21 frames.
- `App release gate` runs `cargo clippy -p rowplay-app --all-targets`, the
  `smoke_screenshot` test (uploaded as `screenshot-smoke`) and the release
  quick walk (`gate-log-release`). Through the aggregate it is part of the
  required check: a defect that only optimisation exposes fails the pull
  request (issue #143, bridge notes entry 22).
- `App (ubuntu-24.04)`, the required check, compiles nothing. It needs all
  three workers and passes only when all three succeeded; on a docs-only
  pull request it prints a notice and passes. A skipped or cancelled worker
  on a code change fails it.

Every test of `rowplay-app` runs in exactly one of the walk and release
jobs at the debug profile: a new test binary is added to one of their two
lists in `ci.yml`. `App captures` runs `qml_runtime_gate` again, for the
other half of the walk. The workers may be skipped at job level because they
are not required checks. They upload the gate's timestamped app log
whenever the walk writes one, also when it fails.

### Rules

- A newer push to a pull request cancels the run it supersedes. Runs on
  `main` are never cancelled. A re-run of an older run cancels nothing: it
  waits for the run in progress.
- Required check names are load-bearing. Renaming a job or its matrix
  means updating the ruleset. Never skip a required job with a job-level
  `if:`: a matrix job skipped at job level does not report its per-OS
  check names, which blocks merging. Skip its steps instead.
- Checks test exit codes, not output patterns. A check that greps a
  command's output for failure markers passes whenever the command never got
  far enough to emit them: a compile error produces no failed-test
  lines. The one output grep in `tools/`
  (`macos.sh`'s `otool | grep -F`) fails the build on the *presence* of a
  leak signature, not on the absence of a success marker.
- CXX-Qt generates its C++ with `cxx-gen`, which Cargo resolves apart from
  CXX, and CXX's macro and generators write their patch number into every
  bridge symbol, so a cxx-gen whose patch is not cxx's cannot link.
  rowplay-app's Cargo.toml pins `cxx` and `cxx-gen` exactly, so the
  resolver enforces the match: bump both together, to the same patch
  number, never one alone (bridge notes, entry 21).
- The Rust toolchain is pinned in `rust-toolchain.toml` and CI; it is
  bumped deliberately, in its own pull request (new clippy lints land with
  each stable).

### Docs-only pull requests

A docs-only pull request compiles and tests nothing, yet still reports
both required checks. `tools/ci/change-scope.sh` decides, and
`tools/ci/test-change-scope.sh` pins its cases; the `Change scope` job runs
both.

- Docs-only means every changed path is under `docs/` or `LICENSES/`, or is
  `LICENSE`, the pull request template, a repository-root `*.md` other than
  `ASSET_PROVENANCE.md`, or a `README.md` under `tools/`. A rename counts
  both its old and its new path, and an empty change list is code.
- On such a pull request the Qt-free job checks out the tree and runs only
  `git diff --check`. The `App (ubuntu-24.04)` check prints a notice and
  nothing else: no Rust, no Qt, no apt packages, no gate walk,
  no artifacts. The app workers are skipped.
- Markdown that something reads stays code. `asset_hashes.rs` reads
  `ASSET_PROVENANCE.md`, and the asset and fixture manifest tests police
  the Markdown under `assets/`, `tests/fixtures/` and `i18n/`. No script or
  test reads a tool README (checked 2026-09-26). Widening the list needs the
  same check against the tests and tools first, and a case in the test
  script.
- Every push to `main` and every dispatch runs the full CI, whatever the
  paths.
- The Qt-free job runs even when `Change scope` fails, and then fails
  itself: a required job skipped because a job it needs failed
  would report success.

### Caches

Rust caches (`Swatinem/rust-cache`) are used by `ci.yml`, `nightly.yml` and
`release.yml`. Measured against the repository's 10 GB cache limit:

- **Only `main` saves them** (`save-if: github.ref == 'refs/heads/main'`).
  A pull request, a branch dispatch or a tag run restores `main`'s cache
  and rebuilds what changed; the nightly and release runs on `main` save.
  The Qt and apt caches keep their own rules. When every pull request saved
  its own copy, the repository reached 11.2 GB across 30 caches and evicted
  caches still in use (2026-12-02).
- `App walk (debug)` and `App captures` share one dev-profile cache
  (`shared-key: app-debug`). Only the walk job saves it: it builds every
  target the captures job does. `App release gate` has its own key, and
  the Qt-free job keeps its job key.
- Every job that links Qt names the Qt version in its Rust cache key
  (`prefix-key: v0-rust-qt-<version>`, in all three workflows). Cargo
  tracks no Qt version: the Qt crates' build scripts rerun only when
  `QMAKE` changes, and CI finds qmake on `PATH`. A cache built against Qt
  6.11.2 kept `-L …/Qt/6.11.2/gcc_64/lib` on the link line, and every app
  job of the Qt 6.12.1 pull request failed to find `-lQt6Core`
  (2026-12-09).
- Every Rust job, on every OS, runs `.github/actions/rust-pin` before
  rust-cache. It uninstalls every rustup toolchain but the pinned one.
  rust-cache keys on the rustc release of every installed toolchain, and
  the runner images' preinstalled stable differs between image versions
  (1.100.0 and 1.100.1 on 2026-12-02), so the same job's key changed with
  its image. That holds whatever `add-rust-environment-hash-key` says: that
  flag drops the `Cargo.lock`, `Cargo.toml`, `rust-toolchain` and
  `RUSTFLAGS` hashing instead, so leave it on.
- A branch that adds or renames a Rust cache key has nothing to restore
  until it reaches `main`, so its own pull-request runs build cold. Judge
  its timings on the first `main` runs.

All three workers set Qt up with `.github/actions/qt-linux`: it restores the
Qt tree with `actions/cache` and runs `install-qt-action` (no cache, no apt
step) only on a miss, so a hit pays neither aqt's `pip install` nor the
action's apt list. One step exports the environment the action sets
(`PATH`, `LD_LIBRARY_PATH`, `PKG_CONFIG_PATH`, `QT_ROOT_DIR`,
`QT_PLUGIN_PATH`, `QML2_IMPORT_PATH`) on both paths, and one apt step
installs only the packages the build and walk need. A Qt bump changes
the version there and in its cache key, in `nightly.yml` and `release.yml`,
and in the Rust cache keys of the jobs that link Qt.

The same action caches the apt archives (`.deb` files only), keyed on the
runner image and the package list, plus the archives' names when saved. A
slow mirror once held that step for 16 to 19 minutes, in three of four runs
(2026-12-02).

- apt still runs `update` and `install` against a fresh index and
  downloads straight into the cached directory (`Dir::Cache::archives`).
  It uses a cached archive only when the index names that version; nothing
  is installed from the cache by hand.
- `autoclean` then drops archives the index no longer offers. A stale
  cache heals itself: the newer archive is fetched and saved under a new
  key.
- `apt-get install` runs under a three-minute timeout with one retry, so a
  slow mirror on a miss fails fast instead of hanging.

### The Microsoft apt source

The GitHub runner image configures Microsoft's package index
(`packages.microsoft.com`). We install nothing from it, but `apt-get update`
fails as a whole when any configured index answers with an error: on
2026-12-11 it answered `403 Forbidden` and failed the App release gate on two
pull requests. Every Linux job that runs `apt-get update` therefore runs
`tools/ci/drop-microsoft-apt-source.sh` first, which removes any source file
that names that host. In `release.yml` it runs before `install-qt-action`,
which runs `apt-get update` itself.

### Nightly (macOS, Windows)

The macOS and Windows App legs run in `.github/workflows/nightly.yml`,
`Nightly (macOS, Windows)`: every night on `main` (skipped when the commit
already passed a nightly), and on dispatch for any branch. They are not
per-pull-request checks: macOS arm64 runners queue for minutes and are
sometimes never acquired (#159), and the Windows leg costs 6 to 13 minutes
a push. A failed night is fixed on `main` like any red check.

Dispatch the nightly on a pull request's branch before merging a change
that is likely to break one platform only: a Qt, qtbridge, CXX or Rust
toolchain bump, `build.rs`, `qml/+windows/`, or the packaging scripts.

The nightly Windows App job also runs four quick walks in a real window
(the Windows style and FluentWinUI3, light and dark, the replay on D3D11)
and uploads their captures as `screenshots-windows`. They are informational
(`continue-on-error`): the walk that counts is the offscreen one before it.

## Packaging and releases

ADR 0012 chose the packaging route and ADR 0014 the distribution.
`tools/package/{macos.sh,linux.sh,windows.ps1}` build the `.app`/`.dmg`,
the AppImage and the Inno Setup installer + zip from a release build with
Qt's own deployment tools (`macdeployqt`, `windeployqt`) and pinned,
SHA-256-verified `linuxdeploy` tools; each script launch-checks its output
from a clean environment before it keeps it. `.github/workflows/release.yml`
runs all three nightly on `main` (skipped when the commit already packaged
green), on dispatch, and on `v*` tags, where it drafts a GitHub release.
On pull requests touching `packaging/**`, `tools/package/**`,
`assets/icon/**`, the app `build.rs` or the Cargo manifests it packages
Linux only.

- Release artifacts come only from that workflow. Never upload a hand-built
  package to a release.
- Tag a release only on a commit whose `CI` run and `Nightly (macOS,
  Windows)` run both passed. `ci.yml` doesn't run on tags, and
  `release.yml` doesn't check it yet (ADR 0014); "verified by CI" means
  nothing for a commit CI never passed.
- A Qt bump or a qtbridge bump must be re-packaged and launch-checked on
  all three OSes in the same pull request: dispatch `release.yml` (and
  `nightly.yml`) on the branch, since the pull request itself packages
  Linux only, and link the runs in the pull request.
- All three platforms are distributed (ADR 0014). The launch check proves
  start / load / render / exit, not pixels.
  - **macOS:** a person looks at the packaged app on a Mac before a release
    is published. The gate walk run in a real window there captures every
    screen, 3D included, and `cargo test` with `QT_QPA_PLATFORM=cocoa
    QSG_RHI_BACKEND=metal` runs its visual assertions too (note #17), in
    either scheme ([gate profiles](../CONTRIBUTING.md#gate-profiles)).
  - **Windows:** CI builds and tests it. There is no one to look at the
    UI, so it ships verified by CI (#81), and the release notes say so.
    Beyond CI there was one manual build, install and launch check on
    Windows 11 (2026-12-03, #83), covering the subsystem and launch only.
    The release binary opens no console window from Explorer, the
    installer's Start-menu shortcut or a terminal. The UI was not reviewed.

  In CI, the gate's visual assertions run on the Linux leg only. Any
  release pull request says what was looked at, where.
- Icons live under `assets/icon/`, pinned like the replay assets. A new
  icon is converted with the platform's own tools and re-pinned
  (`asset_hashes.rs`, `ASSET_PROVENANCE.md`).
- `linux.sh` on a Fedora 44 host builds an AppImage that crashes before
  `main`: linuxdeploy corrupts the RELR-packed system libraries it deploys.
  It is a local host limitation, not an app defect. Build local comparison
  packages in `ubuntu:24.04`, the release runner's OS, with the recipe in
  `linux.sh`'s header (ADR 0018).
