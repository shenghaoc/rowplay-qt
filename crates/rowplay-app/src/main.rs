// SPDX-License-Identifier: GPL-3.0-or-later
//! rowplay-qt desktop application entry point. The app is the
//! `rowplay_app` library ([`rowplay_app::run`]).
#![forbid(unsafe_code)]
// Windows (#83): link the release binary for the GUI subsystem, so starting
// it from Explorer, a shortcut or the installer opens no console window
// beside the app (closing that console also ended the app). Debug builds,
// and the release gate built with debug assertions, stay console programs
// so their logs reach the terminal. A GUI-subsystem process started from a
// terminal prints nothing there; started with redirected handles (the
// launch check, `subprocess`), its stdout and stderr still reach the pipes.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    rowplay_app::run()
}
