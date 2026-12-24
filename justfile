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
