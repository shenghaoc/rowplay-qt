# tools/

Pipeline scripts. Nothing here is linked into the app. The only custom dev
tasks live in the workspace as `crates/xtask`, run as `cargo xtask <task>`
(`cargo xtask --help` lists them): `launch-check`, `blender` and
`hero-fit`. Each task's module docs carry the details.

| Script | Purpose |
| --- | --- |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Phase 9 packaging (ADR 0012): release build → platform bundle (`macdeployqt` / `linuxdeploy` + Qt plugin / `windeployqt` + Inno Setup) → launch check (`cargo xtask launch-check`) → `.dmg` / `.AppImage` / installer + zip under `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `ci/change-scope.sh` (+ `ci/test-change-scope.sh`) | The CI workflow's docs-only classifier: prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script pins its cases, renames through git included; CI runs it before every classification (`docs/ci-and-releases.md`, "Docs-only pull requests"). Bash and git only. |
| `blender/` | The Blender asset pipeline (generation, export and validation of the committed replay assets), driven by `cargo xtask blender <part>`. See `tools/blender/README.md`. |

No script here executes rowplay's TypeScript: rowplay is read as source,
never run (ADR 0020). The toolchain is Rust, shell and Blender.

## Replacing vendored files

The committed copies change rarely and are policed by tests, so replacing
one is a small manual, reviewed act with standard tools: copy the file from
its source, hash it (`sha256sum`), and record the new hash in
`tests/fixtures/manifest.json` / `ASSET_PROVENANCE.md` /
`crates/rowplay-app/tests/asset_hashes.rs`, whichever pins it, with the
commit it was copied from in its provenance row. The fixture and asset tests
fail on any copy whose bytes or hash rows disagree.
