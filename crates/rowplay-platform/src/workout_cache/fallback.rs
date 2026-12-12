// SPDX-License-Identifier: GPL-3.0-or-later
//! The in-memory cache for a database that does not open at start-up.

use std::collections::BTreeMap;
use std::fmt;

use rowplay_core::models::{Workout, WorkoutDetail};

use super::{CacheError, InMemoryWorkoutCache, SummaryStamp, WorkoutCache};

type OpenDatabase = dyn Fn() -> Result<Box<dyn WorkoutCache>, CacheError> + Send + Sync;

/// An in-memory cache that replaces a database that did not open.
///
/// The database file can hold workouts of an earlier run. Thus
/// [`WorkoutCache::clear`] empties that database before the memory. If the
/// database does not open or the delete fails, the clear fails and deletes
/// nothing.
pub struct FallbackWorkoutCache {
    memory: InMemoryWorkoutCache,
    open_database: Box<OpenDatabase>,
}

impl FallbackWorkoutCache {
    /// Makes an empty cache. `open_database` opens the database that it
    /// replaces.
    #[must_use]
    pub fn new(
        open_database: impl Fn() -> Result<Box<dyn WorkoutCache>, CacheError> + Send + Sync + 'static,
    ) -> Self {
        FallbackWorkoutCache {
            memory: InMemoryWorkoutCache::default(),
            open_database: Box::new(open_database),
        }
    }
}

impl fmt::Debug for FallbackWorkoutCache {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FallbackWorkoutCache")
            .field("memory", &self.memory)
            .finish_non_exhaustive()
    }
}

impl WorkoutCache for FallbackWorkoutCache {
    fn create_schema(&self) -> Result<(), CacheError> {
        self.memory.create_schema()
    }

    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
        self.memory.list_workouts()
    }

    fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
        self.memory.details(ids)
    }

    fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError> {
        self.memory.save_details(details)
    }

    fn clear(&self) -> Result<usize, CacheError> {
        let database = (self.open_database)()?;
        database.create_schema()?;
        let removed_from_database = database.clear()?;
        let removed_from_memory = self.memory.clear()?;
        Ok(removed_from_database + removed_from_memory)
    }

    fn summary_stamps(&self) -> Result<BTreeMap<i64, SummaryStamp>, CacheError> {
        self.memory.summary_stamps()
    }

    fn is_fully_synced(&self) -> Result<bool, CacheError> {
        self.memory.is_fully_synced()
    }

    fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
        self.memory.set_fully_synced(fully_synced)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rowplay_core::demo::demo_details;

    use super::FallbackWorkoutCache;
    use crate::workout_cache::{CacheError, SqliteWorkoutCache, WorkoutCache};

    fn database_with_workouts(count: usize) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("workouts.sqlite");
        let database = SqliteWorkoutCache::open(&path).expect("open");
        database.create_schema().expect("create_schema");
        database
            .save_details(&demo_details()[..count])
            .expect("seed the database");
        (dir, path)
    }

    #[test]
    fn clearing_empties_the_database_it_stands_in_for_and_the_memory() {
        let (_dir, path) = database_with_workouts(3);
        let reopen = path.clone();
        let cache = FallbackWorkoutCache::new(move || {
            SqliteWorkoutCache::open(&reopen)
                .map(|database| Box::new(database) as Box<dyn WorkoutCache>)
        });
        cache.save_details(&demo_details()[3..5]).unwrap();
        cache.set_fully_synced(true).unwrap();

        assert_eq!(cache.clear().unwrap(), 5, "3 from the file, 2 from memory");
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(!cache.is_fully_synced().unwrap());
        let database = SqliteWorkoutCache::open(&path).unwrap();
        assert!(
            database.list_workouts().unwrap().is_empty(),
            "the file is empty"
        );
    }

    #[test]
    fn a_database_that_still_cannot_be_opened_deletes_nothing() {
        let cache = FallbackWorkoutCache::new(|| Err(CacheError::Open("permission denied".into())));
        cache.save_details(&demo_details()[..2]).unwrap();

        assert_eq!(
            cache.clear(),
            Err(CacheError::Open("permission denied".into()))
        );
        assert_eq!(cache.list_workouts().unwrap().len(), 2);
    }

    #[test]
    fn reads_and_writes_stay_in_memory() {
        let cache = FallbackWorkoutCache::new(|| panic!("only a clear opens the database"));
        cache.create_schema().unwrap();
        cache.save_details(&demo_details()[..1]).unwrap();
        let id = demo_details()[0].id();
        assert_eq!(cache.list_workouts().unwrap().len(), 1);
        assert!(cache.details(&[id]).unwrap().contains_key(&id));
        assert!(cache.summary_stamps().unwrap().contains_key(&id));
        cache.set_fully_synced(true).unwrap();
        assert!(cache.is_fully_synced().unwrap());
    }
}
