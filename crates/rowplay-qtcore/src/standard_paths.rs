// SPDX-License-Identifier: GPL-3.0-or-later
//! The directories of the platform, from `QStandardPaths`.

use std::path::PathBuf;

#[cxx::bridge(namespace = "rowplay")]
mod ffi {
    unsafe extern "C++" {
        include!("rowplay-qtcore/src/standard_paths.h");

        fn set_application(name: &str, domain: &str);
        fn home_location() -> String;
        fn app_local_data_location() -> String;
        fn state_location() -> String;
    }
}

/// Sets the names from which Qt makes the directories of the application and
/// the place of its [`crate::Settings`]. Call it before each of these. Qt
/// permits the call before the application object exists.
pub fn set_application(name: &str, domain: &str) {
    ffi::set_application(name, domain);
}

/// Returns the home directory of the user.
#[must_use]
pub fn home() -> Option<PathBuf> {
    path(ffi::home_location())
}

/// Returns the directory for the data of the application on this computer
/// (`AppLocalDataLocation`).
#[must_use]
pub fn app_local_data() -> Option<PathBuf> {
    path(ffi::app_local_data_location())
}

/// Returns the directory for the state of the application (`StateLocation`).
#[must_use]
pub fn state() -> Option<PathBuf> {
    path(ffi::state_location())
}

/// Qt gives an empty text for a location that the platform does not have.
fn path(text: String) -> Option<PathBuf> {
    (!text.is_empty()).then(|| PathBuf::from(text))
}
