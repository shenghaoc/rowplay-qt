// SPDX-License-Identifier: GPL-3.0-or-later
//! Sign-out: the ordered removal of all data that the app stores for a
//! Concept2 account: the workout cache and the keychain token. In demo
//! mode nothing is stored.
//!
//! The steps, and the state after a failure:
//!
//! 1. **All writers stop.** A worker that writes account data (the sync,
//!    the live poll) holds a [`WriteLease`]. A sign-out sets each cancel
//!    flag, refuses new leases and waits for the last drop. Thus no write
//!    occurs after the delete. New leases are refused until the caller
//!    drops the [`SignOut`], after it applies the outcome.
//! 2. **The cache becomes empty** in one transaction
//!    ([`WorkoutCache::clear`]). On failure nothing is deleted and the
//!    token stays ([`SignOutError::Cache`]). A cancelled sync leaves the
//!    full-sync checkpoint clear, thus the next sync reads all pages.
//! 3. **The token goes.** On failure the cache is empty
//!    ([`SignOutError::Token`]): the account is signed in with no cached
//!    data, and a second sign-out completes the work. Do not remove the
//!    token first: a cache failure then leaves the data with no Log out
//!    control for a second try.
//!
//! Each step is atomic, thus a crash between steps leaves one of these
//! states. The app layer resets its copies in memory when the cache is
//! empty (success, or [`SignOutError::cache_cleared`]).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::token_store::{TokenStore, TokenStoreError};
use crate::workout_cache::{CacheError, WorkoutCache};

/// The register of the workers that write account data. One for each
/// process.
#[derive(Debug, Default)]
pub struct AccountWriters {
    state: Mutex<WritersState>,
    idle: Condvar,
}

#[derive(Debug, Default)]
struct WritersState {
    signing_out: bool,
    next_lease: u64,
    /// Cancel flag of each held lease, by lease id.
    leases: BTreeMap<u64, Arc<AtomicBool>>,
}

impl AccountWriters {
    /// Returns an empty register.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Returns a lease for a worker, or `None` during a sign-out.
    ///
    /// Take it on the thread that starts the worker, before the spawn, and
    /// move it into the worker. A later sign-out waits for its drop.
    #[must_use]
    pub fn lease(self: &Arc<Self>) -> Option<WriteLease> {
        let mut state = self.lock();
        if state.signing_out {
            return None;
        }
        let id = state.next_lease;
        state.next_lease += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        state.leases.insert(id, Arc::clone(&cancel));
        Some(WriteLease {
            writers: Arc::clone(self),
            id,
            cancel,
        })
    }

    /// Returns true from [`Self::begin_sign_out`] to the drop of the
    /// [`SignOut`].
    #[must_use]
    pub fn is_signing_out(&self) -> bool {
        self.lock().signing_out
    }

    /// Starts a sign-out: [`Self::lease`] refuses and each held cancel flag is
    /// set. Returns `None` during a sign-out.
    ///
    /// Call it on the thread that takes the leases, thus no worker starts
    /// between the decision and the refusal. Run the [`SignOut`] on a thread
    /// that can wait.
    #[must_use]
    pub fn begin_sign_out(self: &Arc<Self>) -> Option<SignOut> {
        let mut state = self.lock();
        if state.signing_out {
            return None;
        }
        state.signing_out = true;
        for cancel in state.leases.values() {
            cancel.store(true, Ordering::Relaxed);
        }
        Some(SignOut {
            writers: Arc::clone(self),
        })
    }

    /// Recovers a poisoned lock. Each update is one insert, remove or flag
    /// store, thus a panic cannot leave the state incomplete.
    fn lock(&self) -> MutexGuard<'_, WritersState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Blocks until no lease is held.
    fn wait_until_idle(&self) {
        let mut state = self.lock();
        while !state.leases.is_empty() {
            state = self
                .idle
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// The permission of a worker to write account data.
///
/// Drop it only after the last cache write and the last UI message of the
/// worker.
#[derive(Debug)]
#[must_use = "a lease protects the worker's writes only while it is held"]
pub struct WriteLease {
    writers: Arc<AccountWriters>,
    id: u64,
    cancel: Arc<AtomicBool>,
}

impl WriteLease {
    /// Returns the flag that a sign-out sets. The Cancel control of the worker
    /// can also set it.
    #[must_use]
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }
}

impl Drop for WriteLease {
    fn drop(&mut self) {
        let mut state = self.writers.lock();
        state.leases.remove(&self.id);
        if state.leases.is_empty() {
            self.writers.idle.notify_all();
        }
    }
}

/// A sign-out in progress. New writers are refused until its drop. Keep it
/// until you apply the outcome.
#[derive(Debug)]
#[must_use = "a begun sign-out refuses every new writer until it is dropped"]
pub struct SignOut {
    writers: Arc<AccountWriters>,
}

impl SignOut {
    /// Waits for all leased writers, empties `cache`, then removes the token
    /// from `tokens`. See the module documentation.
    ///
    /// Blocks until the slowest writer gets to its next cancellation check: at
    /// most one request timeout.
    ///
    /// Drop `self` after you apply the outcome, on the thread that takes the
    /// leases. Thus no writer starts between the delete and the reset of the
    /// copies in memory.
    pub fn run(
        &self,
        cache: &dyn WorkoutCache,
        tokens: &dyn TokenStore,
    ) -> Result<SignedOut, SignOutError> {
        self.writers.wait_until_idle();
        // A store that cannot be read counts as a store with a token: the
        // outcome is not that of demo mode.
        let had_token = !matches!(tokens.load(), Ok(None));
        // A store that was never open has no tables for the delete.
        cache.create_schema().map_err(SignOutError::Cache)?;
        let removed_workouts = cache.clear().map_err(SignOutError::Cache)?;
        tokens.clear().map_err(SignOutError::Token)?;
        Ok(SignedOut {
            had_token,
            removed_workouts,
        })
    }
}

impl Drop for SignOut {
    fn drop(&mut self) {
        self.writers.lock().signing_out = false;
    }
}

/// The data that a sign-out removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedOut {
    /// True if a token was stored, or if the store cannot be read.
    pub had_token: bool,
    /// Number of deleted cached workouts.
    pub removed_workouts: usize,
}

impl SignedOut {
    /// Returns true if data was stored. `false` is the demo-mode result.
    #[must_use]
    pub fn had_account_data(&self) -> bool {
        self.had_token || self.removed_workouts > 0
    }
}

/// A sign-out that stopped before its end. No payload or token in the text.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignOutError {
    /// The cache delete failed. Nothing is deleted and the token stays.
    #[error("the cached workouts could not be deleted: {0}")]
    Cache(CacheError),
    /// The cache is empty, but the token stays.
    #[error("the cached workouts were deleted, but the token was kept: {0}")]
    Token(TokenStoreError),
}

impl SignOutError {
    /// Returns true if the cache is empty. The app must then reset its copies
    /// in memory.
    #[must_use]
    pub fn cache_cleared(&self) -> bool {
        matches!(self, Self::Token(_))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use rowplay_core::demo::demo_details;
    use rowplay_core::models::{Sport, Stroke, WorkoutDetail};

    use super::{AccountWriters, SignOutError, SignedOut};
    use crate::concept2::{Concept2Client, Concept2Error, MockConcept2Client, ResultsPage};
    use crate::sync::WorkoutSyncCoordinator;
    use crate::token_store::{
        FallbackTokenStore, InMemoryTokenStore, SecretToken, TokenStore, TokenStoreError,
    };
    use crate::workout_cache::{
        CacheError, FailingWorkoutCache, FallbackWorkoutCache, InMemoryWorkoutCache,
        SqliteWorkoutCache, WorkoutCache,
    };

    fn sqlite_cache() -> (tempfile::TempDir, SqliteWorkoutCache) {
        let dir = tempfile::tempdir().expect("temp dir");
        let cache = SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).expect("open");
        cache.create_schema().expect("create_schema");
        (dir, cache)
    }

    fn signed_in() -> InMemoryTokenStore {
        let tokens = InMemoryTokenStore::default();
        tokens
            .save(&SecretToken::new("account-test-token").expect("valid token"))
            .expect("save");
        tokens
    }

    /// A token store with a clear that fails, as for a locked keychain.
    #[derive(Default)]
    struct StuckTokenStore {
        inner: InMemoryTokenStore,
    }

    impl TokenStore for StuckTokenStore {
        fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
            self.inner.load()
        }
        fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError> {
            self.inner.save(token)
        }
        fn clear(&self) -> Result<(), TokenStoreError> {
            Err(TokenStoreError::Unavailable("locked".to_owned()))
        }
    }

    #[test]
    fn signing_out_empties_the_cache_and_removes_the_token() {
        let (dir, cache) = sqlite_cache();
        let details = demo_details();
        let client = MockConcept2Client::new(details.clone());
        let result = WorkoutSyncCoordinator::new(&client, &cache)
            .sync_all()
            .expect("seed sync");
        assert_eq!(result.saved_count, details.len());
        assert!(cache.is_fully_synced().unwrap());
        let tokens = signed_in();

        let writers = AccountWriters::new();
        let signed_out = writers
            .begin_sign_out()
            .expect("no sign-out running")
            .run(&cache, &tokens)
            .expect("sign-out");

        assert_eq!(
            signed_out,
            SignedOut {
                had_token: true,
                removed_workouts: details.len(),
            }
        );
        assert!(signed_out.had_account_data());
        assert!(tokens.load().unwrap().is_none(), "the token must be gone");
        let ids: Vec<i64> = details.iter().map(WorkoutDetail::id).collect();
        let reopened =
            SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).expect("reopen");
        assert!(reopened.list_workouts().unwrap().is_empty());
        assert!(reopened.details(&ids).unwrap().is_empty(), "replay detail");
        assert!(!reopened.is_fully_synced().unwrap(), "sync checkpoint");
        assert!(!writers.is_signing_out(), "writers reopen afterwards");
    }

    #[test]
    fn signing_out_with_nothing_stored_reports_demo_mode() {
        let cache = InMemoryWorkoutCache::default();
        let tokens = InMemoryTokenStore::default();
        let signed_out = AccountWriters::new()
            .begin_sign_out()
            .unwrap()
            .run(&cache, &tokens)
            .unwrap();
        assert_eq!(
            signed_out,
            SignedOut {
                had_token: false,
                removed_workouts: 0,
            }
        );
        assert!(!signed_out.had_account_data());
    }

    #[test]
    fn a_cache_failure_keeps_the_token() {
        let cache = FailingWorkoutCache {
            error: CacheError::Query("disk I/O error".to_owned()),
        };
        let tokens = signed_in();
        let writers = AccountWriters::new();
        let error = writers
            .begin_sign_out()
            .unwrap()
            .run(&cache, &tokens)
            .unwrap_err();
        assert_eq!(
            error,
            SignOutError::Cache(CacheError::Query("disk I/O error".to_owned()))
        );
        assert!(!error.cache_cleared());
        assert!(tokens.load().unwrap().is_some(), "still signed in");
        assert!(
            !writers.is_signing_out(),
            "a failed sign-out reopens writers"
        );
    }

    #[test]
    fn a_token_failure_leaves_the_cache_empty() {
        let cache = InMemoryWorkoutCache::with_details(&demo_details());
        cache.set_fully_synced(true).unwrap();
        let tokens = StuckTokenStore::default();
        tokens
            .save(&SecretToken::new("account-test-token").unwrap())
            .unwrap();
        let error = AccountWriters::new()
            .begin_sign_out()
            .unwrap()
            .run(&cache, &tokens)
            .unwrap_err();
        assert!(matches!(error, SignOutError::Token(_)));
        assert!(error.cache_cleared());
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(!cache.is_fully_synced().unwrap());
        assert!(tokens.load().unwrap().is_some());
    }

    #[test]
    fn a_running_sign_out_refuses_writers_and_a_second_sign_out() {
        let writers = AccountWriters::new();
        let sign_out = writers.begin_sign_out().expect("first");
        assert!(writers.is_signing_out());
        assert!(writers.lease().is_none());
        assert!(writers.begin_sign_out().is_none());
        drop(sign_out);
        assert!(!writers.is_signing_out());
        assert!(writers.lease().is_some());
    }

    /// The app drops the sign-out after it applies the outcome. Thus a live
    /// poll in that interval cannot write into the empty cache.
    #[test]
    fn a_sign_out_refuses_writers_until_it_is_dropped_even_after_running() {
        let writers = AccountWriters::new();
        let cache = InMemoryWorkoutCache::with_details(&demo_details());
        let tokens = signed_in();
        let sign_out = writers.begin_sign_out().expect("sign-out");
        sign_out.run(&cache, &tokens).expect("signed out");
        assert!(writers.is_signing_out(), "the outcome is not applied yet");
        assert!(writers.lease().is_none(), "no writer before the reset");
        drop(sign_out);
        assert!(!writers.is_signing_out());
        assert!(writers.lease().is_some());
    }

    /// The keychain did not open at start-up and does not open at sign-out.
    /// The sign-out removes the local data, but reports the error, because
    /// the token of an earlier run can stay in the keychain.
    #[test]
    fn a_keychain_that_stays_unavailable_signs_out_locally_and_reports_the_error() {
        let cache = InMemoryWorkoutCache::with_details(&demo_details()[..2]);
        let tokens = FallbackTokenStore::new(|| {
            Err(TokenStoreError::Unavailable("no session bus".to_owned()))
        });
        tokens
            .save(&SecretToken::new("account-test-token").unwrap())
            .unwrap();
        let error = AccountWriters::new()
            .begin_sign_out()
            .unwrap()
            .run(&cache, &tokens)
            .unwrap_err();
        assert!(matches!(
            error,
            SignOutError::Token(TokenStoreError::Unavailable(_))
        ));
        assert!(error.cache_cleared());
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(tokens.load().unwrap().is_none(), "signed out locally");
    }

    #[test]
    fn a_fallback_whose_database_stays_closed_keeps_the_token() {
        let cache = FallbackWorkoutCache::new(|| Err(CacheError::Open("permission denied".into())));
        cache.save_details(&demo_details()[..2]).unwrap();
        let tokens = signed_in();
        let error = AccountWriters::new()
            .begin_sign_out()
            .unwrap()
            .run(&cache, &tokens)
            .unwrap_err();
        assert!(matches!(error, SignOutError::Cache(CacheError::Open(_))));
        assert!(!error.cache_cleared());
        assert_eq!(cache.list_workouts().unwrap().len(), 2, "nothing deleted");
        assert!(tokens.load().unwrap().is_some(), "still signed in");
    }

    #[test]
    fn a_sign_out_waits_for_a_writer_and_deletes_its_last_write() {
        let cache = Arc::new(InMemoryWorkoutCache::default());
        let writers = AccountWriters::new();
        let lease = writers.lease().expect("lease");
        let cancel = lease.cancel_flag();
        let (started, wait_started) = channel();
        let worker_cache = Arc::clone(&cache);
        let worker = thread::spawn(move || {
            started.send(()).unwrap();
            while !cancel.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            // One more write after the cancel, as from a sync that completes
            // its detail.
            worker_cache
                .save_details(&demo_details()[..1])
                .expect("last write");
            drop(lease);
        });
        wait_started.recv().unwrap();

        let tokens = signed_in();
        let signed_out = writers
            .begin_sign_out()
            .unwrap()
            .run(cache.as_ref(), &tokens)
            .unwrap();
        worker.join().unwrap();

        assert_eq!(signed_out.removed_workouts, 1);
        assert!(cache.list_workouts().unwrap().is_empty());
    }

    struct HeldClient {
        inner: MockConcept2Client,
        in_request: Mutex<Option<Sender<()>>>,
        release: Mutex<Receiver<()>>,
    }

    impl Concept2Client for HeldClient {
        fn list_results(&self, page: u32, per_page: u32) -> Result<ResultsPage, Concept2Error> {
            self.inner.list_results(page, per_page)
        }
        fn result_detail(&self, id: i64) -> Result<WorkoutDetail, Concept2Error> {
            if let Some(in_request) = self.in_request.lock().unwrap().take() {
                in_request.send(()).unwrap();
                self.release.lock().unwrap().recv().unwrap();
            }
            self.inner.result_detail(id)
        }
        fn strokes(&self, id: i64, sport: Sport) -> Result<Vec<Stroke>, Concept2Error> {
            self.inner.strokes(id, sport)
        }
    }

    #[test]
    fn signing_out_during_a_sync_cancels_it_and_deletes_what_it_wrote() {
        let (_dir, cache) = sqlite_cache();
        let cache = Arc::new(cache);
        let (in_request, wait_in_request) = channel();
        let (release, held) = channel();
        let client = HeldClient {
            inner: MockConcept2Client::new(demo_details()),
            in_request: Mutex::new(Some(in_request)),
            release: Mutex::new(held),
        };
        let writers = AccountWriters::new();
        let lease = writers.lease().expect("lease");
        let cancel = lease.cancel_flag();
        let sync_cache = Arc::clone(&cache);
        let sync = thread::spawn(move || {
            let outcome = WorkoutSyncCoordinator::new(&client, sync_cache.as_ref()).sync_with(
                &cancel,
                false,
                &mut |_| {},
            );
            drop(lease);
            outcome
        });
        wait_in_request.recv().unwrap();

        let sign_out = writers.begin_sign_out().unwrap();
        let tokens = Arc::new(signed_in());
        let sign_out_cache = Arc::clone(&cache);
        let sign_out_tokens = Arc::clone(&tokens);
        let signing_out =
            thread::spawn(move || sign_out.run(sign_out_cache.as_ref(), sign_out_tokens.as_ref()));
        // The sign-out waits while the sync holds its lease.
        thread::sleep(Duration::from_millis(50));
        assert!(!signing_out.is_finished(), "the sign-out must wait");
        release.send(()).unwrap();

        let outcome = sync.join().unwrap().expect("sync outcome");
        assert!(outcome.cancelled, "the sign-out cancels the sync");
        let signed_out = signing_out.join().unwrap().expect("sign-out");
        assert_eq!(signed_out.removed_workouts, outcome.result.saved_count);
        assert!(cache.list_workouts().unwrap().is_empty());
        assert!(!cache.is_fully_synced().unwrap());
        assert!(tokens.load().unwrap().is_none());
        assert!(!writers.is_signing_out());
    }
}
