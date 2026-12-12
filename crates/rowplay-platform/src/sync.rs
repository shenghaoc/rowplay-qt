// SPDX-License-Identifier: GPL-3.0-or-later
//! The Concept2 logbook sync.
//!
//! The coordinator is synchronous and runs on a worker thread. It reads the
//! cancel flag between requests.
//!
//! Failure policy:
//!
//! - A schema failure or a summary-page failure is fatal.
//! - A failed detail fetch or cache save is counted, and the sync continues.
//!   But 401, 403 and 429 stop the sync.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
use rowplay_core::models::Workout;
use rowplay_core::privacy::{PrivacySafeLogger, redact};

use crate::concept2::Concept2Client;
use crate::logging::logger;
use crate::workout_cache::WorkoutCache;

/// The results for each API page: the Concept2 maximum.
pub const DEFAULT_PER_PAGE: u32 = 250;

/// The result of a completed sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutSyncResult {
    /// Summaries fetched, on all pages.
    pub fetched_count: usize,
    /// Details fetched and written to the cache.
    pub saved_count: usize,
    /// Details skipped because the cached stamp agrees. Always 0 for a full
    /// sync.
    pub skipped_count: usize,
    /// Details that the sync did not fetch or save.
    pub failed_count: usize,
    /// Start time.
    pub started_at: DateTime<Utc>,
    /// Stop time.
    pub finished_at: DateTime<Utc>,
}

/// The progress of a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncProgress {
    /// Details processed (saved, skipped or failed).
    pub completed: usize,
    /// Details that the summary pass found.
    pub total: usize,
    /// Details written to the cache.
    pub saved: usize,
    /// Details skipped.
    pub skipped: usize,
}

/// A sync that finished or that the caller cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    /// Counts and times of the work done.
    pub result: WorkoutSyncResult,
    /// `true` if the cancel flag stopped the sync.
    pub cancelled: bool,
}

/// Sync failures. The messages contain no tokens, headers or payloads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkoutSyncError {
    /// The Concept2 client failed.
    #[error("Sync client failed: {0}")]
    ClientFailed(String),
    /// The workout cache failed.
    #[error("Sync cache failed: {0}")]
    CacheFailed(String),
    /// A raw payload did not map to the domain model.
    #[error("Sync mapping failed: {0}")]
    MappingFailed(String),
}

/// Fetches all workout summaries and details from the Logbook into the cache.
pub struct WorkoutSyncCoordinator<'a> {
    client: &'a dyn Concept2Client,
    cache: &'a dyn WorkoutCache,
    per_page: u32,
    logger: PrivacySafeLogger<'static>,
}

impl std::fmt::Debug for WorkoutSyncCoordinator<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkoutSyncCoordinator")
            .field("per_page", &self.per_page)
            .finish_non_exhaustive()
    }
}

impl<'a> WorkoutSyncCoordinator<'a> {
    /// Makes a coordinator that uses [`DEFAULT_PER_PAGE`].
    #[must_use]
    pub fn new(client: &'a dyn Concept2Client, cache: &'a dyn WorkoutCache) -> Self {
        Self::with_per_page(client, cache, DEFAULT_PER_PAGE)
    }

    /// Makes a coordinator that requests `per_page` results for each page.
    #[must_use]
    pub fn with_per_page(
        client: &'a dyn Concept2Client,
        cache: &'a dyn WorkoutCache,
        per_page: u32,
    ) -> Self {
        WorkoutSyncCoordinator {
            client,
            cache,
            per_page: per_page.max(1),
            logger: logger("sync-coordinator"),
        }
    }

    /// Does an incremental sync without cancellation or progress.
    pub fn sync_all(&self) -> Result<WorkoutSyncResult, WorkoutSyncError> {
        self.sync_all_mode(false)
    }

    /// Does a sync in the given mode, without cancellation or progress.
    pub fn sync_all_mode(&self, full: bool) -> Result<WorkoutSyncResult, WorkoutSyncError> {
        let cancel = AtomicBool::new(false);
        self.sync_with(&cancel, full, &mut |_| {})
            .map(|outcome| outcome.result)
    }

    /// Syncs until the end or until `cancel` is set.
    ///
    /// - Incremental (`full` is `false`): skips a detail if the cache holds
    ///   that id with the same stamp. The summary pass can stop early, but
    ///   only if the last run was clean.
    /// - Full: reads all pages and fetches all details again.
    ///
    /// The sync clears the checkpoint ([`WorkoutCache::set_fully_synced`])
    /// before the first request, and stops with
    /// [`WorkoutSyncError::CacheFailed`] if that write fails. Only a clean run
    /// (all pages, no failure, no cancellation) sets it again.
    ///
    /// The sync calls `progress` one time for each processed detail.
    pub fn sync_with(
        &self,
        cancel: &AtomicBool,
        full: bool,
        progress: &mut dyn FnMut(SyncProgress),
    ) -> Result<SyncOutcome, WorkoutSyncError> {
        let started_at = Utc::now();

        self.cache.create_schema().map_err(|error| {
            let message = redact(&error.to_string());
            self.logger
                .warn("cache schema creation failed", &[&message]);
            WorkoutSyncError::CacheFailed(message)
        })?;

        let (stamps, may_stop_early) = if full {
            (BTreeMap::new(), false)
        } else {
            let stamps = self.cache.summary_stamps().map_err(|error| {
                let message = redact(&error.to_string());
                self.logger.warn("could not read cache stamps", &[&message]);
                WorkoutSyncError::CacheFailed(message)
            })?;
            let fully_synced = self.cache.is_fully_synced().map_err(|error| {
                let message = redact(&error.to_string());
                self.logger
                    .warn("could not read sync checkpoint", &[&message]);
                WorkoutSyncError::CacheFailed(message)
            })?;
            (stamps, fully_synced)
        };

        // Clear the checkpoint here and not at each exit. Thus no early
        // return, crash or failed write can leave it set.
        self.cache.set_fully_synced(false).map_err(|error| {
            let message = redact(&error.to_string());
            self.logger
                .warn("could not clear sync checkpoint", &[&message]);
            WorkoutSyncError::CacheFailed(message)
        })?;

        let summaries = self.fetch_summaries(cancel, full, may_stop_early, &stamps)?;
        let total = summaries.len();
        if cancel.load(Ordering::Relaxed) {
            return Ok(outcome(started_at, total, 0, 0, 0, true));
        }

        let mut saved_count = 0;
        let mut skipped_count = 0;
        let mut failed_count = 0;
        for (completed, summary) in summaries.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(outcome(
                    started_at,
                    total,
                    saved_count,
                    skipped_count,
                    failed_count,
                    true,
                ));
            }

            if stamps
                .get(&summary.id)
                .is_some_and(|stamp| stamp.matches(summary))
            {
                skipped_count += 1;
                progress(SyncProgress {
                    completed: completed + 1,
                    total,
                    saved: saved_count,
                    skipped: skipped_count,
                });
                continue;
            }

            match self.client.result_detail(summary.id) {
                Ok(detail) => match self.cache.save_details(std::slice::from_ref(&detail)) {
                    Ok(_) => saved_count += 1,
                    Err(error) => {
                        // Do not log the result id. It names a logbook entry
                        // of the athlete.
                        let message = redact(&error.to_string());
                        self.logger.warn("cache save failed", &[&message]);
                        failed_count += 1;
                    }
                },
                Err(error) => {
                    let message = redact(&error.to_string());
                    self.logger.warn("detail fetch failed", &[&message]);
                    failed_count += 1;
                    if error.should_abort_sync() {
                        progress(SyncProgress {
                            completed: completed + 1,
                            total,
                            saved: saved_count,
                            skipped: skipped_count,
                        });
                        return Err(WorkoutSyncError::ClientFailed(message));
                    }
                }
            }

            progress(SyncProgress {
                completed: completed + 1,
                total,
                saved: saved_count,
                skipped: skipped_count,
            });
        }

        // The run is clean: no failure, no cancellation, and an early stop
        // only on a complete cache.
        if failed_count == 0 {
            self.record_clean_run();
        }
        Ok(outcome(
            started_at,
            total,
            saved_count,
            skipped_count,
            failed_count,
            false,
        ))
    }

    /// Reads the summary pages up to the largest page count that the API
    /// reports.
    ///
    /// With `may_stop_early`, the pass stops at the first page on which each
    /// summary is cached with the same stamp. The results are newest first,
    /// thus all older results are also in the cache.
    fn fetch_summaries(
        &self,
        cancel: &AtomicBool,
        full: bool,
        may_stop_early: bool,
        stamps: &BTreeMap<i64, crate::workout_cache::SummaryStamp>,
    ) -> Result<Vec<Workout>, WorkoutSyncError> {
        let mut summaries = Vec::new();
        let mut page = 1;
        let mut total_pages = 1;
        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let result = self
                .client
                .list_results(page, self.per_page)
                .map_err(|error| {
                    let message = redact(&error.to_string());
                    self.logger.error("summary fetch failed", &[&message]);
                    WorkoutSyncError::ClientFailed(message)
                })?;
            let page_fully_cached = !result.workouts.is_empty()
                && result.workouts.iter().all(|summary| {
                    stamps
                        .get(&summary.id)
                        .is_some_and(|stamp| stamp.matches(summary))
                });
            summaries.extend(result.workouts);
            total_pages = total_pages.max(result.total_pages.max(1));
            page += 1;
            if page > total_pages {
                break;
            }
            if !full && may_stop_early && page_fully_cached {
                break;
            }
        }
        Ok(summaries)
    }
}

impl WorkoutSyncCoordinator<'_> {
    /// Persists the checkpoint. A failure is not fatal: the checkpoint stays
    /// cleared and the next incremental run reads all pages.
    fn record_clean_run(&self) {
        if let Err(error) = self.cache.set_fully_synced(true) {
            let message = redact(&error.to_string());
            self.logger
                .warn("could not record sync checkpoint", &[&message]);
        }
    }
}

fn outcome(
    started_at: DateTime<Utc>,
    fetched_count: usize,
    saved_count: usize,
    skipped_count: usize,
    failed_count: usize,
    cancelled: bool,
) -> SyncOutcome {
    SyncOutcome {
        result: WorkoutSyncResult {
            fetched_count,
            saved_count,
            skipped_count,
            failed_count,
            started_at,
            finished_at: Utc::now(),
        },
        cancelled,
    }
}

/// A snapshot of the sync lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncState {
    /// End time of the last successful sync.
    pub last_sync_date: Option<DateTime<Utc>>,
    /// Workouts in the cache.
    pub total_workouts: usize,
    /// `true` while a sync runs.
    pub in_progress: bool,
    /// Redacted message of the last failed sync.
    pub last_error: Option<String>,
    /// Time of that failure.
    pub last_error_date: Option<DateTime<Utc>>,
    /// `true` if the last run was clean. The early page stop needs this.
    pub fully_synced: bool,
}

/// Tracks the sync lifecycle for the UI: `sync_started`, then
/// `sync_completed` or `sync_failed`. A retry calls `sync_started`, which
/// clears the error.
pub struct SyncStateTracker<'a> {
    cache: &'a dyn WorkoutCache,
    state: Mutex<SyncState>,
    logger: PrivacySafeLogger<'static>,
}

impl std::fmt::Debug for SyncStateTracker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncStateTracker")
            .field("state", &self.state())
            .finish_non_exhaustive()
    }
}

impl<'a> SyncStateTracker<'a> {
    /// Makes a tracker that reads its workout count from `cache`.
    #[must_use]
    pub fn new(cache: &'a dyn WorkoutCache) -> Self {
        SyncStateTracker {
            cache,
            state: Mutex::new(SyncState::default()),
            logger: logger("sync"),
        }
    }

    /// Returns the current state.
    #[must_use]
    pub fn state(&self) -> SyncState {
        self.state.lock().expect("sync state lock").clone()
    }

    /// Reads the workout count and the sync checkpoint again. On a cache
    /// failure, it logs and keeps the old values.
    pub fn refresh_workout_count(&self) {
        match self.cache.list_workouts() {
            Ok(workouts) => {
                self.state.lock().expect("sync state lock").total_workouts = workouts.len();
            }
            Err(error) => {
                let message = redact(&error.to_string());
                self.logger
                    .warn("could not count cached workouts", &[&message]);
            }
        }
        match self.cache.is_fully_synced() {
            Ok(fully_synced) => {
                self.state.lock().expect("sync state lock").fully_synced = fully_synced;
            }
            Err(error) => {
                let message = redact(&error.to_string());
                self.logger
                    .warn("could not read the sync checkpoint", &[&message]);
            }
        }
    }

    /// Marks a sync as started and clears the last error.
    pub fn sync_started(&self) {
        let mut state = self.state.lock().expect("sync state lock");
        state.in_progress = true;
        state.last_error = None;
        state.last_error_date = None;
    }

    /// Marks a sync as successful and reads the count again.
    pub fn sync_completed(&self) {
        {
            let mut state = self.state.lock().expect("sync state lock");
            state.in_progress = false;
            state.last_sync_date = Some(Utc::now());
            state.last_error = None;
            state.last_error_date = None;
        }
        self.refresh_workout_count();
    }

    /// Records a failure and reads the count again.
    pub fn sync_failed(&self, error: &WorkoutSyncError) {
        let message = redact(&error.to_string());
        {
            let mut state = self.state.lock().expect("sync state lock");
            state.in_progress = false;
            state.last_error = Some(message.clone());
            state.last_error_date = Some(Utc::now());
        }
        self.logger.error("sync failed", &[&message]);
        self.refresh_workout_count();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept2::{Concept2Error, ResultsPage};
    use crate::token_store::SecretToken;
    use crate::workout_cache::{CacheError, InMemoryWorkoutCache, SqliteWorkoutCache};
    use rowplay_core::demo::demo_details;
    use rowplay_core::models::{Sport, WorkoutDetail};
    use std::collections::BTreeMap;

    struct TestClient {
        summaries: Vec<Workout>,
        details: BTreeMap<i64, WorkoutDetail>,
        detail_failures: BTreeMap<i64, Concept2Error>,
        summary_failure: Option<Concept2Error>,
        calls: Mutex<Vec<String>>,
    }

    impl TestClient {
        fn new(details: Vec<WorkoutDetail>) -> Self {
            let mut sorted = details;
            sorted.sort_by(|a, b| {
                b.workout
                    .date
                    .cmp(&a.workout.date)
                    .then_with(|| b.id().cmp(&a.id()))
            });
            TestClient {
                summaries: sorted.iter().map(WorkoutDetail::summary).collect(),
                details: sorted.into_iter().map(|d| (d.id(), d)).collect(),
                detail_failures: BTreeMap::new(),
                summary_failure: None,
                calls: Mutex::new(Vec::new()),
            }
        }

        fn failing_detail(mut self, id: i64, error: Concept2Error) -> Self {
            self.detail_failures.insert(id, error);
            self
        }

        fn failing_summaries(mut self, error: Concept2Error) -> Self {
            self.summary_failure = Some(error);
            self
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().expect("calls lock").clone()
        }
    }

    impl Concept2Client for TestClient {
        fn list_results(&self, page: u32, per_page: u32) -> Result<ResultsPage, Concept2Error> {
            self.calls
                .lock()
                .expect("calls lock")
                .push(format!("list:{page}"));
            if let Some(error) = &self.summary_failure {
                return Err(error.clone());
            }
            if per_page == 0 {
                return Ok(ResultsPage {
                    workouts: Vec::new(),
                    page,
                    total_pages: page,
                });
            }
            let total_pages = self.summaries.len().div_ceil(per_page as usize).max(1) as u32;
            let start = (page.max(1) as usize - 1) * per_page as usize;
            Ok(ResultsPage {
                workouts: self
                    .summaries
                    .iter()
                    .skip(start)
                    .take(per_page as usize)
                    .cloned()
                    .collect(),
                page: page.max(1),
                total_pages,
            })
        }

        fn result_detail(&self, id: i64) -> Result<WorkoutDetail, Concept2Error> {
            self.calls
                .lock()
                .expect("calls lock")
                .push(format!("detail:{id}"));
            if let Some(error) = self.detail_failures.get(&id) {
                return Err(error.clone());
            }
            self.details
                .get(&id)
                .cloned()
                .ok_or(Concept2Error::NotFound(id))
        }

        fn strokes(
            &self,
            id: i64,
            _sport: Sport,
        ) -> Result<Vec<rowplay_core::models::Stroke>, Concept2Error> {
            self.calls
                .lock()
                .expect("calls lock")
                .push(format!("strokes:{id}"));
            self.details
                .get(&id)
                .map(|detail| detail.strokes.clone())
                .ok_or(Concept2Error::NotFound(id))
        }
    }

    /// A cache that refuses each write of details.
    struct UnwritableCache {
        inner: InMemoryWorkoutCache,
    }

    impl WorkoutCache for UnwritableCache {
        fn create_schema(&self) -> Result<(), CacheError> {
            self.inner.create_schema()
        }

        fn is_fully_synced(&self) -> Result<bool, CacheError> {
            self.inner.is_fully_synced()
        }

        fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
            self.inner.set_fully_synced(fully_synced)
        }

        fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
            self.inner.list_workouts()
        }

        fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
            self.inner.details(ids)
        }

        fn save_details(&self, _details: &[WorkoutDetail]) -> Result<usize, CacheError> {
            Err(CacheError::Query("disk is full".to_owned()))
        }

        fn clear(&self) -> Result<usize, CacheError> {
            self.inner.clear()
        }
    }

    /// A cache whose checkpoint writes fail while `refuse_checkpoint` is set.
    #[derive(Default)]
    struct FlakyCheckpointCache {
        inner: InMemoryWorkoutCache,
        refuse_checkpoint: AtomicBool,
    }

    impl WorkoutCache for FlakyCheckpointCache {
        fn create_schema(&self) -> Result<(), CacheError> {
            self.inner.create_schema()
        }

        fn is_fully_synced(&self) -> Result<bool, CacheError> {
            self.inner.is_fully_synced()
        }

        fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
            if self.refuse_checkpoint.load(Ordering::Relaxed) {
                return Err(CacheError::Query("database is locked".to_owned()));
            }
            self.inner.set_fully_synced(fully_synced)
        }

        fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
            self.inner.list_workouts()
        }

        fn details(&self, ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
            self.inner.details(ids)
        }

        fn save_details(&self, details: &[WorkoutDetail]) -> Result<usize, CacheError> {
            self.inner.save_details(details)
        }

        fn clear(&self) -> Result<usize, CacheError> {
            self.inner.clear()
        }
    }

    struct SchemalessCache;

    impl WorkoutCache for SchemalessCache {
        fn create_schema(&self) -> Result<(), CacheError> {
            Err(CacheError::Schema("bad schema".to_owned()))
        }

        fn is_fully_synced(&self) -> Result<bool, CacheError> {
            Ok(false)
        }

        fn set_fully_synced(&self, _fully_synced: bool) -> Result<(), CacheError> {
            Ok(())
        }

        fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
            Ok(Vec::new())
        }

        fn details(&self, _ids: &[i64]) -> Result<BTreeMap<i64, WorkoutDetail>, CacheError> {
            Ok(BTreeMap::new())
        }

        fn save_details(&self, _details: &[WorkoutDetail]) -> Result<usize, CacheError> {
            Ok(0)
        }

        fn clear(&self) -> Result<usize, CacheError> {
            Ok(0)
        }
    }

    fn demo_client() -> TestClient {
        TestClient::new(demo_details())
    }

    #[test]
    fn syncs_every_page_then_every_detail() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        let coordinator = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5);

        let mut seen = Vec::new();
        let outcome = coordinator
            .sync_with(&AtomicBool::new(false), false, &mut |progress| {
                seen.push(progress);
            })
            .unwrap();

        assert!(!outcome.cancelled);
        assert_eq!(outcome.result.fetched_count, 17);
        assert_eq!(outcome.result.saved_count, 17);
        assert_eq!(outcome.result.failed_count, 0);
        assert!(outcome.result.started_at <= outcome.result.finished_at);
        assert_eq!(cache.list_workouts().unwrap().len(), 17);
        assert!(cache.has_schema());

        // Four pages (5, 5, 5, 2), then one detail request for each summary.
        assert_eq!(
            &client.calls()[..4],
            &["list:1", "list:2", "list:3", "list:4"]
        );
        assert_eq!(client.calls().len(), 4 + 17);
        assert!(
            client.calls()[4..]
                .iter()
                .all(|call| call.starts_with("detail:"))
        );

        assert_eq!(seen.len(), 17);
        assert_eq!(seen[0].completed, 1);
        assert_eq!(seen[0].total, 17);
        assert_eq!(seen[0].saved, 1);
        assert_eq!(seen[0].skipped, 0);
        assert_eq!(seen[16].completed, 17);
        assert_eq!(seen[16].total, 17);
        assert_eq!(seen[16].saved, 17);
        assert_eq!(seen[16].skipped, 0);
    }

    #[test]
    fn sync_all_is_the_uncancellable_shortcut() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        let result = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_all()
            .unwrap();
        assert_eq!(result.fetched_count, 17);
        assert_eq!(result.saved_count, 17);
        assert_eq!(result.failed_count, 0);
    }

    #[test]
    fn counts_per_workout_failures_and_continues() {
        let client = demo_client()
            .failing_detail(1001, Concept2Error::NotFound(1001))
            .failing_detail(1004, Concept2Error::Decode("malformed payload".into()));
        let cache = InMemoryWorkoutCache::default();
        let outcome = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_with(&AtomicBool::new(false), false, &mut |_| {})
            .unwrap();

        assert_eq!(outcome.result.fetched_count, 17);
        assert_eq!(outcome.result.saved_count, 15);
        assert_eq!(outcome.result.failed_count, 2);
        assert!(!outcome.cancelled);
        assert_eq!(cache.list_workouts().unwrap().len(), 15);
        assert_eq!(client.calls().len(), 1 + 17);
    }

    #[test]
    fn a_failed_cache_save_counts_and_continues() {
        let client = demo_client();
        let cache = UnwritableCache {
            inner: InMemoryWorkoutCache::default(),
        };
        let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 10)
            .sync_with(&AtomicBool::new(false), false, &mut |_| {})
            .unwrap();

        assert_eq!(outcome.result.fetched_count, 17);
        assert_eq!(outcome.result.saved_count, 0);
        assert_eq!(outcome.result.failed_count, 17);
        assert!(cache.inner.list_workouts().unwrap().is_empty());
    }

    #[test]
    fn aborting_statuses_stop_the_sync() {
        for error in [
            Concept2Error::Unauthorized,
            Concept2Error::Forbidden,
            Concept2Error::RateLimited {
                retry_after_secs: Some(30),
            },
            Concept2Error::Http { status: 401 },
            Concept2Error::Http { status: 403 },
            Concept2Error::Http { status: 429 },
        ] {
            let client = demo_client().failing_detail(1001, error.clone());
            let cache = InMemoryWorkoutCache::default();
            let outcome = WorkoutSyncCoordinator::new(&client, &cache).sync_with(
                &AtomicBool::new(false),
                false,
                &mut |_| {},
            );
            assert_eq!(
                outcome,
                Err(WorkoutSyncError::ClientFailed(redact(&error.to_string()))),
                "{error}"
            );
            let calls = client.calls();
            assert_eq!(calls.len(), 1 + 1, "{error}: {calls:?}");
            assert!(cache.list_workouts().unwrap().is_empty());
        }
    }

    #[test]
    fn a_summary_failure_is_fatal() {
        let client = demo_client().failing_summaries(Concept2Error::Unauthorized);
        let cache = InMemoryWorkoutCache::default();
        let error = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_all()
            .unwrap_err();
        assert_eq!(
            error,
            WorkoutSyncError::ClientFailed("Concept2 rejected the token".to_owned())
        );
        assert_eq!(client.calls(), vec!["list:1"]);
    }

    #[test]
    fn a_schema_failure_is_fatal_and_touches_nothing() {
        let client = demo_client();
        let cache = SchemalessCache;
        let error = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_all()
            .unwrap_err();
        assert_eq!(
            error,
            WorkoutSyncError::CacheFailed("cache schema creation failed: bad schema".to_owned())
        );
        assert!(
            client.calls().is_empty(),
            "no request may precede schema creation"
        );
    }

    #[test]
    fn a_pre_set_cancel_flag_stops_before_the_summaries() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        let cancel = AtomicBool::new(true);
        let outcome = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_with(&cancel, false, &mut |_| {})
            .unwrap();

        assert!(outcome.cancelled);
        assert_eq!(outcome.result.fetched_count, 0);
        assert_eq!(outcome.result.saved_count, 0);
        assert!(client.calls().is_empty());
        assert!(cache.has_schema());
    }

    #[test]
    fn cancelling_mid_way_keeps_what_was_written() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        let cancel = AtomicBool::new(false);
        let outcome = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_with(&cancel, false, &mut |progress| {
                if progress.completed == 3 {
                    cancel.store(true, Ordering::Relaxed);
                }
            })
            .unwrap();

        assert!(outcome.cancelled);
        assert_eq!(outcome.result.fetched_count, 17);
        assert_eq!(outcome.result.saved_count, 3);
        assert_eq!(outcome.result.failed_count, 0);
        assert_eq!(cache.list_workouts().unwrap().len(), 3);
        assert_eq!(client.calls().len(), 1 + 3);
    }

    /// After a cancelled first sync, the next incremental run must not stop
    /// at page 1.
    #[test]
    fn an_incremental_sync_after_a_cancelled_run_fetches_the_missing_pages() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();

        let cancel = AtomicBool::new(false);
        let first = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5).sync_with(
            &cancel,
            false,
            &mut |progress| {
                if progress.completed == 5 {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
        );
        let outcome = first.unwrap();
        assert!(outcome.cancelled);
        assert_eq!(outcome.result.saved_count, 5);
        assert_eq!(cache.list_workouts().unwrap().len(), 5);
        assert!(
            !cache.is_fully_synced().unwrap(),
            "a cancelled run must not leave the cache marked complete"
        );
        let after_cancel = client.calls().len();

        // The SQLite test below covers the app restart.
        let second = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(second.saved_count, 12, "the older details are fetched");
        assert_eq!(second.skipped_count, 5, "page 1 is still skipped");
        assert_eq!(cache.list_workouts().unwrap().len(), 17);
        let calls = &client.calls()[after_cancel..];
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.starts_with("list:"))
                .count(),
            4,
            "an interrupted history must be walked to the end: {calls:?}"
        );
        assert!(
            !calls.contains(&"detail:1001".to_owned()),
            "the cancelled run's details must not be refetched: {calls:?}"
        );
        assert!(cache.is_fully_synced().unwrap(), "and now it is complete");
    }

    #[test]
    fn a_failed_detail_is_refetched_on_the_next_incremental_run() {
        let client = demo_client().failing_detail(1001, Concept2Error::NotFound(1001));
        let cache = InMemoryWorkoutCache::default();
        let first = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_all()
            .unwrap();
        assert_eq!(first.failed_count, 1);
        assert_eq!(first.skipped_count, 0);
        assert!(
            !cache.is_fully_synced().unwrap(),
            "a run with failures must not be marked complete"
        );

        // A new client simulates a Logbook without the failure.
        let recovered = demo_client();
        let second = WorkoutSyncCoordinator::new(&recovered, &cache)
            .sync_all()
            .unwrap();
        assert_eq!(
            second.saved_count, 1,
            "only the failed workout is refetched"
        );
        assert_eq!(second.skipped_count, 16);
        assert_eq!(second.failed_count, 0);
        let calls = recovered.calls();
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.starts_with("detail:"))
                .count(),
            1,
            "{calls:?}"
        );
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.as_str() == "detail:1001")
                .count(),
            1
        );
        assert!(cache.is_fully_synced().unwrap());
    }

    #[test]
    fn a_clean_run_restores_the_early_stop() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert!(cache.is_fully_synced().unwrap());
        let baseline = client.calls().len();

        let second = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(second.fetched_count, 5, "early stop at page 1");
        assert_eq!(second.skipped_count, 5);
        assert_eq!(&client.calls()[baseline..], &["list:1"]);
        assert!(
            cache.is_fully_synced().unwrap(),
            "a permitted early stop keeps the cache marked complete"
        );

        let third_baseline = client.calls().len();
        let third = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(third.fetched_count, 5);
        assert_eq!(&client.calls()[third_baseline..], &["list:1"]);
    }

    /// An interrupted run after a clean run must not leave the checkpoint
    /// set, also when the cache then refuses checkpoint writes. A set
    /// checkpoint makes the next incremental run stop at the newest page.
    #[test]
    fn an_interrupted_run_after_a_clean_one_cannot_leave_a_stale_checkpoint() {
        let library = demo_client();
        // The Logbook at an earlier time: the oldest 7 of the 17 results.
        let older = TestClient::new(
            library.summaries[10..]
                .iter()
                .map(|summary| library.details[&summary.id].clone())
                .collect(),
        );
        let cache = FlakyCheckpointCache::default();
        let clean = WorkoutSyncCoordinator::with_per_page(&older, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(clean.saved_count, 7);
        assert!(cache.is_fully_synced().unwrap(), "an earlier clean run");

        // Ten new results: pages 1 and 2 are new, page 3 is cached. The run is
        // cancelled after it saves the details of page 1, and the cache then
        // refuses checkpoint writes.
        let cancel = AtomicBool::new(false);
        let interrupted = WorkoutSyncCoordinator::with_per_page(&library, &cache, 5).sync_with(
            &cancel,
            false,
            &mut |progress| {
                if progress.completed == 5 {
                    cancel.store(true, Ordering::Relaxed);
                    cache.refuse_checkpoint.store(true, Ordering::Relaxed);
                }
            },
        );
        assert!(interrupted.unwrap().cancelled);
        assert_eq!(cache.list_workouts().unwrap().len(), 12);

        cache.refuse_checkpoint.store(false, Ordering::Relaxed);
        let calls_before = library.calls().len();
        let next = WorkoutSyncCoordinator::with_per_page(&library, &cache, 5)
            .sync_all()
            .unwrap();
        let calls = &library.calls()[calls_before..];
        assert_eq!(
            next.saved_count, 5,
            "page 2's new workouts are fetched: {calls:?}"
        );
        assert_eq!(cache.list_workouts().unwrap().len(), 17);
        assert!(cache.is_fully_synced().unwrap());
    }

    #[test]
    fn the_checkpoint_is_cleared_while_a_run_is_in_flight() {
        for full in [false, true] {
            let client = demo_client();
            let cache = InMemoryWorkoutCache::default();
            WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
                .sync_all()
                .unwrap();
            assert!(cache.is_fully_synced().unwrap());

            let mut seen = Vec::new();
            WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
                .sync_with(&AtomicBool::new(false), full, &mut |_| {
                    seen.push(cache.is_fully_synced().unwrap());
                })
                .unwrap();
            assert!(!seen.is_empty(), "full: {full}");
            assert!(
                seen.iter().all(|fully_synced| !fully_synced),
                "full: {full}: {seen:?}"
            );
            assert!(cache.is_fully_synced().unwrap(), "full: {full}");
        }
    }

    #[test]
    fn a_checkpoint_that_cannot_be_cleared_stops_the_sync() {
        let client = demo_client();
        let cache = FlakyCheckpointCache::default();
        WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        let calls_before = client.calls().len();

        cache.refuse_checkpoint.store(true, Ordering::Relaxed);
        let error = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap_err();
        assert_eq!(
            error,
            WorkoutSyncError::CacheFailed("cache query failed: database is locked".to_owned())
        );
        assert_eq!(client.calls().len(), calls_before, "no request was sent");
    }

    #[test]
    fn an_incremental_resync_skips_every_unchanged_detail() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();

        let first = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(first.fetched_count, 17);
        assert_eq!(first.saved_count, 17);
        assert_eq!(first.skipped_count, 0);
        let first_calls = client.calls();
        assert_eq!(first_calls.len(), 4 + 17, "4 pages + 17 details");

        let second = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(second.fetched_count, 5, "only the first page is walked");
        assert_eq!(second.saved_count, 0);
        assert_eq!(second.skipped_count, 5);
        assert_eq!(second.failed_count, 0);
        let second_calls = &client.calls()[first_calls.len()..];
        assert_eq!(
            second_calls,
            &["list:1"],
            "an unchanged library must issue zero detail requests"
        );
    }

    #[test]
    fn a_changed_summary_stamp_refetches_only_that_workout() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();

        // The Logbook gives a new stamp for one result.
        let mut edited = client.details[&1001].clone();
        edited.workout.date = "2026-05-27 09:00:00".to_owned();
        let client = TestClient {
            summaries: {
                let mut summaries = client.summaries.clone();
                for summary in &mut summaries {
                    if summary.id == 1001 {
                        summary.date = edited.workout.date.clone();
                    }
                }
                summaries
            },
            details: {
                let mut details = client.details.clone();
                details.insert(1001, edited);
                details
            },
            detail_failures: BTreeMap::new(),
            summary_failure: None,
            calls: Mutex::new(Vec::new()),
        };

        let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        // The early stop needs a page that is fully cached. Thus the pass
        // continues after the page with the change.
        assert_eq!(outcome.saved_count, 1, "only 1001 is refetched");
        assert_eq!(
            outcome.skipped_count,
            outcome.fetched_count - 1,
            "every other walked summary is skipped"
        );
        let calls = client.calls();
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.starts_with("detail:"))
                .count(),
            1,
            "{calls:?}"
        );
        assert!(calls.contains(&"detail:1001".to_owned()), "{calls:?}");
    }

    #[test]
    fn a_full_resync_ignores_the_cache_and_walks_every_page() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        let calls_after_incremental = client.calls().len();

        let full = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all_mode(true)
            .unwrap();
        assert_eq!(full.fetched_count, 17);
        assert_eq!(full.saved_count, 17);
        assert_eq!(full.skipped_count, 0);
        let full_calls = &client.calls()[calls_after_incremental..];
        assert_eq!(
            full_calls
                .iter()
                .filter(|call| call.starts_with("list:"))
                .count(),
            4,
            "full mode pages to the reported end"
        );
        assert_eq!(
            full_calls
                .iter()
                .filter(|call| call.starts_with("detail:"))
                .count(),
            17
        );
    }

    #[test]
    fn incremental_paging_continues_past_a_partly_changed_page() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        // The cache holds only the newest result. Page 1 is not fully cached,
        // thus the pass reads all pages.
        cache
            .save_details(&[client.details[&1005].clone()])
            .unwrap();
        let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_all()
            .unwrap();
        assert_eq!(outcome.fetched_count, 17);
        assert_eq!(outcome.saved_count, 16);
        assert_eq!(outcome.skipped_count, 1);
    }

    #[test]
    fn progress_reports_saved_and_skipped() {
        let client = demo_client();
        let cache = InMemoryWorkoutCache::default();
        cache.save_details(&demo_details()).unwrap();
        // An earlier clean run, so that the pass stops after one page.
        cache.set_fully_synced(true).unwrap();
        let mut seen = Vec::new();
        WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
            .sync_with(&AtomicBool::new(false), false, &mut |progress| {
                seen.push(progress);
            })
            .unwrap();
        assert_eq!(seen.len(), 5, "one entry per summary on the walked page");
        assert_eq!(seen[4].completed, 5);
        assert_eq!(seen[4].skipped, 5);
        assert_eq!(seen[4].saved, 0);
    }

    #[test]
    fn an_empty_logbook_syncs_cleanly() {
        let client = TestClient::new(Vec::new());
        let cache = InMemoryWorkoutCache::default();
        let outcome = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_with(&AtomicBool::new(false), false, &mut |_| {})
            .unwrap();
        assert!(!outcome.cancelled);
        assert_eq!(outcome.result.fetched_count, 0);
        assert_eq!(client.calls(), vec!["list:1"]);
    }

    #[test]
    fn the_early_stop_guard_survives_a_restart_on_sqlite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workouts.sqlite");
        let client = demo_client();

        {
            let cache = SqliteWorkoutCache::open(&path).unwrap();
            let cancel = AtomicBool::new(false);
            let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
                .sync_with(&cancel, false, &mut |progress| {
                    if progress.completed == 5 {
                        cancel.store(true, Ordering::Relaxed);
                    }
                })
                .unwrap();
            assert!(outcome.cancelled);
            assert!(!cache.is_fully_synced().unwrap());
        }

        // Restart: open the store again and do an incremental sync.
        {
            let cache = SqliteWorkoutCache::open(&path).unwrap();
            assert!(
                !cache.is_fully_synced().unwrap(),
                "the checkpoint is persisted, not in-memory"
            );
            let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
                .sync_all()
                .unwrap();
            assert_eq!(outcome.saved_count, 12, "older pages are fetched");
            assert_eq!(outcome.skipped_count, 5);
            assert_eq!(cache.list_workouts().unwrap().len(), 17);
            assert!(cache.is_fully_synced().unwrap());
        }

        {
            let cache = SqliteWorkoutCache::open(&path).unwrap();
            let outcome = WorkoutSyncCoordinator::with_per_page(&client, &cache, 5)
                .sync_all()
                .unwrap();
            assert_eq!(outcome.fetched_count, 5, "early stop restored");
            assert_eq!(outcome.skipped_count, 5);
        }
    }

    #[test]
    fn the_state_tracker_follows_the_lifecycle() {
        let cache = InMemoryWorkoutCache::default();
        cache.create_schema().unwrap();
        cache.save_details(&demo_details()).unwrap();
        let tracker = SyncStateTracker::new(&cache);

        assert_eq!(tracker.state(), SyncState::default());

        tracker.refresh_workout_count();
        assert_eq!(tracker.state().total_workouts, 17);

        tracker.sync_started();
        let started = tracker.state();
        assert!(started.in_progress);
        assert_eq!(started.last_error, None);

        tracker.sync_completed();
        let completed = tracker.state();
        assert!(!completed.in_progress);
        assert!(completed.last_sync_date.is_some());
        assert_eq!(completed.last_error, None);
        assert_eq!(completed.total_workouts, 17);

        tracker.sync_started();
        tracker.sync_failed(&WorkoutSyncError::ClientFailed("rate limited".to_owned()));
        let failed = tracker.state();
        assert!(!failed.in_progress);
        assert_eq!(
            failed.last_error.as_deref(),
            Some("Sync client failed: rate limited")
        );
        assert!(failed.last_error_date.is_some());
        assert_eq!(failed.total_workouts, 17);

        tracker.sync_completed();
        let retried = tracker.state();
        assert_eq!(retried.last_error, None);
        assert_eq!(retried.last_error_date, None);
    }

    #[test]
    fn the_tracker_survives_a_cache_that_cannot_be_read() {
        let cache = UnwritableCache {
            inner: InMemoryWorkoutCache::default(),
        };
        let tracker = SyncStateTracker::new(&cache);
        tracker.refresh_workout_count();
        assert_eq!(tracker.state().total_workouts, 0);
    }

    #[test]
    fn sync_errors_are_privacy_safe() {
        let token = SecretToken::new("test-token-abc123").unwrap();
        assert_eq!(token.expose(), "test-token-abc123");
        for error in [
            WorkoutSyncError::ClientFailed("Concept2 rejected the token".to_owned()),
            WorkoutSyncError::CacheFailed("cache query failed".to_owned()),
            WorkoutSyncError::MappingFailed("malformed payload".to_owned()),
        ] {
            let text = format!("{error} {error:?}");
            assert!(!text.contains("test-token-abc123"), "{text}");
        }
    }
}
