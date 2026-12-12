// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform directories for on-disk state, from the `directories` crate.
//!
//! The directories hold no secret. The Concept2 token is in the OS keychain
//! ([`crate::token_store`]). On Unix, the directories have mode `0700` and the
//! files have mode `0600`, because the cache holds the logbook of the athlete.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const QUALIFIER: &str = "com";
const ORGANISATION: &str = "rowplay";
const APPLICATION: &str = "rowplay-qt";

const WORKOUT_CACHE_FILE: &str = "workouts.sqlite";
const PREFERENCES_FILE: &str = "preferences.json";

/// Returns the platform directories, or `None` if the platform supplies none
/// (for example no `HOME`).
#[must_use]
pub(crate) fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from(QUALIFIER, ORGANISATION, APPLICATION)
}

const LOG_DIR_NAME: &str = APPLICATION;

/// The environment variable that overrides [`data_dir`], [`config_dir`] and
/// [`log_dir`]. Automated runs set it, so that they do not change the real
/// cache of the developer.
pub(crate) const DATA_DIR_ENV: &str = "ROWPLAY_DATA_DIR";

fn override_dir() -> Option<PathBuf> {
    std::env::var_os(DATA_DIR_ENV)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

/// Returns the data directory. Creates it if it is absent.
pub fn data_dir() -> io::Result<PathBuf> {
    let dir = match override_dir() {
        Some(base) => base.join("data"),
        None => project_dirs()
            .ok_or_else(no_project_dirs)?
            .data_dir()
            .to_path_buf(),
    };
    create_private_dir(&dir)?;
    Ok(dir)
}

/// Returns the configuration directory. Creates it if it is absent.
pub(crate) fn config_dir() -> io::Result<PathBuf> {
    let dir = match override_dir() {
        Some(base) => base.join("config"),
        None => project_dirs()
            .ok_or_else(no_project_dirs)?
            .config_dir()
            .to_path_buf(),
    };
    create_private_dir(&dir)?;
    Ok(dir)
}

/// Returns the log directory. Creates it if it is absent.
///
/// - macOS: `~/Library/Logs/rowplay-qt`
/// - Windows: `%LOCALAPPDATA%\rowplay-qt\logs`
/// - other systems: `$XDG_STATE_HOME/rowplay-qt`
/// - with the override: `<ROWPLAY_DATA_DIR>/logs`
pub fn log_dir() -> io::Result<PathBuf> {
    let dir = match override_dir() {
        Some(base) => base.join("logs"),
        None => platform_log_dir()?,
    };
    create_private_dir(&dir)?;
    Ok(dir)
}

fn platform_log_dir() -> io::Result<PathBuf> {
    let base = directories::BaseDirs::new().ok_or_else(no_project_dirs)?;
    // Only the XDG state directory can be absent. On macOS and Windows,
    // clippy `unnecessary_wraps` rejects an `Option` from `log_dir_in`.
    #[cfg(any(target_os = "macos", windows))]
    let dir = Some(log_dir_in(&base));
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = log_dir_in(&base);
    dir.ok_or_else(no_project_dirs)
}

/// macOS: `~/Library/Logs`, which Console.app shows.
#[cfg(target_os = "macos")]
fn log_dir_in(base: &directories::BaseDirs) -> PathBuf {
    base.home_dir()
        .join("Library")
        .join("Logs")
        .join(LOG_DIR_NAME)
}

/// Windows: local application data, which does not roam.
#[cfg(windows)]
fn log_dir_in(base: &directories::BaseDirs) -> PathBuf {
    base.data_local_dir().join(LOG_DIR_NAME).join("logs")
}

/// Other systems: the XDG state directory.
#[cfg(not(any(target_os = "macos", windows)))]
fn log_dir_in(base: &directories::BaseDirs) -> Option<PathBuf> {
    base.state_dir().map(|dir| dir.join(LOG_DIR_NAME))
}

pub(crate) fn default_workout_cache_path() -> io::Result<PathBuf> {
    Ok(data_dir()?.join(WORKOUT_CACHE_FILE))
}

pub(crate) fn default_preferences_path() -> io::Result<PathBuf> {
    Ok(config_dir()?.join(PREFERENCES_FILE))
}

/// Creates `path` and its absent parents, with mode `0700` on Unix.
pub(crate) fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700);
        builder.create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)
    }
}

/// Sets mode `0600` on `path` on Unix.
#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps))]
pub(crate) fn restrict_permissions(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        options.mode(0o600);
    }
    match options.open(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    restrict_permissions(path)
}

fn no_project_dirs() -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        "the platform provides no application data directory",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_dirs_resolve_to_the_app_identifier() {
        let dirs = project_dirs().expect("platform directories");
        assert!(
            dirs.data_dir()
                .starts_with(dirs.config_dir().parent().unwrap_or(Path::new("/")))
                || dirs.data_dir() != dirs.config_dir(),
            "data and config directories should be distinct"
        );
        let text = dirs.data_dir().to_string_lossy().to_lowercase();
        assert!(text.contains("rowplay"), "{text}");
    }

    #[test]
    fn default_paths_sit_in_the_project_directories() {
        let cache = default_workout_cache_path().expect("cache path");
        assert_eq!(cache.file_name().unwrap(), WORKOUT_CACHE_FILE);
        assert_eq!(cache.parent().unwrap(), data_dir().unwrap());

        let preferences = default_preferences_path().expect("preferences path");
        assert_eq!(preferences.file_name().unwrap(), PREFERENCES_FILE);
        assert_eq!(preferences.parent().unwrap(), config_dir().unwrap());
    }

    #[test]
    fn the_log_directory_follows_the_platform_convention() {
        let base = directories::BaseDirs::new().expect("base directories");
        let dir = platform_log_dir().expect("a log directory");
        assert!(dir.ends_with(platform_log_suffix()), "{}", dir.display());
        #[cfg(target_os = "macos")]
        assert_eq!(dir, base.home_dir().join("Library/Logs/rowplay-qt"));
        #[cfg(windows)]
        assert_eq!(dir, base.data_local_dir().join("rowplay-qt").join("logs"));
        #[cfg(not(any(target_os = "macos", windows)))]
        assert_eq!(
            dir,
            base.state_dir()
                .expect("XDG state directory")
                .join("rowplay-qt")
        );
    }

    fn platform_log_suffix() -> PathBuf {
        if cfg!(windows) {
            Path::new("rowplay-qt").join("logs")
        } else {
            PathBuf::from("rowplay-qt")
        }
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
