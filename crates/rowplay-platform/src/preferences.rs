// SPDX-License-Identifier: GPL-3.0-or-later
//! Durable user preferences. Never holds credentials.
//!
//! Production storage is [`FilePreferencesStore`]: a JSON file in the platform
//! configuration directory, written atomically (temporary file + rename) and
//! read tolerantly (a missing or corrupt file falls back to defaults).

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rowplay_core::models::DistanceUnit;
use rowplay_core::privacy::{PrivacySafeLogger, redact};
use serde::{Deserialize, Serialize};

use crate::logging::logger;
use crate::paths;

/// Largest preferences file the store will read, in bytes.
///
/// The file holds a handful of scalars; anything larger is treated as corrupt
/// rather than parsed.
pub const MAX_PREFERENCES_BYTES: u64 = 64 * 1024;

/// Preferences persisted between launches.
///
/// Deliberately has no token field: the Concept2 token lives only in the
/// [`crate::token_store::TokenStore`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    /// Show deterministic demo workouts when the cache is empty.
    pub demo_mode_enabled: bool,
    /// Freeze articulation and camera smoothing in the replay.
    pub reduce_replay_motion: bool,
    /// Distance display unit.
    pub preferred_distance_unit: DistanceUnit,
    /// IANA home time zone for calendar bucketing.
    pub home_timezone: Option<String>,
    /// UI language code (`en`, `zh`, `de`, `es`, `fr`, `ja`). `None` reads as
    /// the default (`en`), matching the web's stored-language fallback.
    pub language: Option<String>,
    /// Replay quality tier index (0 Low, 1 Medium, 2 High, 3 Ultra).
    /// `None` reads as Medium (the web's `loadQualityPref` default).
    /// Tolerant of absent key: a pre-5c preferences file omits this field
    /// and serde's `default` fills `None`.
    #[serde(default)]
    pub replay_quality: Option<u8>,
    /// Live-mode enabled (web `liveModePrefs.enabled`). Absent key → false.
    #[serde(default)]
    pub live_mode_enabled: bool,
    /// Live-mode interval seconds (one of 30/60/120/300). Absent → 60.
    #[serde(default = "default_live_interval_sec")]
    pub live_interval_sec: u32,
    /// Live-mode chime on new workout. Absent → false.
    #[serde(default)]
    pub live_sound_enabled: bool,
}

fn default_live_interval_sec() -> u32 {
    60
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            demo_mode_enabled: true,
            reduce_replay_motion: false,
            preferred_distance_unit: DistanceUnit::Metric,
            home_timezone: None,
            language: None,
            replay_quality: None,
            live_mode_enabled: false,
            live_interval_sec: default_live_interval_sec(),
            live_sound_enabled: false,
        }
    }
}

/// Preference store failures.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PreferencesError {
    /// The store could not be read or written.
    #[error("preferences unavailable: {0}")]
    Unavailable(String),
    /// Stored data was corrupt; callers should fall back to defaults.
    #[error("preferences corrupt: {0}")]
    Corrupt(String),
}

/// Storage for [`Preferences`].
pub trait PreferencesStore: Send + Sync {
    /// Load preferences, or defaults when nothing is stored.
    fn load(&self) -> Result<Preferences, PreferencesError>;
    /// Persist preferences.
    fn save(&self, preferences: &Preferences) -> Result<(), PreferencesError>;
}

/// Process-local store for tests.
#[derive(Debug, Default)]
pub struct InMemoryPreferencesStore {
    value: Mutex<Option<Preferences>>,
}

impl PreferencesStore for InMemoryPreferencesStore {
    fn load(&self) -> Result<Preferences, PreferencesError> {
        Ok(self
            .value
            .lock()
            .expect("preferences lock")
            .clone()
            .unwrap_or_default())
    }

    fn save(&self, preferences: &Preferences) -> Result<(), PreferencesError> {
        *self.value.lock().expect("preferences lock") = Some(preferences.clone());
        Ok(())
    }
}

/// JSON-file preferences store.
///
/// Writes go to a uniquely named temporary file in the same directory
/// ([`tempfile::NamedTempFile`], mode `0600` on Unix), which is flushed to disk
/// and then renamed over the target, so a crash mid-write can never leave a
/// truncated file. Reads
/// ignore unknown fields and fall back to [`Preferences::default`] for a
/// missing, oversized or corrupt file — the app always starts.
pub struct FilePreferencesStore {
    path: PathBuf,
    logger: PrivacySafeLogger<'static>,
}

impl std::fmt::Debug for FilePreferencesStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilePreferencesStore")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl FilePreferencesStore {
    /// A store backed by `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        FilePreferencesStore {
            path: path.into(),
            logger: logger("preferences"),
        }
    }

    /// A store at the platform's default configuration path.
    pub fn open_default() -> Result<Self, PreferencesError> {
        let path = paths::default_preferences_path()
            .map_err(|error| PreferencesError::Unavailable(redact(&error.to_string())))?;
        Ok(Self::new(path))
    }

    /// Path of the JSON file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl PreferencesStore for FilePreferencesStore {
    fn load(&self) -> Result<Preferences, PreferencesError> {
        let metadata = match std::fs::metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // First launch: defaults, not an error. No path in the
                // line: it carries the account name (issue #172's audit).
                self.logger
                    .info("no stored preferences; using defaults", &[]);
                return Ok(Preferences::default());
            }
            Err(error) => {
                return Err(PreferencesError::Unavailable(redact(&error.to_string())));
            }
        };
        if metadata.len() > MAX_PREFERENCES_BYTES {
            self.logger.warn(
                "stored preferences are implausibly large; using defaults",
                &[&metadata.len() as &dyn std::fmt::Display],
            );
            return Ok(Preferences::default());
        }

        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Err(PreferencesError::Unavailable(redact(&error.to_string())));
            }
        };
        let Ok(preferences) = serde_json::from_slice::<Preferences>(&bytes) else {
            // Never fatal, never echoed: the file may contain anything.
            self.logger.warn(
                "stored preferences could not be decoded; using defaults",
                &[],
            );
            return Ok(Preferences::default());
        };
        Ok(preferences)
    }

    fn save(&self, preferences: &Preferences) -> Result<(), PreferencesError> {
        let json = serde_json::to_vec_pretty(preferences)
            .map_err(|error| PreferencesError::Unavailable(redact(&error.to_string())))?;

        if let Some(parent) = self.path.parent() {
            paths::create_private_dir(parent)
                .map_err(|error| PreferencesError::Unavailable(redact(&error.to_string())))?;
        }

        // The temporary file is removed when it is dropped unpersisted, so
        // a failure at any step leaves nothing behind.
        let write = || -> io::Result<()> {
            let directory = self.path.parent().unwrap_or_else(|| Path::new("."));
            let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
            temporary.write_all(&json)?;
            paths::restrict_permissions(temporary.path())?;
            temporary.as_file().sync_all()?;
            temporary.persist(&self.path).map_err(|error| error.error)?;
            Ok(())
        };
        write().map_err(|error| PreferencesError::Unavailable(redact(&error.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_demo_mode_on_and_metric() {
        let prefs = Preferences::default();
        assert!(prefs.demo_mode_enabled);
        assert!(!prefs.reduce_replay_motion);
        assert_eq!(prefs.preferred_distance_unit, DistanceUnit::Metric);
        assert_eq!(prefs.home_timezone, None);
        assert_eq!(prefs.language, None);
    }

    #[test]
    fn serialises_without_any_token_field() {
        let prefs = Preferences {
            home_timezone: Some("Asia/Singapore".into()),
            ..Preferences::default()
        };
        let json = serde_json::to_string(&prefs).unwrap();
        assert!(!json.to_lowercase().contains("token"));
        let back: Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(back, prefs);
        // Unknown or missing fields fall back to defaults rather than failing.
        let partial: Preferences =
            serde_json::from_str(r#"{"preferredDistanceUnit":"imperial"}"#).unwrap();
        assert_eq!(partial.preferred_distance_unit, DistanceUnit::Imperial);
        assert!(partial.demo_mode_enabled);
    }

    #[test]
    fn in_memory_store_round_trips() {
        let store = InMemoryPreferencesStore::default();
        assert_eq!(store.load().unwrap(), Preferences::default());
        let prefs = Preferences {
            reduce_replay_motion: true,
            ..Preferences::default()
        };
        store.save(&prefs).unwrap();
        assert_eq!(store.load().unwrap(), prefs);
    }

    fn file_store() -> (tempfile::TempDir, FilePreferencesStore) {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = FilePreferencesStore::new(dir.path().join("preferences.json"));
        (dir, store)
    }

    #[test]
    fn a_missing_file_yields_defaults_without_failing() {
        let (_dir, store) = file_store();
        assert_eq!(store.load().unwrap(), Preferences::default());
    }

    #[test]
    fn round_trips_through_the_json_file() {
        let (_dir, store) = file_store();
        let prefs = Preferences {
            demo_mode_enabled: false,
            reduce_replay_motion: true,
            preferred_distance_unit: DistanceUnit::Imperial,
            home_timezone: Some("Asia/Singapore".into()),
            language: Some("ja".into()),
            replay_quality: Some(2),
            live_mode_enabled: true,
            live_interval_sec: 120,
            live_sound_enabled: true,
        };
        store.save(&prefs).unwrap();
        assert_eq!(store.load().unwrap(), prefs);

        // The temporary file is renamed away, and nothing token-shaped lands in
        // the file.
        let entries: Vec<_> = std::fs::read_dir(store.path().parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(entries, ["preferences.json"]);
        let text = std::fs::read_to_string(store.path()).unwrap();
        assert!(!text.to_lowercase().contains("token"), "{text}");

        // A store built on the same path reads the same values.
        let reopened = FilePreferencesStore::new(store.path());
        assert_eq!(reopened.load().unwrap(), prefs);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let (dir, _store) = file_store();
        let path = dir.path().join("preferences.json");
        std::fs::write(
            &path,
            r#"{"demoModeEnabled":false,"futureOption":42,"nested":{"a":1}}"#,
        )
        .unwrap();
        let prefs = FilePreferencesStore::new(&path).load().unwrap();
        assert!(!prefs.demo_mode_enabled);
        assert_eq!(prefs.preferred_distance_unit, DistanceUnit::Metric);
        assert_eq!(prefs.home_timezone, None);
    }

    #[test]
    fn a_corrupt_or_oversized_file_yields_defaults() {
        let (dir, _store) = file_store();
        let path = dir.path().join("preferences.json");
        for content in ["{not json", "", "\u{0}\u{1}\u{2}", "[]", "null"] {
            std::fs::write(&path, content).unwrap();
            assert_eq!(
                FilePreferencesStore::new(&path).load().unwrap(),
                Preferences::default(),
                "{content:?} should fall back to defaults"
            );
        }

        std::fs::write(&path, "x".repeat(MAX_PREFERENCES_BYTES as usize + 1)).unwrap();
        assert_eq!(
            FilePreferencesStore::new(&path).load().unwrap(),
            Preferences::default()
        );
    }

    #[test]
    fn a_failed_write_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let store = FilePreferencesStore::new(blocker.join("preferences.json"));
        assert!(store.save(&Preferences::default()).is_err());

        // Reading through the file is where the OSes really differ. Unix
        // reports ENOTDIR, which load surfaces as an error. Windows reports
        // ERROR_PATH_NOT_FOUND, the same code a config directory that does not
        // exist yet gives on first launch (`a_missing_parent_directory_*`), so
        // load cannot tell the two apart and yields defaults. The app reaches
        // the same state either way: it starts on defaults and the next save
        // fails, as asserted above.
        let loaded = store.load();
        if cfg!(windows) {
            assert_eq!(loaded.unwrap(), Preferences::default());
        } else {
            assert!(
                matches!(loaded, Err(PreferencesError::Unavailable(_))),
                "{loaded:?}"
            );
        }
    }

    #[test]
    fn a_failed_save_leaves_no_temporary_file() {
        let (dir, store) = file_store();
        // A directory where the file should be: the rename over it fails.
        std::fs::create_dir(store.path()).unwrap();
        assert!(store.save(&Preferences::default()).is_err());
        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(entries, ["preferences.json"]);
    }

    #[test]
    fn a_missing_parent_directory_yields_defaults_without_failing() {
        let dir = tempfile::tempdir().unwrap();
        let store = FilePreferencesStore::new(dir.path().join("absent").join("preferences.json"));
        assert_eq!(store.load().unwrap(), Preferences::default());
    }

    #[test]
    fn saving_creates_the_directory_and_restricts_the_file_on_unix() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("config").join("rowplay-qt");
        let store = FilePreferencesStore::new(nested.join("preferences.json"));
        store.save(&Preferences::default()).unwrap();
        assert!(nested.join("preferences.json").is_file());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            assert_eq!(
                std::fs::metadata(&nested).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                std::fs::metadata(nested.join("preferences.json"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn preferences_never_serialise_a_token_field() {
        let (_dir, store) = file_store();
        store.save(&Preferences::default()).unwrap();
        let text = std::fs::read_to_string(store.path()).unwrap();
        for forbidden in ["token", "secret", "bearer", "authorization"] {
            assert!(!text.to_lowercase().contains(forbidden), "{text}");
        }
    }
}
