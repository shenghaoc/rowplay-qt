# tools/

This directory contains pipeline scripts. The application links none of
them. The `justfile` in the root gives the commands: `just` lists them. The
other development tasks are in `crates/xtask`. Run them as
`cargo xtask <task>`: `assets`, `hero-fit` and `qmltypes`.
`cargo xtask --help` gives the list, and the module docs of each task give
the details.

| Script | Purpose |
| --- | --- |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Packaging (ADR 0012). Each script makes a release build and a platform bundle (`macdeployqt`, `linuxdeploy` with its Qt plugin, or `windeployqt` with Inno Setup). It then does the launch check (`crates/rowplay-platform/examples/launch_check.rs`, through Cargo) and writes the `.dmg`, the `.AppImage`, or the installer and `.zip` into `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `ci/change-scope.sh`, `ci/test-change-scope.sh` | The docs-only classifier of CI. It prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script tests its cases, and CI runs it before each classification (`docs/ci-and-releases.md`). The scripts use Bash and git only. |
| `blender/` | The Blender asset pipeline: generation, export and validation of the committed replay assets. `just blender <part>` runs it. See `tools/blender/README.md`. |

No script runs the TypeScript of rowplay (ADR 0020). The toolchain is Rust,
shell and Blender.

## CC0 sources

`assets/cc0-sources.json` pins each download from Poly Haven and ambientCG
(ADR 0028). `cargo xtask assets fetch` downloads them into `.cache/cc0/`
and refuses a file with a different SHA-256. It also refuses a redirect to
a host that is not a host or a file server of the site (`SITES` in
`crates/xtask/src/assets.rs`). `cargo xtask assets materials` makes
`assets/replay/materials/` from the cache. It makes only the sets of
`SETS` in the same file.

To add a source of material maps:

1. Add the entry of the source to `assets/cc0-sources.json`.
2. Add its set to `SETS`: the name of the set, the source and the names of
   its maps, the edge of the maps and the label of the files.
3. Run the two tasks.
4. Record the outputs in `ASSET_PROVENANCE.md` and
   `crates/rowplay-app/tests/asset_hashes.rs`.

## Replacing vendored files

To replace a vendored file:

1. Copy the file from its source.
2. Calculate its hash with `sha256sum`.
3. Record the new hash in the file that pins it:
   `tests/fixtures/manifest.json`, `ASSET_PROVENANCE.md` or
   `crates/rowplay-app/tests/asset_hashes.rs`.
4. Record the source commit in the provenance row.

The fixture tests and the asset tests fail if the bytes of a file and its
hash rows do not agree.
