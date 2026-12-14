# tools/

This directory contains pipeline scripts. The application links none of
them. The development tasks are in `crates/xtask`. Run them as
`cargo xtask <task>`: `launch-check`, `blender`, `hero-fit`, `qmltypes`
and `qmllint`.
`cargo xtask --help` gives the list, and the module docs of each task give
the details.

| Script | Purpose |
| --- | --- |
| `package/macos.sh`, `package/linux.sh`, `package/windows.ps1` | Packaging (ADR 0012). Each script makes a release build and a platform bundle (`macdeployqt`, `linuxdeploy` with its Qt plugin, or `windeployqt` with Inno Setup). It then does the launch check (`cargo xtask launch-check`) and writes the `.dmg`, the `.AppImage`, or the installer and `.zip` into `dist/`, each with a `.sha256`. `.github/workflows/release.yml` runs all three. |
| `ci/change-scope.sh`, `ci/test-change-scope.sh` | The docs-only classifier of CI. It prints `code=true` or `code=false` for a change list on stdin or for `--diff <base-ref>`. The test script tests its cases, and CI runs it before each classification (`docs/ci-and-releases.md`). The scripts use Bash and git only. |
| `blender/` | The Blender asset pipeline: generation, export and validation of the committed replay assets. `cargo xtask blender <part>` runs it. See `tools/blender/README.md`. |

No script runs the TypeScript of rowplay (ADR 0020). The toolchain is Rust,
shell and Blender.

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
