// SPDX-License-Identifier: GPL-3.0-or-later
//! Loader for the golden parity fixtures in `tests/fixtures/`.
//!
//! `tests/fixtures/PROVENANCE.md` and `tests/fixtures/manifest.json` give the
//! source, commit and SHA-256 of each fixture.
//! This crate is a dev-dependency only.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

/// Fixture errors.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    /// The file is not in the fixtures directory.
    #[error("fixture file not found: {0}")]
    NotFound(PathBuf),
    /// The read failed.
    #[error("failed to read fixture {path}: {source}")]
    Io {
        /// File path.
        path: PathBuf,
        /// I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The file is not valid JSON for the requested type.
    #[error("failed to decode fixture {path}: {source}")]
    Json {
        /// File path.
        path: PathBuf,
        /// JSON error.
        #[source]
        source: serde_json::Error,
    },
}

/// Returns the fixtures directory (`<repo>/tests/fixtures`).
/// `ROWPLAY_FIXTURES_DIR` overrides it.
///
/// The directory is found when the test runs, not when it is compiled. Cargo
/// gives a test the manifest directory of its package in
/// `CARGO_MANIFEST_DIR` and starts it there, thus the checkout is that of the
/// test. The path of this crate at compile time is only the last candidate:
/// a build directory that two checkouts share can hold this crate as the
/// other checkout compiled it, and that path names the fixtures of the other
/// checkout.
#[must_use]
pub fn fixtures_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ROWPLAY_FIXTURES_DIR") {
        return PathBuf::from(dir);
    }
    let starts = [
        std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
        std::env::current_dir().ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    ];
    starts
        .iter()
        .flatten()
        .find_map(|start| fixtures_above(start))
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("tests")
                .join("fixtures")
        })
}

/// Returns the `tests/fixtures` directory of the checkout that holds `start`:
/// the first one, from `start` up, that has the fixture manifest.
fn fixtures_above(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join("tests").join("fixtures"))
        .find(|dir| dir.join("manifest.json").is_file())
}

/// Returns the path of a fixture from its relative path, for example
/// `"Concept2/rower-steady.fixture.json"`.
#[must_use]
pub(crate) fn fixture_path(relative: &str) -> PathBuf {
    fixtures_dir().join(relative)
}

/// Reads the bytes of a fixture.
pub fn read_bytes(relative: &str) -> Result<Vec<u8>, FixtureError> {
    let path = fixture_path(relative);
    if !path.is_file() {
        return Err(FixtureError::NotFound(path));
    }
    std::fs::read(&path).map_err(|source| FixtureError::Io { path, source })
}

/// Reads a fixture as UTF-8 text.
pub fn read_string(relative: &str) -> Result<String, FixtureError> {
    let path = fixture_path(relative);
    if !path.is_file() {
        return Err(FixtureError::NotFound(path));
    }
    std::fs::read_to_string(&path).map_err(|source| FixtureError::Io { path, source })
}

/// Decodes a JSON fixture into `T`.
pub fn load_json<T: DeserializeOwned>(relative: &str) -> Result<T, FixtureError> {
    let bytes = read_bytes(relative)?;
    serde_json::from_slice(&bytes).map_err(|source| FixtureError::Json {
        path: fixture_path(relative),
        source,
    })
}

/// Decodes a JSON fixture into a `serde_json::Value`.
pub fn load_value(relative: &str) -> Result<serde_json::Value, FixtureError> {
    load_json(relative)
}

/// Returns the lowercase hex SHA-256 of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::fixtures_above;

    /// The fixtures are those of the checkout that holds the start
    /// directory, at any depth, and not those of another checkout.
    #[test]
    fn the_fixtures_are_those_of_the_checkout_of_the_test() {
        // A new directory for each run, removed also when an assertion fails.
        let dir = tempfile::tempdir().expect("a temporary directory");
        let root = dir.path();
        let checkout = |name: &str| {
            let fixtures = root.join(name).join("tests").join("fixtures");
            std::fs::create_dir_all(&fixtures).expect("a directory");
            std::fs::write(fixtures.join("manifest.json"), "{}").expect("a manifest");
            let package = root.join(name).join("crates").join("some-crate");
            std::fs::create_dir_all(&package).expect("a directory");
            (package, fixtures)
        };
        let (first_package, first_fixtures) = checkout("first");
        let (second_package, second_fixtures) = checkout("second");
        assert_eq!(fixtures_above(&first_package), Some(first_fixtures));
        assert_eq!(fixtures_above(&second_package), Some(second_fixtures));
        assert_eq!(fixtures_above(root), None);
    }

    /// Under `cargo test` the directory is in the checkout of this test.
    #[test]
    fn the_directory_holds_the_manifest() {
        if std::env::var_os("ROWPLAY_FIXTURES_DIR").is_none() {
            assert!(super::fixtures_dir().join("manifest.json").is_file());
        }
    }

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
