// SPDX-License-Identifier: GPL-3.0-or-later
//! Log sinks. `rowplay_core::privacy` redacts each line before it comes here.
//!
//! The sink ([`logger`]) writes each line to standard error. After
//! [`init_file_log`], it also writes to `rowplay-qt.log` in
//! [`crate::paths::log_dir`]. A release build that starts from a desktop shows
//! no stderr, thus a bug report uses the file. Qt and QML messages are not
//! in the file (tracked in #172).
//!
//! The sink replaces the home directory with `~` in each line, because a path
//! in an error message contains the account name.

use std::fs::{self, File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use chrono::{SecondsFormat, Utc};
use rowplay_core::privacy::{LogLevel, LogSink, PrivacySafeLogger};

/// The name of the current log file. Older files are `rowplay-qt.<n>.log`.
pub const LOG_FILE_NAME: &str = "rowplay-qt.log";
/// The size at which the current file rotates (1 MiB).
pub const MAX_LOG_FILE_BYTES: u64 = 1024 * 1024;
/// The number of log files that the folder keeps, with the current file.
pub const KEPT_LOG_FILES: usize = 5;

const LOG_STEM: &str = "rowplay-qt";
const LOG_EXTENSION: &str = "log";

/// Writes redacted lines to standard error.
#[derive(Debug, Default, Clone, Copy)]
pub struct StderrSink;

impl LogSink for StderrSink {
    fn write(&self, level: LogLevel, category: &str, message: &str) {
        eprintln!("[{}] [{category}] {message}", level.as_str());
    }
}

/// A log file that rotates at a size limit and keeps a fixed number of files.
/// Each line is one write, so that two processes interleave lines, not bytes.
#[derive(Debug)]
pub struct RotatingFile {
    dir: PathBuf,
    max_bytes: u64,
    keep: usize,
    file: Mutex<Option<File>>,
}

impl RotatingFile {
    /// Opens or creates [`LOG_FILE_NAME`] in `dir` for append. `keep` counts
    /// all files and is 1 at minimum.
    pub fn open(dir: &Path, max_bytes: u64, keep: usize) -> io::Result<Self> {
        crate::paths::create_private_dir(dir)?;
        let rotating = RotatingFile {
            dir: dir.to_path_buf(),
            max_bytes,
            keep: keep.max(1),
            file: Mutex::new(None),
        };
        *rotating.file.lock().expect("log file lock") = Some(rotating.open_current()?);
        Ok(rotating)
    }

    /// Returns the path of the current file.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.dir.join(LOG_FILE_NAME)
    }

    /// Returns the path of older file `index`. Index `0` is the current file.
    #[must_use]
    pub fn rotated_path(&self, index: usize) -> PathBuf {
        if index == 0 {
            self.path()
        } else {
            self.dir.join(format!("{LOG_STEM}.{index}.{LOG_EXTENSION}"))
        }
    }

    /// Appends `line` and a newline. Rotates first if the line makes the file
    /// larger than the limit.
    pub fn append_line(&self, line: &str) -> io::Result<()> {
        // The log must not panic on a poisoned lock: the panic hook uses it.
        let mut guard = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes = line.len() as u64 + 1;
        // Read the real file length. A second instance of the app can append
        // to the same file.
        let length = match guard.as_ref() {
            Some(file) => file.metadata()?.len(),
            None => 0,
        };
        if guard.is_none() || (length > 0 && length + bytes > self.max_bytes) {
            // Close the handle first. Windows renames an open file only if
            // all handles permit it.
            *guard = None;
            *guard = Some(self.rotate()?);
        }
        let file = guard.as_mut().expect("an open log file");
        let mut buffer = String::with_capacity(line.len() + 1);
        buffer.push_str(line);
        buffer.push('\n');
        file.write_all(buffer.as_bytes())
    }

    /// Moves each file one place older and opens a new current file. If a
    /// rename fails (on Windows, a file that is open in a different process),
    /// it empties the current file.
    fn rotate(&self) -> io::Result<File> {
        let shifted = (1..self.keep).rev().try_for_each(|index| {
            let from = self.rotated_path(index - 1);
            let to = self.rotated_path(index);
            match fs::rename(&from, &to) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        });
        if self.keep == 1 || shifted.is_err() {
            self.empty_current()?;
        }
        self.open_current()
    }

    /// Empties the current file through a second handle. On Windows,
    /// `set_len` fails on an append handle, which has no `FILE_WRITE_DATA`.
    fn empty_current(&self) -> io::Result<()> {
        self.open_with(private_options().create(true).write(true))?
            .set_len(0)
    }

    fn open_current(&self) -> io::Result<File> {
        self.open_with(private_options().create(true).append(true))
    }

    fn open_with(&self, options: &OpenOptions) -> io::Result<File> {
        let path = self.path();
        let file = options.open(&path)?;
        crate::paths::restrict_permissions(&path)?;
        Ok(file)
    }
}

fn private_options() -> OpenOptions {
    let options = OpenOptions::new();
    #[cfg(unix)]
    let options = {
        use std::os::unix::fs::OpenOptionsExt;

        let mut options = options;
        options.mode(0o600);
        options
    };
    options
}

/// The process-wide sink of [`logger`].
struct AppSink {
    file: OnceLock<RotatingFile>,
    /// The home directory as text.
    home: OnceLock<Option<String>>,
    echo_stderr: AtomicBool,
    /// Set after the first failed file write, so that stderr reports it one
    /// time only.
    write_failed: AtomicBool,
}

impl AppSink {
    const fn new() -> Self {
        AppSink {
            file: OnceLock::new(),
            home: OnceLock::new(),
            echo_stderr: AtomicBool::new(true),
            write_failed: AtomicBool::new(false),
        }
    }

    fn home(&self) -> Option<&str> {
        self.home
            .get_or_init(|| {
                directories::BaseDirs::new()
                    .map(|base| base.home_dir().to_string_lossy().into_owned())
                    .filter(|home| home.len() > 1)
            })
            .as_deref()
    }

    fn emit(&self, level: LogLevel, category: &str, message: &str, echo: bool) {
        let message = scrub_home(message, self.home());
        if echo {
            eprintln!("[{}] [{category}] {message}", level.as_str());
        }
        if let Some(file) = self.file.get() {
            let line = format_line(&Utc::now(), level, category, &message);
            if let Err(error) = file.append_line(&line) {
                if !self.write_failed.swap(true, Ordering::Relaxed) {
                    eprintln!("[WARN] [logging] could not write the log file: {error}");
                }
            }
        }
    }
}

impl LogSink for AppSink {
    fn write(&self, level: LogLevel, category: &str, message: &str) {
        self.emit(
            level,
            category,
            message,
            self.echo_stderr.load(Ordering::Relaxed),
        );
    }
}

static SINK: AppSink = AppSink::new();

/// Writes to the log file only. It is for a line that a different component
/// prints to stderr, for example the panic hook.
struct FileOnlySink;

impl LogSink for FileOnlySink {
    fn write(&self, level: LogLevel, category: &str, message: &str) {
        SINK.emit(level, category, message, false);
    }
}

static FILE_ONLY: FileOnlySink = FileOnlySink;

/// Returns a privacy-safe logger for `category` that writes to the app sink.
#[must_use]
pub fn logger(category: &str) -> PrivacySafeLogger<'static> {
    PrivacySafeLogger::new(category, &SINK)
}

/// Returns a privacy-safe logger for `category` that writes to the log file
/// only. Use it for lines that get to stderr by a different path.
#[must_use]
pub fn file_logger(category: &str) -> PrivacySafeLogger<'static> {
    PrivacySafeLogger::new(category, &FILE_ONLY)
}

/// The lines that also go to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StderrEcho {
    /// All lines. Debug builds use it, and the gate tests read stderr.
    Always,
    /// Lines only if standard error is a terminal. Release builds use it.
    WhenTerminal,
}

/// Opens the log file in `dir` and returns its path. Before a success, lines
/// go to standard error only. A second call keeps the first file.
pub fn init_file_log(dir: &Path, echo: StderrEcho) -> io::Result<PathBuf> {
    if SINK.file.get().is_none() {
        let file = RotatingFile::open(dir, MAX_LOG_FILE_BYTES, KEPT_LOG_FILES)?;
        let _ = SINK.file.set(file);
    }
    let echo_stderr = match echo {
        StderrEcho::Always => true,
        StderrEcho::WhenTerminal => io::stderr().is_terminal(),
    };
    SINK.echo_stderr.store(echo_stderr, Ordering::Relaxed);
    Ok(SINK.file.get().expect("log file opened").path())
}

/// Returns the path of the current log file, after [`init_file_log`].
#[must_use]
pub fn log_file_path() -> Option<PathBuf> {
    SINK.file.get().map(RotatingFile::path)
}

/// Formats one line: UTC time to the millisecond, level, category, message.
/// UTC gives no data about the location of the user.
fn format_line(
    now: &chrono::DateTime<Utc>,
    level: LogLevel,
    category: &str,
    message: &str,
) -> String {
    format!(
        "{} [{}] [{category}] {message}",
        now.to_rfc3339_opts(SecondsFormat::Millis, true),
        level.as_str()
    )
}

fn scrub_home(message: &str, home: Option<&str>) -> String {
    match home {
        Some(home) if message.contains(home) => message.replace(home, "~"),
        _ => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logger_can_be_constructed_and_used() {
        let log = logger("test");
        log.warn("smoke", &[&"abcdef1234567890abcdef1234567890"]);
        log.error("smoke", &[]);
    }

    fn contents(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn lines_are_appended_whole() {
        let root = tempfile::tempdir().expect("temp dir");
        let file = RotatingFile::open(root.path(), 1024, 3).expect("open");
        file.append_line("first").unwrap();
        file.append_line("second").unwrap();
        assert_eq!(contents(&file.path()), "first\nsecond\n");
        assert_eq!(file.path().file_name().unwrap(), LOG_FILE_NAME);

        drop(file);
        let file = RotatingFile::open(root.path(), 1024, 3).expect("reopen");
        file.append_line("third").unwrap();
        assert_eq!(contents(&file.path()), "first\nsecond\nthird\n");
    }

    #[test]
    fn files_roll_over_at_the_cap_and_only_the_newest_are_kept() {
        let root = tempfile::tempdir().expect("temp dir");
        // Lines of 10 bytes and a limit of 25 bytes give two lines per file.
        let file = RotatingFile::open(root.path(), 25, 3).expect("open");
        for index in 0..9 {
            file.append_line(&format!("line {index:04}")).unwrap();
        }
        assert_eq!(contents(&file.rotated_path(0)), "line 0008\n");
        assert_eq!(contents(&file.rotated_path(1)), "line 0006\nline 0007\n");
        assert_eq!(contents(&file.rotated_path(2)), "line 0004\nline 0005\n");
        assert!(!file.rotated_path(3).exists(), "a fourth file was kept");
        assert_eq!(
            file.rotated_path(2).file_name().unwrap(),
            "rowplay-qt.2.log"
        );
        let names: Vec<_> = fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
    }

    #[test]
    fn a_line_over_the_cap_gets_a_file_of_its_own() {
        let root = tempfile::tempdir().expect("temp dir");
        let file = RotatingFile::open(root.path(), 8, 2).expect("open");
        file.append_line("ab").unwrap();
        file.append_line("a line longer than the cap").unwrap();
        assert_eq!(
            contents(&file.rotated_path(0)),
            "a line longer than the cap\n"
        );
        assert_eq!(contents(&file.rotated_path(1)), "ab\n");
        file.append_line("cd").unwrap();
        assert_eq!(contents(&file.rotated_path(0)), "cd\n");
    }

    #[test]
    fn keeping_one_file_empties_it_instead() {
        let root = tempfile::tempdir().expect("temp dir");
        let file = RotatingFile::open(root.path(), 12, 1).expect("open");
        file.append_line("12345").unwrap();
        file.append_line("67890").unwrap();
        file.append_line("abcde").unwrap();
        assert_eq!(contents(&file.path()), "abcde\n");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    /// On Windows, a rename fails for a log that a different process holds
    /// open without delete sharing.
    #[cfg(windows)]
    #[test]
    fn a_log_held_open_elsewhere_is_emptied_instead_of_renamed() {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_WRITE: u32 = 0x2;

        let root = tempfile::tempdir().expect("temp dir");
        let file = RotatingFile::open(root.path(), 12, 3).expect("open");
        file.append_line("12345").unwrap();
        file.append_line("67890").unwrap();
        let held = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(file.path())
            .expect("hold the log open");
        assert!(
            fs::rename(file.path(), file.rotated_path(1)).is_err(),
            "the held file must refuse a rename for this test to mean anything"
        );
        file.append_line("abcde").unwrap();
        file.append_line("f").unwrap();
        assert_eq!(contents(&file.path()), "abcde\nf\n");
        assert!(!file.rotated_path(1).exists());
        drop(held);
    }

    #[test]
    fn the_shipped_cap_is_one_mebibyte_and_five_files() {
        assert_eq!(MAX_LOG_FILE_BYTES, 1_048_576);
        assert_eq!(KEPT_LOG_FILES, 5);
    }

    #[test]
    fn seven_mebibytes_leave_five_files_under_the_shipped_cap() {
        let root = tempfile::tempdir().expect("temp dir");
        let file =
            RotatingFile::open(root.path(), MAX_LOG_FILE_BYTES, KEPT_LOG_FILES).expect("open");
        let line = "x".repeat(999);
        for _ in 0..7 * 1_048_576 / 1000 {
            file.append_line(&line).unwrap();
        }
        let lines_per_file = 1_048_576 / 1000;
        for index in 1..KEPT_LOG_FILES {
            let len = fs::metadata(file.rotated_path(index))
                .expect("rotated")
                .len();
            assert_eq!(len, lines_per_file * 1000, "rowplay-qt.{index}.log");
        }
        assert!(fs::metadata(file.path()).unwrap().len() <= MAX_LOG_FILE_BYTES);
        assert!(!file.rotated_path(KEPT_LOG_FILES).exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), KEPT_LOG_FILES);
    }

    #[cfg(unix)]
    #[test]
    fn log_files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().expect("temp dir");
        let dir = root.path().join("logs");
        let file = RotatingFile::open(&dir, 8, 2).expect("open");
        file.append_line("first line").unwrap();
        file.append_line("second line").unwrap();
        for path in [file.rotated_path(0), file.rotated_path(1)] {
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "{}", path.display());
        }
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn lines_carry_utc_time_level_and_category() {
        let at = chrono::DateTime::parse_from_rfc3339("2026-12-02T21:45:03.123+08:00")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(
            format_line(&at, LogLevel::Warn, "sync", "detail fetch failed"),
            "2026-12-02T13:45:03.123Z [WARN] [sync] detail fetch failed"
        );
    }

    #[test]
    fn the_home_directory_becomes_a_tilde() {
        assert_eq!(
            scrub_home(
                "could not prepare /home/alice/.local/share/rowplay-qt/workouts.sqlite",
                Some("/home/alice")
            ),
            "could not prepare ~/.local/share/rowplay-qt/workouts.sqlite"
        );
        assert_eq!(
            scrub_home(r"open C:\Users\alice\AppData", Some(r"C:\Users\alice")),
            r"open ~\AppData"
        );
        assert_eq!(
            scrub_home("no path here", Some("/home/alice")),
            "no path here"
        );
        assert_eq!(scrub_home("/home/alice", None), "/home/alice");
    }
}
