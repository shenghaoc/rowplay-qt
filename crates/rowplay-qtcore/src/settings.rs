// SPDX-License-Identifier: GPL-3.0-or-later
//! Settings that stay between two runs, from `QSettings`.

use std::path::Path;

use cxx::UniquePtr;

#[cxx::bridge(namespace = "rowplay")]
mod ffi {
    unsafe extern "C++" {
        include!("rowplay-qtcore/src/settings.h");

        type QSettings;

        fn settings_native() -> UniquePtr<QSettings>;
        fn settings_ini(path: &str) -> UniquePtr<QSettings>;
        fn settings_contains(settings: &QSettings, key: &str) -> bool;
        fn settings_bool(settings: &QSettings, key: &str) -> bool;
        fn settings_integer(settings: &QSettings, key: &str) -> i64;
        fn settings_text(settings: &QSettings, key: &str) -> String;
        fn settings_set_bool(settings: Pin<&mut QSettings>, key: &str, value: bool);
        fn settings_set_integer(settings: Pin<&mut QSettings>, key: &str, value: i64);
        fn settings_set_text(settings: Pin<&mut QSettings>, key: &str, value: &str);
        fn settings_remove(settings: Pin<&mut QSettings>, key: &str);
        fn settings_sync(settings: Pin<&mut QSettings>) -> i32;
        fn settings_status(settings: &QSettings) -> i32;
    }
}

/// The error of a [`Settings`]: the `QSettings::Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    /// Qt cannot read or write the settings.
    Access,
    /// The settings file is not an INI file.
    Format,
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SettingsError::Access => "the settings cannot be read or written",
            SettingsError::Format => "the settings have a wrong format",
        })
    }
}

impl std::error::Error for SettingsError {}

/// A `QSettings`. An absent key gives `None`.
pub struct Settings(UniquePtr<ffi::QSettings>);

impl Settings {
    /// Opens the settings of the application in the native store: the
    /// property list on macOS, the registry on Windows and
    /// `~/.config/<domain>/<name>.conf` on Linux
    /// ([`crate::standard_paths::set_application`]).
    #[must_use]
    pub fn native() -> Self {
        Settings(ffi::settings_native())
    }

    /// Opens the INI file at `path`.
    #[must_use]
    pub fn ini(path: &Path) -> Self {
        Settings(ffi::settings_ini(&path.to_string_lossy()))
    }

    /// Returns the result of the operations until now.
    pub fn status(&self) -> Result<(), SettingsError> {
        result(ffi::settings_status(&self.0))
    }

    /// Returns a Boolean value.
    #[must_use]
    pub fn bool(&self, key: &str) -> Option<bool> {
        self.contains(key).then(|| ffi::settings_bool(&self.0, key))
    }

    /// Returns an integer. A text that is not an integer gives 0.
    #[must_use]
    pub fn integer(&self, key: &str) -> Option<i64> {
        self.contains(key)
            .then(|| ffi::settings_integer(&self.0, key))
    }

    /// Returns a text.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<String> {
        self.contains(key).then(|| ffi::settings_text(&self.0, key))
    }

    /// Sets a Boolean value.
    pub fn set_bool(&mut self, key: &str, value: bool) {
        ffi::settings_set_bool(self.0.pin_mut(), key, value);
    }

    /// Sets an integer, or removes the key.
    pub fn set_integer(&mut self, key: &str, value: Option<i64>) {
        match value {
            Some(value) => ffi::settings_set_integer(self.0.pin_mut(), key, value),
            None => ffi::settings_remove(self.0.pin_mut(), key),
        }
    }

    /// Sets a text, or removes the key.
    pub fn set_text(&mut self, key: &str, value: Option<&str>) {
        match value {
            Some(value) => ffi::settings_set_text(self.0.pin_mut(), key, value),
            None => ffi::settings_remove(self.0.pin_mut(), key),
        }
    }

    /// Writes the changes to the store.
    pub fn sync(&mut self) -> Result<(), SettingsError> {
        result(ffi::settings_sync(self.0.pin_mut()))
    }

    fn contains(&self, key: &str) -> bool {
        ffi::settings_contains(&self.0, key)
    }
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings").finish_non_exhaustive()
    }
}

fn result(status: i32) -> Result<(), SettingsError> {
    match status {
        0 => Ok(()),
        2 => Err(SettingsError::Format),
        _ => Err(SettingsError::Access),
    }
}
