// SPDX-License-Identifier: GPL-3.0-or-later
//! The live-mode poll: page 1 only.
//!
//! A live poll must not write [`WorkoutCache::set_fully_synced`], also not a
//! value that it read. A sync can run at the same time and clears the
//! checkpoint at its start. A wrong `true` makes the next incremental sync
//! lose older history. A wrong `false` makes each restart download all data
//! again.
//!
//! The result id identifies a new workout, not the count or the position.
//!
//! A log out sets the cancel flag ([`crate::account`]). The poll then stops
//! before its next detail request and keeps the saved data.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

use rowplay_core::privacy::redact;

use crate::concept2::{Concept2Client, Concept2Error};
use crate::logging::logger;
use crate::workout_cache::WorkoutCache;

/// The result of one live poll of page 1.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LivePollResult {
    /// Summaries on page 1.
    pub fetched_count: usize,
    /// Details written to the cache.
    pub saved_count: usize,
    /// Page-1 ids that were known.
    pub skipped_count: usize,
    /// Ids that this poll saved.
    pub new_ids: Vec<i64>,
    /// `true` if the cancel flag stopped the poll. The next poll imports the
    /// remaining ids.
    pub cancelled: bool,
}

/// Live-poll failures.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum LivePollError {
    /// Concept2 rejected the token (401 or 403). Live mode must stop.
    #[error("Concept2 rejected the token")]
    Unauthorized,
    /// Rate limit (429).
    #[error("Concept2 rate limit reached")]
    RateLimited {
        /// Seconds from `Retry-After`, if present.
        retry_after_secs: Option<u64>,
    },
    /// The demo path has no mock workout generator.
    #[error("live poll not implemented")]
    NotImplemented,
    /// A cache I/O failure.
    #[error("live poll cache failed: {0}")]
    Cache(String),
    /// A different client or transport failure.
    #[error("live poll failed: {0}")]
    Client(String),
}

/// The page size of the live poll.
pub const LIVE_PER_PAGE: u32 = 25;

/// Fetches the newest results page and imports the unknown ids. Does not
/// change the full-history checkpoint.
///
/// The poll reads `cancel` before each detail request. `known_ids` holds the
/// ids that the session knows. The ids in the cache are also known, thus a
/// corrected result with the same id is not new.
pub fn poll_recent(
    client: &dyn Concept2Client,
    cache: &dyn WorkoutCache,
    known_ids: &BTreeSet<i64>,
    cancel: &AtomicBool,
) -> Result<LivePollResult, LivePollError> {
    let log = logger("live-poll");

    cache.create_schema().map_err(|error| {
        let message = redact(&error.to_string());
        log.warn("cache schema creation failed", &[&message]);
        LivePollError::Cache(message)
    })?;

    let page = client
        .list_results(1, LIVE_PER_PAGE)
        .map_err(|error| map_client_error(&log, error))?;

    let cached_ids: BTreeSet<i64> = cache
        .list_workouts()
        .map_err(|error| {
            let message = redact(&error.to_string());
            LivePollError::Cache(message)
        })?
        .into_iter()
        .map(|w| w.id)
        .collect();

    let mut result = LivePollResult {
        fetched_count: page.workouts.len(),
        ..LivePollResult::default()
    };

    for summary in &page.workouts {
        let id = summary.id;
        if known_ids.contains(&id) || cached_ids.contains(&id) {
            result.skipped_count += 1;
            continue;
        }
        if cancel.load(Ordering::Relaxed) {
            result.cancelled = true;
            break;
        }
        match client.result_detail(id) {
            Ok(detail) => match cache.save_details(std::slice::from_ref(&detail)) {
                Ok(_) => {
                    result.saved_count += 1;
                    result.new_ids.push(id);
                }
                Err(error) => {
                    // Do not log the result id. It names a logbook entry of
                    // the athlete.
                    let message = redact(&error.to_string());
                    log.warn("cache save failed", &[&message]);
                    return Err(LivePollError::Cache(message));
                }
            },
            Err(error) => {
                return Err(map_client_error(&log, error));
            }
        }
    }

    Ok(result)
}

fn map_client_error(
    log: &rowplay_core::privacy::PrivacySafeLogger<'static>,
    error: Concept2Error,
) -> LivePollError {
    let message = redact(&error.to_string());
    log.warn("live poll client error", &[&message]);
    match error {
        Concept2Error::Unauthorized | Concept2Error::Forbidden => LivePollError::Unauthorized,
        Concept2Error::RateLimited { retry_after_secs } => {
            LivePollError::RateLimited { retry_after_secs }
        }
        other => LivePollError::Client(redact(&other.to_string())),
    }
}

/// Returns `true` if the checkpoint did not change.
#[must_use]
pub fn checkpoint_untouched(before: bool, after: bool) -> bool {
    before == after
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use rowplay_core::models::{Sport, Workout, WorkoutDetail};

    use crate::concept2::{Concept2Client, Concept2Error, ResultsPage};
    use crate::workout_cache::{CacheError, InMemoryWorkoutCache, WorkoutCache};

    fn detail(id: i64, date: &str) -> WorkoutDetail {
        WorkoutDetail {
            workout: Workout::new(id, date, Sport::Rower, 2000.0, 400.0, 100.0),
            strokes: Vec::new(),
            splits: Vec::new(),
        }
    }

    struct ScriptedClient {
        list: Mutex<Vec<Result<ResultsPage, Concept2Error>>>,
        details: BTreeMap<i64, WorkoutDetail>,
        calls: Mutex<Vec<String>>,
    }

    impl ScriptedClient {
        fn new(list: Vec<Result<ResultsPage, Concept2Error>>, details: Vec<WorkoutDetail>) -> Self {
            ScriptedClient {
                list: Mutex::new(list),
                details: details.into_iter().map(|d| (d.id(), d)).collect(),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().expect("calls").clone()
        }
    }

    impl Concept2Client for ScriptedClient {
        fn list_results(&self, page: u32, per_page: u32) -> Result<ResultsPage, Concept2Error> {
            self.calls
                .lock()
                .expect("calls")
                .push(format!("list:{page}:{per_page}"));
            let mut queue = self.list.lock().expect("list");
            if queue.is_empty() {
                return Ok(ResultsPage::default());
            }
            queue.remove(0)
        }

        fn result_detail(&self, id: i64) -> Result<WorkoutDetail, Concept2Error> {
            self.calls
                .lock()
                .expect("calls")
                .push(format!("detail:{id}"));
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
                .expect("calls")
                .push(format!("strokes:{id}"));
            Ok(Vec::new())
        }
    }

    fn page(workouts: Vec<Workout>) -> ResultsPage {
        ResultsPage {
            workouts,
            page: 1,
            total_pages: 1,
        }
    }

    fn not_cancelled() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn checkpoint_invariant_holds_when_fully_synced_is_true() {
        let cache = InMemoryWorkoutCache::default();
        cache.set_fully_synced(true).unwrap();
        let existing = detail(1, "2026-01-01 12:00:00");
        cache.save_details(std::slice::from_ref(&existing)).unwrap();

        let client = ScriptedClient::new(
            vec![Ok(page(vec![existing.workout.clone()]))],
            vec![existing],
        );
        let before = cache.is_fully_synced().unwrap();
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        let after = cache.is_fully_synced().unwrap();

        assert!(checkpoint_untouched(before, after));
        assert!(before && after, "true must stay true");
        assert_eq!(result.saved_count, 0);
        assert_eq!(result.skipped_count, 1);
        assert_eq!(client.calls(), vec!["list:1:25"]);
    }

    #[test]
    fn checkpoint_invariant_holds_when_fully_synced_is_false() {
        let cache = InMemoryWorkoutCache::default();
        assert!(!cache.is_fully_synced().unwrap());

        let fresh = detail(42, "2026-09-01 08:00:00");
        let client = ScriptedClient::new(vec![Ok(page(vec![fresh.workout.clone()]))], vec![fresh]);
        let before = cache.is_fully_synced().unwrap();
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        let after = cache.is_fully_synced().unwrap();

        assert!(checkpoint_untouched(before, after));
        assert!(!before && !after, "false must stay false");
        assert_eq!(result.new_ids, vec![42]);
        assert_eq!(result.saved_count, 1);
    }

    #[test]
    fn checkpoint_invariant_assert_bites_on_corruption() {
        let caught = std::panic::catch_unwind(|| {
            assert!(
                checkpoint_untouched(true, false),
                "checkpoint must not flip"
            );
        });
        assert!(caught.is_err(), "a flipped checkpoint must fail the assert");
        assert!(checkpoint_untouched(true, true));
        assert!(checkpoint_untouched(false, false));
    }

    #[test]
    fn unchanged_page_skips_everything() {
        let cache = InMemoryWorkoutCache::default();
        let a = detail(1, "2026-01-02 10:00:00");
        let b = detail(2, "2026-01-01 10:00:00");
        cache.save_details(&[a.clone(), b.clone()]).unwrap();
        cache.set_fully_synced(true).unwrap();

        let client = ScriptedClient::new(
            vec![Ok(page(vec![a.workout.clone(), b.workout.clone()]))],
            vec![a, b],
        );
        let before = cache.is_fully_synced().unwrap();
        let before_ids: BTreeSet<i64> = cache
            .list_workouts()
            .unwrap()
            .into_iter()
            .map(|w| w.id)
            .collect();
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        assert_eq!(result.saved_count, 0);
        assert_eq!(result.skipped_count, 2);
        assert!(result.new_ids.is_empty());
        assert_eq!(cache.is_fully_synced().unwrap(), before);
        let after_ids: BTreeSet<i64> = cache
            .list_workouts()
            .unwrap()
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert_eq!(
            after_ids, before_ids,
            "200 with no new ids must add nothing"
        );
        assert_eq!(client.calls(), vec!["list:1:25"]);
    }

    #[test]
    fn one_new_result_is_imported_by_id() {
        let cache = InMemoryWorkoutCache::default();
        let old = detail(1, "2026-01-01 10:00:00");
        cache.save_details(std::slice::from_ref(&old)).unwrap();

        let fresh = detail(99, "2026-09-18 18:00:00");
        let client = ScriptedClient::new(
            vec![
                Ok(page(vec![fresh.workout.clone(), old.workout.clone()])),
                Ok(page(vec![fresh.workout.clone(), old.workout.clone()])),
            ],
            vec![fresh.clone(), old.clone()],
        );
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        assert_eq!(result.new_ids, vec![99]);
        assert_eq!(result.saved_count, 1);
        assert_eq!(result.skipped_count, 1);
        let ids: BTreeSet<i64> = cache
            .list_workouts()
            .unwrap()
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert!(ids.contains(&99));
        assert!(ids.contains(&1));

        let known = BTreeSet::from([99, 1]);
        let again = poll_recent(&client, &cache, &known, &not_cancelled()).unwrap();
        assert!(again.new_ids.is_empty());
        assert_eq!(again.saved_count, 0);
        assert_eq!(again.skipped_count, 2);
        assert_eq!(cache.list_workouts().unwrap().len(), 2);
    }

    #[test]
    fn a_cancelled_poll_requests_no_detail() {
        let cache = InMemoryWorkoutCache::default();
        let fresh = detail(99, "2026-09-18 18:00:00");
        let client = ScriptedClient::new(vec![Ok(page(vec![fresh.workout.clone()]))], vec![fresh]);
        let result =
            poll_recent(&client, &cache, &BTreeSet::new(), &AtomicBool::new(true)).unwrap();
        assert!(result.cancelled);
        assert_eq!(result.saved_count, 0);
        assert!(result.new_ids.is_empty());
        assert_eq!(client.calls(), vec!["list:1:25"]);
        assert!(cache.list_workouts().unwrap().is_empty());
    }

    #[test]
    fn a_poll_cancelled_mid_way_keeps_what_it_saved() {
        /// Sets the flag after the first detail, as a log out during the poll does.
        struct CancelAfterFirstDetail<'a> {
            inner: ScriptedClient,
            cancel: &'a AtomicBool,
        }
        impl Concept2Client for CancelAfterFirstDetail<'_> {
            fn list_results(&self, page: u32, per_page: u32) -> Result<ResultsPage, Concept2Error> {
                self.inner.list_results(page, per_page)
            }
            fn result_detail(&self, id: i64) -> Result<WorkoutDetail, Concept2Error> {
                let detail = self.inner.result_detail(id);
                self.cancel.store(true, Ordering::Relaxed);
                detail
            }
            fn strokes(
                &self,
                id: i64,
                sport: Sport,
            ) -> Result<Vec<rowplay_core::models::Stroke>, Concept2Error> {
                self.inner.strokes(id, sport)
            }
        }

        let cache = InMemoryWorkoutCache::default();
        let newer = detail(99, "2026-09-18 18:00:00");
        let older = detail(98, "2026-09-17 18:00:00");
        let summaries = vec![newer.workout.clone(), older.workout.clone()];
        let cancel = AtomicBool::new(false);
        let client = CancelAfterFirstDetail {
            inner: ScriptedClient::new(
                vec![Ok(page(summaries.clone()))],
                vec![newer.clone(), older.clone()],
            ),
            cancel: &cancel,
        };
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &cancel).unwrap();
        assert!(result.cancelled);
        assert_eq!(result.new_ids, vec![99]);
        assert_eq!(client.inner.calls(), vec!["list:1:25", "detail:99"]);
        assert_eq!(cache.list_workouts().unwrap().len(), 1);

        let next = ScriptedClient::new(vec![Ok(page(summaries))], vec![newer, older]);
        let rest = poll_recent(&next, &cache, &BTreeSet::from([99]), &not_cancelled()).unwrap();
        assert!(!rest.cancelled);
        assert_eq!(rest.new_ids, vec![98]);
        assert_eq!(cache.list_workouts().unwrap().len(), 2);
    }

    #[test]
    fn corrected_older_result_same_id_is_not_new() {
        // A corrected or deleted logbook row can change the page count
        // without a new id. Thus the poll compares ids, not counts.
        let cache = InMemoryWorkoutCache::default();
        let mut corrected = detail(7, "2026-01-01 10:00:00");
        corrected.workout.distance = 2500.0; // "correction"
        cache
            .save_details(&[detail(7, "2026-01-01 10:00:00")])
            .unwrap();

        let client = ScriptedClient::new(
            vec![Ok(page(vec![corrected.workout.clone()]))],
            vec![corrected],
        );
        let known = BTreeSet::from([7]);
        let result = poll_recent(&client, &cache, &known, &not_cancelled()).unwrap();
        assert!(result.new_ids.is_empty());
        assert_eq!(result.skipped_count, 1);
        assert_eq!(result.saved_count, 0);
        assert_eq!(client.calls(), vec!["list:1:25"]);
        assert_eq!(cache.list_workouts().unwrap().len(), 1);
    }

    #[test]
    fn unauthorized_surfaces_without_touching_checkpoint() {
        let cache = InMemoryWorkoutCache::default();
        cache.set_fully_synced(true).unwrap();
        let client = ScriptedClient::new(vec![Err(Concept2Error::Unauthorized)], vec![]);
        let before = cache.is_fully_synced().unwrap();
        let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
        assert_eq!(err, LivePollError::Unauthorized);
        assert_eq!(cache.is_fully_synced().unwrap(), before);
    }

    #[test]
    fn forbidden_maps_to_unauthorized() {
        let cache = InMemoryWorkoutCache::default();
        let client = ScriptedClient::new(vec![Err(Concept2Error::Forbidden)], vec![]);
        let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
        assert_eq!(err, LivePollError::Unauthorized);
    }

    #[test]
    fn rate_limited_with_retry_after_surfaces() {
        let cache = InMemoryWorkoutCache::default();
        let client = ScriptedClient::new(
            vec![Err(Concept2Error::RateLimited {
                retry_after_secs: Some(42),
            })],
            vec![],
        );
        let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
        assert_eq!(
            err,
            LivePollError::RateLimited {
                retry_after_secs: Some(42)
            }
        );
        assert!(!cache.is_fully_synced().unwrap());
    }

    #[test]
    fn connection_failure_surfaces_without_touching_checkpoint() {
        let cache = InMemoryWorkoutCache::default();
        cache.set_fully_synced(true).unwrap();
        let client = ScriptedClient::new(
            vec![Err(Concept2Error::Transport("connection reset".into()))],
            vec![],
        );
        let before = cache.is_fully_synced().unwrap();
        let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
        assert!(matches!(err, LivePollError::Client(_)));
        assert_eq!(cache.is_fully_synced().unwrap(), before);
    }

    /// A sync can start during a poll and clears the checkpoint. The poll
    /// must not write its earlier value back.
    #[test]
    fn a_sync_starting_mid_poll_keeps_the_checkpoint_it_cleared() {
        struct SyncStartsMidPoll {
            inner: InMemoryWorkoutCache,
        }

        impl WorkoutCache for SyncStartsMidPoll {
            fn create_schema(&self) -> Result<(), CacheError> {
                self.inner.create_schema()
            }

            fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
                // The first write of the sync, between the two cache reads of the poll.
                self.inner.set_fully_synced(false)?;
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

            fn is_fully_synced(&self) -> Result<bool, CacheError> {
                self.inner.is_fully_synced()
            }

            fn set_fully_synced(&self, fully_synced: bool) -> Result<(), CacheError> {
                self.inner.set_fully_synced(fully_synced)
            }
        }

        let cache = SyncStartsMidPoll {
            inner: InMemoryWorkoutCache::default(),
        };
        cache.inner.set_fully_synced(true).unwrap();
        let fresh = detail(7, "2026-09-18 18:00:00");
        let client = ScriptedClient::new(vec![Ok(page(vec![fresh.workout.clone()]))], vec![fresh]);
        let result = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        assert_eq!(result.new_ids, vec![7]);
        assert!(
            !cache.is_fully_synced().unwrap(),
            "the running sync's cleared checkpoint must stay cleared"
        );
    }

    #[test]
    fn live_poll_asks_for_page_one_with_twenty_five() {
        let cache = InMemoryWorkoutCache::default();
        let client = ScriptedClient::new(vec![Ok(page(vec![]))], vec![]);
        poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        assert_eq!(client.calls(), vec!["list:1:25"]);
    }

    /// Each poll assertion fails when the behaviour that it covers is wrong.
    #[test]
    fn poll_assertions_fail_when_the_poll_is_broken() {
        // No new id: `fully_synced` must not change.
        let caught = std::panic::catch_unwind(|| {
            assert!(
                checkpoint_untouched(true, false),
                "checkpoint must not flip"
            );
        });
        assert!(caught.is_err(), "flipped fully_synced must fail");

        // One new id: the second poll must not import it again.
        let cache = InMemoryWorkoutCache::default();
        let old = detail(1, "2026-01-01 10:00:00");
        cache.save_details(std::slice::from_ref(&old)).unwrap();
        let fresh = detail(99, "2026-09-18 18:00:00");
        let client = ScriptedClient::new(
            vec![
                Ok(page(vec![fresh.workout.clone(), old.workout.clone()])),
                Ok(page(vec![fresh.workout.clone(), old.workout.clone()])),
            ],
            vec![fresh, old],
        );
        let _ = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap();
        let known = BTreeSet::from([99, 1]);
        let again = poll_recent(&client, &cache, &known, &not_cancelled()).unwrap();
        let caught = std::panic::catch_unwind(|| {
            assert!(!again.new_ids.is_empty()); // deliberately wrong
        });
        assert!(caught.is_err(), "second identical poll must add nothing");

        // A corrected older id must not import again.
        let caught = std::panic::catch_unwind(|| {
            let cache = InMemoryWorkoutCache::default();
            cache
                .save_details(&[detail(7, "2026-01-01 10:00:00")])
                .unwrap();
            let mut corrected = detail(7, "2026-01-01 10:00:00");
            corrected.workout.distance = 2500.0;
            let client = ScriptedClient::new(
                vec![Ok(page(vec![corrected.workout.clone()]))],
                vec![corrected],
            );
            let result =
                poll_recent(&client, &cache, &BTreeSet::from([7]), &not_cancelled()).unwrap();
            assert_eq!(result.saved_count, 1); // deliberately wrong
        });
        assert!(caught.is_err(), "corrected same id must not re-import");

        // 401 maps to Unauthorized.
        let caught = std::panic::catch_unwind(|| {
            let cache = InMemoryWorkoutCache::default();
            let client = ScriptedClient::new(vec![Err(Concept2Error::Unauthorized)], vec![]);
            let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
            assert_eq!(
                err,
                LivePollError::RateLimited {
                    retry_after_secs: None
                }
            );
        });
        assert!(caught.is_err(), "401 must be Unauthorized not RateLimited");

        // 403 maps to Unauthorized.
        let caught = std::panic::catch_unwind(|| {
            let cache = InMemoryWorkoutCache::default();
            let client = ScriptedClient::new(vec![Err(Concept2Error::Forbidden)], vec![]);
            let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
            assert_eq!(err, LivePollError::Client("x".into()));
        });
        assert!(caught.is_err(), "403 must map to Unauthorized");

        // 429 gives the `Retry-After` value.
        let caught = std::panic::catch_unwind(|| {
            let cache = InMemoryWorkoutCache::default();
            let client = ScriptedClient::new(
                vec![Err(Concept2Error::RateLimited {
                    retry_after_secs: Some(42),
                })],
                vec![],
            );
            let err = poll_recent(&client, &cache, &BTreeSet::new(), &not_cancelled()).unwrap_err();
            assert_eq!(
                err,
                LivePollError::RateLimited {
                    retry_after_secs: Some(1)
                }
            );
        });
        assert!(caught.is_err(), "wrong Retry-After must fail");
    }
}
