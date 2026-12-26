# ADR 0012 — Packaging: macdeployqt bundle + DMG, windeployqt + Inno Setup, linuxdeploy AppImage; ad-hoc signing by default; Flatpak deferred

Status: accepted

## Context

The binary contains the QML, the translations, the replay packs and the
venue textures as `.rcc` bundles from `build.rs`. Thus a package must add
only the Qt frameworks, plugins and QML modules, an icon and the platform
manifests. These constraints apply:

- No C++ and no new Rust dependencies (ADR 0001, ADR 0007). Packaging is
  tooling, not code.
- CI builds with the Qt 6.12.1 archives of aqt on the three operating
  systems. A package built with a different Qt has no tests.
- A release build contains no test hooks (`backend::test_env` is compiled
  out). Thus the runtime gate cannot operate the packaged binary.
- The signing identities are the property of the author, not of the
  repository. The pipeline must work without them.

## Decision

Each platform has one script in `tools/package/`. One workflow
(`.github/workflows/release.yml`) runs them, and one launch check examines
each package.

| Platform | Procedure | Artifact |
| --- | --- | --- |
| macOS (arm64) | Assemble `rowplay-qt.app`, run `macdeployqt -qmldir=qml`, scan with `otool`, do the launch check, make the disk image with `hdiutil`. | `rowplay-qt-<v>-macos-arm64.dmg` |
| Windows (x64) | Stage `rowplay-qt.exe`, run `windeployqt --qmldir qml --no-compiler-runtime`, add the VC++ runtime DLLs, do the launch check, run Inno Setup 6 (`packaging/windows/rowplay-qt.iss`) and `Compress-Archive`. | `…-windows-x86_64-setup.exe`, `…-windows-x86_64.zip` |
| Linux (x86_64) | Make the AppDir, run `linuxdeploy --plugin qt --output appimage` with `QML_SOURCES_PATHS=qml` and the Wayland platform plugins, do the launch check with Xvfb. | `…-linux-x86_64.AppImage` |

### Deployment tools

- `macdeployqt`, `windeployqt` and `linuxdeploy` with
  `linuxdeploy-plugin-qt` find the dependencies. They read the same Qt that
  built the binary, thus the package is the tested configuration.
- `linux.sh` downloads `linuxdeploy` and its plugin at fixed release tags
  and makes sure that their SHA-256 values are correct before it runs them.
- The QML is in the binary. Thus each tool gets `qml/` as its import source.
  The generated `RowPlay.ReplayAssets` module imports only `QtQuick3D`,
  which `qml/` also imports.
- `macos.sh` removes the QtSql driver plugins. They link libraries that
  users do not have, and the application does not use QtSql.

### Launch check

- Each script runs the `launch_check` example of `rowplay-platform` on its
  package on the runner that built it. It runs it through Cargo, thus a
  package build does not need just.
- The check starts the deployed binary with `ROWPLAY_EXIT_AFTER_FRAMES=30`
  and a temporary `ROWPLAY_DATA_DIR`. Its environment has only the system
  directories in `PATH` and no `DYLD_*`, `LD_LIBRARY_PATH` or `QML*`
  variables. It has two `QT_*` variables: `QT_FORCE_STDERR_LOGGING=1`, and
  `QT_QPA_PLATFORM` if the script gives `--platform` (`xcb` for the Linux
  package).
- The binary must exit with 0, and stderr must not contain a failure
  signature of `launch_check.rs`: a loader error or a QML load error. Other
  QML warnings do not stop the check. A QML load failure does not exit,
  thus the timeout finds it.
- All builds read `ROWPLAY_EXIT_AFTER_FRAMES` with `env::var`. It cannot
  change or show data, and the release bundle must have a probe.

### macOS search paths

- On Apple targets, `build.rs` adds the rpaths `<QT_INSTALL_LIBS>` and
  `@executable_path/../Frameworks`. Thus a tree build finds Qt without
  `DYLD_FALLBACK_FRAMEWORK_PATH`, and the bundle has its search path.
- `macdeployqt` removes the absolute rpath. `macos.sh` scans each Mach-O
  file in the bundle for the Qt installation path, and fails if it finds
  one.

### Signing

- macOS: `macdeployqt` applies an ad-hoc signature. If
  `ROWPLAY_MAC_SIGN_IDENTITY` is set, `macos.sh` signs with that Developer
  ID, the hardened runtime and a secure timestamp.
- Windows: the packages are not signed, and SmartScreen shows a warning.
- The README tells the user how to open each package. The pipeline uses no
  secret.

### Releases

- A `v*` tag runs the three package jobs and makes a draft release with a
  `SHA256SUMS` file. The author publishes it. ADR 0014 gives the artifacts
  of a release.
- [docs/ci-and-releases.md](../ci-and-releases.md) gives the triggers of
  the package jobs.

### Names, icon and version

- The bundle id, desktop id and AppStream id are
  `io.github.shenghaoc.rowplay`, a domain that the author controls. The
  display name is `rowplay` and the executable is `rowplay-qt`.
- The application name of Qt is `rowplay-qt`, and the organization domain is
  the domain of the ids, `shenghaoc.github.io`. `QStandardPaths` and
  `QSettings` make the names of the directories and of the settings store
  from them (ADR 0007).
- The icon sources in `assets/icon/` come from rowplay (MIT). The `.icns`
  and `.ico` files derive from them. `asset_hashes.rs` gives the SHA-256 of
  the four files. The build downloads nothing.
- The version comes from `Cargo.toml` (`cargo metadata`). It goes into
  `Info.plist`, the Inno Setup script, the AppStream release entry and each
  file name.

### Windows VC++ runtime

- The installer and the zip come from one staging tree and contain the same
  files.
- The tree contains the VC++ runtime DLLs that the binaries import.
  `dumpbin /dependents` finds them, and the script copies them from the
  Visual Studio redist folder.
- No package installs files for the full machine. Thus the per-user
  installer does not ask for administrator rights.
- Windows Update does not service these DLLs. A security fix of the runtime
  gets to users only through a new release, built with a newer Visual
  Studio. The README says so.

## Alternatives

- Flatpak: deferred. A Flatpak builds with the Qt of the KDE runtime, not
  with the tested Qt. Publication also includes a Flathub review. The
  AppDir layout is correct for a later Flatpak.
- cargo-bundle, cargo-packager, tauri-bundler: they do not find the Qt
  plugins and QML modules, thus the Qt tools stay necessary.
- Static Qt: aqt does not supply a static Qt build, and `qtbridge` has no
  build with one.
- NSIS or WiX: Inno Setup is on the `windows-2025` runner image and its
  script is a text file that a person can read. WiX is heavier for one
  directory tree.
- A redistributable installer (`vc_redist.x64.exe`) in the Windows
  installer: it installs only for the full machine. Thus each installation
  must have administrator rights. The installer and the zip then also
  contain different files.
- A smaller macOS bundle: `macdeployqt` copies the full `QtQuick` QML tree.
  The scripts do not remove unused modules, because each removed module
  must have a launch check.

## Consequences

- `packaging/**`, `tools/package/**` and `assets/icon/**` are runtime inputs
  that a reviewer must examine.
- The launch check shows that the package starts, loads, renders frames and
  exits. It does not examine pixels.
- The packages are for the architectures that `qtbridge` lists: macOS arm64,
  Windows x64 and Linux x86_64.
- The `.metainfo.xml` file is CC0-1.0, because the AppStream specification
  permits only permissive metadata licences. All other packaging files are
  GPL-3.0-or-later.
