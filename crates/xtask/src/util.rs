// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers that the tasks share.

use std::path::PathBuf;

/// The error type of each task. `main` prints the message.
pub(crate) type Error = Box<dyn std::error::Error>;
pub(crate) type Result<T> = std::result::Result<T, Error>;

/// Returns the repository root, 2 levels above `crates/xtask`.
pub(crate) fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("crates/xtask has a repository root two levels up")
        .to_path_buf()
}
