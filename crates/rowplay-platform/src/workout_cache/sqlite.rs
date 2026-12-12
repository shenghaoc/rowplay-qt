// SPDX-License-Identifier: GPL-3.0-or-later
//! The SQLite workout cache, on `rusqlite` with bundled SQLite.
//!
//! The database has one schema, which `create_schema()` creates. There is no schema
//! upgrade path. `PRAGMA user_version` holds the schema version.
//!
//! A read decodes `detail_json`, so that a summary keeps the fields that have
//! no column. The columns are for SQL filters (`docs/source-map.md`).
//!
//! On Unix, the directory mode is `0700` and the file mode is `0600`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rowplay_core::models::{Workout, WorkoutDetail};
use rusqlite::{Connection, params_from_iter};

use rowplay_core::privacy::redact;

use super::CacheError;
use crate::logging::logger;
use crate::paths;

/// The schema version in `PRAGMA user_version`.
pub(crate) const SCHEMA_VERSION: i32 = 1;

/// The only schema. `create_schema()` creates it.
const CREATE_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS workouts (
    id INTEGER PRIMARY KEY,
    sport TEXT NOT NULL,
    date TEXT NOT NULL,
    date_utc TEXT,
    workout_type TEXT,
    distance REAL NOT NULL,
    time REAL NOT NULL,
    pace REAL NOT NULL,
    stroke_rate REAL,
    stroke_count REAL,
    heart_rate_avg REAL,
    calories_total REAL,
    watt_minutes REAL,
    drag_factor REAL,
    comments TEXT,
    source TEXT,
    verified INTEGER,
    has_stroke_data INTEGER NOT NULL DEFAULT 0,
    is_interval INTEGER NOT NULL DEFAULT 0,
    detail_json TEXT NOT NULL,
    updated_at REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workouts_date ON workouts (date DESC);
CREATE TABLE IF NOT EXISTS sync_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    fully_synced INTEGER NOT NULL DEFAULT 0
);
INSERT OR IGNORE INTO sync_state (id, fully_synced) VALUES (1, 0);
";

const SELECT_FULLY_SYNCED: &str = "SELECT fully_synced FROM sync_state WHERE id = 1;";
const UPSERT_FULLY_SYNCED: &str = "
INSERT INTO sync_state (id, fully_synced) VALUES (1, ?1)
ON CONFLICT (id) DO UPDATE SET fully_synced = excluded.fully_synced;
";

const UPSERT_WORKOUT: &str = "
INSERT OR REPLACE INTO workouts (
    id, sport, date, date_utc, workout_type, distance, time, pace,
    stroke_rate, stroke_count, heart_rate_avg, calories_total,
    watt_minutes, drag_factor, comments, source, verified,
    has_stroke_data, is_interval, detail_json, updated_at
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
          ?17, ?18, ?19, ?20, ?21);
";

/// The result id breaks ties, as in the in-memory cache.
const SELECT_LIST: &str = "SELECT detail_json FROM workouts ORDER BY date DESC, id DESC;";

/// Reads the stamp columns only, without a JSON decode.
const SELECT_STAMPS: &str = "SELECT id, date, date_utc FROM workouts;";

/// The SQLite [`super::WorkoutCache`]. Call [`super::WorkoutCache::create_schema`]
/// before all other operations.
pub struct SqliteWorkoutCache {
    connection: Mutex<Connection>,
    path: PathBuf,
}

impl std::fmt::Debug for SqliteWorkoutCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteWorkoutCache")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl SqliteWorkoutCache {
    /// Opens a cache at `path`. Creates the file with owner-only permissions,
    /// but not the schema.
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        paths::ensure_private_file(path).map_err(|error| {
            CacheError::Open(format!("could not prepare {}: {error}", path.display()))
        })?;
        let connection =
            Connection::open(path).map_err(|error| CacheError::Open(format!("sqlite: {error}")))?;
        Ok(SqliteWorkoutCache {
            connection: Mutex::new(connection),
            path: path.to_path_buf(),
        })
    }

    /// Opens a cache at the default path.
    pub fn open_default() -> Result<Self, CacheError> {
        let path = paths::default_workout_cache_path()
            .map_err(|error| CacheError::Open(format!("no data directory: {error}")))?;
        Self::open(&path)
    }

    /// Returns the database file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, CacheError> {
        self.connection
            .lock()
            .map_err(|_| CacheError::Query("cache lock poisoned".to_owned()))
    }
}

impl super::WorkoutCache for SqliteWorkoutCache {
    fn create_schema(&self) -> Result<(), CacheError> {
        let mut connection = self.lock()?;
        let version: i32 = connection
            .query_row("PRAGMA user_version;", [], |row| row.get(0))
            .map_err(|error| query_error(&error))?;
        if version >= SCHEMA_VERSION {
            return Ok(());
        }

        let transaction = connection
            .transaction()
            .map_err(|error| query_error(&error))?;
        transaction
            .execute_batch(CREATE_SCHEMA)
            .map_err(|error| CacheError::Schema(format!("schema: {error}")))?;
        transaction
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|error| CacheError::Schema(format!("user_version: {error}")))?;
        transaction
            .commit()
            .map_err(|error| CacheError::Schema(format!("commit: {error}")))?;
        Ok(())
    }

    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(SELECT_LIST)
            .map_err(|error| query_error(&error))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| query_error(&error))?;

        let mut workouts = Vec::new();
        for row in rows {
            let json = row.map_err(|error| query_error(&error))?;
            // The row id is in the JSON. Thus this error cannot give the id.
            let detail = decode_detail(&json).map_err(|_| {
                CacheError::Query("a cached workout could not be decoded".to_owned())
            })?;
            workouts.push(detail.summary());
        }
        Ok(workouts)
    }

    fn details(
        &self,
        ids: &[i64],
    ) -> Result<std::collections::BTreeMap<i64, WorkoutDetail>, CacheError> {
        let mut found = std::collections::BTreeMap::new();
        if ids.is_empty() {
            return Ok(found);
        }

        let placeholders = vec!["?"; ids.len()].join(",");
        let sql = format!("SELECT id, detail_json FROM workouts WHERE id IN ({placeholders});");
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(&sql)
            .map_err(|error| query_error(&error))?;
        let rows = statement
            .query_map(params_from_iter(ids.iter()), |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| query_error(&error))?;

        for row in rows {
            let (id, json) = row.map_err(|error| query_error(&error))?;
            let detail = decode_detail(&json).map_err(|_| CacheError::Decode { id })?;
            found.insert(id, detail);
        }
        Ok(found)
    }

    fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError> {
        if details.is_empty() {
            return Ok(0);
        }

        let mut connection = self.lock()?;
        let transaction = connection
            .transaction()
            .map_err(|error| query_error(&error))?;
        {
            let mut statement = transaction
                .prepare(UPSERT_WORKOUT)
                .map_err(|error| query_error(&error))?;
            let updated_at = now_epoch_seconds();
            for detail in details {
                let workout = &detail.workout;
                let json = serde_json::to_string(detail)
                    .map_err(|_| CacheError::Encode { id: workout.id })?;
                statement
                    .execute(rusqlite::params![
                        workout.id,
                        <&str>::from(workout.sport),
                        workout.date,
                        workout.date_utc,
                        workout.workout_type,
                        workout.distance,
                        workout.time,
                        workout.pace,
                        workout.stroke_rate,
                        workout.stroke_count,
                        workout.heart_rate_avg,
                        workout.calories_total,
                        workout.watt_minutes,
                        workout.drag_factor,
                        workout.comments,
                        workout.source,
                        workout.verified,
                        workout.has_stroke_data,
                        workout.is_interval,
                        json,
                        updated_at,
                    ])
                    .map_err(|error| query_error(&error))?;
            }
        }
        transaction.commit().map_err(|error| query_error(&error))?;
        Ok(details.len())
    }

    /// Deletes all rows and resets the checkpoint in one transaction, then
    /// runs `VACUUM`. A delete leaves the row bytes in free pages, and a
    /// sign-out must remove them. A `VACUUM` failure is not fatal.
    fn clear(&self) -> Result<usize, CacheError> {
        let mut connection = self.lock()?;
        let transaction = connection
            .transaction()
            .map_err(|error| query_error(&error))?;
        let removed = transaction
            .execute("DELETE FROM workouts;", [])
            .map_err(|error| query_error(&error))?;
        transaction
            .execute(UPSERT_FULLY_SYNCED, rusqlite::params![false])
            .map_err(|error| query_error(&error))?;
        transaction.commit().map_err(|error| query_error(&error))?;
        if let Err(error) = connection.execute_batch("VACUUM;") {
            logger("workout-cache").warn(
                "the cleared cache was not compacted",
                &[&redact(&query_error(&error).to_string())],
            );
        }
        Ok(removed)
    }

    fn summary_stamps(
        &self,
    ) -> Result<std::collections::BTreeMap<i64, super::SummaryStamp>, CacheError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(SELECT_STAMPS)
            .map_err(|error| query_error(&error))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    super::SummaryStamp {
                        date: row.get::<_, String>(1)?,
                        date_utc: row.get::<_, Option<String>>(2)?,
                    },
                ))
            })
            .map_err(|error| query_error(&error))?;

        let mut stamps = std::collections::BTreeMap::new();
        for row in rows {
            let (id, stamp) = row.map_err(|error| query_error(&error))?;
            stamps.insert(id, stamp);
        }
        Ok(stamps)
    }

    fn is_fully_synced(&self) -> Result<bool, CacheError> {
        let connection = self.lock()?;
        // An absent row means that `create_schema()` did not run.
        connection
            .query_row(SELECT_FULLY_SYNCED, [], |row| row.get::<_, bool>(0))
            .or_else(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(query_error(&other)),
            })
    }

    fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
        let connection = self.lock()?;
        connection
            .execute(UPSERT_FULLY_SYNCED, rusqlite::params![fully_synced])
            .map_err(|error| query_error(&error))?;
        Ok(())
    }
}

fn decode_detail(json: &str) -> Result<WorkoutDetail, serde_json::Error> {
    serde_json::from_str(json)
}

/// SQLite messages name tables and columns, not row data.
fn query_error(error: &rusqlite::Error) -> CacheError {
    CacheError::Query(error.to_string())
}

fn now_epoch_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workout_cache::{InMemoryWorkoutCache, WorkoutCache};
    use rowplay_core::demo::demo_details;
    use rowplay_core::models::{Sport, Workout};
    use strum::VariantArray as _;

    fn cache() -> (tempfile::TempDir, SqliteWorkoutCache) {
        let dir = tempfile::tempdir().expect("temp dir");
        let cache = SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).expect("open");
        (dir, cache)
    }

    #[test]
    fn creates_the_schema_in_an_empty_file_and_is_idempotent() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("workouts.sqlite");

        // A zero-byte file, as an interrupted first run leaves.
        std::fs::File::create(&path).expect("empty file");
        let cache = SqliteWorkoutCache::open(&path).expect("open");
        cache.create_schema().expect("first call");
        cache.create_schema().expect("second call");
        assert!(cache.list_workouts().unwrap().is_empty());

        let connection = Connection::open(&path).expect("reopen");
        let version: i32 = connection
            .query_row("PRAGMA user_version;", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'workouts';",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 1);
    }

    #[test]
    fn every_trait_method_round_trips_through_sqlite() {
        let (_dir, cache) = cache();
        cache.create_schema().unwrap();
        assert!(cache.list_workouts().unwrap().is_empty());

        let details = demo_details();
        assert_eq!(cache.save_details(&details).unwrap(), details.len());

        let listed = cache.list_workouts().unwrap();
        assert_eq!(listed.len(), details.len());
        assert!(listed.windows(2).all(|pair| pair[0].date >= pair[1].date));
        // All fields agree, also the fields that have no column.
        let mut expected: Vec<Workout> = details.iter().map(WorkoutDetail::summary).collect();
        expected.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
        assert_eq!(listed, expected);

        let ids: Vec<i64> = details.iter().map(WorkoutDetail::id).collect();
        let fetched = cache.details(&ids).unwrap();
        assert_eq!(fetched.len(), details.len());
        for detail in &details {
            assert_eq!(&fetched[&detail.id()], detail, "id {}", detail.id());
        }
        assert!(cache.details(&[424_242]).unwrap().is_empty());
        assert!(cache.details(&[]).unwrap().is_empty());

        assert_eq!(cache.clear().unwrap(), details.len());
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(cache.details(&ids).unwrap().is_empty());
    }

    #[test]
    fn clearing_resets_the_sync_checkpoint() {
        let (_dir, cache) = cache();
        cache.create_schema().unwrap();
        cache.save_details(&demo_details()).unwrap();
        cache.set_fully_synced(true).unwrap();
        assert_eq!(cache.clear().unwrap(), 17);
        assert!(!cache.is_fully_synced().unwrap());
        assert_eq!(cache.clear().unwrap(), 0);
    }

    /// After a clear, the file contains no byte of a deleted workout, also
    /// not in free pages.
    #[test]
    fn a_cleared_database_file_keeps_no_deleted_bytes() {
        const MARKER: &str = "rowplay-issue-77-private-comment";
        let (dir, cache) = cache();
        cache.create_schema().unwrap();
        let mut details = demo_details();
        for detail in &mut details {
            detail.workout.comments = Some(format!("{MARKER} {}", detail.id()));
        }
        cache.save_details(&details).unwrap();
        // A full sync replaces each row and leaves the old copies in the file.
        cache.save_details(&details).unwrap();
        let path = dir.path().join("workouts.sqlite");
        let contains_marker = |bytes: &[u8]| {
            bytes
                .windows(MARKER.len())
                .any(|window| window == MARKER.as_bytes())
        };
        assert!(
            contains_marker(&std::fs::read(&path).unwrap()),
            "the fixture must put the marker in the file"
        );

        cache.clear().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(
            !contains_marker(&bytes),
            "a deleted workout's comment is still in the database file"
        );
        for suffix in ["-journal", "-wal"] {
            let mut side_file = path.clone().into_os_string();
            side_file.push(suffix);
            assert!(
                !std::path::Path::new(&side_file).exists(),
                "{suffix} file left beside the database"
            );
        }
    }

    #[test]
    fn saving_the_same_id_replaces_the_row() {
        let (_dir, cache) = cache();
        cache.create_schema().unwrap();
        cache.save_details(&demo_details()).unwrap();

        let mut updated = cache.details(&[1001]).unwrap().remove(&1001).unwrap();
        updated.workout.comments = Some("edited".into());
        updated.workout.privacy = Some("private".into());
        assert_eq!(
            cache.save_details(std::slice::from_ref(&updated)).unwrap(),
            1
        );

        assert_eq!(cache.list_workouts().unwrap().len(), 17);
        let back = cache.details(&[1001]).unwrap().remove(&1001).unwrap();
        assert_eq!(back.workout.comments.as_deref(), Some("edited"));
        assert_eq!(back.workout.privacy.as_deref(), Some("private"));
    }

    #[test]
    fn summary_columns_agree_with_the_stored_json() {
        let (dir, cache) = cache();
        cache.create_schema().unwrap();
        let details = demo_details();
        cache.save_details(&details).unwrap();
        drop(cache);

        let connection =
            Connection::open(dir.path().join("workouts.sqlite")).expect("independent open");
        for detail in &details {
            let workout = &detail.workout;
            let row = connection
                .query_row(
                    "SELECT sport, date, distance, time, pace, stroke_rate, stroke_count,
                            heart_rate_avg, calories_total, watt_minutes, drag_factor, comments,
                            source, verified, has_stroke_data, is_interval
                     FROM workouts WHERE id = ?1;",
                    [workout.id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, f64>(2)?,
                            row.get::<_, f64>(3)?,
                            row.get::<_, f64>(4)?,
                            row.get::<_, Option<f64>>(5)?,
                            row.get::<_, Option<f64>>(6)?,
                            row.get::<_, Option<f64>>(7)?,
                            row.get::<_, Option<f64>>(8)?,
                            row.get::<_, Option<f64>>(9)?,
                            row.get::<_, Option<f64>>(10)?,
                            row.get::<_, Option<String>>(11)?,
                            row.get::<_, Option<String>>(12)?,
                            row.get::<_, Option<bool>>(13)?,
                            row.get::<_, bool>(14)?,
                            row.get::<_, bool>(15)?,
                        ))
                    },
                )
                .unwrap_or_else(|error| panic!("row {}: {error}", workout.id));

            assert_eq!(row.0, <&str>::from(workout.sport), "sport {}", workout.id);
            assert_eq!(row.1, workout.date, "date {}", workout.id);
            assert_eq!(row.2, workout.distance);
            assert_eq!(row.3, workout.time);
            assert_eq!(row.4, workout.pace);
            assert_eq!(row.5, workout.stroke_rate);
            assert_eq!(row.6, workout.stroke_count);
            assert_eq!(row.7, workout.heart_rate_avg);
            assert_eq!(row.8, workout.calories_total);
            assert_eq!(row.9, workout.watt_minutes);
            assert_eq!(row.10, workout.drag_factor);
            assert_eq!(row.11, workout.comments);
            assert_eq!(row.12, workout.source);
            assert_eq!(row.13, workout.verified);
            assert_eq!(row.14, workout.has_stroke_data);
            assert_eq!(row.15, workout.is_interval);
        }
    }

    #[test]
    fn a_corrupt_row_is_typed_rather_than_panicking() {
        let (dir, cache) = cache();
        cache.create_schema().unwrap();
        cache.save_details(&demo_details()).unwrap();
        drop(cache);

        let connection =
            Connection::open(dir.path().join("workouts.sqlite")).expect("independent open");
        connection
            .execute(
                "UPDATE workouts SET detail_json = '{not json' WHERE id = 1001;",
                [],
            )
            .unwrap();
        drop(connection);

        let cache = SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).unwrap();
        assert!(cache.details(&[1001]).is_err());
        assert!(cache.list_workouts().is_err());
        assert!(cache.details(&[1004]).unwrap().contains_key(&1004));
    }

    #[test]
    fn a_database_without_a_schema_reports_a_query_failure() {
        let (_dir, cache) = cache();
        assert!(cache.list_workouts().is_err());
        assert!(cache.details(&[1]).is_err());
        assert!(cache.save_details(&demo_details()[..1]).is_err());
        assert!(cache.clear().is_err());
        cache.create_schema().unwrap();
        assert!(cache.list_workouts().unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn the_database_file_is_owner_only_on_unix() {
        use std::os::unix::fs::PermissionsExt;

        let (dir, cache) = cache();
        cache.create_schema().unwrap();
        let mode = std::fs::metadata(dir.path().join("workouts.sqlite"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "cache file mode");
    }

    #[test]
    fn stamps_come_from_columns_without_decoding_the_payload() {
        let (dir, cache) = cache();
        cache.create_schema().unwrap();
        let details = demo_details();
        cache.save_details(&details).unwrap();

        let stamps = cache.summary_stamps().unwrap();
        assert_eq!(stamps.len(), details.len());
        for detail in &details {
            assert_eq!(
                stamps[&detail.id()],
                super::super::SummaryStamp::of(&detail.workout)
            );
        }

        drop(cache);
        let connection =
            Connection::open(dir.path().join("workouts.sqlite")).expect("independent open");
        connection
            .execute(
                "UPDATE workouts SET detail_json = '{oops' WHERE id = 1001;",
                [],
            )
            .unwrap();
        drop(connection);
        let cache = SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).unwrap();
        assert_eq!(cache.summary_stamps().unwrap().len(), details.len());
        assert!(cache.list_workouts().is_err());
    }

    #[test]
    fn the_fully_synced_flag_round_trips_and_defaults_to_false() {
        let (_dir, cache) = cache();
        cache.create_schema().unwrap();
        assert!(
            !cache.is_fully_synced().unwrap(),
            "a fresh cache is not current"
        );
        cache.set_fully_synced(true).unwrap();
        assert!(cache.is_fully_synced().unwrap());

        let reopened = SqliteWorkoutCache::open(cache.path()).unwrap();
        assert!(reopened.is_fully_synced().unwrap());

        cache.set_fully_synced(false).unwrap();
        assert!(!reopened.is_fully_synced().unwrap());
    }

    #[test]
    fn the_sqlite_and_in_memory_caches_agree() {
        let (_dir, sqlite) = cache();
        sqlite.create_schema().unwrap();
        let memory = InMemoryWorkoutCache::default();
        memory.create_schema().unwrap();

        let details = demo_details();
        assert_eq!(
            sqlite.save_details(&details).unwrap(),
            memory.save_details(&details).unwrap()
        );
        assert_eq!(
            sqlite.list_workouts().unwrap(),
            memory.list_workouts().unwrap()
        );
        let ids = vec![1001, 1004, 999_999];
        assert_eq!(sqlite.details(&ids).unwrap(), memory.details(&ids).unwrap());
        sqlite.clear().unwrap();
        memory.clear().unwrap();
        assert_eq!(
            sqlite.list_workouts().unwrap(),
            memory.list_workouts().unwrap()
        );
    }

    #[test]
    fn sports_round_trip() {
        let (_dir, cache) = cache();
        cache.create_schema().unwrap();
        let mut details = Vec::new();
        for (index, sport) in Sport::VARIANTS.iter().enumerate() {
            details.push(WorkoutDetail {
                workout: Workout::new(
                    index as i64 + 1,
                    "2026-05-15 07:30:00",
                    *sport,
                    2000.0,
                    450.0,
                    112.5,
                ),
                strokes: Vec::new(),
                splits: Vec::new(),
            });
        }
        cache.save_details(&details).unwrap();
        let listed = cache.list_workouts().unwrap();
        let mut sports: Vec<Sport> = listed.iter().map(|workout| workout.sport).collect();
        sports.sort();
        assert_eq!(sports, vec![Sport::Rower, Sport::Skierg, Sport::Bike]);
    }
}
