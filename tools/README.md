# tools/

Pipeline scripts. Nothing here is linked into the app.

| Script | Purpose |
| --- | --- |
| `vendor-fixtures.py` | Copy rowplay-studio's golden parity fixtures into `tests/fixtures/` and rewrite `manifest.json` (locally generated fixtures are re-hashed in place; see its `LOCAL_FIXTURES`). |
| `gen-rig-phase-parity.mjs` (+ `gen-rig-phase-resolve.mjs`) | Regenerate `tests/fixtures/replay-rig-phase-parity.json`: evaluates the web avatar factories in `reference/rowplay` at the pinned commit under Node (`pnpm install` there first; Node ≥ 23.6 with `--experimental-transform-types`). Parity audit stage 2, `docs/parity-coverage.md`. |
| `gen-row-phase-parity.mjs` | Regenerate `tests/fixtures/replay-row-phase-parity.json`: pins the rower authored stroke-phase calibration from the web at its pinned commit (Node ≥ 23.6; needs the web checkout's `node_modules` for three.js). |
| `gen-stroke-model-parity.mjs` | Regenerate `tests/fixtures/replay-stroke-model-parity.json`: imports the web's real `strokeModel.ts` at the pinned commit and records `buildStrokeTimeline` / `strokePoseAt` / `fallbackStrokePose` outputs over nine timelines and a boundary-inclusive query sweep (Node ≥ 23.6; no node_modules needed). Parity audit ranking 5. |
| `gen-v4-hand-parity.mjs` | Regenerate `tests/fixtures/replay-v4-hand-parity.json`: installs the web's real `ReplayV4MotionController` on the real SkiErg avatar with the production wiring and drives it through the dense guard's own sweep (2000 steps, 30 spm, `meters = step·3`), recording the rendered hand's per-step position / orientation / elbow / contact-point deltas and the grip residual — the oracle the guard compares against instead of a continuity budget (issue #40; Node ≥ 23.6 with `--experimental-transform-types`). |
| `gen-web-reference-rig.py` | Regenerate the web reference rig, `tests/fixtures/web-reference-rig.glb` and `web-reference-rig.contract.json`: the web's hero athlete without its mesh (nodes, skin joints and inverse binds, the three cycle clips; meshes, materials, vertex data and skin weights dropped) plus the web contract verbatim. It reads `static/replay-assets/rowplay-athlete-v4.glb` and its contract from `reference/rowplay` (or a checkout given as the argument) and refuses to write unless both match their pinned SHA-256. The pose solver's web-parity tests in `rowplay-viewmodel` load the result; it is test-only and never built, packaged or drawn. Refresh `tests/fixtures/manifest.json` with `vendor-fixtures.py` afterwards. |
| `vendor-replay-assets.py` | Vendor the web's V3 rig pack (`rowplay-rigs-v3.glb`) and the `environments/` texture sets into `assets/replay/` byte for byte, verify every file against its SHA-256 and rewrite the vendored table in `ASSET_PROVENANCE.md`. It no longer vendors an athlete: the athlete is the modelled one under `assets/replay/authored/` (`tools/blender/README.md`). |
| `gen-venue-shadow-parity.mjs` (+ `gen-venue-shadow-resolve.mjs`) | Regenerate `tests/fixtures/replay-venue-shadow-parity.json`: builds the web's production `CourseRenderer3D` headless (the resolve hook gives the web's modules the stand-in `WebGLRenderer` its own tests mock in) for every sport at High and Ultra, and records each venue mesh's `castShadow` / `receiveShadow` under the vendored GLBs' names (issue #96; Node ≥ 24 with `--experimental-transform-types`). |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Phase 9 packaging (ADR 0012): release build → platform bundle (`macdeployqt` / `linuxdeploy` + Qt plugin / `windeployqt` + Inno Setup) → launch check → `.dmg` / `.AppImage` / installer + zip under `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `package/launch-check.py` | Starts a packaged binary from a clean environment (no `PATH`, `DYLD_*`, `LD_LIBRARY_PATH`, `QT_*`), with `ROWPLAY_EXIT_AFTER_FRAMES=30`, and fails on a non-zero exit, a timeout, or a loader / QML failure signature. Shared by the three package scripts. |
| `package/gen-icons.py` | Derives the committed `assets/icon/rowplay-qt.icns` / `.ico` from the vendored web icon with Pillow (`--check` compares bytes); both outputs are SHA-256-pinned by `asset_hashes.rs`. |
| `convert-locales.mjs` | Regenerate the ID-based Qt `.ts` catalogues in `i18n/` from the web locales in `reference/rowplay/src/lib/locales/` (`--check` verifies the committed files; needs Node ≥ 23.6 for type stripping). |
| `capture-diff.py` | Compares two directories of gate captures (the raw `.ppm` files the walk saves next to its PNGs in `ROWPLAY_SMOKE_SCREENSHOT_DIR`) and marks every capture outside the capture noise bound (AGENTS.md, "Working efficiently"); name substrings narrow it to the captures a change reaches. Standard library only. |
| `kde/acceptance.py` (+ `kde/`) | The Fedora KDE Plasma native acceptance harness (ADR 0018): host and Qt probe, the native and release gates, the spatial visual-difference contract (`kde/expected-visual-diff.json`), generic Xvfb/Fusion, the Ubuntu 24.04 AppImage comparison, the exact AppImage on Plasma Wayland (KWin identity, AT-SPI), and appearance changes with verified restoration. Local by design; CI runs only its unit tests. Python standard library. See `kde/README.md`. |
| `ci/change-scope.sh` (+ `ci/test-change-scope.sh`) | The CI workflow's docs-only classifier: prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script pins its cases, renames through git included; CI runs it before every classification (AGENTS.md, "Continuous integration"). Bash and git only. |

Later phases add asset vendoring and `balsam` pre-processing (Phase 5), and
the Node venue exporter plus Blender clean-up scripts (Phase 6).

## Pinned-reference guard

Every script that reads the working tree of `reference/` refuses to run
unless the checkout is at the commit pinned in `docs/source-map.md`:
`convert-locales.mjs`, `gen-ski-arm-hand-window.mjs`,
`gen-rig-phase-parity.mjs`, `gen-v4-hand-parity.mjs`,
`gen-venue-shadow-parity.mjs` and `web-tilt-probe.mjs` against
`reference/rowplay`, `vendor-fixtures.py` against `reference/rowplay-studio`;
`vendor-replay-assets.py` compares the checkout's texture-pin table against
the committed vendored one (its assets predate the current session pin).
`gen-web-reference-rig.py` checks the bytes it reads instead: it stops unless
the web's athlete pack and contract match their pinned SHA-256.
`gen-row-phase-parity.mjs` and `gen-stroke-model-parity.mjs` need no guard:
they read blobs via `git show <pinned-commit>:<path>`, and the venue baker's
output is byte-pinned by the venues manifest (verified by `vendor-venues.py`
and the nightly `venue-bake-check.yml`, which clones the pinned commit
itself). An explicit different source (`--locales`, `--reference`, a
non-default checkout path) is a deliberate override that skips the guard and
prints a note.

There are deliberately **two** rowplay pins, not one: the *session* pin in
`docs/source-map.md` (`173c6fac`) covers the locales/fixtures surface every
regeneration reads, while the *venues/assets* pin (`011e830`, the commit
those sources last changed at) is carried identically by
`vendor-venues.py`'s `UPSTREAM_COMMIT`, `bake.mjs`'s `AUTHORED_AGAINST` and
`venue-bake-check.yml`'s `ROWPLAY_REF_COMMIT`, which must move together.
A comment claiming any of these must equal the session pin is wrong — the
split is what keeps vendored bytes stable while the session pin advances.
