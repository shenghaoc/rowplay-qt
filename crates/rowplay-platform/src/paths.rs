// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform directories for on-disk state, from `QStandardPaths`.
//!
//! The directories hold no secret. The Concept2 token is in the OS keychain
//! ([`crate::token_store`]). On Unix, the directories have mode `0700` and the
//! files have mode `0600`, because the cache holds the logbook of the athlete.
//! Qt owns the settings file ([`crate::preferences`]).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rowplay_qtcore::standard_paths;

const WORKOUT_CACHE_FILE: &str = "workouts.sqlite";

/// The environment variable that puts all state below one directory: the
/// data, the log and the preferences. Automated runs set it, so that they do
/// not change the real cache of the developer.
pub(crate) const DATA_DIR_ENV: &str = "ROWPLAY_DATA_DIR";

/// Returns the directory of [`DATA_DIR_ENV`], if it is set.
pub(crate) fn override_dir() -> Option<PathBuf> {
    std::env::var_os(DATA_DIR_ENV)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

/// Returns the data directory. Creates it if it is absent.
pub fn data_dir() -> io::Result<PathBuf> {
    created(
        override_dir().map_or_else(standard_paths::app_local_data, |base| {
            Some(base.join("data"))
        }),
    )
}

/// Returns the log directory. Creates it if it is absent.
///
/// - macOS: `~/Library/Logs/rowplay-qt`, which Console.app shows. Qt has no
///   location for logs.
/// - Windows and other systems: the state directory of Qt
/// - with the override: `<ROWPLAY_DATA_DIR>/logs`
pub fn log_dir() -> io::Result<PathBuf> {
    created(override_dir().map_or_else(platform_log_dir, |base| Some(base.join("logs"))))
}

fn platform_log_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        standard_paths::home().map(|home| home.join("Library/Logs/rowplay-qt"))
    } else {
        standard_paths::state()
    }
}

fn created(dir: Option<PathBuf>) -> io::Result<PathBuf> {
    let dir = dir.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "the platform provides no application data directory",
        )
    })?;
    create_private_dir(&dir)?;
    Ok(dir)
}

pub(crate) fn default_workout_cache_path() -> io::Result<PathBuf> {
    Ok(data_dir()?.join(WORKOUT_CACHE_FILE))
}

/// Creates `path` and its absent parents, with mode `0700` on Unix.
pub(crate) fn create_private_dir(path: &Path) -> io::Result<()> {
    cfg_select! {
        unix => {
            use std::os::unix::fs::DirBuilderExt;

            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            builder.create(path)
        }
        _ => {
            fs::create_dir_all(path)
        }
    }
}

/// Sets `mode` on `path` on Unix.
#[cfg_attr(
    not(unix),
    expect(
        clippy::unnecessary_wraps,
        reason = "only the Unix build sets a mode, which can fail"
    )
)]
pub(crate) fn restrict_permissions(path: &Path, mode: u32) -> io::Result<()> {
    cfg_select! {
        unix => {
            use std::os::unix::fs::PermissionsExt;

            fs::set_permissions(path, fs::Permissions::from_mode(mode))
        }
        _ => {
            let _ = (path, mode);
            Ok(())
        }
    }
}

/// Creates `path` with mode `0600` on Unix, or restricts a file that exists.
/// Call it before a library (SQLite) creates the file with default
/// permissions.
pub(crate) fn ensure_private_file(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        create_private_dir(parent)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    cfg_select! {
        unix => {
            use std::os::unix::fs::OpenOptionsExt;

            options.mode(0o600);
        }
        _ => {}
    }
    match options.open(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    restrict_permissions(path, 0o600)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names go into the paths. No other test of this crate sets them.
    #[test]
    fn the_directories_have_the_name_of_the_application() {
        standard_paths::set_application("rowplay-qt", "shenghaoc.github.io");
        let data = standard_paths::app_local_data().expect("a data directory");
        let logs = platform_log_dir().expect("a log directory");
        let home = standard_paths::home().expect("a home directory");
        assert_eq!(home, std::env::home_dir().expect("a home directory"));
        assert_ne!(data, logs);
        // Qt ignores an empty and a relative path, as the XDG rules tell it.
        let base = |name: &str, default: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(default))
        };
        let expected = if cfg!(target_os = "macos") {
            [
                home.join("Library/Application Support/rowplay-qt"),
                home.join("Library/Logs/rowplay-qt"),
            ]
        } else if cfg!(windows) {
            let local = base("LOCALAPPDATA", "AppData/Local").join("rowplay-qt");
            [local.clone(), local.join("State")]
        } else {
            [
                base("XDG_DATA_HOME", ".local/share").join("rowplay-qt"),
                base("XDG_STATE_HOME", ".local/state").join("rowplay-qt"),
            ]
        };
        assert_eq!([data, logs], expected);
    }

    #[test]
    fn private_files_and_directories_are_owner_only_on_unix() {
        let root = tempfile::tempdir().expect("temp dir");
        let dir = root.path().join("nested").join("data");
        create_private_dir(&dir).expect("create dir");
        assert!(dir.is_dir());

        let file = dir.join("workouts.sqlite");
        ensure_private_file(&file).expect("create file");
        assert!(file.is_file());
        ensure_private_file(&file).expect("existing file");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            assert_eq!(
                fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
                0o700,
                "directory mode"
            );
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600,
                "file mode"
            );

            fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
            ensure_private_file(&file).unwrap();
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600,
                "existing file mode"
            );
        }
    }
}
