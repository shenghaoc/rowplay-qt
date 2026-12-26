// SPDX-License-Identifier: GPL-3.0-or-later
//! Durable user preferences. They do not hold credentials.
//!
//! [`SettingsPreferencesStore`] is the production store: the `QSettings` of
//! the application.

use std::sync::Mutex;

use rowplay_core::models::DistanceUnit;
use rowplay_qtcore::{Settings, SettingsError};

use crate::paths;

/// The preferences that the app keeps between launches. There is no token
/// field: the token is only in the [`crate::token_store::TokenStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    /// Shows demo workouts when the cache is empty.
    pub demo_mode_enabled: bool,
    /// Stops articulation and camera smoothing in the replay.
    pub reduce_replay_motion: bool,
    /// Distance display unit.
    pub preferred_distance_unit: DistanceUnit,
    /// IANA home time zone for calendar buckets.
    pub home_timezone: Option<String>,
    /// UI language code (`en`, `zh`, `de`, `es`, `fr`, `ja`). `None` means `en`.
    pub language: Option<String>,
    /// Replay quality tier (0 Low, 1 Medium, 2 High, 3 Ultra). `None` means
    /// Medium.
    pub replay_quality: Option<u8>,
    /// Live mode is on.
    pub live_mode_enabled: bool,
    /// Live-mode interval in seconds (30, 60, 120 or 300).
    pub live_interval_sec: u32,
    /// Live mode plays a chime for a new workout.
    pub live_sound_enabled: bool,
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
            live_interval_sec: 60,
            live_sound_enabled: false,
        }
    }
}

impl Preferences {
    /// Reads the preferences. An absent value, and a value that is not
    /// possible, gives the default.
    fn read(settings: &Settings) -> Self {
        let default = Preferences::default();
        Preferences {
            demo_mode_enabled: settings
                .bool("demoModeEnabled")
                .unwrap_or(default.demo_mode_enabled),
            reduce_replay_motion: settings
                .bool("reduceReplayMotion")
                .unwrap_or(default.reduce_replay_motion),
            preferred_distance_unit: settings
                .text("preferredDistanceUnit")
                .and_then(|unit| unit.parse().ok())
                .unwrap_or(default.preferred_distance_unit),
            home_timezone: settings.text("homeTimezone"),
            language: settings.text("language"),
            replay_quality: settings
                .integer("replayQuality")
                .and_then(|tier| tier.try_into().ok()),
            live_mode_enabled: settings
                .bool("liveModeEnabled")
                .unwrap_or(default.live_mode_enabled),
            live_interval_sec: settings
                .integer("liveIntervalSec")
                .and_then(|seconds| seconds.try_into().ok())
                .unwrap_or(default.live_interval_sec),
            live_sound_enabled: settings
                .bool("liveSoundEnabled")
                .unwrap_or(default.live_sound_enabled),
        }
    }

    fn write(&self, settings: &mut Settings) {
        settings.set_bool("demoModeEnabled", self.demo_mode_enabled);
        settings.set_bool("reduceReplayMotion", self.reduce_replay_motion);
        settings.set_text(
            "preferredDistanceUnit",
            Some(self.preferred_distance_unit.into()),
        );
        settings.set_text("homeTimezone", self.home_timezone.as_deref());
        settings.set_text("language", self.language.as_deref());
        settings.set_integer("replayQuality", self.replay_quality.map(i64::from));
        settings.set_bool("liveModeEnabled", self.live_mode_enabled);
        settings.set_integer("liveIntervalSec", Some(self.live_interval_sec.into()));
        settings.set_bool("liveSoundEnabled", self.live_sound_enabled);
    }
}

/// The store did not read or write.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("preferences unavailable: {0}")]
pub struct PreferencesError(#[from] SettingsError);

/// Storage for [`Preferences`].
pub trait PreferencesStore: Send + Sync {
    /// Loads the preferences, or the defaults if the store is empty.
    fn load(&self) -> Result<Preferences, PreferencesError>;
    /// Saves the preferences.
    fn save(&self, preferences: &Preferences) -> Result<(), PreferencesError>;
}

/// An in-memory store for tests.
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

/// The preferences in the `QSettings` of the application: the property list
/// on macOS, the registry on Windows and a file in `~/.config` on Linux.
/// Automated runs use an INI file below `ROWPLAY_DATA_DIR`.
///
/// Qt replaces a file in one step, so that a crash cannot leave a truncated
/// file. Each call opens the settings, because a `QSettings` belongs to one
/// thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct SettingsPreferencesStore;

impl SettingsPreferencesStore {
    fn open() -> Result<Settings, SettingsError> {
        match paths::override_dir() {
            Some(base) => Settings::ini(&base.join("preferences.ini")),
            None => Ok(Settings::native()),
        }
    }
}

impl PreferencesStore for SettingsPreferencesStore {
    fn load(&self) -> Result<Preferences, PreferencesError> {
        load(Self::open)
    }

    fn save(&self, preferences: &Preferences) -> Result<(), PreferencesError> {
        save(Self::open, preferences)
    }
}

fn load(
    open: impl Fn() -> Result<Settings, SettingsError>,
) -> Result<Preferences, PreferencesError> {
    let settings = open()?;
    let preferences = Preferences::read(&settings);
    // After the read, because Qt finds a wrong line only when it reads it.
    settings.status()?;
    Ok(preferences)
}

fn save(
    open: impl Fn() -> Result<Settings, SettingsError>,
    preferences: &Preferences,
) -> Result<(), PreferencesError> {
    let mut settings = open()?;
    preferences.write(&mut settings);
    match settings.sync() {
        // The status of a corrupt file stays after Qt replaced the file. Read
        // the new file.
        Err(SettingsError::Format) => load(open).map(drop),
        written => Ok(written?),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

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

    fn settings_file() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("preferences.ini");
        (dir, path)
    }

    fn load_file(path: &Path) -> Result<Preferences, PreferencesError> {
        load(|| Settings::ini(path))
    }

    #[test]
    fn a_missing_file_yields_defaults_without_failing() {
        let (_dir, path) = settings_file();
        assert_eq!(load_file(&path), Ok(Preferences::default()));
    }

    #[test]
    fn round_trips_through_the_settings_file() {
        let (_dir, path) = settings_file();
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
        save(|| Settings::ini(&path), &prefs).unwrap();
        assert_eq!(load_file(&path), Ok(prefs));

        // The file has no token and no temporary file next to it.
        let text = std::fs::read_to_string(&path).unwrap().to_lowercase();
        for forbidden in ["token", "secret", "bearer", "authorization"] {
            assert!(!text.contains(forbidden), "{text}");
        }
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["preferences.ini"]);

        // `None` removes the value.
        save(|| Settings::ini(&path), &Preferences::default()).unwrap();
        assert_eq!(load_file(&path), Ok(Preferences::default()));
    }

    #[test]
    fn a_value_that_is_not_possible_gives_its_default() {
        let (dir, _) = settings_file();
        let path = dir.path().join("preferences.ini");
        std::fs::write(
            &path,
            "[General]\ndemoModeEnabled=false\npreferredDistanceUnit=cubits\n\
             replayQuality=-1\nliveIntervalSec=-5\nother=42\n",
        )
        .unwrap();
        assert_eq!(
            load_file(&path),
            Ok(Preferences {
                demo_mode_enabled: false,
                ..Preferences::default()
            })
        );
    }

    #[test]
    fn a_replay_quality_that_is_not_a_number_is_not_the_low_tier() {
        for (text, tier) in [
            ("garbage", None),
            ("", None),
            ("0", Some(0)),
            ("3", Some(3)),
        ] {
            let (dir, _) = settings_file();
            let path = dir.path().join("preferences.ini");
            std::fs::write(&path, format!("[General]\nreplayQuality={text}\n")).unwrap();
            assert_eq!(load_file(&path).unwrap().replay_quality, tier, "{text:?}");
        }
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_the_next_save_replaces_it() {
        let (dir, _) = settings_file();
        let path = dir.path().join("preferences.ini");
        for text in [
            "[General\nnot an INI file",
            // The wrong line comes after a good one.
            "[General]\ndemoModeEnabled=false\nbroken\n",
        ] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(
                load_file(&path),
                Err(PreferencesError(SettingsError::Format)),
                "{text:?}"
            );
            save(|| Settings::ini(&path), &Preferences::default()).unwrap();
            assert_eq!(load_file(&path), Ok(Preferences::default()), "{text:?}");
        }
    }

    /// Qt would use a different path, which a second folder can also give.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_path_that_is_not_unicode_is_an_error() {
        use std::os::unix::ffi::OsStrExt;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(std::ffi::OsStr::from_bytes(b"data\xff"));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("preferences.ini");
        let error = Err(PreferencesError(SettingsError::Path));
        assert_eq!(load_file(&path), error);
        assert_eq!(
            save(|| Settings::ini(&path), &Preferences::default()),
            error.map(drop)
        );
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_write_is_an_error_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        // A directory where the file should be.
        let path = dir.path().join("preferences.ini");
        std::fs::create_dir(&path).unwrap();
        assert_eq!(
            save(|| Settings::ini(&path), &Preferences::default()),
            Err(PreferencesError(SettingsError::Access))
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
