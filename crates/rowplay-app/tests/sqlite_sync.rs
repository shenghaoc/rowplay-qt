// SPDX-License-Identifier: GPL-3.0-or-later
//! A mock sync through the app's `Sync` and `Settings` singletons into a
//! SQLite file, then a log out that empties it (issue #77).
//!
//! Qt Quick Test runs `tests/sqlite/tst_*.qml` as `tests/quick.rs` runs its
//! files, but the workout cache is the SQLite file `workouts.sqlite` in a
//! new temporary directory, not the real profile. The preferences and the
//! token stay in memory, and `ROWPLAY_SYNC_MOCK=1` keeps the sync off the
//! network. The `SqliteFile` singleton reads the file through its own
//! connection, thus a QML test sees what the app wrote to the disk.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use qtbridge::{QmlElement, qobject};
use rowplay_platform::workout_cache::{SqliteWorkoutCache, WorkoutCache};

/// The variable that gives a test process the temporary directory.
const DIR: &str = "ROWPLAY_SQLITE_SYNC_DIR";

/// The cache file in `dir`.
#[must_use]
fn cache_file(dir: &Path) -> PathBuf {
    dir.join("workouts.sqlite")
}

/// What the cache file holds, read through a new connection.
struct SqliteFile {
    path: PathBuf,
}

impl Default for SqliteFile {
    fn default() -> Self {
        let dir = std::env::var_os(DIR).expect("the test process has its directory");
        SqliteFile {
            path: cache_file(Path::new(&dir)),
        }
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl SqliteFile {
    /// The workouts in the file; -1 when the file cannot be read.
    #[qslot]
    fn workouts(&mut self) -> i64 {
        self.open()
            .and_then(|cache| cache.list_workouts().ok())
            .map_or(-1, |workouts| workouts.len() as i64)
    }

    /// Whether the file holds the checkpoint of a finished sync.
    #[qslot]
    fn fully_synced(&mut self) -> bool {
        self.open()
            .and_then(|cache| cache.is_fully_synced().ok())
            .unwrap_or(false)
    }
}

impl SqliteFile {
    fn open(&self) -> Option<SqliteWorkoutCache> {
        let cache = SqliteWorkoutCache::open(&self.path).ok()?;
        cache.create_schema().ok()?;
        Some(cache)
    }
}

impl QmlElement for SqliteFile {
    const URI: &str = "RowPlayTest";
    const ELEMENT_NAME: &str = "SqliteFile";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

fn main() -> ExitCode {
    let child_dir = std::env::var_os(DIR).map(PathBuf::from);
    let dir = child_dir.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("rowplay-sqlite-sync-{}", std::process::id()))
    });
    let dir_text = dir.to_string_lossy().into_owned();
    let code = rowplay_quicktest::main(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sqlite"),
        &[("ROWPLAY_SYNC_MOCK", "1"), (DIR, &dir_text)],
        || {
            std::fs::create_dir_all(&dir).expect("create the temporary directory");
            rowplay_app::set_up_quick_test_with_cache_file(&cache_file(&dir));
            <SqliteFile as QmlElement>::register();
        },
    );
    if child_dir.is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    code
}
