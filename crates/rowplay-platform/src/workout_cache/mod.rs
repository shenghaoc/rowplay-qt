// SPDX-License-Identifier: GPL-3.0-or-later
//! The local workout cache boundary. [`SqliteWorkoutCache`] is the production
//! implementation.

pub mod fallback;
pub mod sqlite;

pub use fallback::FallbackWorkoutCache;
pub use sqlite::SqliteWorkoutCache;

use std::collections::BTreeMap;
use std::sync::Mutex;

use rowplay_core::models::{Workout, WorkoutDetail};

/// Cache failures. A message must not contain workout data.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum CacheError {
    /// The store did not open.
    #[error("cache could not be opened: {0}")]
    Open(String),
    /// The schema creation failed.
    #[error("cache schema creation failed: {0}")]
    Schema(String),
    /// A query failed.
    #[error("cache query failed: {0}")]
    Query(String),
    /// A stored row did not decode.
    #[error("cache row {id} could not be decoded")]
    Decode {
        /// Workout id.
        id: i64,
    },
    /// A row did not encode.
    #[error("cache row {id} could not be encoded")]
    Encode {
        /// Workout id.
        id: i64,
    },
}

/// The identity of a workout summary for change detection: `date` and the
/// optional `date_utc`. The Concept2 list payload has no `updated_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryStamp {
    /// Logbook date (`YYYY-MM-DD HH:MM:SS`).
    pub date: String,
    /// Concept2 `date_utc`, if present.
    pub date_utc: Option<String>,
}

impl SummaryStamp {
    /// Returns the stamp of `workout`.
    #[must_use]
    pub fn of(workout: &Workout) -> Self {
        SummaryStamp {
            date: workout.date.clone(),
            date_utc: workout.date_utc.clone(),
        }
    }

    /// Returns `true` if `workout` has this stamp.
    #[must_use]
    pub fn matches(&self, workout: &Workout) -> bool {
        self.date == workout.date && self.date_utc == workout.date_utc
    }
}

/// A persistent store of workout details, by Concept2 result id.
pub trait WorkoutCache: Send + Sync {
    /// Creates the schema. Idempotent.
    fn create_schema(&self) -> Result<(), CacheError>;
    /// Returns all summaries, newest first.
    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError>;
    /// Returns the details for `ids`. Absent ids are not in the map.
    fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError>;
    /// Inserts or replaces details. Returns the row count.
    fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError>;
    /// Removes all rows and resets the sync checkpoint, in one transaction if
    /// the store has transactions. Returns the number of removed rows.
    fn clear(&self) -> Result<usize, CacheError>;
    /// Returns the stamp of each row, by result id. A store can override the
    /// default with a faster query.
    fn summary_stamps(&self) -> Result<BTreeMap<i64, SummaryStamp>, CacheError> {
        Ok(self
            .list_workouts()?
            .iter()
            .map(|workout| (workout.id, SummaryStamp::of(workout)))
            .collect())
    }
    /// Returns `true` if the last sync read all summary pages without a
    /// failure or a cancellation.
    ///
    /// Only then can an incremental sync stop at an early page. The store
    /// persists the flag.
    fn is_fully_synced(&self) -> Result<bool, CacheError>;
    /// Sets or clears the checkpoint ([`Self::is_fully_synced`]).
    fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError>;
}

/// An in-memory cache for tests and demo mode.
#[derive(Debug, Default)]
pub struct InMemoryWorkoutCache {
    rows: Mutex<BTreeMap<i64, WorkoutDetail>>,
    #[cfg(test)]
    schema_created: Mutex<bool>,
    fully_synced: Mutex<bool>,
}

impl InMemoryWorkoutCache {
    /// Makes a cache that contains `details`.
    #[must_use]
    pub fn with_details(details: &[WorkoutDetail]) -> Self {
        let cache = Self::default();
        cache
            .save_details(details)
            .expect("in-memory save cannot fail");
        cache
    }

    /// Returns `true` after a call to `create_schema`.
    #[cfg(test)]
    pub(crate) fn has_schema(&self) -> bool {
        *self.schema_created.lock().expect("cache lock")
    }
}

impl WorkoutCache for InMemoryWorkoutCache {
    fn create_schema(&self) -> Result<(), CacheError> {
        #[cfg(test)]
        {
            *self.schema_created.lock().expect("cache lock") = true;
        }
        Ok(())
    }

    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
        let rows = self.rows.lock().expect("cache lock");
        let mut list: Vec<Workout> = rows.values().map(WorkoutDetail::summary).collect();
        list.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
        Ok(list)
    }

    fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
        let rows = self.rows.lock().expect("cache lock");
        Ok(ids
            .iter()
            .filter_map(|id| rows.get(id).map(|d| (*id, d.clone())))
            .collect())
    }

    fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError> {
        let mut rows = self.rows.lock().expect("cache lock");
        for detail in details {
            rows.insert(detail.id(), detail.clone());
        }
        Ok(details.len())
    }

    fn clear(&self) -> Result<usize, CacheError> {
        let removed = {
            let mut rows = self.rows.lock().expect("cache lock");
            let removed = rows.len();
            rows.clear();
            removed
        };
        *self.fully_synced.lock().expect("cache lock") = false;
        Ok(removed)
    }

    fn is_fully_synced(&self) -> Result<bool, CacheError> {
        Ok(*self.fully_synced.lock().expect("cache lock"))
    }

    fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
        *self.fully_synced.lock().expect("cache lock") = fully_synced;
        Ok(())
    }
}

/// A cache in which each operation fails with `error`.
#[derive(Debug, Clone)]
pub struct FailingWorkoutCache {
    /// The error.
    pub error: CacheError,
}

impl WorkoutCache for FailingWorkoutCache {
    fn create_schema(&self) -> Result<(), CacheError> {
        Err(self.error.clone())
    }

    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
        Err(self.error.clone())
    }

    fn details(&self, _ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
        Err(self.error.clone())
    }

    fn save_details(&self, _details: &[WorkoutDetail]) -> Result<usize, CacheError> {
        Err(self.error.clone())
    }

    fn clear(&self) -> Result<usize, CacheError> {
        Err(self.error.clone())
    }

    fn is_fully_synced(&self) -> Result<bool, CacheError> {
        Err(self.error.clone())
    }

    fn set_fully_synced(&self, _fully_synced: bool) -> Result<(), CacheError> {
        Err(self.error.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::demo::demo_details;

    #[test]
    fn round_trips_details_newest_first() {
        let cache = InMemoryWorkoutCache::default();
        cache.create_schema().unwrap();
        assert!(cache.has_schema());
        assert!(cache.list_workouts().unwrap().is_empty());
        let details = demo_details();
        assert_eq!(cache.save_details(&details).unwrap(), details.len());
        let listed = cache.list_workouts().unwrap();
        assert_eq!(listed.len(), details.len());
        assert!(listed.windows(2).all(|pair| pair[0].date >= pair[1].date));
        let fetched = cache.details(&[1001, 424_242]).unwrap();
        assert_eq!(fetched.len(), 1);
        assert_eq!(
            fetched[&1001].strokes.len(),
            details
                .iter()
                .find(|d| d.id() == 1001)
                .unwrap()
                .strokes
                .len()
        );
        cache.set_fully_synced(true).unwrap();
        assert_eq!(cache.clear().unwrap(), details.len());
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(
            !cache.is_fully_synced().unwrap(),
            "clear resets the checkpoint"
        );
        assert_eq!(cache.clear().unwrap(), 0);
    }

    #[test]
    fn saving_the_same_id_replaces_the_row() {
        let cache = InMemoryWorkoutCache::with_details(&demo_details());
        let mut updated = cache.details(&[1001]).unwrap().remove(&1001).unwrap();
        updated.workout.comments = Some("edited".into());
        cache.save_details(std::slice::from_ref(&updated)).unwrap();
        assert_eq!(cache.list_workouts().unwrap().len(), 17);
        assert_eq!(
            cache.details(&[1001]).unwrap()[&1001]
                .workout
                .comments
                .as_deref(),
            Some("edited")
        );
    }

    #[test]
    fn summary_stamps_track_the_date_and_utc_instant() {
        let cache = InMemoryWorkoutCache::with_details(&demo_details());
        let stamps = cache.summary_stamps().unwrap();
        assert_eq!(stamps.len(), 17);

        let mut edited = cache.details(&[1001]).unwrap().remove(&1001).unwrap();
        assert!(stamps[&1001].matches(&edited.workout));
        assert_eq!(stamps[&1001], SummaryStamp::of(&edited.workout));

        edited.workout.date = "2027-01-01 00:00:00".to_owned();
        assert!(!stamps[&1001].matches(&edited.workout));
        edited.workout.date = "2024-01-01 00:00:00".to_owned();
        edited.workout.date_utc = Some("2027-01-01T00:00:00Z".to_owned());
        assert!(!stamps[&1001].matches(&edited.workout));
    }

    #[test]
    fn the_fully_synced_flag_defaults_to_false_and_round_trips() {
        let cache = InMemoryWorkoutCache::default();
        assert!(!cache.is_fully_synced().unwrap());
        cache.set_fully_synced(true).unwrap();
        assert!(cache.is_fully_synced().unwrap());
        cache.set_fully_synced(false).unwrap();
        assert!(!cache.is_fully_synced().unwrap());
    }

    #[test]
    fn failing_cache_propagates_errors() {
        let cache = FailingWorkoutCache {
            error: CacheError::Open("disk full".into()),
        };
        assert_eq!(
            cache.create_schema(),
            Err(CacheError::Open("disk full".into()))
        );
        assert!(cache.list_workouts().is_err());
        assert!(cache.details(&[1]).is_err());
        assert!(cache.save_details(&[]).is_err());
        assert!(cache.clear().is_err());
        assert!(cache.is_fully_synced().is_err());
        assert!(cache.set_fully_synced(true).is_err());
        assert_eq!(
            CacheError::Decode { id: 7 }.to_string(),
            "cache row 7 could not be decoded"
        );
    }
}
