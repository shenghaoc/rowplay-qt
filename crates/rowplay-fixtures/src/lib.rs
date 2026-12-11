// SPDX-License-Identifier: GPL-3.0-or-later
//! Loader for the golden parity fixtures vendored under `tests/fixtures/`.
//!
//! The fixtures were copied from `shenghaoc/rowplay-studio`
//! (`Tests/RowPlayCoreTests/Fixtures/`); their origin, commit and SHA-256 are
//! recorded in `tests/fixtures/PROVENANCE.md` and `tests/fixtures/manifest.json`.
//! This crate is a dev-dependency only: the application never performs file I/O
//! through it.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

/// Errors raised while locating or decoding a fixture.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    /// The fixture file does not exist under the fixtures directory.
    #[error("fixture file not found: {0}")]
    NotFound(PathBuf),
    /// The fixture file could not be read.
    #[error("failed to read fixture {path}: {source}")]
    Io {
        /// Path that failed to read.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The fixture file is not valid JSON for the requested type.
    #[error("failed to decode fixture {path}: {source}")]
    Json {
        /// Path that failed to decode.
        path: PathBuf,
        /// Underlying JSON error.
        #[source]
        source: serde_json::Error,
    },
}

/// Directory holding the vendored fixtures (`<repo>/tests/fixtures`).
///
/// `ROWPLAY_FIXTURES_DIR` overrides the compiled-in location.
#[must_use]
pub fn fixtures_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ROWPLAY_FIXTURES_DIR") {
        return PathBuf::from(dir);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
}

/// Absolute path of a fixture given its path relative to the fixtures directory
/// (for example `"performance-predictor-parity.json"` or `"Concept2/rower-steady.fixture.json"`).
#[must_use]
pub fn fixture_path(relative: &str) -> PathBuf {
    fixtures_dir().join(relative)
}

/// Read a fixture's raw bytes.
pub fn read_bytes(relative: &str) -> Result<Vec<u8>, FixtureError> {
    let path = fixture_path(relative);
    if !path.is_file() {
        return Err(FixtureError::NotFound(path));
    }
    std::fs::read(&path).map_err(|source| FixtureError::Io { path, source })
}

/// Read a fixture as UTF-8 text.
pub fn read_string(relative: &str) -> Result<String, FixtureError> {
    let path = fixture_path(relative);
    if !path.is_file() {
        return Err(FixtureError::NotFound(path));
    }
    std::fs::read_to_string(&path).map_err(|source| FixtureError::Io { path, source })
}

/// Decode a JSON fixture into `T`.
pub fn load_json<T: DeserializeOwned>(relative: &str) -> Result<T, FixtureError> {
    let bytes = read_bytes(relative)?;
    serde_json::from_slice(&bytes).map_err(|source| FixtureError::Json {
        path: fixture_path(relative),
        source,
    })
}

/// Decode a JSON fixture into a loosely typed `serde_json::Value`.
pub fn load_value(relative: &str) -> Result<serde_json::Value, FixtureError> {
    load_json(relative)
}

/// Lower-case hex SHA-256 of `bytes` (used by the provenance manifest test).
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_vectors() {
        assert_eq!(
            super::sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            super::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
