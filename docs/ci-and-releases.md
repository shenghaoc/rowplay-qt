# CI and releases

The workflows in `.github/workflows/` examine and package the application.
[CONTRIBUTING.md](../CONTRIBUTING.md) gives the local commands and the gate
walk.

## Continuous integration

`.github/workflows/ci.yml` examines each pull request on Linux, and lints
the Qt-free crates on Windows. The ruleset on `main` requires two checks:

- `Qt-free crates (fmt, clippy, test)`
- `App (ubuntu-24.04)`

CI and the nightly legs run the tests with `cargo nextest run --profile
ci` ([test runner](../CONTRIBUTING.md#test-runner)).
`taiki-e/install-action` installs nextest, and `.config/nextest.toml` sets
the lowest nextest version, the profiles and the time limits. nextest runs
no doctests, and the crates have none: each code block in a doc comment is
`text` or `sh`. The Qt-free job runs the unit tests of `rowplay-core` and
`rowplay-viewmodel` a second time with `PROPTEST_CASES=1000`
([property tests](../CONTRIBUTING.md#property-tests)).

`rust-toolchain.toml` pins the Rust toolchain, and the pin is also the
MSRV. No job checks a lower Rust version. Change `rust-toolchain.toml`,
`rust-version` in `Cargo.toml` and the `dtolnay/rust-toolchain` refs of the
workflows together, in a pull request of their own, because each stable
release adds clippy lints.

The Qt-free job also runs two tests in a release build. The debug test run
skips them.

- The pose-solve budget (`crates/rowplay-viewmodel/tests/pose_budget.rs`).
  The pose of the athlete and the ghost must take less than 1 ms for each
  frame, for each sport. The value is the mean of the fastest of three
  sweeps, not a limit for one frame.
- The hero-fit bounds (`the_athlete_fits_the_boat_inside_every_bound` in
  `crates/xtask`). Each row of `cargo xtask hero-fit` must be in its bound.

`Qt-free crates (Windows clippy)` runs `cargo clippy --all-targets` with
`-D warnings` on `windows-latest` for the crates that do not depend on Qt:
`rowplay-core`, `rowplay-platform`, `rowplay-viewmodel`,
`rowplay-fixtures` and `xtask`. It lints the code that only Windows
compiles, for example the `cfg_select!` arms in
`rowplay-platform/src/paths.rs`. It installs no Qt, and it does not build
or test the application. It is not a required check, and it runs only on a
code change. If a crate gets a Qt dependency, remove it from the job.

Two worker jobs and one aggregate job examine the application. They
start immediately after `Change scope` and do not wait for the Qt-free
job.

| Job | Work | Artifacts |
| --- | --- | --- |
| `App walk (debug)` | Builds the application and runs qmllint over `qml/` (`cargo xtask qmllint`). Runs the unit tests, the QML component tests and the `qml_runtime_gate`, `asset_hashes` and `viewport_assert_selftest` binaries on the offscreen platform of Qt, with the full walk and the phase steps. | `gate-log` |
| `App clippy` | Runs `cargo clippy -p rowplay-app --all-targets`. | None |
| `App (ubuntu-24.04)` | Compiles nothing. Passes only if the two workers pass. | None |

- `App (ubuntu-24.04)` is the required check.
- The offscreen platform draws no Quick 3D. The
  [nightly Linux job](#what-the-nightly-linux-job-adds) runs the walk that
  draws and the walk of a release build.
- If a worker is skipped or cancelled on a code change,
  `App (ubuntu-24.04)` fails.
- Add a new test binary of `rowplay-app` to the list of the walk job in
  `ci.yml`. The `smoke_screenshot` test is not in the list: it draws a
  scene of its own, not the application, and it is a local test of the Qt
  and OpenGL setup.
- The walk job uploads the gate log also after a failure.

### Rules

- **A red `main` stops all merges.** `main` is red if its last CI run or
  its last nightly run failed. Correct `main` or revert the commit before
  you merge a different pull request. GitHub does not enforce this rule:
  the ruleset does not examine the runs of `main`.
- A newer push to a pull request cancels the older run. Runs on `main` are
  not cancelled. A re-run of an older run waits for the run in progress.
- If you rename a required job or its matrix, update the ruleset.
- Do not skip a required job with a job-level `if:`. A matrix job that is
  skipped at job level does not report its check names, and the merge
  stays blocked. Skip its steps.
- A check must test an exit code, not an output pattern. A search for
  failure markers passes when the command stops before it prints them.
- Change the exact pins of `cxx` and `cxx-gen` together
  ([qt-bridges-notes.md](qt-bridges-notes.md)).

### Docs-only pull requests

A docs-only pull request compiles and tests nothing, but it reports the
two required checks. `tools/ci/change-scope.sh` makes the decision and
`tools/ci/test-change-scope.sh` tests its cases. The `Change scope` job
runs the two scripts.

A pull request is docs-only if each changed path is one of these:

- A path in `docs/` or `LICENSES/`.
- `LICENSE`.
- The pull request template.
- A `*.md` file in the repository root, but not `ASSET_PROVENANCE.md`.
- A `README.md` in `tools/`.

A rename counts as its old path and its new path. An empty change list is
code.

- On a docs-only pull request, the Qt-free job checks out the tree and
  runs only `git diff --check`. `App (ubuntu-24.04)` prints a notice. The workflow skips the application workers and the Windows clippy job.
- Markdown that a test reads is code. `asset_hashes.rs` reads
  `ASSET_PROVENANCE.md`. The asset tests and the fixture manifest tests
  read the Markdown in `assets/`, `tests/fixtures/` and `i18n/`.
- Before you add a path to the docs-only list, make sure that no test or
  tool reads it. Then add a case to the test script.
- Each push to `main` and each dispatch runs the full CI.
- If `Change scope` fails, the Qt-free job runs and then fails. A skipped
  required job reports a pass, which is not correct here.

### Caches

`ci.yml`, `nightly.yml` and `release.yml` use Rust caches
(`Swatinem/rust-cache`). The cache limit of the repository is 10 GB.

- Only `main` saves the Rust caches
  (`save-if: github.ref == 'refs/heads/main'`). A pull request, a branch
  dispatch or a tag run restores the cache of `main` and builds the
  changes. If each pull request saves a cache, the repository goes above
  the limit and GitHub deletes caches that are in use.
- `App walk (debug)` and the nightly Linux job share one dev-profile cache
  (`shared-key: app-debug`). Only the walk job saves it. The nightly job
  builds its release walk cold.
- `App clippy` has its own key. The Qt-free job and the Windows
  clippy job keep their job keys.
- Each job that links Qt puts the Qt version in its Rust cache key
  (`prefix-key: v0-rust-qt-<version>`). Cargo does not track the Qt
  version, thus a cache from a different Qt version keeps the old library
  path on the link line.
- Each Rust job runs `.github/actions/rust-pin` before rust-cache. The
  action removes each rustup toolchain but the pinned one. rust-cache makes
  its key from all installed toolchains, and the stable toolchain of the
  runner image changes between image versions.
- Keep `add-rust-environment-hash-key` on. It controls the hashes of
  `Cargo.lock`, `Cargo.toml`, `rust-toolchain` and `RUSTFLAGS`.
- A branch that adds or renames a Rust cache key builds cold until it is on
  `main`.

The two workers and the nightly Linux job use `.github/actions/qt-linux` to set up Qt:

- The action restores the Qt tree with `actions/cache`. It runs
  `install-qt-action` only on a cache miss.
- One step exports the environment (`PATH`, `LD_LIBRARY_PATH`,
  `PKG_CONFIG_PATH`, `QT_ROOT_DIR`, `QT_PLUGIN_PATH`, `QML2_IMPORT_PATH`)
  on a hit and on a miss.
- One apt step installs only the packages that the build and the walk use.

For a new Qt version, change the version in four places: this action and
its cache key, `nightly.yml`, `release.yml`, and the Rust cache keys of the
jobs that link Qt.

The action also caches the apt archives (`.deb` files only). The key
contains the runner image, the package list and the archive names.

- apt downloads into the cached directory (`Dir::Cache::archives`). It
  uses a cached archive only if the new index names that version.
- `autoclean` then deletes the archives that the index does not offer.
- `apt-get install` has a timeout of 3 minutes and one retry, because a
  mirror can be slow.

The runner image has a source for `packages.microsoft.com`. The jobs
install nothing from it. But `apt-get update` fails if one source gives an
error, and that source can give `403 Forbidden`. Thus each Linux job runs
`tools/ci/drop-microsoft-apt-source.sh` before `apt-get update`. In
`release.yml` the script runs before `install-qt-action`, which also runs
`apt-get update`.

### Nightly (macOS, Windows)

`.github/workflows/nightly.yml` runs the macOS and Windows App jobs and
one Linux job. It
runs each night on `main` and on dispatch for a branch. A scheduled run
does nothing if the commit already passed a nightly run.

- These jobs do not run for each pull request, because the macOS arm64
  runners have long queues and the Windows job takes 6 to 13 minutes.
- A failed nightly run on `main` [stops all merges](#rules).
- Dispatch the nightly on the branch of a pull request before you merge a
  change that can break one platform only. Such changes are a new version
  of Qt, qtbridge, CXX or the Rust toolchain, and changes to `build.rs`,
  `qml/+windows/` or the packaging scripts.
- The Windows App job also runs four quick walks in a real window: the
  Windows style and FluentWinUI3, each in light and dark, with the replay
  on D3D11. It uploads their captures as `screenshots-windows`. These
  walks are `continue-on-error`. The offscreen walk before them is the
  walk that must pass.

#### What the nightly Linux job adds

`Gate walks (Linux, Mesa and release)` runs two walks. Each one finds a
class of defect that no job of a pull request finds:

- **The full walk with Mesa** (llvmpipe, under Xvfb). It fails on a shader
  that does not compile, a mesh or an instance table that Quick 3D cannot
  load, a blank or stale 3D view, a shadow of the athlete that is absent,
  and incorrect levels of detail, shoulder shapes or water effects. Quick
  3D logs these and draws these only where it renders.
- **The quick walk in a release build**, offscreen. It fails on a defect
  that only optimisation shows, for example the
  [model proxy re-entry](qt-bridges-notes.md#model-proxy-re-entry-in-qtbridge-030).

Before you merge a change to the 3D scene, to bridge code or to the
version of Qt, qtbridge, CXX or Rust, dispatch the nightly on the branch:
`gh workflow run nightly.yml --ref <branch>`. The `gate-walks-linux`
artifact has the logs and the captures.

## Packaging and releases

ADR 0012 gives the packaging scripts and their launch check. ADR 0014
gives the contents of a release and the checks of each platform.

`.github/workflows/release.yml` runs the three scripts:

- Each night on `main`. A scheduled run does nothing if a scheduled run
  already packaged the commit.
- On dispatch.
- On a `v*` tag. It then makes a draft GitHub release.
- On a pull request that touches `release.yml`, `tools/package/**`,
  `crates/xtask/**`, `packaging/**`, `assets/icon/**`,
  `crates/rowplay-app/build.rs`, `Cargo.toml` or `Cargo.lock`. Such a pull
  request packages Linux only.

Rules:

- Release artifacts come only from this workflow. Do not upload a locally
  built package to a release.
- Put a release tag only on a commit that passed its `CI` run and its
  `Nightly (macOS, Windows)` run. `ci.yml` does not run on tags.
- For a new version of Qt or qtbridge, package and launch-check all three
  platforms in the same pull request. Dispatch `release.yml` and
  `nightly.yml` on the branch and link the runs in the pull request.
- The visual assertions of the gate run on Linux only, in the nightly. A
  release
  pull request must tell what an agent with computer use examined, and on
  which platform.
- Convert a new icon in `assets/icon/` with the tools of the platform, then
  update its pins (`asset_hashes.rs`, `ASSET_PROVENANCE.md`).
- Build a local AppImage in `ubuntu:24.04`, not on a Fedora 44 host
  (ADR 0018). Use the procedure in the header of `linux.sh`.
