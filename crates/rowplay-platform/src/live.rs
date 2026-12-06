// SPDX-License-Identifier: GPL-3.0-or-later
//! Live-mode poll: page-1 only over the existing Concept2 client and cache.
//!
//! A live poll must **never** set or clear [`WorkoutCache::set_fully_synced`]:
//! that flag means "every page back to the beginning has been fetched." Page-1
//! polling is not a full history walk. Getting this wrong in the setting
//! direction permanently loses older history on the next incremental sync;
//! wrong in the clearing direction re-downloads everything on every restart.
//! The poll never writes it, not even to put back a value it read earlier: a
//! sync may run alongside it and clears the checkpoint when it starts (issue
//! #197), and restoring the poll's earlier reading would mark that unfinished
//! sync complete. The tests compare the flag before and after each poll.
//!
//! "New" is identified by result **id**, not by count or position (web
//! `knownIds`).
//!
//! A poll is cancellable like the sync: a log out sets the flag
//! ([`crate::account`]), and the poll stops before its next detail request,
//! keeping what it had saved.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

use rowplay_core::privacy::redact;

use crate::concept2::{Concept2Client, Concept2Error};
use crate::logging::logger;
use crate::workout_cache::WorkoutCache;

/// Outcome of one live poll against page 1.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LivePollResult {
    /// Summaries returned by page 1.
    pub fetched_count: usize,
    /// Details newly written to the cache.
    pub saved_count: usize,
    /// Page-1 ids already present in the cache (or already known).
    pub skipped_count: usize,
    /// Ids that were unknown before this poll and were saved.
    pub new_ids: Vec<i64>,
    /// Whether the cancel flag stopped the poll before every unknown id was
    /// imported. What it saved stays, and the next poll imports the rest.
    pub cancelled: bool,
}

/// Typed live-poll failures the UI can branch on (auth, rate limit, other).
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum LivePollError {
    /// Token rejected (401/403) — live mode must stop and surface signed-out.
    #[error("Concept2 rejected the token")]
    Unauthorized,
    /// Rate limited (429).
    #[error("Concept2 rate limit reached")]
    RateLimited {
        /// Seconds from `Retry-After`, when present.
        retry_after_secs: Option<u64>,
    },
    /// Demo / stub path has no mock workout generator yet.
    #[error("live poll not implemented")]
    NotImplemented,
    /// Cache I/O failure.
    #[error("live poll cache failed: {0}")]
    Cache(String),
    /// Any other client / transport failure.
    #[error("live poll failed: {0}")]
    Client(String),
}

/// Page size the live poll asks for (web `listRecentWorkouts(25)`).
pub const LIVE_PER_PAGE: u32 = 25;

/// Fetch the newest results page, import unknown ids by id, leave the
/// full-history checkpoint untouched.
///
/// `cancel` is checked before each detail request; once it is set the poll
/// stops there and returns what it saved, marked
/// [`LivePollResult::cancelled`].
///
/// `known_ids` is the set of result ids the session already treats as seen
/// (typically the library plus any ids discovered earlier in this live
/// session). Ids already in the cache via [`WorkoutCache::list_workouts`]
/// are also treated as known — a corrected older result with the same id is
/// not "new."
pub fn poll_recent(
    client: &dyn Concept2Client,
    cache: &dyn WorkoutCache,
    known_ids: &BTreeSet<i64>,
    cancel: &AtomicBool,
) -> Result<LivePollResult, LivePollError> {
    let log = logger("live-poll");

    cache.migrate().map_err(|error| {
        let message = redact(&error.to_string());
        log.warn("cache migration failed", &[&message]);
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
                    // No result id: it names one of the athlete's logbook
                    // entries (issue #172's audit).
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

/// Assert the live-poll checkpoint invariant directly (for tests and the
/// bite self-test).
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

    /// Scripted client for the live-poll fake-API matrix.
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
        // No detail fetches when everything is known.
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

        // Second identical poll adds nothing.
        let known = BTreeSet::from([99, 1]);
        let again = poll_recent(&client, &cache, &known, &not_cancelled()).unwrap();
        assert!(again.new_ids.is_empty());
        assert_eq!(again.saved_count, 0);
        assert_eq!(again.skipped_count, 2);
        assert_eq!(cache.list_workouts().unwrap().len(), 2);
    }

    /// A log out sets the lease's cancel flag: a poll that sees it set
    /// requests no detail and saves nothing, and says it was cancelled.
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

    /// Cancelled mid-way, a poll stops before its next detail request and
    /// keeps what it saved; the next poll imports the rest.
    #[test]
    fn a_poll_cancelled_mid_way_keeps_what_it_saved() {
        /// Sets the flag once the first detail has been served, as a log out
        /// arriving during the poll would.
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
        // A corrected/deleted logbook row can change the page count without
        // introducing a new id. Count-based checks would mis-fire; id wins.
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

    /// A sync may start while a poll is in flight (live mode does not block
    /// syncing), and a sync clears the checkpoint when it starts (issue
    /// #197). The poll must leave that write alone: putting its own earlier
    /// reading back would mark an unfinished sync complete.
    #[test]
    fn a_sync_starting_mid_poll_keeps_the_checkpoint_it_cleared() {
        struct SyncStartsMidPoll {
            inner: InMemoryWorkoutCache,
        }

        impl WorkoutCache for SyncStartsMidPoll {
            fn migrate(&self) -> Result<(), CacheError> {
                self.inner.migrate()
            }

            fn list_workouts(&self) -> Result<Vec<Workout>, CacheError> {
                // The sync's first write, between the poll's two cache reads.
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

    /// Prove each Task-4 poll assertion bites when the covered behaviour is broken.
    #[test]
    fn task4_poll_assertions_bite_when_broken() {
        // 200 no-new: fully_synced must stay put.
        let caught = std::panic::catch_unwind(|| {
            assert!(
                checkpoint_untouched(true, false),
                "checkpoint must not flip"
            );
        });
        assert!(caught.is_err(), "flipped fully_synced must fail");

        // 200 one-new: second poll must not re-import.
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

        // Corrected older id must not double-import.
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

        // 429 Retry-After value.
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
