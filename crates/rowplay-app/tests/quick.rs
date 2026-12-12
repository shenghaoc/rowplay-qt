// SPDX-License-Identifier: GPL-3.0-or-later
//! QML component tests: Qt Quick Test runs each `tests/quick/tst_*.qml`
//! file against the real `RowPlay` module and its Rust singletons, with the
//! services in memory (`rowplay_app::set_up_quick_test`).
//!
//! Each file is one test with the file's name, run in its own process
//! (`rowplay_quicktest::main`). `QT_QPA_PLATFORM=offscreen` opens no
//! window, and `QUICK_TEST_ARGS` takes Qt Test's options.
//!
//! `ROWPLAY_SYNC_MOCK=1` in each test process: a sync uses the mock
//! client, thus no QML test reaches the network.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    rowplay_quicktest::main(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/quick"),
        &[("ROWPLAY_SYNC_MOCK", "1")],
        rowplay_app::set_up_quick_test,
    )
}
