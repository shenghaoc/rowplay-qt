// SPDX-License-Identifier: GPL-3.0-or-later
//! Small helpers the tasks share.

use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

/// Every task's error type: a message for the user, printed by `main`.
pub type Error = Box<dyn std::error::Error>;
/// Every task's result type.
pub type Result<T> = std::result::Result<T, Error>;

/// The repository root (this crate lives at `crates/xtask`).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("crates/xtask has a repository root two levels up")
        .to_path_buf()
}

/// Wait for `child` until `deadline`: `Some(status)` on exit, `None` on
/// timeout (the child is then killed and reaped).
pub fn wait_until(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The last `limit` characters of `text`, cut on a character boundary.
pub fn tail(text: &str, limit: usize) -> &str {
    let mut start = text.len().saturating_sub(limit);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// `status` as a short description: the exit code, or the reason there is none.
pub fn describe(status: ExitStatus) -> String {
    status
        .code()
        .map_or_else(|| format!("{status}"), |code| code.to_string())
}
