# rowplay-qt

Cross-platform (Linux, macOS, Windows) desktop app for Concept2 logbook
analytics and real-time workout replay for RowErg, SkiErg and BikeErg
athletes, and the lead implementation of RowPlay.

**Distribution: Linux, macOS and Windows** (ADR 0014; see
[Packaged builds](#packaged-builds)): a Linux AppImage, a macOS disk image
and a Windows installer and portable zip, each built and launch-checked by
CI. **The Windows builds are tested by CI**: CI builds and tests them.
Beyond CI there was one manual build, install and launch check on
Windows 11 (2026-12-03, #83). It covered the subsystem and launch only; the
UI was not reviewed (#81). The macOS and Windows packages are not code-signed, so macOS
Gatekeeper and Windows SmartScreen warn on first launch.

- **Rust** implements all application logic (`crates/rowplay-core`,
  `crates/rowplay-platform`).
- **Qt Bridges for Rust** (`qtbridge`, public beta) exposes Rust objects to
  **QML / Qt Quick**; **Qt Quick 3D** renders the replay and **Qt Graphs** the
  charts, on **Qt 6.12**. No hand-written C++ in the app (ADR 0027 has the
  one test-only exception).
- The owner's earlier implementations,
  [rowplay](https://github.com/shenghaoc/rowplay) (web) and
  [rowplay-studio](https://github.com/shenghaoc/rowplay-studio) (native
  macOS), are prior art: behaviour may be taken from **reading** their
  source, and their code is never run (ADR 0020, ADR 0024).

Not affiliated with Concept2. Concept2, RowErg, SkiErg and BikeErg are
Concept2 trademarks.

## Why

One native code base for three desktop platforms, with a real 3D replay and
charts, without a second C++ code base. The decisions behind the stack are
recorded as ADRs in [`docs/decisions/`](docs/decisions/README.md).

## Status

Phases 0–8 are done (Phase 8, live mode, is in review); Phase 9 adds the
packaged builds — see [Packaged builds](#packaged-builds). The bullets below
are the phase summaries as each landed.

- **UI design system (ADR 0013):** one visual system of our own on Linux,
  macOS and Windows, built on Qt Quick Controls' Basic style. It uses this
  repository's neutral light and dark ramps with the PM5 metric colours
  (WCAG AA, measured), scales every length and font size from the system
  font, and follows the system accent and contrast preference. Shared
  controls replace the stock ones: toolbar buttons, segmented controls,
  switches, grouped settings rows, and themed menus, dialogs and scroll bars.
  A thin platform layer keeps each OS's shortcuts, the native macOS menu bar
  and the platform's dialog button order. The replay's playback controls
  float over the scene and hide while it plays.

- **Phase 5a — replay assets and scene:** the rowplay V3 rig pack, the web's
  hero athlete (the app draws the modelled athlete of Blender
  Phase 5.4 instead) and Poly Haven environment textures vendored with provenance and a SHA-256
  pin; a Qt-free V3 contract validator with named-slot errors; the
  material-role, venue-palette and anchor tables in `rowplay-viewmodel`;
  `build.rs` converting both packs with Qt's `balsam` into a generated QML
  module in every build (ADR 0008); and the replay scene — procedural-sky
  IBL, the web's per-sport key light casting shadows, a palette-tinted ground
  plane, the current sport's equipment placed at its anchors and the unposed
  athlete — captured per sport by the runtime-error gate. Playback is
  Phase 5b.

- **Phase 4 — QML shell:** the Qt-free `rowplay-viewmodel` crate, the design-token
  theme (light/dark), the application shell, the settings screen (keyring
  token, units, home timezone, language, demo mode, threaded sync), the
  six-language i18n pipeline generated from the web locales, and the screens:
  day-sectioned library sidebar, dashboard (metric tiles, personal bests,
  Qt Graphs trend charts), workout detail (metric strip, splits/intervals,
  targets) and stroke analysis (pace, power, rate and heart-rate charts).

- **Phase 1–2 — `rowplay-core`:** the pure ports of the web app's models,
  formatting, datetime, pace input, privacy redaction, analytics, personal
  bests, performance predictor, workout query, tags and deterministic demo
  library, plus the whole replay core (engine, motion, stroke model, motion
  graph, 2D kinematics, ghost pick, race gap / result, rival parsers and the
  quality budgets), all with parity tests.
- **Phase 3 — `rowplay-platform`:** the Concept2 raw-payload mapper, the
  blocking `ureq` HTTPS client (HTTPS-only, same-origin redirects only, strict
  timeouts, 25 MiB body cap), the OS-keychain token store, the `rusqlite`
  workout cache, the JSON preferences store and the synchronous cancellable
  sync coordinator.

- **Phase 4a — shell foundation:** `rowplay-viewmodel` (Qt-free UI logic),
  `Theme.qml` (Studio's design tokens, light/dark via the system colour
  scheme), the Fusion-styled application shell, the settings screen (keyring
  token, units, home timezone, language, demo mode, threaded sync) and the
  six-language i18n pipeline generated from the web locales.

See [`docs/roadmap.md`](docs/roadmap.md) for every phase.

Standard controls are each platform's own: the macOS style, FluentWinUI3 on
Windows and Fusion on Linux. The content (charts, metric colours, tiles, the
replay) is the same everywhere
([ADR 0015](docs/decisions/0015-native-qt-styles.md),
[design system](docs/design-system.md)), and follows the system's light or
dark scheme. No screenshots are committed: every CI run uploads the gate
walk's capture of each screen — the `screenshots` artifact, with the
replay's phase shots as `screenshots-phase` — so the current UI is in the
latest [CI run's artifacts](https://github.com/shenghaoc/rowplay-qt/actions/workflows/ci.yml?query=branch%3Amain).

## Requirements

- Rust ≥ 1.100.1 (stable toolchain with `rustfmt` and `clippy`).
- Linux only, for the keyring Secret Service backend, the `libdbus-1` headers
  at build time: `libdbus-1-dev` and `pkg-config` on Debian/Ubuntu, `dbus-devel`
  and `pkgconf` on RHEL/Fedora. macOS (Keychain) and Windows (Credential
  Manager) use system frameworks and need nothing extra.
- For the app: Qt 6.12 with the Quick 3D, Shader Tools, Quick Timeline and
  Graphs modules, a C++ toolchain, and `qmake` on `PATH` (or `QMAKE` set).
  `build.rs` also needs Qt's `balsam` tool (part of the Quick 3D module) to
  convert the replay packs; it is found through `qmake` like `rcc`, and
  `ROWPLAY_BALSAM` overrides the executable. Qt-free crates build without any
  of that.

## Build and run

```bash
cargo test                          # core + platform + fixtures, no Qt needed
cargo build -p rowplay-app          # needs Qt
cargo run -p rowplay-app            # Phase 0 smoke window
```

No test in the default run touches the network or a real credential store: the
HTTP rules are exercised against a local `TcpListener` server and every service
has an in-memory mock. The round trip against the real OS keychain is opt-in,
because CI has no Secret Service and macOS prompts:

```bash
ROWPLAY_KEYRING_TESTS=1 cargo test -p rowplay-platform
```

Headless screenshot test on Linux (Xvfb + Mesa):

```bash
QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
  ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app
```

On macOS no Xvfb is needed — the app renders through the normal window server
and writes the same artifacts:

```bash
ROWPLAY_QT_SMOKE=1 ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts \
  cargo test -p rowplay-app
```

## Installing Qt locally

CI installs Qt with `jurplel/install-qt-action` (in `ci.yml` only on a cache miss); for a local build `aqtinstall` fetches the
same archives. Install the modules the app imports and leave the **default
archives** alone: on Linux the defaults are what bring `qtwayland`, so the app
runs natively under Wayland (a restricted `--archives` list would drop it), and
on every platform they bring `qttranslations`, whose `qtbase_<lang>.qm` the
build embeds so Qt's own strings follow the UI language (#80; the build stops
when they are missing).

```bash
python3 -m venv ~/.venvs/aqtinstall
~/.venvs/aqtinstall/bin/pip install "aqtinstall==3.3.*"
# Where python3-pip/venv are not installed (minimal RHEL 10), any pip works:
# `pipx install aqtinstall` or `uv tool install aqtinstall`.

# Linux — the desktop architecture is linux_gcc_64
~/.venvs/aqtinstall/bin/aqt install-qt linux desktop 6.12.1 linux_gcc_64 \
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir ~/Qt

# macOS
~/.venvs/aqtinstall/bin/aqt install-qt mac desktop 6.12.1 clang_64 \
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir ~/Qt
```

On Windows, released aqt 3.3.x cannot parse the Windows repository layout
of Qt 6.11 and later (miurahr/aqtinstall#1007); install aqt from the commit CI pins
(`nightly.yml`), and the MSVC build. It needs:
- Visual Studio 2022 (or its Build Tools) with the C++ desktop workload;
- the Rust MSVC toolchain;
- Git on `PATH`, because pip clones the `git+https` aqt pin with it.

```powershell
python -m venv $HOME\.venvs\aqtinstall
& $HOME\.venvs\aqtinstall\Scripts\pip install "git+https://github.com/miurahr/aqtinstall@8c3695d4a4e1ceabf6a74dc6c79681656dc6b74b"
& $HOME\.venvs\aqtinstall\Scripts\aqt install-qt windows desktop 6.12.1 win64_msvc2022_64 `
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir $HOME\Qt
```

`qmake` must be on `PATH` (or `QMAKE` set) for `build.rs` to find `rcc`:

```bash
export PATH="$HOME/Qt/6.12.1/macos/bin:$PATH"        # .../gcc_64/bin on Linux
export QMAKE="$HOME/Qt/6.12.1/macos/bin/qmake"
cargo build -p rowplay-app
```

On macOS nothing else is needed: `build.rs` links the binary with an
`LC_RPATH` for the Qt install (and one for `@executable_path/../Frameworks`,
which the `.app` bundle uses), so `cargo run` and `cargo test` find the
frameworks without any `DYLD_*` variable (note 10 in
[`docs/qt-bridges-notes.md`](docs/qt-bridges-notes.md) has the history). The
committed `.envrc` exports the paths above for both the Linux and the macOS
install locations.

On Windows, put `%USERPROFILE%\Qt\6.12.1\msvc2022_64\bin` on `PATH`. It
carries `qmake` for the build and the Qt DLLs that `cargo run` and
`cargo test` load, since Windows has no rpath. The `.envrc` covers Linux and
macOS only.

A build without debug assertions is a GUI-subsystem program (#83). That
covers `cargo build --release` and the packages. It opens no console window,
and started from a terminal it prints nothing.

Debug builds stay console programs and print as usual. So does a release
build with `--config profile.release.debug-assertions=true`, as CI's
release gate (`ci.yml`) builds it. That is
fine but not required: redirected output reaches the gate from either
subsystem, as the launch check shows. Keeping the gate builds as console
programs mainly keeps them behaving like the debug walk.

To read a GUI-subsystem build's log, redirect its stderr. Set
`QT_FORCE_STDERR_LOGGING=1` to get Qt's own messages as well. From `cmd`:
`cmd /c "set QT_FORCE_STDERR_LOGGING=1&& target\release\rowplay-app.exe 2> rowplay.log"`.

From PowerShell, use `Start-Process`, because `& exe 2>&1` neither waits
for a GUI program nor captures its output:

```powershell
$env:QT_FORCE_STDERR_LOGGING=1; $p = Start-Process -Wait -NoNewWindow -PassThru -FilePath .\rowplay-qt.exe -RedirectStandardError rowplay.log; $p.ExitCode
```

It returns when the app exits, and `$p.ExitCode` is the app's exit status.

On a Wayland desktop the app runs natively (`QT_QPA_PLATFORM` unset — Qt picks
`libqwayland`) and the headless tests need no Xvfb:
`QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1
ROWPLAY_QT_SMOKE=1 cargo test -p rowplay-app` passes on RHEL 10.2 with Qt
6.11.2 (verified; Xvfb is not even installed there).

Demo mode is first-class: everything is explorable with deterministic seeded
data and no Concept2 token.

## Packaged builds

Phase 9 ships installers built by
[`.github/workflows/release.yml`](.github/workflows/release.yml) from a `v*`
tag (as a draft release the author publishes) and, as plain workflow
artifacts, from every pull request that touches a packaging input. Each
package is started on its own runner from a clean environment and must
render 30 frames and exit cleanly before it is kept (ADR 0012).

All three platforms are distributed (ADR 0014). What stands behind each:

- **Linux:** CI and hand-driven checks.
- **macOS:** CI and a check on a real Mac.
- **Windows:** CI, plus one manual check.
  - **CI** builds and tests it. For the tagged commit, the app's build, its
    tests (the runtime-error gate walk among them) and the launch check all
    pass; the other crates' tests run on Linux.
  - **One manual build, install and launch check on Windows 11
    (2026-12-03, #83)** covered the subsystem and launch only. The app
    started from Explorer and the Start menu with no console window.
  - The UI was not reviewed, so problems that only a person would notice
    can ship (#81).

**Release assets.** Until the release workflow is changed to attach the
macOS and Windows packages (pending the author's approval), a draft release
still attaches only the AppImage and `SHA256SUMS`. Until then, the `.dmg`,
installer and `.zip`, each with its `.sha256`, are workflow artifacts of the
tag's run of the **Release** workflow. Downloading them needs a GitHub
sign-in, and they expire after 90 days.

macOS x86_64 and Linux aarch64 are not packaged (qtbridge's support
statement, note #8). Flatpak stays deferred (ADR 0012).

**Unsigned builds.** Neither the macOS nor the Windows package is
code-signed or notarised yet; that is an open decision (ADR 0014).

- **macOS:** the app is ad-hoc signed, and Gatekeeper refuses to open it the
  first time. On macOS 15 and later, try to open it once, then choose
  **Open Anyway** in System Settings → Privacy & Security. Control-click →
  **Open** no longer bypasses Gatekeeper there, though it still does on
  macOS 13 and 14. Alternatively, clear the download quarantine from
  Terminal: `xattr -dr com.apple.quarantine /Applications/rowplay-qt.app`.
- **Windows:** SmartScreen shows "Windows protected your PC". Choose
  **More info** → **Run anyway**.

Only open packages that come from this repository: from its releases or,
for macOS and Windows until the workflow change, from the tagged Release
run's artifacts. Check each package's SHA-256 against its `.sha256` file.

| Platform | Artifact | Install |
| --- | --- | --- |
| Linux (x86_64, X11 or Wayland) | `rowplay-qt-<version>-linux-x86_64.AppImage` | First time: `chmod +x rowplay-qt-….AppImage`, then run it (`./rowplay-qt-….AppImage`). Without FUSE 2: `APPIMAGE_EXTRACT_AND_RUN=1 ./rowplay-qt-….AppImage`. It bundles its own Qt (6.11.2 in the 0.1.0 artifact), so no Qt install is needed. |
| macOS 13+ (Apple silicon) | `rowplay-qt-<version>-macos-arm64.dmg` | Open the image and copy **rowplay-qt** into Applications. It is ad-hoc signed and not notarised, so Gatekeeper blocks the first launch; see **Unsigned builds** above. |
| Windows 10/11 (x64) | `rowplay-qt-<version>-windows-x86_64-setup.exe` (or the portable `.zip`); **tested by CI**, plus one manual build, install and launch check (2026-12-03; UI not reviewed, #81) | Run the installer: it installs for you alone, into `%LOCALAPPDATA%\Programs\rowplay-qt`, and never asks for administrator rights. Or unzip the portable `.zip` anywhere and run `rowplay-qt.exe`; it holds the same files. Both carry their own copy of the Microsoft VC++ runtime DLLs, so nothing else needs installing. Windows Update does not update that copy: each rowplay-qt release refreshes it, so install new releases to get runtime fixes. Settings, cache and logs stay in your user profile, and uninstalling leaves them. If you installed an earlier build for all users (into Program Files), uninstall that in **Settings → Apps → Installed apps** first: this installer does not look for it and would add a second copy. Both are unsigned, so SmartScreen warns; see **Unsigned builds** above. |

Every artifact has a `.sha256` sidecar and each release a `SHA256SUMS`.

To build a package locally (same prerequisites as the app build, plus
Inno Setup 6 on Windows; the Linux script fetches pinned, SHA-256-verified
`linuxdeploy` tools into `tools/package/.cache/`):

```bash
tools/package/macos.sh      # dist/rowplay-qt.app + .dmg
tools/package/linux.sh      # dist/*.AppImage (needs xvfb-run when headless)
pwsh tools/package/windows.ps1   # dist/*-setup.exe + .zip
```

`ROWPLAY_EXIT_AFTER_FRAMES=N` makes any build of the app quit after N
rendered frames; it is what the launch check uses and is safe to leave set
nowhere else.

### Log file

Every build writes its log to `rowplay-qt.log` in the platform's log
folder. **About → Open log folder** opens it; the dialog also shows the
path, which you can select and copy. On Windows and Linux, About is the last
item of the application menu.

| Platform | Log folder |
| --- | --- |
| macOS | `~/Library/Logs/rowplay-qt/` |
| Windows | `%LOCALAPPDATA%\rowplay-qt\logs\` |
| Linux | `$XDG_STATE_HOME/rowplay-qt/` (default `~/.local/state/rowplay-qt/`) |

- `ROWPLAY_DATA_DIR=<dir>` moves the log to `<dir>/logs/`, as it moves the
  cache and the preferences under `<dir>`.
- The file rolls over at 1 MiB, to `rowplay-qt.1.log` through
  `rowplay-qt.4.log`: five files at most, the oldest dropped. When the
  current file cannot be renamed (on Windows, another program holding it
  open), it is emptied in place instead, so the cap still holds.
- Each line is `<UTC time> [LEVEL] [category] message`. Lines go through the
  same redaction as before (no tokens, authorisation headers, e-mail
  addresses or workout ids), and the home directory is written as `~`.
  On Unix the folder is owner-only (0700) and the files 0600.
- Debug builds also print every line to the terminal. Release builds print
  them only when stderr is a terminal, so a release started from a desktop
  launcher writes the file alone.
- Qt's and QML's own messages are not in the file yet: they need a Qt
  message handler, which the bridge does not offer
  ([bridge notes, entry 25](docs/qt-bridges-notes.md)). They still go to
  stderr.

## Layout

```
crates/rowplay-core/       pure domain logic; no Qt, no I/O beyond parsing byte slices
crates/rowplay-platform/   services behind traits with mocks: token store, cache, Concept2 client, preferences, sync, paths
crates/rowplay-viewmodel/  Qt-free UI logic: navigation state, locale date display, settings options, screen view models
crates/rowplay-app/        the app (a library and its binary): qtbridge backend objects, QML shell, Qt Quick 3D (build.rs runs rcc + lrelease)
crates/rowplay-fixtures/   dev-only loader for tests/fixtures
crates/rowplay-quicktest/  dev-only: Qt Quick Test (quick_test_main) for the QML component tests
crates/xtask/              dev tasks (cargo xtask): launch-check, the Blender pipeline runner, hero-fit
qml/                       QML modules (RowPlay/qmldir, Main.qml, Theme/Tr singletons, screens) + rowplay.qrc
assets/                    vendored .glb / textures / icon with provenance (ASSET_PROVENANCE.md)
packaging/                 macOS Info.plist, Linux .desktop + AppStream, Windows Inno Setup script
i18n/                      ID-based Qt .ts catalogues, maintained directly
tools/                     packaging and CI scripts + the Blender asset pipeline; tools/package/ builds the installers
tests/fixtures/            plain-data test fixtures + manifest.json (SHA-256) + PROVENANCE.md
docs/                      architecture, CI and releases, roadmap, design system, Qt Bridges notes, source map, ADRs
reference/                 optional, git-ignored checkouts of rowplay and rowplay-studio to read (never committed)
```

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and submit
changes.

## Licence

The application is GPL-3.0-or-later (Qt Quick 3D and Qt Graphs are GPLv3-only
in the open-source Qt edition). That covers its Rust, QML, build scripts and
tools, including the Blender tooling.

Common RowPlay-family assets authored here, everything under
`assets/replay/authored/`, are MIT (ADR 0002). The owner holds their copyright
and their provenance is clean, so rowplay and rowplay-studio can reuse them;
their inputs from elsewhere are recorded in `ASSET_PROVENANCE.md`. Vendored
assets and fixtures keep their original MIT / CC0 terms. See `LICENSES/`,
`ASSET_PROVENANCE.md` and `tests/fixtures/PROVENANCE.md`.
