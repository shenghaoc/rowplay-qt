// SPDX-License-Identifier: GPL-3.0-or-later
//! Local workout cache boundary (native-only offline capability; the web app
//! is stateless).
//!
//! [`SqliteWorkoutCache`] is the production implementation (Phase 3);
//! [`InMemoryWorkoutCache`] and [`FailingWorkoutCache`] stay for tests and demo
//! mode. [`FallbackWorkoutCache`] stands in for a database that could not be
//! opened at start-up.

pub mod fallback;
pub mod sqlite;

pub use fallback::FallbackWorkoutCache;
pub use sqlite::{SCHEMA_VERSION, SqliteWorkoutCache};

use std::collections::BTreeMap;
use std::sync::Mutex;

use rowplay_core::models::{Workout, WorkoutDetail};

/// Cache failures. Messages must never contain workout payloads.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum CacheError {
    /// The store could not be opened.
    #[error("cache could not be opened: {0}")]
    Open(String),
    /// Schema migration failed.
    #[error("cache migration failed: {0}")]
    Migration(String),
    /// A query failed.
    #[error("cache query failed: {0}")]
    Query(String),
    /// A stored row could not be decoded.
    #[error("cache row {id} could not be decoded")]
    Decode {
        /// Workout id of the undecodable row.
        id: i64,
    },
    /// A row could not be encoded for storage.
    #[error("cache row {id} could not be encoded")]
    Encode {
        /// Workout id of the unencodable row.
        id: i64,
    },
}

/// The stamp a workout summary reports for change detection.
///
/// The Concept2 list payload has no explicit `updated_at`, so an incremental
/// sync treats `date` plus the optional `date_utc` instant as the identity
/// stamp: when both match the cached row, the detail is still current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryStamp {
    /// Logbook wall-clock date string (`YYYY-MM-DD HH:MM:SS`).
    pub date: String,
    /// Concept2 `date_utc`, when the summary carried it.
    pub date_utc: Option<String>,
}

impl SummaryStamp {
    /// The stamp reported by `workout`.
    #[must_use]
    pub fn of(workout: &Workout) -> Self {
        SummaryStamp {
            date: workout.date.clone(),
            date_utc: workout.date_utc.clone(),
        }
    }

    /// Whether `workout` reports this same stamp.
    #[must_use]
    pub fn matches(&self, workout: &Workout) -> bool {
        self.date == workout.date && self.date_utc == workout.date_utc
    }
}

/// Persistent store of workout details, keyed by Concept2 result id.
pub trait WorkoutCache: Send + Sync {
    /// Create or upgrade the schema. Idempotent.
    fn migrate(&self) -> Result<(), CacheError>;
    /// Every cached summary, newest first.
    fn list_workouts(&self) -> Result<Vec<Workout>, CacheError>;
    /// Details for the requested ids; ids without a row are simply absent.
    fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError>;
    /// Insert or replace details; returns how many rows were written.
    fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError>;
    /// Remove every row and reset the sync checkpoint
    /// ([`Self::is_fully_synced`]): the sign-out's delete
    /// ([`crate::account`]). Returns how many rows were removed.
    ///
    /// All or nothing: a store with transactions removes the rows and resets
    /// the checkpoint in one, so a failure leaves both as they were.
    fn clear(&self) -> Result<usize, CacheError>;
    /// Identity stamps for every cached row, keyed by result id.
    ///
    /// An incremental sync skips the detail fetch for an id whose stamp still
    /// matches the summary the Logbook reports, so this is the change-detection
    /// query. The default derives it from [`Self::list_workouts`]; stores with
    /// a cheaper path (a stamp-only column read) may override it.
    fn summary_stamps(&self) -> Result<BTreeMap<i64, SummaryStamp>, CacheError> {
        Ok(self
            .list_workouts()?
            .iter()
            .map(|workout| (workout.id, SummaryStamp::of(workout)))
            .collect())
    }
    /// Whether the last sync walked every summary page with no failures and no
    /// cancellation.
    ///
    /// The incremental early page stop is only sound while this holds: a first
    /// sync that was cancelled (or hit failures) leaves the newest page cached
    /// and older ones missing, and stopping at page 1 would then strand those
    /// older workouts forever. It is persisted rather than kept in memory so a
    /// cancelled-then-restarted app still pages all the way to the end.
    fn is_fully_synced(&self) -> Result<bool, CacheError>;
    /// Sets or clears the checkpoint (see [`Self::is_fully_synced`]). A sync
    /// clears it before its first request and sets it at the end of a clean
    /// run.
    fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError>;
}

/// Process-local cache for tests and demo mode.
#[derive(Debug, Default)]
pub struct InMemoryWorkoutCache {
    rows: Mutex<BTreeMap<i64, WorkoutDetail>>,
    migrated: Mutex<bool>,
    fully_synced: Mutex<bool>,
}

impl InMemoryWorkoutCache {
    /// A cache pre-populated with `details`.
    #[must_use]
    pub fn with_details(details: &[WorkoutDetail]) -> Self {
        let cache = Self::default();
        cache
            .save_details(details)
            .expect("in-memory save cannot fail");
        cache
    }

    /// Whether `migrate` has been called.
    #[must_use]
    pub fn is_migrated(&self) -> bool {
        *self.migrated.lock().expect("cache lock")
    }
}

impl WorkoutCache for InMemoryWorkoutCache {
    fn migrate(&self) -> Result<(), CacheError> {
        *self.migrated.lock().expect("cache lock") = true;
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

/// A cache whose every operation fails with the configured error (Studio
/// `ThrowingWorkoutCache`), for verifying that failures propagate.
#[derive(Debug, Clone)]
pub struct FailingWorkoutCache {
    /// Error returned by every call.
    pub error: CacheError,
}

impl WorkoutCache for FailingWorkoutCache {
    fn migrate(&self) -> Result<(), CacheError> {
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
        cache.migrate().unwrap();
        assert!(cache.is_migrated());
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

        // A changed logbook date (or a changed UTC instant) invalidates it.
        edited.workout.date = "2027-01-01 00:00:00".to_owned();
        assert!(!stamps[&1001].matches(&edited.workout));
        edited.workout.date = "2024-01-01 00:00:00".to_owned();
        edited.workout.date_utc = Some("2027-01-01T00:00:00Z".to_owned());
        assert!(!stamps[&1001].matches(&edited.workout));
    }

    #[test]
    fn the_fully_synced_flag_defaults_to_false_and_round_trips() {
        let cache = InMemoryWorkoutCache::default();
        // A cache that has never completed a sync is not known to be current.
        assert!(!cache.is_fully_synced().unwrap());
        cache.set_fully_synced(true).unwrap();
        assert!(cache.is_fully_synced().unwrap());
        // An interrupted run clears it again.
        cache.set_fully_synced(false).unwrap();
        assert!(!cache.is_fully_synced().unwrap());
    }

    #[test]
    fn failing_cache_propagates_errors() {
        let cache = FailingWorkoutCache {
            error: CacheError::Open("disk full".into()),
        };
        assert_eq!(cache.migrate(), Err(CacheError::Open("disk full".into())));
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
