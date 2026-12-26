// SPDX-License-Identifier: GPL-3.0-or-later
//! The log: the `tracing` events of the application and the messages of Qt.
//!
//! [`start`] sends each line to `rowplay-qt.log` in [`crate::paths::log_dir`]
//! and to standard error. A release build that starts from a desktop shows
//! no stderr, thus a bug report uses the file.
//!
//! The formatter redacts each line ([`rowplay_core::privacy::redact`]). It
//! also replaces the home directory with `~`, because a path in an error
//! message contains the account name.

use std::fmt;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use rolling_file::{BasicRollingFileAppender, RollingConditionBasic};
use rowplay_core::privacy::redact;
use rowplay_qtcore::QtMessages;
use tracing::level_filters::LevelFilter;
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{Targets, filter_fn};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{ChronoUtc, FormatTime};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;

/// The name of the current log file. Older files are `rowplay-qt.log.<n>`.
const LOG_FILE_NAME: &str = "rowplay-qt.log";
/// The size at which the current file rolls over (1 MiB).
const MAX_LOG_FILE_BYTES: u64 = 1024 * 1024;
/// The number of older files that the folder keeps.
const OLDER_LOG_FILES: usize = 4;

/// The target of an event whose text gets to standard error by a different
/// path. The panic hook uses it.
pub const FILE_ONLY: &str = "panic";

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Starts the log. If no log file is available, the lines go to standard
/// error only.
///
/// Qt sends its messages to the log until the caller drops the result. Keep
/// it longer than the Qt application object.
///
/// # Panics
///
/// On a second call.
#[must_use]
pub fn start() -> QtMessages {
    let opened = crate::paths::log_dir().and_then(|dir| Ok((open(&dir)?, dir)));
    let (file, error) = match opened {
        Ok((file, dir)) => {
            let _ = FOLDER.set(dir);
            (Some(file), None)
        }
        Err(error) => (None, Some(error)),
    };
    // The gate tests read stderr of a debug build.
    let stderr = cfg!(debug_assertions) || error.is_some() || io::stderr().is_terminal();
    // Qt and the default panic hook write their own lines to stderr.
    let only_ours =
        filter_fn(|event| event.target() != QtMessages::TARGET && event.target() != FILE_ONLY);
    tracing_subscriber::registry()
        .with(file.map(|file| lines(Mutex::new(file))))
        .with(stderr.then(|| lines(io::stderr).with_filter(only_ours)))
        .with(sources())
        .init();
    if let Some(error) = error {
        tracing::warn!("log file unavailable; logging to stderr only: {error}");
    }
    QtMessages::install()
}

/// Returns the folder of the log file, after [`start`] opened it.
#[must_use]
pub fn folder() -> Option<&'static Path> {
    FOLDER.get().map(PathBuf::as_path)
}

/// The sources of the log. The other crates are off: a crate can put the data
/// of the user in its events, for example the D-Bus messages of the keychain.
fn sources() -> Targets {
    Targets::new()
        .with_target("rowplay_app", LevelFilter::INFO)
        .with_target("rowplay_platform", LevelFilter::INFO)
        .with_target(FILE_ONLY, LevelFilter::INFO)
        .with_target(QtMessages::TARGET, LevelFilter::DEBUG)
}

/// Opens the log file in `dir`. A line goes to the file at once, thus the last
/// lines before a crash are in the file.
///
/// The appender creates each file with the default mode, thus the folder must
/// keep the other users out. It can exist with a different mode.
fn open(dir: &Path) -> io::Result<BasicRollingFileAppender> {
    crate::paths::create_private_dir(dir)?;
    crate::paths::restrict_permissions(dir, 0o700)?;
    BasicRollingFileAppender::new_with_buffer_capacity(
        dir.join(LOG_FILE_NAME),
        RollingConditionBasic::new().max_size(MAX_LOG_FILE_BYTES),
        OLDER_LOG_FILES,
        0,
    )
}

/// The layer that writes the lines to `writer`.
fn lines<S, W>(writer: W) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> tracing_subscriber::fmt::MakeWriter<'w> + 'static,
{
    tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(writer)
        .event_format(PrivateLine {
            home: rowplay_qtcore::standard_paths::home()
                .map(|home| home.to_string_lossy().into_owned())
                .filter(|home| home.len() > 1),
        })
}

/// The format `<UTC time> [LEVEL] [target] message`, without private data.
/// UTC gives no data about the location of the user.
struct PrivateLine {
    /// The home directory as text.
    home: Option<String>,
}

impl PrivateLine {
    fn scrub(&self, message: &str) -> String {
        let message = redact(message);
        match &self.home {
            Some(home) => message.replace(home, "~"),
            None => message,
        }
    }
}

impl<S, N> FormatEvent<S, N> for PrivateLine
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut message = String::new();
        context.format_fields(Writer::new(&mut message), event)?;
        ChronoUtc::new("%Y-%m-%dT%H:%M:%S%.3fZ".to_owned()).format_time(&mut writer)?;
        let metadata = event.metadata();
        writeln!(
            writer,
            " [{}] [{}] {}",
            metadata.level(),
            metadata.target(),
            self.scrub(&message)
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// Runs `log` with the log file in a new folder.
    fn logged(log: impl FnOnce()) -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().expect("temp dir");
        let dir = root.path().join("logs");
        let file = open(&dir).expect("open the log");
        let subscriber = tracing_subscriber::registry()
            .with(lines(Mutex::new(file)))
            .with(sources());
        tracing::subscriber::with_default(subscriber, log);
        (root, dir)
    }

    fn contents(dir: &Path) -> String {
        fs::read_to_string(dir.join(LOG_FILE_NAME)).expect("read the log")
    }

    #[test]
    fn a_line_has_utc_time_level_and_target() {
        let (_root, dir) = logged(|| tracing::warn!("detail fetch failed: {}", 7));
        let log = contents(&dir);
        let (time, rest) = log.split_once(' ').expect("a time");
        assert_eq!(
            rest,
            "[WARN] [rowplay_platform::logging::tests] detail fetch failed: 7\n"
        );
        assert_eq!(time.len(), "2026-12-02T13:45:03.123Z".len());
        chrono::DateTime::parse_from_rfc3339(time).expect("an RFC 3339 time");
        assert!(time.ends_with('Z'), "{time}");
    }

    #[test]
    fn a_line_has_no_token_and_no_home_directory() {
        let home = rowplay_qtcore::standard_paths::home().expect("a home directory");
        let path = home.join("workouts.sqlite");
        let (_root, dir) = logged(|| {
            tracing::error!(
                field = "abcdef1234567890abcdef1234567890",
                "Authorization: Bearer abcdef1234567890abcdef1234567890"
            );
            tracing::error!("cannot open {}", path.display());
        });
        let log = contents(&dir);
        assert!(!log.contains("abcdef1234567890"), "{log}");
        assert!(!log.contains(&*home.to_string_lossy()), "{log}");
        assert!(log.contains("cannot open ~"), "{log}");
    }

    /// `zbus` of the Linux keychain puts the D-Bus messages in its events.
    #[test]
    fn the_events_of_other_crates_are_off() {
        let (_root, dir) = logged(|| {
            tracing::error!(target: "zbus::connection", "a secret");
            tracing::debug!("a detail");
            tracing::debug!(target: "qt", "console.log");
        });
        let log = contents(&dir);
        assert!(log.ends_with("[DEBUG] [qt] console.log\n"), "{log}");
        assert_eq!(log.lines().count(), 1, "{log}");
    }

    #[test]
    fn five_files_of_one_mebibyte_stay() {
        let line = "x".repeat(1000);
        let (_root, dir) = logged(|| {
            for _ in 0..7 * 1024 {
                tracing::info!("{line}");
            }
        });
        let mut names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        let older = (1..=OLDER_LOG_FILES).map(|n| format!("{LOG_FILE_NAME}.{n}"));
        let expected: Vec<_> = std::iter::once(LOG_FILE_NAME.to_owned())
            .chain(older)
            .collect();
        assert_eq!(names, expected);
        for name in &names[1..] {
            let length = fs::metadata(dir.join(name)).unwrap().len();
            // The last line of a file can go over the limit.
            assert!(
                (MAX_LOG_FILE_BYTES..MAX_LOG_FILE_BYTES + 2048).contains(&length),
                "{name}: {length}"
            );
        }
        // No line is in two files.
        assert!(contents(&dir).lines().all(|text| text.ends_with(&line)));
    }

    /// A user can delete the files from the log folder while the app runs.
    #[test]
    fn a_deleted_older_file_does_not_stop_the_log() {
        let root = tempfile::tempdir().unwrap();
        let mut file = open(root.path()).unwrap();
        for _ in 0..3 {
            file.rollover().unwrap();
        }
        fs::remove_file(root.path().join("rowplay-qt.log.1")).unwrap();
        fs::remove_file(root.path().join("rowplay-qt.log.2")).unwrap();
        file.rollover().unwrap();
        assert!(root.path().join(LOG_FILE_NAME).exists());
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_open_the_folder() {
        use std::os::unix::fs::PermissionsExt;

        let (_root, dir) = logged(|| {});
        let mode = fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    /// The mode of the folder protects the first file and the file after a
    /// rollover.
    #[cfg(unix)]
    #[test]
    fn an_open_folder_becomes_private_before_the_first_line() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logs");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let mode = || fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        let mut file = open(&dir).unwrap();
        assert_eq!(mode(), 0o700);
        file.rollover().unwrap();
        assert!(dir.join("rowplay-qt.log.1").exists());
        assert_eq!(mode(), 0o700);
    }
}
