# tools/

Pipeline scripts. Nothing here is linked into the app. The only custom dev
tasks live in the workspace as `crates/xtask`, run as `cargo xtask <task>`
(`cargo xtask --help` lists them): `launch-check` and `blender`. Each
task's module docs carry the details.

| Script | Purpose |
| --- | --- |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Phase 9 packaging (ADR 0012): release build → platform bundle (`macdeployqt` / `linuxdeploy` + Qt plugin / `windeployqt` + Inno Setup) → launch check (`cargo xtask launch-check`) → `.dmg` / `.AppImage` / installer + zip under `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `ci/change-scope.sh` (+ `ci/test-change-scope.sh`) | The CI workflow's docs-only classifier: prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script pins its cases, renames through git included; CI runs it before every classification (AGENTS.md, "Continuous integration"). Bash and git only. |
| `blender/` | The Blender asset pipeline (generation, export and validation of the committed replay assets), driven by `cargo xtask blender <part>`. See `tools/blender/README.md`. |

No script here executes rowplay's TypeScript: rowplay is read as source,
never run (ADR 0020). The toolchain is Rust, shell and Blender.

## Refreshing vendored files

The committed copies change rarely and are policed by tests, so refreshing
one is a small manual, reviewed act with standard tools: copy the file from
the pinned `reference/` checkout (the commit in `docs/source-map.md` for
fixtures; the asset rows of `ASSET_PROVENANCE.md` name their own upstream
commit), hash it (`sha256sum`), and record the new hash in
`tests/fixtures/manifest.json` / `ASSET_PROVENANCE.md` /
`crates/rowplay-app/tests/asset_hashes.rs`, whichever pins it. The fixture
and asset tests fail on any copy whose bytes or hash rows disagree.

There are deliberately **two** rowplay pins, not one: the *session* pin in
`docs/source-map.md` (`173c6fac`) covers the source surface read while
porting, while the *venues/assets* pin (`011e830`, the commit those sources
last changed at) is carried by the venue and asset rows of
`ASSET_PROVENANCE.md`. A comment claiming either must equal the session pin
is wrong — the split is what keeps vendored bytes stable while the session
pin advances.
