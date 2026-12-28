# SPDX-License-Identifier: GPL-3.0-or-later
#
# The command interface of the repository. A recipe only runs a command: its
# logic is in the crate or the script that it names. The recipes have one
# form for `sh` and for PowerShell. Thus they put their arguments into the
# line as text, and an argument with a space needs its own quotes.

set minimum-version := "1.59.0"

# Evaluate a variable only for a recipe that uses it.
set lazy

# Windows uses pwsh 7.3 or later, which gives a program its arguments as they are.
[windows]
set shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]

# List the recipes.
default:
    @just --list

# Build all crates (needs Qt 6.12).
build *args:
    cargo build {{ args }}

# Test all crates; `just test -p rowplay-core` tests one.
test *args:
    cargo test {{ args }}

# Format the workspace; `just fmt --check` only examines it.
fmt *args:
    cargo fmt --all {{ args }}

# Lint all crates.
clippy *args:
    cargo clippy --all-targets {{ args }} -- -D warnings

# Run the app, with the demo data by default.
run *args:
    cargo run -p rowplay-app {{ args }}

# Run the QML runtime-error gate on the platform of the session.
gate *args:
    cargo test -p rowplay-app --test qml_runtime_gate {{ args }}

# Run the QML component tests; `just quick tst_settings_screen` runs one file.
quick *args:
    cargo test -p rowplay-app --test quick {{ args }}

# Run qmllint over qml/, with the report of the QML compiler.
qmllint:
    cargo test -p rowplay-app --test qmllint -- --nocapture

# Write qml/RowPlay/backend.qmltypes from the registered QML singletons, for qmllint.
[env("ROWPLAY_WRITE_QMLTYPES", "1")]
qmltypes:
    cargo test -p rowplay-app --test qmltypes the_backend_qmltypes_are_current

# Test the app without a display (Xvfb and Mesa), with its captures in artifacts/.
[env("LIBGL_ALWAYS_SOFTWARE", "1")]
[env("QSG_RHI_BACKEND", "opengl")]
[env("QT_QPA_PLATFORM", "xcb")]
[env("ROWPLAY_GATE_NO_WINDOW_MANAGER", "1")]
[env("ROWPLAY_QT_SMOKE", "1")]
[env("ROWPLAY_SMOKE_ARTIFACT_DIR", justfile_directory() / "artifacts")]
[env("ROWPLAY_SMOKE_SCREENSHOT_DIR", justfile_directory() / "artifacts")]
[linux]
test-xvfb *args:
    xvfb-run -a cargo test -p rowplay-app {{ args }}

# Test the token store against the keychain of the system.
[env("ROWPLAY_KEYRING_TESTS", "1")]
test-keyring:
    cargo test -p rowplay-platform

# Measure the athlete against the single scull and print the table (docs/hero-fit.md).
hero-fit:
    cargo test --release -p rowplay-viewmodel --test hero_fit the_athlete_fits_the_boat_inside_every_bound -- --nocapture

# Download the pinned CC0 sources into .cache/cc0/ and compare each SHA-256.
assets-fetch:
    cargo run --quiet --locked -p rowplay-cc0 -- fetch

# Make assets/replay/materials/ from the downloads; `--set snow005` makes one set.
assets-materials *args:
    cargo run --quiet --locked -p rowplay-cc0 -- materials {{ args }}

# Blender: `BLENDER`, or the usual install location. The scripts refuse a
# release other than 5.x. PowerShell runs a quoted path only with `&`, and it
# doubles an apostrophe in a quoted string.

blender_default := if os() == "macos" { "/Applications/Blender.app/Contents/MacOS/Blender" } else if os() == "windows" { `(Get-Item "$env:ProgramFiles\Blender Foundation\Blender 5*\blender.exe" | Sort-Object { [version]($_.Directory.Name -replace '^Blender ') } | Select-Object -Last 1).FullName` } else { "blender" }
blender := env("BLENDER", blender_default)

run_blender := (if os() == "windows" { "& '" + replace(blender, "'", "''") + "'" } else { quote(blender) }) + " -b --factory-startup --python-exit-code 1 -P"

# Export a part of the asset pack with Blender 5, or `all` (tools/blender/README.md).
[arg("part", pattern="[a-z-]+")]
[env("PYTHONHASHSEED", "0")]
blender part:
    {{ run_blender }} tools/blender/build_all.py -- --only {{ part }} --ski-course '{{ `cargo run --quiet --locked -p rowplay-viewmodel --example ski_course` }}'

# Export the reviewed athlete two times, then replace the tracked GLB if the replay accepts it.
[arg("source_sha256", long="source-sha256", pattern="[0-9a-fA-F]{64}", help="The SHA-256 of the reviewed source. It is a review gate: do not compute it from the file.")]
[env("PYTHONHASHSEED", "0")]
blender-athlete source_sha256:
    git clean -fdxq -- build/athlete-export build/athlete-repeat
    {{ run_blender }} tools/blender/export_athlete.py -- --source-sha256 {{ source_sha256 }} --output build/athlete-export/rowplay-athlete.glb
    {{ run_blender }} tools/blender/export_athlete.py -- --source-sha256 {{ source_sha256 }} --output build/athlete-repeat/rowplay-athlete.glb
    cargo run --quiet --locked -p rowplay-viewmodel --example accept_athlete -- build/athlete-export/rowplay-athlete.glb build/athlete-repeat/rowplay-athlete.glb
