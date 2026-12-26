# rowplay-qt

rowplay-qt is a desktop application for Linux, macOS and Windows. It gives
Concept2 logbook analytics and a real-time 3D replay of a workout for
RowErg, SkiErg and BikeErg athletes. It is the lead implementation of
RowPlay.

- Rust contains all the application logic.
- Qt Bridges for Rust (`qtbridge`, public beta) shows the Rust objects to
  QML and Qt Quick.
- Qt Quick 3D renders the replay and Qt Graphs renders the charts, on
  Qt 6.12.
- Where Qt has a feature but no Rust interface to it, a small C++ header in
  `rowplay-qtcore` gives it to Rust (ADR 0001).

The reasons for these decisions are in the ADRs in
[docs/decisions/](docs/decisions/README.md). The open work is in
[docs/roadmap.md](docs/roadmap.md).

[rowplay](https://github.com/shenghaoc/rowplay) (web) and
[rowplay-studio](https://github.com/shenghaoc/rowplay-studio) (macOS) are
earlier implementations by the same owner. You can read their source to
find a behaviour. Do not run their code (ADR 0020, ADR 0024).

rowplay-qt is not affiliated with Concept2. Concept2, RowErg, SkiErg and
BikeErg are trademarks of Concept2.

## User interface

The standard controls use the Qt style of each platform: the macOS style,
FluentWinUI3 on Windows and Fusion on Linux (ADR 0015). The content is the
same on all platforms and follows the light or dark scheme of the system.
The rules are in [docs/design-system.md](docs/design-system.md).

The repository contains no screenshots. Each CI run uploads the captures of
all screens as the `screenshots` and `screenshots-phase` artifacts. Find
them in the latest
[CI run](https://github.com/shenghaoc/rowplay-qt/actions/workflows/ci.yml?query=branch%3Amain).

Demo mode shows the full application with seeded demo data. A Concept2
token is not necessary.

## Requirements

- The Rust toolchain that `rust-toolchain.toml` pins. rustup installs it
  with `rustfmt` and `clippy`.
- Qt 6.12 with the Quick 3D, Shader Tools, Quick Timeline and Graphs
  modules, a C++ toolchain, and `qmake` on `PATH` (or `QMAKE` set).
- [just](https://just.systems), optional: the `justfile` gives the commands
  for development. On Windows, just also needs PowerShell 7.3 or later.

`build.rs` finds the Qt tools through `qmake`.

## Build and run

```bash
cargo build                         # all crates
cargo test                          # all tests but the opt-in ones
cargo run -p rowplay-app            # the app
```

[CONTRIBUTING.md](CONTRIBUTING.md) gives the other test commands, the gate
walk and the pull-request rules.

## Installing Qt locally

Use `aqtinstall` to install Qt. Install the modules below and do not limit
the archives with `--archives`. The default archives supply two necessary
parts:

- `qtwayland`, which lets the application run on Wayland on Linux.
- `qttranslations`, which contains the `qtbase_<lang>.qm` files that the
  build embeds. The build stops if they are missing.

```bash
python3 -m venv ~/.venvs/aqtinstall
. ~/.venvs/aqtinstall/bin/activate
pip install "aqtinstall==3.3.*"
# Without python3-pip or venv, use `pipx install aqtinstall` or
# `uv tool install aqtinstall`.

# Linux
aqt install-qt linux desktop 6.12.1 linux_gcc_64 \
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir ~/Qt

# macOS
aqt install-qt mac desktop 6.12.1 clang_64 \
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir ~/Qt
```

On Windows, aqt 3.3.x cannot parse the repository layout of Qt 6.11 and
later (miurahr/aqtinstall#1007). Install aqt from the commit that
`nightly.yml` pins. The Windows build must have:

- Visual Studio 2022 (or its Build Tools) with the C++ desktop workload.
- The Rust MSVC toolchain.
- Git on `PATH`, because pip clones the aqt commit.

```powershell
python -m venv $HOME\.venvs\aqtinstall
& $HOME\.venvs\aqtinstall\Scripts\pip install "git+https://github.com/miurahr/aqtinstall@8c3695d4a4e1ceabf6a74dc6c79681656dc6b74b"
& $HOME\.venvs\aqtinstall\Scripts\aqt install-qt windows desktop 6.12.1 win64_msvc2022_64 `
  -m qtquick3d qtshadertools qtquicktimeline qtgraphs --outputdir $HOME\Qt
```

Put `qmake` on `PATH`, or set `QMAKE`:

```bash
export PATH="$HOME/Qt/6.12.1/macos/bin:$PATH"        # .../gcc_64/bin on Linux
export QMAKE="$HOME/Qt/6.12.1/macos/bin/qmake"
cargo build -p rowplay-app
```

The file `.envrc` exports these paths for the Linux and macOS install
locations. If `qmake` is not on `PATH`, source `.envrc` (or run
`direnv allow`) before a `rowplay-app` command.

- macOS: `build.rs` gives the binary an `LC_RPATH` for the Qt installation.
  Thus `cargo run` and `cargo test` find the frameworks, and a `DYLD_*`
  variable is not necessary.
- Windows: put `%USERPROFILE%\Qt\6.12.1\msvc2022_64\bin` on `PATH`. This
  directory contains `qmake` and the Qt DLLs that `cargo run` and
  `cargo test` load. Windows has no rpath.
- Linux on Wayland: do not set `QT_QPA_PLATFORM`. Qt then selects the
  Wayland platform plugin.

### Output of a Windows build

A Windows build without debug assertions is a GUI-subsystem program. This
includes `cargo build --release` and the packages. Such a build opens no
console window and prints nothing in a terminal.

A debug build is a console program. A release build with
`--config profile.release.debug-assertions=true` is also a console program.

To read the log of a GUI-subsystem build, redirect its stderr. Set
`QT_FORCE_STDERR_LOGGING=1` to get the Qt messages also. From `cmd`:

```bat
cmd /c "set QT_FORCE_STDERR_LOGGING=1&& target\release\rowplay-app.exe 2> rowplay.log"
```

From PowerShell, use `Start-Process`. `& exe 2>&1` does not wait for a GUI
program and does not capture its output.

```powershell
$env:QT_FORCE_STDERR_LOGGING=1; $p = Start-Process -Wait -NoNewWindow -PassThru -FilePath .\rowplay-qt.exe -RedirectStandardError rowplay.log; $p.ExitCode
```

The command returns when the application stops. `$p.ExitCode` is the exit
status of the application.

## Packaged builds

[`.github/workflows/release.yml`](.github/workflows/release.yml) builds the
packages for all three platforms. ADR 0012 gives the packages and their
launch check. ADR 0014 gives the contents of a release and the checks of
each platform.

| Platform | Package | Installation |
| --- | --- | --- |
| Linux (x86_64, X11 or Wayland) | `rowplay-qt-<version>-linux-x86_64.AppImage` | Run `chmod +x` on the file, then run the file. Without FUSE 2, set `APPIMAGE_EXTRACT_AND_RUN=1`. The package contains its own Qt. |
| macOS 13 and later (Apple silicon) | `rowplay-qt-<version>-macos-arm64.dmg` | Open the image and copy **rowplay-qt** into Applications. |
| Windows 10 and 11 (x64) | `rowplay-qt-<version>-windows-x86_64-setup.exe`, or the portable `.zip` | Run the installer, or extract the `.zip` and run `rowplay-qt.exe`. |

A release contains only the AppImage. The macOS and Windows packages are
artifacts of the **Release** workflow run of the tag (ADR 0014).

Use only packages from this repository. Compare the SHA-256 of each package
with its `.sha256` file.

### Windows packages

- The installer installs for the current user only, into
  `%LOCALAPPDATA%\Programs\rowplay-qt`. It does not ask for administrator
  rights.
- The installer and the `.zip` contain the same files, with a copy of the
  Microsoft VC++ runtime DLLs. Windows Update does not update this copy.
  Install each new release to get the runtime corrections.
- The settings, the cache and the logs are in the user profile. The
  uninstaller does not delete them.

### Unsigned packages

The macOS and Windows packages have no code signature and no notarisation.
This decision is open (ADR 0014).

- macOS: the application has an ad-hoc signature, and Gatekeeper blocks the
  first start. On macOS 15 and later, try to open the application one time.
  Then select **Open Anyway** in System Settings → Privacy & Security. On
  macOS 13 and 14, Control-click the application and select **Open**. As an
  alternative, run
  `xattr -dr com.apple.quarantine /Applications/rowplay-qt.app`.
- Windows: SmartScreen shows "Windows protected your PC". Select
  **More info**, then **Run anyway**.

### Local package build

The prerequisites are those of the application build. Windows must also
have Inno Setup 6. The Linux script downloads pinned `linuxdeploy` tools
into `tools/package/.cache/` and examines their SHA-256.

```bash
tools/package/macos.sh      # dist/rowplay-qt.app + .dmg
tools/package/linux.sh      # dist/*.AppImage (needs xvfb-run when headless)
pwsh tools/package/windows.ps1   # dist/*-setup.exe + .zip
```

## Log file

Each build writes its log to `rowplay-qt.log` in the log folder of the
platform. **About → Open log folder** opens the folder. The About dialog
also shows the path. On Windows and Linux, About is the last item of the
application menu.

| Platform | Log folder |
| --- | --- |
| macOS | `~/Library/Logs/rowplay-qt/` |
| Windows | `%LOCALAPPDATA%\rowplay-qt\State\` |
| Linux | `$XDG_STATE_HOME/rowplay-qt/` (default `~/.local/state/rowplay-qt/`) |

- `ROWPLAY_DATA_DIR=<dir>` moves the log to `<dir>/logs/`. It also moves
  the cache and the preferences into `<dir>`.
- At 1 MiB, the file rolls over to `rowplay-qt.log.1` through
  `rowplay-qt.log.4`. The maximum is five files. If the rename fails, the
  application continues with the current file.
- Each line has the form `<UTC time> [LEVEL] [target] message`. The target
  is the Rust module. It is `qt` for a message of Qt or QML, and `panic` for
  a panic. The message of Qt or QML starts with its category.
- The log contains no user data
  ([privacy invariants](docs/architecture.md#privacy-and-security-invariants)).
- On Unix, the application sets the mode of the folder to 0700 at each start,
  thus no other user can open the files.
- A debug build also prints each line to the terminal. A release build
  prints the lines only if stderr is a terminal.

## Layout

```
crates/rowplay-geometry/   the 3D replay in numbers: motion, pose, equipment, courses, asset contracts
crates/rowplay-core/       domain logic: no I/O
crates/rowplay-platform/   services with mocks: token store, cache, Concept2 client, preferences, sync, paths
crates/rowplay-viewmodel/  UI logic: navigation, date display, settings options, screen view models
crates/rowplay-app/        the app (a library and its binary): qtbridge backend objects, QML shell, Qt Quick 3D
crates/rowplay-fixtures/   loader for tests/fixtures (development only)
crates/rowplay-qtcore/     QtCore classes that the Rust bindings of Qt do not have (QLocale, QSettings, QStandardPaths, the message handler)
crates/rowplay-quicktest/  Qt Quick Test and the qmltypes reader, for the tests of the app (development only)
crates/rowplay-cc0/        the CC0 downloads and the material maps from them (development only)
qml/                       QML modules and rowplay.qrc
assets/                    vendored .glb files, textures and icons (ASSET_PROVENANCE.md)
packaging/                 macOS Info.plist, Linux .desktop and AppStream, Windows Inno Setup script
i18n/                      Qt .ts catalogues
justfile                   the commands for development (`just` lists them)
tools/                     packaging scripts, CI scripts and the Blender asset pipeline
tests/fixtures/            test fixtures, manifest.json (SHA-256) and PROVENANCE.md
docs/                      architecture, CI and releases, roadmap, design system, Qt Bridges notes, source map, ADRs
reference/                 optional checkouts of rowplay and rowplay-studio (git-ignored)
```

## Licence

The application is GPL-3.0-or-later. The authored assets are MIT, and
vendored assets and fixtures keep their MIT or CC0 terms. ADR 0002 gives
the reasons. See `LICENSES/`, `ASSET_PROVENANCE.md` and
`tests/fixtures/PROVENANCE.md`.
