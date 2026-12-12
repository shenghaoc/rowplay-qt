// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Sync` QML singleton. It runs `rowplay_platform::sync` on a worker
//! thread and sends the progress to the Qt thread.
//!
//! The coordinator runs on a `std::thread`, and events go through an `mpsc`
//! channel. The worker posts a closure to the Qt event loop through a
//! `QThreadHandle<SyncBackend>` (docs/qt-bridges-notes.md), and the closure
//! calls `pump_events`. A QML `Timer` also calls `pumpEvents` while a sync
//! runs, because a post can fail.
//!
//! A sync holds a `rowplay_platform::account::WriteLease`, and the cancel
//! flag of the sync is the flag of the lease.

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

/// An event that the worker thread sends to the Qt thread.
enum SyncEvent {
    Progress {
        completed: usize,
        total: usize,
        /// The "completed/total · remaining" line.
        text: String,
        /// True when the UI must read the library again.
        refresh_library: bool,
    },
    Finished {
        outcome: Result<FinishedSync, String>,
    },
}

/// A finished or cancelled sync, as display data.
struct FinishedSync {
    added: i64,
    skipped: i64,
    cancelled: bool,
}

/// The backend of the sync section on the settings screen.
pub(crate) struct SyncBackend {
    is_running: bool,
    can_sync: bool,
    progress_total: i64,
    progress_fraction: f64,
    progress_text: String,

    /// The locale message id of the status line, or empty.
    status_id: String,
    /// `{added}` for `sync.done`.
    status_added: i64,
    /// `{total}` for `sync.done` and `settings.lastSync`.
    status_total: i64,
    /// `{date}` for `settings.lastSync`.
    status_date: String,
    /// `{message}` for `sync.errorHint`, always redacted.
    status_message: String,
    /// `{skipped}` for the incremental summary line.
    status_skipped: i64,
    /// True while a full sync runs or was the last result.
    full_mode: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    events: Option<Receiver<SyncEvent>>,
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
    // True with a stored token, demo mode off, no sync and no log out.
    qproperty!("canSync", Member = can_sync, Notify = sync_changed);
    qproperty!(
        "progressTotal",
        Member = progress_total,
        Notify = sync_changed
    );
    // 0.0 to 1.0, or -1 while the size of the detail pass is not known.
    qproperty!(
        "progressFraction",
        Member = progress_fraction,
        Notify = sync_changed
    );
    // The worker builds this line, because QML must not format numbers.
    qproperty!(
        "progressText",
        Member = progress_text,
        Notify = sync_changed
    );
    qproperty!("statusId", Member = status_id, Notify = sync_changed);
    qproperty!("statusAdded", Member = status_added, Notify = sync_changed);
    qproperty!("statusTotal", Member = status_total, Notify = sync_changed);
    qproperty!("statusDate", Member = status_date, Notify = sync_changed);
    // The number of details that the last incremental run skipped. The gate
    // reads it.
    qproperty!(
        "statusSkipped",
        Member = status_skipped,
        Notify = sync_changed
    );
    // The redacted error detail for `sync.errorHint`.
    qproperty!(
        "statusMessage",
        Member = status_message,
        Notify = sync_changed
    );

    #[qsignal]
    fn sync_changed(&mut self);

    /// Tells the shell to read the library again, at intervals while a sync
    /// writes details and one time at the end.
    #[qsignal(qml_name = "libraryRefreshRequested")]
    fn library_refresh_requested(&mut self);

    /// Starts an incremental sync.
    #[qslot]
    fn start(&mut self) {
        self.start_internal(false);
    }

    /// Starts a full sync, which downloads each detail again.
    #[qslot]
    fn start_full(&mut self) {
        self.start_internal(true);
    }

    /// Starts the last sync again in the same mode.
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

        // `lease()` refuses only while a log out runs, which `can_sync` excludes.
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

        // Only the handle (`Send`, a weak `QPointer`) and the channel sender
        // move to the worker.
        let invoker = self.get_thread_handle();
        let cache = Arc::clone(&state.cache);
        let counts = Arc::clone(&self.last_counts);
        std::thread::Builder::new()
            .name("rowplay-sync".to_owned())
            .spawn(move || {
                run_sync(token, &cache, &cancel, full, &sender, &invoker, &counts);
                // Drop the lease after the last write and the `Finished` event,
                // because a log out waits for it.
                drop(lease);
            })
            .expect("spawn the sync worker");
    }

    /// Tells the worker to stop at the next detail boundary.
    #[qslot]
    fn cancel(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Drains the event channel of the worker.
    #[qslot]
    fn pump_events(&mut self) {
        // `self` owns the receiver: take it out, drain it and put it back.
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
                            // An incremental run that added no workout shows "caught up".
                            let status = if !self.full_mode && finished.added == 0 {
                                "sync.incrementalDone"
                            } else {
                                "sync.done"
                            };
                            status.clone_into(&mut self.status_id);
                            self.status_added = finished.added;
                            self.status_skipped = finished.skipped;
                            self.status_total = self.last_counts.lock().expect("sync counts").0;
                            self.status_date = fmt_date(
                                &rowplay_core::datetime::instant_iso_from_epoch_millis(
                                    self.last_finished.map_or(0, |at| at.timestamp_millis()),
                                ),
                                language,
                                prefs.home_timezone.as_deref(),
                            );
                            if finished.cancelled {
                                // A cancelled sync shows its partial counts.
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
                    self.library_refresh_requested();
                }
            }
        }

        if disconnected && self.is_running {
            // The worker stopped and sent no `Finished` event.
            self.is_running = false;
            self.cancel_flag = None;
            self.events = None;
            "sync.failed".clone_into(&mut self.status_id);
            self.status_message = redact("sync worker disconnected");
            self.refresh_can_sync();
            self.sync_changed();
        }
    }

    /// Calculates `canSync` again. QML calls it on `Settings.settingsChanged`.
    #[qslot]
    fn refresh(&mut self) {
        self.refresh_can_sync();
        self.sync_changed();
    }

    /// Clears the state of the last run after a log out
    /// (`Settings.accountDataCleared`). The slot reads the total again, because
    /// the cache is possibly not empty if no outcome arrived.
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

/// Tells the Qt thread to drain the event channel.
///
/// `invoke_mut` borrows the backend's `Rc<RefCell<_>>` mutably, and qtbridge
/// aborts the application if a borrow is active then. Thus no slot here, and
/// no QML handler of `syncChanged` or `libraryRefreshRequested`, can run a
/// nested event loop (`processEvents`, `exec`, `QEventLoop`).
fn poke(invoker: &QThreadHandle<SyncBackend>) {
    invoker.invoke_mut(SyncBackend::pump_events);
}

/// The worker body: the blocking Concept2 sync.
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
        // `ROWPLAY_SYNC_MOCK`: the mock client supplies the demo library.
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
        // The UI reads the library again after each 25 details.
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

/// Returns "completed/total · remaining". A skipped detail counts as
/// progress.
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

// Manual registration keeps the `RowPlay` URI (docs/qt-bridges-notes.md).
impl QmlElement for SyncBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Sync";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
