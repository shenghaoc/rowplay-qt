// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Sync` QML singleton: runs `rowplay_platform::sync` on a worker
//! thread and marshals progress back to the Qt thread.
//!
//! Threading (Phase 4 ground rule 3): the coordinator never runs on the Qt
//! thread. `start()` spawns a `std::thread`; progress and completion events
//! travel over an `mpsc` channel; the worker pokes the Qt event loop through
//! a qtbridge `QThreadHandle<SyncBackend>` (a closure posted to the Qt event
//! loop, see docs/qt-bridges-notes.md entry 24), which calls `pump_events`
//! here. A QML
//! `Timer` polls `pumpEvents` while a sync runs as a safety net for dropped
//! pokes. Cancel flips the coordinator's `AtomicBool`.
//!
//! A sync holds a `rowplay_platform::account::WriteLease` from start to
//! finish, and its cancel flag is the lease's: a log out sets it, waits for
//! the worker to drop the lease after its last write and its `Finished`
//! event, and only then deletes. `resetForSignOut` drops whatever the run
//! left here afterwards.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use qtbridge::qobject;
use qtbridge::{QThreadHandle, QmlElement, QmlObject};
use rowplay_core::privacy::redact;
use rowplay_platform::concept2::MockConcept2Client;
use rowplay_platform::concept2::http::Concept2HttpClient;
use rowplay_platform::sync::{SyncProgress, WorkoutSyncCoordinator, WorkoutSyncError};
use rowplay_platform::token_store::SecretToken;
use rowplay_platform::workout_cache::WorkoutCache;
use rowplay_viewmodel::dates::fmt_date;

use crate::backend::AppState;

/// What the worker thread hands back to the Qt thread.
enum SyncEvent {
    Progress {
        completed: usize,
        total: usize,
        /// Pre-rendered "completed/total · remaining" line (formatting stays
        /// in Rust; the worker builds it off the Qt thread).
        text: String,
        /// True on the periodic ticks where the UI should re-read the
        /// library so rows appear as they land.
        refresh_library: bool,
    },
    Finished {
        outcome: Result<FinishedSync, String>,
    },
}

/// A finished (or cancelled) sync, already reduced to display data.
struct FinishedSync {
    added: i64,
    skipped: i64,
    cancelled: bool,
}

/// Backend for the settings-screen sync section.
pub struct SyncBackend {
    is_running: bool,
    can_sync: bool,
    progress_total: i64,
    progress_fraction: f64,
    progress_text: String,

    /// Locale message id of the status line ("" = none yet).
    status_id: String,
    /// `{added}` for `sync.done`.
    status_added: i64,
    /// `{total}` for `sync.done` / `settings.lastSync`.
    status_total: i64,
    /// `{date}` for `settings.lastSync`, formatted by the view-model.
    status_date: String,
    /// `{message}` for `sync.errorHint` — always redacted.
    status_message: String,
    /// `{skipped}` for the incremental summary line.
    status_skipped: i64,
    /// True while a full re-sync is running or was the last result.
    full_mode: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    events: Option<Receiver<SyncEvent>>,
    /// Last completion, for `lastSyncText` after a restart-free reload.
    last_finished: Option<chrono::DateTime<chrono::Utc>>,
    last_counts: Arc<Mutex<(i64, Option<String>)>>,
}

impl Default for SyncBackend {
    fn default() -> Self {
        let state = AppState::get();
        let total = state
            .cache
            .list_workouts()
            .map_or(0, |workouts| workouts.len() as i64);
        SyncBackend {
            is_running: false,
            can_sync: false,
            progress_total: 0,
            progress_fraction: 0.0,
            progress_text: String::new(),
            status_id: String::new(),
            status_added: 0,
            status_total: total,
            status_date: String::new(),
            status_message: String::new(),
            status_skipped: 0,
            full_mode: false,
            cancel_flag: None,
            events: None,
            last_finished: None,
            last_counts: Arc::new(Mutex::new((total, None))),
        }
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl SyncBackend {
    qproperty!("isRunning", Member = is_running, Notify = sync_changed);
    // True with a stored token, demo mode off, no sync running and no log
    // out under way.
    qproperty!("canSync", Member = can_sync, Notify = sync_changed);
    // The ProgressBar reads `progressFraction` (indeterminate at -1); the
    // label reads `progressTotal`/`progressText`. `progressCompleted` was
    // registered but never read, so it is gone rather than left as dead
    // bridge surface.
    qproperty!(
        "progressTotal",
        Member = progress_total,
        Notify = sync_changed
    );
    // 0.0–1.0, or -1 while the summary pass has not sized the detail pass.
    qproperty!(
        "progressFraction",
        Member = progress_fraction,
        Notify = sync_changed
    );
    // Pre-rendered "saved/skipped/total" line from the worker (QML must not
    // format numbers — ground rule 2). Until this is registered, reading
    // `Sync.progressText` yields `undefined` with no QML warning, which is
    // exactly what the gate's property check now catches.
    qproperty!(
        "progressText",
        Member = progress_text,
        Notify = sync_changed
    );
    qproperty!("statusId", Member = status_id, Notify = sync_changed);
    qproperty!("statusAdded", Member = status_added, Notify = sync_changed);
    qproperty!("statusTotal", Member = status_total, Notify = sync_changed);
    qproperty!("statusDate", Member = status_date, Notify = sync_changed);
    // How many details the last run skipped because the cache was current
    // (incremental mode); read by the gate.
    qproperty!(
        "statusSkipped",
        Member = status_skipped,
        Notify = sync_changed
    );
    // Redacted error detail for `sync.errorHint`; never token material.
    qproperty!(
        "statusMessage",
        Member = status_message,
        Notify = sync_changed
    );

    #[qsignal]
    fn sync_changed(&mut self);

    /// Emitted periodically while a sync writes details, and once when it
    /// finishes: the shell re-reads the library so rows appear as they land.
    #[qsignal(qml_name = "libraryRefreshRequested")]
    fn library_refresh_requested(&mut self);

    /// Starts an **incremental** sync (the default) on the worker thread.
    #[qslot]
    fn start(&mut self) {
        self.start_internal(false);
    }

    /// Starts a **full** re-sync, re-downloading every detail.
    #[qslot]
    fn start_full(&mut self) {
        self.start_internal(true);
    }

    /// Runs the last sync again, in the mode it was started in: the
    /// settings page's "Retry sync" on a failure.
    #[qslot]
    fn retry(&mut self) {
        let full = self.full_mode;
        self.start_internal(full);
    }

    #[qslot]
    fn start_internal(&mut self, full: bool) {
        self.refresh_can_sync();
        if self.is_running || !self.can_sync {
            return;
        }
        self.full_mode = full;
        let state = AppState::get();
        let mock = crate::backend::test_env("ROWPLAY_SYNC_MOCK").is_some();
        let token = if mock {
            None
        } else {
            match state.token_store.load() {
                Ok(Some(token)) => Some(token),
                Ok(None) => {
                    "token.empty".clone_into(&mut self.status_id);
                    self.sync_changed();
                    return;
                }
                Err(error) => {
                    "sync.failed".clone_into(&mut self.status_id);
                    self.status_message = redact(&error.to_string());
                    self.sync_changed();
                    return;
                }
            }
        };

        // Refused only while a log out runs, which `can_sync` already
        // excludes: both are decided on this thread.
        let Some(lease) = state.writers.lease() else {
            return;
        };
        let (sender, receiver) = channel::<SyncEvent>();
        let cancel = lease.cancel_flag();
        self.events = Some(receiver);
        self.cancel_flag = Some(Arc::clone(&cancel));
        self.is_running = true;
        self.progress_total = 0;
        self.progress_fraction = -1.0;
        "sync.inProgress".clone_into(&mut self.status_id);
        self.status_message.clear();
        self.refresh_can_sync();
        self.sync_changed();

        // The handle is created on the Qt thread; its posted closure lands
        // back here in `pump_events`. The Rc keeps nothing alive across
        // threads: only the handle (Send, a weak QPointer) and the channel
        // sender move.
        let invoker = self.get_thread_handle();
        let cache = Arc::clone(&state.cache);
        let counts = Arc::clone(&self.last_counts);
        std::thread::Builder::new()
            .name("rowplay-sync".to_owned())
            .spawn(move || {
                run_sync(token, &cache, &cancel, full, &sender, &invoker, &counts);
                // After the last write and the `Finished` event: a log out
                // waiting on the lease then finds the worker done.
                drop(lease);
            })
            .expect("spawn the sync worker");
    }

    /// Asks the worker to stop at the next detail boundary.
    #[qslot]
    fn cancel(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Drains the worker's event channel. Called through the invoker's queued
    /// connection and, as a safety net, by a QML timer while `isRunning`.
    #[qslot]
    fn pump_events(&mut self) {
        // Drain first, then process: the receiver lives in `self`, so it is
        // taken out for the non-borrowing drain and put back afterwards.
        let Some(receiver) = self.events.take() else {
            return;
        };
        let mut drained = Vec::new();
        let mut disconnected = false;
        loop {
            match receiver.try_recv() {
                Ok(event) => drained.push(event),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if !disconnected {
            self.events = Some(receiver);
        }

        for event in drained {
            match event {
                SyncEvent::Progress {
                    completed,
                    total,
                    text,
                    refresh_library,
                } => {
                    self.progress_total = total as i64;
                    self.progress_fraction = if total == 0 {
                        -1.0
                    } else {
                        (completed as f64 / total as f64).clamp(0.0, 1.0)
                    };
                    self.progress_text = text;
                    self.sync_changed();
                    if refresh_library {
                        self.library_refresh_requested();
                    }
                }
                SyncEvent::Finished { outcome } => {
                    self.is_running = false;
                    self.cancel_flag = None;
                    self.events = None;
                    self.progress_fraction = 0.0;
                    match outcome {
                        Ok(finished) => {
                            let state = AppState::get();
                            let prefs = state.prefs();
                            let language = state.language();
                            self.last_finished = Some(chrono::Utc::now());
                            // Incremental runs that only caught up use the
                            // web's "caught up" string.
                            let status = if !self.full_mode && finished.added == 0 {
                                "sync.incrementalDone"
                            } else {
                                "sync.done"
                            };
                            status.clone_into(&mut self.status_id);
                            self.status_added = finished.added;
                            self.status_skipped = finished.skipped;
                            self.status_total = self.last_counts.lock().expect("sync counts").0;
                            // Display dates come from the view-model (ground
                            // rule 2): the instant is formatted in Rust.
                            self.status_date = fmt_date(
                                &rowplay_core::datetime::instant_iso_from_epoch_millis(
                                    self.last_finished.map_or(0, |at| at.timestamp_millis()),
                                ),
                                language,
                                prefs.home_timezone.as_deref(),
                            );
                            if finished.cancelled {
                                // A cancelled sync reports its partial counts
                                // like Studio does; the web has no
                                // cancelled-sync string.
                                self.status_message.clear();
                            }
                        }
                        Err(message) => {
                            "sync.failed".clone_into(&mut self.status_id);
                            self.status_message = message;
                        }
                    }
                    self.refresh_can_sync();
                    self.sync_changed();
                    // Rows written by the sync must show up immediately.
                    self.library_refresh_requested();
                }
            }
        }

        if disconnected && self.is_running {
            // The worker died without a Finished event: surface it.
            self.is_running = false;
            self.cancel_flag = None;
            self.events = None;
            "sync.failed".clone_into(&mut self.status_id);
            self.status_message = redact("sync worker disconnected");
            self.refresh_can_sync();
            self.sync_changed();
        }
    }

    /// Recomputes `canSync` from the shared state. QML calls this when
    /// `Settings.settingsChanged` fires (token/demo-mode changes).
    #[qslot]
    fn refresh(&mut self) {
        self.refresh_can_sync();
        self.sync_changed();
    }

    /// After a log out emptied the cache (`Settings.accountDataCleared`):
    /// forget the last run, its counts and any event it left unread, as a
    /// fresh launch would show. The worker is gone by then: the log out
    /// waited for its lease. The total is re-read, as at launch, for the
    /// one case where the outcome never arrived and the cache may not be
    /// empty.
    #[qslot]
    fn reset_for_sign_out(&mut self) {
        let total = AppState::get()
            .cache
            .list_workouts()
            .map_or(0, |workouts| workouts.len() as i64);
        self.is_running = false;
        self.cancel_flag = None;
        self.events = None;
        self.progress_total = 0;
        self.progress_fraction = 0.0;
        self.progress_text.clear();
        self.status_id.clear();
        self.status_added = 0;
        self.status_total = total;
        self.status_date.clear();
        self.status_message.clear();
        self.status_skipped = 0;
        self.full_mode = false;
        self.last_finished = None;
        *self.last_counts.lock().expect("sync counts") = (total, None);
        self.refresh_can_sync();
        self.sync_changed();
    }
}

impl SyncBackend {
    fn refresh_can_sync(&mut self) {
        let state = AppState::get();
        let prefs = state.prefs();
        let mock = crate::backend::test_env("ROWPLAY_SYNC_MOCK").is_some();
        self.can_sync = (state.has_token() || mock)
            && !prefs.demo_mode_enabled
            && !self.is_running
            && !state.writers.is_signing_out();
    }
}

/// Asks the Qt thread to drain the event channel.
///
/// `invoke_mut` borrows the backend's `Rc<RefCell<_>>` mutably when the
/// closure runs, and qtbridge aborts the application if the backend is
/// already borrowed at that point. That would need a nested event loop to
/// run while a `SyncBackend` slot holds `&mut self`. None does: no slot here
/// calls `processEvents`, `exec` or anything else that spins the loop, and
/// the signals they emit (`syncChanged`, `libraryRefreshRequested`) reach
/// QML handlers that only read properties or call other singletons' slots,
/// none of which spins the loop either (grep for `processEvents`, `exec(`
/// and `QEventLoop` over `crates/rowplay-app/src` and `qml/` finds nothing,
/// 2026-12-02). The closure therefore always runs from the top-level loop,
/// where nothing borrows the backend. `pump_events` mutates the backend, so
/// shared access via `invoke` is not enough.
fn poke(invoker: &QThreadHandle<SyncBackend>) {
    invoker.invoke_mut(SyncBackend::pump_events);
}

/// The worker body: blocking Concept2 sync off the Qt thread.
fn run_sync(
    token: Option<SecretToken>,
    cache: &Arc<dyn WorkoutCache>,
    cancel: &AtomicBool,
    full: bool,
    sender: &Sender<SyncEvent>,
    invoker: &QThreadHandle<SyncBackend>,
    counts: &Mutex<(i64, Option<String>)>,
) {
    let finish = |outcome: Result<FinishedSync, String>| {
        let _ = sender.send(SyncEvent::Finished { outcome });
        poke(invoker);
    };

    if let Some(token) = token {
        let client = match Concept2HttpClient::new(token) {
            Ok(client) => client,
            Err(error) => {
                finish(Err(redact(&error.to_string())));
                return;
            }
        };
        run_coordinator(
            &client, cache, cancel, full, sender, invoker, counts, finish,
        );
    } else {
        // ROWPLAY_SYNC_MOCK: the deterministic mock serving the demo
        // library; exercises the full worker path without a token.
        let client = MockConcept2Client::new(rowplay_core::demo::demo_details());
        run_coordinator(
            &client, cache, cancel, full, sender, invoker, counts, finish,
        );
    }
}

fn run_coordinator(
    client: &dyn rowplay_platform::concept2::Concept2Client,
    cache: &Arc<dyn WorkoutCache>,
    cancel: &AtomicBool,
    full: bool,
    sender: &Sender<SyncEvent>,
    invoker: &QThreadHandle<SyncBackend>,
    counts: &Mutex<(i64, Option<String>)>,
    finish: impl FnOnce(Result<FinishedSync, String>),
) {
    let coordinator = WorkoutSyncCoordinator::new(client, cache.as_ref());
    let started = std::time::Instant::now();
    let result = coordinator.sync_with(cancel, full, &mut |progress| {
        let text = progress_text(progress, started.elapsed().as_secs_f64());
        // Rows appear as they land: every 25 details (and on the last one)
        // the UI re-reads the library.
        let refresh_library = progress.saved > 0
            && (progress.saved % 25 == 0 || progress.completed == progress.total);
        if sender
            .send(SyncEvent::Progress {
                completed: progress.completed,
                total: progress.total,
                text,
                refresh_library,
            })
            .is_ok()
        {
            poke(invoker);
        }
    });

    match result {
        Ok(outcome) => {
            if let Ok(workouts) = cache.list_workouts() {
                counts.lock().expect("sync counts").0 = workouts.len() as i64;
            }
            finish(Ok(FinishedSync {
                added: outcome.result.saved_count as i64,
                skipped: outcome.result.skipped_count as i64,
                cancelled: outcome.cancelled,
            }));
        }
        Err(WorkoutSyncError::ClientFailed(message)) => finish(Err(redact(&message))),
        Err(error) => finish(Err(redact(&error.to_string()))),
    }
}

/// "completed/total · remaining" with the remaining time estimated from the
/// elapsed rate (core `fmt_time`; QML never formats numbers). Skipped details
/// are counted as progress — an incremental run over a caught-up library
/// finishes immediately.
fn progress_text(progress: SyncProgress, elapsed_secs: f64) -> String {
    let counts = format!("{}/{}", progress.completed, progress.total);
    if progress.completed == 0 || progress.total <= progress.completed {
        return counts;
    }
    let per_item = elapsed_secs / progress.completed as f64;
    let remaining = per_item * (progress.total - progress.completed) as f64;
    format!(
        "{counts} · {}",
        rowplay_core::formatting::fmt_time(remaining, false)
    )
}

// Manual registration keeps the `RowPlay` URI (qt-bridges-notes #1).
impl QmlElement for SyncBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Sync";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
