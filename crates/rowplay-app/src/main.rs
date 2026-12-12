// SPDX-License-Identifier: GPL-3.0-or-later
//! The entry point of the rowplay-qt desktop application. The application
//! is the `rowplay_app` library ([`rowplay_app::run`]).

#![forbid(unsafe_code)]
// Windows: link the release binary for the GUI subsystem, thus a start from
// Explorer opens no console window. Debug builds, and the release gate with
// debug assertions, are console programs, thus their logs go to the terminal.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    rowplay_app::run()
}
