# tools/

Pipeline scripts. Nothing here is linked into the app.

| Script | Purpose |
| --- | --- |
| `vendor-fixtures.py` | Copy rowplay-studio's plain-data fixtures into `tests/fixtures/` and rewrite `manifest.json`. Nothing there is produced by running rowplay's code (ADR 0020). |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Phase 9 packaging (ADR 0012): release build → platform bundle (`macdeployqt` / `linuxdeploy` + Qt plugin / `windeployqt` + Inno Setup) → launch check → `.dmg` / `.AppImage` / installer + zip under `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `package/launch-check.py` | Starts a packaged binary from a clean environment (no `PATH`, `DYLD_*`, `LD_LIBRARY_PATH`, `QT_*`), with `ROWPLAY_EXIT_AFTER_FRAMES=30`, and fails on a non-zero exit, a timeout, or a loader / QML failure signature. Shared by the three package scripts. |
| `package/gen-icons.py` | Derives the committed `assets/icon/rowplay-qt.icns` / `.ico` from the vendored web icon with Pillow (`--check` compares bytes); both outputs are SHA-256-pinned by `asset_hashes.rs`. |
| `capture-diff.py` | Compares two directories of gate captures (the raw `.ppm` files the walk saves next to its PNGs in `ROWPLAY_SMOKE_SCREENSHOT_DIR`) and marks every capture outside the capture noise bound (AGENTS.md, "Working efficiently"); name substrings narrow it to the captures a change reaches. Standard library only. |
| `replay-entry.py` | Times the Replay press to the replay's first presented frame per sport, with the app's shader and pipeline caches cold (empty) and warm, median of N runs (issue #67). Runs the `entry` gate profile with `ROWPLAY_REPLAY_TRACE=1` and `QSG_RENDER_TIMING=1` in the platform the environment names, keeps every log and prints a Markdown table with the first frame's split (GUI thread, sync, render, swap, shader generation, pipeline creation) and any window re-creation. On Linux each run gets its own `XDG_CACHE_HOME`; on Windows and macOS cold runs delete the app's own Qt cache directories. A priming walk that fails stops the tool before the warm runs. Standard library only. |
| `kde/acceptance.py` (+ `kde/`) | The Fedora KDE Plasma native acceptance harness (ADR 0018): host and Qt probe, the native and release gates, the spatial visual-difference contract (`kde/expected-visual-diff.json`), generic Xvfb/Fusion, the Ubuntu 24.04 AppImage comparison, the exact AppImage on Plasma Wayland (KWin identity, AT-SPI), and appearance changes with verified restoration. Local by design; CI runs only its unit tests. Python standard library. See `kde/README.md`. |
| `ci/change-scope.sh` (+ `ci/test-change-scope.sh`) | The CI workflow's docs-only classifier: prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script pins its cases, renames through git included; CI runs it before every classification (AGENTS.md, "Continuous integration"). Bash and git only. |

No script here executes rowplay's TypeScript: rowplay is read as source, never run (ADR 0020). The toolchain is Python, shell, Blender and Rust.

## Pinned-reference guard

The vendoring scripts that read a `reference/` checkout refuse to run unless it is at the commit pinned in `docs/source-map.md`: `vendor-fixtures.py` against `reference/rowplay-studio`; `vendor-replay-assets.py` compares the checkout's texture-pin table against the committed vendored one (its assets predate the current session pin). An explicit different source (a non-default checkout path) is a deliberate override that skips the guard and prints a note.

There are deliberately **two** rowplay pins, not one: the *session* pin in `docs/source-map.md` (`173c6fac`) covers the source surface read while porting, while the *venues/assets* pin (`011e830`, the commit those sources last changed at) is carried by `vendor-replay-assets.py`'s `UPSTREAM_COMMIT` and the venue rows of `ASSET_PROVENANCE.md`. A comment claiming either must equal the session pin is wrong — the split is what keeps vendored bytes stable while the session pin advances.
