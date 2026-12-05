// SPDX-License-Identifier: GPL-3.0-or-later
//! Signing out: the ordered teardown of everything the app stores for a
//! Concept2 account (issue #77).
//!
//! The web's flow is its account-data delete (`deleteData` in
//! `src/routes/settings/+page.svelte` and `POST /api/account/delete`, last
//! present at rowplay `3e7443f`, removed with the server-side cache in
//! rowplay#166): a confirmed request deletes the cached workouts, their
//! replay detail and the sync state, then the session and token cookies;
//! in demo mode nothing was stored and nothing is deleted. Here the same
//! promise covers the workout cache (summary rows, the stroke and split
//! detail the replay reads, and the sync checkpoint) and the keychain token.
//!
//! The order, and what a failure part-way leaves:
//!
//! 1. **Every writer stops.** A worker that writes account data (the sync,
//!    the live poll) holds a [`WriteLease`] for its whole run. A sign-out
//!    sets every lease's cancel flag, refuses new leases and waits until the
//!    last one is dropped, so a cancelled sync or poll stops at its next
//!    request boundary and nothing it writes can land after the delete. New
//!    leases stay refused until the caller drops the [`SignOut`], after it
//!    has applied the outcome: no writer can start between the delete and
//!    the moment the app forgets what it showed.
//! 2. **The cache is emptied** in one transaction ([`WorkoutCache::clear`]).
//!    If that fails the transaction deletes nothing and the token is not
//!    touched: the account stays signed in with its data
//!    ([`SignOutError::Cache`]). A sync that step 1 cancelled keeps what it
//!    had written and, like any interrupted sync, tries to clear the
//!    full-sync checkpoint so that the next sync walks every page. The sync
//!    only logs a failed write (on the same broken database, say); the
//!    checkpoint then keeps its earlier value, and an incremental sync may
//!    stop at the first page it already holds.
//! 3. **The token is removed.** If that fails the cache is already empty:
//!    the account is signed in with nothing cached, the state right after a
//!    token is first connected, and signing out again finishes the job
//!    ([`SignOutError::Token`]). Removing the token first would turn a cache
//!    failure into the opposite: signed out, the data kept, and no Log out
//!    control left to retry with.
//!
//! A crash between the steps leaves one of the same states, since each step
//! is atomic on its own: SQLite rolls an interrupted transaction back.
//!
//! The in-memory copies (the loaded library, the selected workout, a loaded
//! replay, the sync and live-mode status) belong to the app layer, which
//! resets them whenever [`SignOutError::cache_cleared`] or success says the
//! cache was emptied.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::token_store::{TokenStore, TokenStoreError};
use crate::workout_cache::{CacheError, WorkoutCache};

/// The register of workers writing account data, and the sign-out that
/// waits for them.
///
/// One per process, shared by every worker that writes the cache.
#[derive(Debug, Default)]
pub struct AccountWriters {
    state: Mutex<WritersState>,
    idle: Condvar,
}

#[derive(Debug, Default)]
struct WritersState {
    signing_out: bool,
    next_lease: u64,
    /// Each held lease's cancel flag, by lease id.
    leases: BTreeMap<u64, Arc<AtomicBool>>,
}

impl AccountWriters {
    /// An empty register.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// A lease for a worker about to write account data, or `None` while a
    /// sign-out runs.
    ///
    /// Take it on the thread that starts the worker, before the worker is
    /// spawned, and move it into the worker: a sign-out that begins after
    /// this returns waits until the lease is dropped.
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

    /// Whether a sign-out has begun and not yet finished.
    #[must_use]
    pub fn is_signing_out(&self) -> bool {
        self.lock().signing_out
    }

    /// Begins a sign-out: from here on [`Self::lease`] refuses, and every
    /// held lease's cancel flag is set. `None` if a sign-out is already
    /// running.
    ///
    /// Call it on the thread that takes the leases, so that no worker can
    /// start between the decision to sign out and the refusal; run the
    /// returned [`SignOut`] wherever waiting is acceptable.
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

    /// Every update under this lock is a single insert, remove or flag
    /// store, so a panic elsewhere cannot leave the state half-written: a
    /// poisoned lock is recovered rather than propagated.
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

/// A worker's standing to write account data; dropping it ends the run.
///
/// Drop it only after the worker's last cache write and its last message
/// to the UI thread, so a sign-out that waits for it sees the worker done.
#[derive(Debug)]
#[must_use = "a lease protects the worker's writes only while it is held"]
pub struct WriteLease {
    writers: Arc<AccountWriters>,
    id: u64,
    cancel: Arc<AtomicBool>,
}

impl WriteLease {
    /// The flag a sign-out sets. The worker passes it to its cancellation
    /// check, and its own Cancel control may set it too.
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

/// A begun sign-out. New writers are refused until it is dropped, whether
/// or not it has run: keep it until the outcome has been applied.
#[derive(Debug)]
#[must_use = "a begun sign-out refuses every new writer until it is dropped"]
pub struct SignOut {
    writers: Arc<AccountWriters>,
}

impl SignOut {
    /// Waits for every leased writer to finish, then empties `cache`, then
    /// removes the token from `tokens` (the module docs give the order's
    /// reasons and what each failure leaves).
    ///
    /// Blocks for as long as the slowest writer takes to reach its next
    /// cancellation check: at most one request's timeout, for the sync and
    /// the live poll alike.
    ///
    /// New writers are still refused when this returns. Drop `self` once
    /// the outcome has been applied (the app does it on the thread that
    /// takes the leases, before it resets its in-memory copies), so that no
    /// writer starts between the delete and that reset.
    pub fn run(
        &self,
        cache: &dyn WorkoutCache,
        tokens: &dyn TokenStore,
    ) -> Result<SignedOut, SignOutError> {
        self.writers.wait_until_idle();
        // An unreadable store counts as holding a token: the clear below
        // still runs, and the outcome is not mistaken for demo mode.
        let had_token = !matches!(tokens.load(), Ok(None));
        // A store that has never been opened has no tables yet to delete
        // from (Studio migrates before its delete for the same reason).
        cache.migrate().map_err(SignOutError::Cache)?;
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

/// What a completed sign-out removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedOut {
    /// Whether a token was stored (or the store could not say).
    pub had_token: bool,
    /// Cached workouts deleted.
    pub removed_workouts: usize,
}

impl SignedOut {
    /// Whether anything had been stored. `false` is the web's demo-mode
    /// answer: nothing was stored, so there was nothing to delete.
    #[must_use]
    pub fn had_account_data(&self) -> bool {
        self.had_token || self.removed_workouts > 0
    }
}

/// A sign-out that stopped part-way. Descriptions carry no payload or token.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignOutError {
    /// The cache could not be emptied. Its transaction deleted nothing and
    /// the token was kept: still signed in, with every cached workout. A
    /// sync the sign-out cancelled has still tried to clear the full-sync
    /// checkpoint, as any cancelled sync does; a failed write is only
    /// logged and leaves the checkpoint as it was.
    #[error("the cached workouts could not be deleted: {0}")]
    Cache(CacheError),
    /// The cache was emptied, but the token could not be removed: still
    /// signed in, with nothing cached.
    #[error("the cached workouts were deleted, but the token was kept: {0}")]
    Token(TokenStoreError),
}

impl SignOutError {
    /// Whether the cache had been emptied when the sign-out stopped, so the
    /// in-memory copies of its data must go as well.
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
    use crate::token_store::{InMemoryTokenStore, SecretToken, TokenStore, TokenStoreError};
    use crate::workout_cache::{
        CacheError, FailingWorkoutCache, FallbackWorkoutCache, InMemoryWorkoutCache,
        SqliteWorkoutCache, WorkoutCache,
    };

    fn sqlite_cache() -> (tempfile::TempDir, SqliteWorkoutCache) {
        let dir = tempfile::tempdir().expect("temp dir");
        let cache = SqliteWorkoutCache::open(&dir.path().join("workouts.sqlite")).expect("open");
        cache.migrate().expect("migrate");
        (dir, cache)
    }

    fn signed_in() -> InMemoryTokenStore {
        let tokens = InMemoryTokenStore::default();
        tokens
            .save(&SecretToken::new("account-test-token").expect("valid token"))
            .expect("save");
        tokens
    }

    /// A token store whose clear fails (a locked keychain, say).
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

    /// The backend path end to end, on the production cache: a synced
    /// library (rows, stroke detail and the checkpoint) and a token, then a
    /// sign-out; the database, reopened from its file, is empty, the
    /// checkpoint reset and the token gone.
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

    /// Demo mode: nothing stored, nothing deleted, and the outcome says so.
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

    /// A cache that cannot be emptied deletes nothing: the token stays.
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

    /// A token that cannot be removed leaves the account signed in with an
    /// empty cache, and says the cache was cleared.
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

    /// No writer can start while a sign-out runs, a second sign-out is
    /// refused, and both reopen once it is over.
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

    /// A sign-out that has run still refuses writers until it is dropped.
    /// The app drops it once it has applied the outcome on the thread that
    /// takes the leases, so a live poll that falls due in between cannot
    /// write into the emptied cache before the app resets.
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

    /// On the in-memory fallback, a database that still cannot be opened
    /// fails the sign-out at the cache step: nothing is deleted, the token
    /// stays, and no delete is reported for a file that was never reached.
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

    /// A sign-out cancels a held lease and waits for it: the writer's last
    /// write, made after the sign-out began, is still deleted.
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
            // One more write after the cancel, as a sync finishing the
            // detail it was saving would make.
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

    /// A client that holds its first detail request until released, so a
    /// test can sign out while a sync is mid-request.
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

    /// The real coordinator under a lease: a sign-out that begins while the
    /// sync waits on a request cancels it, waits for it, and leaves the
    /// cache empty with the checkpoint reset, whatever the sync wrote.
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
        // The sign-out cannot finish while the sync holds its lease.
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
