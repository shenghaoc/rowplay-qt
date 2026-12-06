# tools/

Pipeline scripts. Nothing here is linked into the app.

| Script | Purpose |
| --- | --- |
| `vendor-fixtures.py` | Copy rowplay-studio's golden parity fixtures into `tests/fixtures/` and rewrite `manifest.json` (locally generated fixtures are re-hashed in place; see its `LOCAL_FIXTURES`). |
| `gen-rig-phase-parity.mjs` (+ `gen-rig-phase-resolve.mjs`) | Regenerate `tests/fixtures/replay-rig-phase-parity.json`: evaluates the web avatar factories in `reference/rowplay` at the pinned commit under Node (`pnpm install` there first; Node 23.6 to 25 with `--experimental-transform-types`, which Node 26 rejects). Parity audit stage 2, `docs/parity-coverage.md`; since 1.2.0 it also records the rower's rendered blades (issue #129). |
| `gen-row-phase-parity.mjs` | Regenerate `tests/fixtures/replay-row-phase-parity.json`: pins the rower authored stroke-phase calibration from the web at its pinned commit (Node ≥ 23.6; needs the web checkout's `node_modules` for three.js). |
| `gen-stroke-model-parity.mjs` | Regenerate `tests/fixtures/replay-stroke-model-parity.json`: imports the web's real `strokeModel.ts` at the pinned commit and records `buildStrokeTimeline` / `strokePoseAt` / `fallbackStrokePose` outputs over nine timelines and a boundary-inclusive query sweep (Node ≥ 23.6; no node_modules needed). Parity audit ranking 5. |
| `gen-v4-hand-parity.mjs` | Regenerate `tests/fixtures/replay-v4-hand-parity.json`: installs the web's real `ReplayV4MotionController` on the real SkiErg avatar with the production wiring and drives it through the dense guard's own sweep (2000 steps, 30 spm, `meters = step·3`), recording the rendered hand's per-step position / orientation / elbow / contact-point deltas and the grip residual — the oracle the guard compares against instead of a continuity budget (issue #40; Node ≥ 23.6 with `--experimental-transform-types`). |
| `gen-athlete-oar-parity.mjs` | Regenerate `tests/fixtures/replay-athlete-oar-parity.json`: installs the web's real athlete controller on the real RowErg avatar with `renderer3d.ts`'s RowErg wiring and drives it in the renderer's order through `refineV4Targets`. Over the 128 RowErg poses of the rig-phase fixture it records the oar solve's sampled shoulders, contact offsets, reach origins, arm reaches, reach corrections, requested reach and rendered yaw, observed through a recording proxy around the controller. It refuses to write unless the recording reproduces both solves' yaws and every sample renders the same bits again in reverse order (refs issue #163; uses the `gen-rig-phase-resolve.mjs` hooks; generated on Node 22.23.5 with `--experimental-transform-types`). |
| `gen-hull-roll-parity.mjs` | Regenerate `tests/fixtures/replay-hull-roll-parity.json`: runs the web's real `CourseRenderer3D.placeAvatar` on the real RowErg avatar, against a host carrying only the renderer fields it reads (host and profile throw on any other read), over the 128 RowErg poses of the rig-phase fixture. It records the athlete group's rendered hull roll, bob and surge and the lane's position and yaw, beside the renderer clock, cadence, the cues `animate` returned and the motion graph's `bladeWater`. It refuses to write unless the roll rebuilt from those inputs equals the rendered one, the avatar's `rollDamp` is `1 − 0.8 · bladeWater`, some samples have their blades buried, and every sample renders the same bits again in reverse order; and it refuses a reference checkout with any modified or untracked file (issue #186; uses the `gen-rig-phase-resolve.mjs` hooks; generated on Node 24.23.0 with `--experimental-transform-types`). |
| `gen-ski-arm-closure-parity.mjs` | Regenerate `tests/fixtures/replay-ski-arm-closure-parity.json`: drives the same real avatar and `ReplayV4MotionController`, wired as `gen-v4-hand-parity.mjs` (no `gripContract`, issue #190), through the dense guard's sweep (every eighth step, plus every step around the two wrist-refinement snaps) and records **absolute** positions in the avatar group's frame: the prepared pelvis, each sampled shoulder and arm reach, what `placePoleArms` hands the V4 chain (hand target and its orientation, elbow marker, pole tip) and what the chain renders. Refuses to write unless the chain closes on its target, the sampled shoulder is the posed upper arm and the pole stays rigid (issue #44; Node ≥ 23.6 with `--experimental-transform-types`). |
| `gen-venue-shadow-parity.mjs` (+ `gen-venue-shadow-resolve.mjs`) | Regenerate `tests/fixtures/replay-venue-shadow-parity.json`: builds the web's production `CourseRenderer3D` headless (the resolve hook gives the web's modules the stand-in `WebGLRenderer` its own tests mock in) for every sport at High and Ultra, and records each venue mesh's `castShadow` / `receiveShadow` under the vendored GLBs' names (issue #96; Node ≥ 24 with `--experimental-transform-types`). |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Phase 9 packaging (ADR 0012): release build → platform bundle (`macdeployqt` / `linuxdeploy` + Qt plugin / `windeployqt` + Inno Setup) → launch check → `.dmg` / `.AppImage` / installer + zip under `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `package/launch-check.py` | Starts a packaged binary from a clean environment (no `PATH`, `DYLD_*`, `LD_LIBRARY_PATH`, `QT_*`), with `ROWPLAY_EXIT_AFTER_FRAMES=30`, and fails on a non-zero exit, a timeout, or a loader / QML failure signature. Shared by the three package scripts. |
| `package/gen-icons.py` | Derives the committed `assets/icon/rowplay-qt.icns` / `.ico` from the vendored web icon with Pillow (`--check` compares bytes); both outputs are SHA-256-pinned by `asset_hashes.rs`. |
| `convert-locales.mjs` | Regenerate the ID-based Qt `.ts` catalogues in `i18n/` from the web locales in `reference/rowplay/src/lib/locales/` (`--check` verifies the committed files; needs Node ≥ 23.6 for type stripping). |
| `capture-diff.py` | Compares two directories of gate captures (the raw `.ppm` files the walk saves next to its PNGs in `ROWPLAY_SMOKE_SCREENSHOT_DIR`) and marks every capture outside the capture noise bound (AGENTS.md, "Working efficiently"); name substrings narrow it to the captures a change reaches. Standard library only. |
| `replay-entry.py` | Times the Replay press to the replay's first presented frame per sport, with the app's shader and pipeline caches cold (empty) and warm, median of N runs (issue #67). Runs the `entry` gate profile with `ROWPLAY_REPLAY_TRACE=1` and `QSG_RENDER_TIMING=1` in the platform the environment names, keeps every log and prints a Markdown table with the first frame's split (GUI thread, sync, render, swap, shader generation, pipeline creation) and any window re-creation. On Linux each run gets its own `XDG_CACHE_HOME`; on Windows and macOS cold runs delete the app's own Qt cache directories. A priming walk that fails stops the tool before the warm runs. Standard library only. |
| `kde/acceptance.py` (+ `kde/`) | The Fedora KDE Plasma native acceptance harness (ADR 0018): host and Qt probe, the native and release gates, the spatial visual-difference contract (`kde/expected-visual-diff.json`), generic Xvfb/Fusion, the Ubuntu 24.04 AppImage comparison, the exact AppImage on Plasma Wayland (KWin identity, AT-SPI), and appearance changes with verified restoration. Local by design; CI runs only its unit tests. Python standard library. See `kde/README.md`. |
| `ci/change-scope.sh` (+ `ci/test-change-scope.sh`) | The CI workflow's docs-only classifier: prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script pins its cases, renames through git included; CI runs it before every classification (AGENTS.md, "Continuous integration"). Bash and git only. |

Later phases add asset vendoring and `balsam` pre-processing (Phase 5), and
the Node venue exporter plus Blender clean-up scripts (Phase 6).

## Pinned-reference guard

Every script that reads the working tree of `reference/` refuses to run
unless the checkout is at the commit pinned in `docs/source-map.md`:
`convert-locales.mjs`, `gen-ski-arm-hand-window.mjs`,
`gen-rig-phase-parity.mjs`, `gen-v4-hand-parity.mjs`,
`gen-athlete-oar-parity.mjs`, `gen-ski-arm-closure-parity.mjs`,
`gen-hull-roll-parity.mjs`, `gen-venue-shadow-parity.mjs` and
`web-tilt-probe.mjs` against
`reference/rowplay`, `vendor-fixtures.py` against `reference/rowplay-studio`;
`vendor-replay-assets.py` compares the checkout's texture-pin table against
the committed vendored one (its assets predate the current session pin).
`gen-ski-arm-closure-parity.mjs` also refuses a checkout whose tracked files
differ from the pin (a locally edited source or GLB), and
`gen-hull-roll-parity.mjs` refuses any modified or untracked file there; the
others check the commit only, tracked in #198.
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
