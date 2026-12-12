// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Live` QML singleton, which polls page 1 of the logbook on a worker
//! thread.
//!
//! As in [`crate::backend::sync`], `LiveSession` decides the timing on the Qt
//! thread and `poll_recent` runs on the worker. The result goes through
//! `mpsc`, and a `QThreadHandle` call makes `pump_events` read it. A QML
//! `Timer` calls `pump_events` and `tick` also.
//!
//! Live mode polls the logbook. It does not use PM5, Bluetooth or FTMS.
//!
//! A poll saves new workouts to the cache. Thus it holds a
//! `rowplay_platform::account::WriteLease`, and no poll starts during a log
//! out. After a log out, `resetForSignOut` starts a new session and keeps
//! the live-mode preferences.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};

use qtbridge::qobject;
use qtbridge::{QThreadHandle, QmlElement, QmlObject};
use rowplay_platform::concept2::http::Concept2HttpClient;
use rowplay_platform::live::{LivePollError, LivePollResult, poll_recent};
use rowplay_platform::token_store::SecretToken;
use rowplay_platform::workout_cache::WorkoutCache;
use rowplay_viewmodel::dates::fmt_time_from_epoch_millis;
use rowplay_viewmodel::live::{
    DEFAULT_LIVE_INTERVAL_SEC, InstantSource, LiveAction, LiveFailureKind, LiveSession,
    SystemClock, parse_interval,
};

use crate::backend::AppState;

/// The message from the worker thread to the Qt thread.
enum LiveEvent {
    Finished {
        outcome: Result<LivePollResult, LivePollError>,
        /// `false` after a manual refresh, which does not move `next_poll_at`.
        reschedule: bool,
    },
}

/// The backend for the live-mode panel of the settings screen.
pub(crate) struct LiveBackend {
    enabled: bool,
    polling: bool,
    /// The locale message id of the status line, or "".
    status_id: String,
    /// The seconds for `liveMode.rateLimitRetry`, or 0.
    status_retry_secs: i64,
    /// The time of the last completed poll, formatted in Rust.
    last_poll_text: String,
    has_warning: bool,
    /// The number of consecutive failures, for `liveMode.warning`.
    failure_count: i64,
    interval_sec: i32,
    can_enable: bool,

    session: LiveSession,
    events: Option<Receiver<LiveEvent>>,
}

impl Default for LiveBackend {
    fn default() -> Self {
        let mut backend = LiveBackend {
            enabled: false,
            polling: false,
            status_id: String::new(),
            status_retry_secs: 0,
            last_poll_text: String::new(),
            has_warning: false,
            failure_count: 0,
            interval_sec: DEFAULT_LIVE_INTERVAL_SEC as i32,
            can_enable: false,
            session: LiveSession::default(),
            events: None,
        };
        backend.start_fresh_session();
        backend
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl LiveBackend {
    qproperty!("enabled", Member = enabled, Notify = live_changed);
    qproperty!("polling", Member = polling, Notify = live_changed);
    qproperty!("statusId", Member = status_id, Notify = live_changed);
    qproperty!(
        "statusRetrySecs",
        Member = status_retry_secs,
        Notify = live_changed
    );
    qproperty!(
        "lastPollText",
        Member = last_poll_text,
        Notify = live_changed
    );
    qproperty!("hasWarning", Member = has_warning, Notify = live_changed);
    qproperty!(
        "failureCount",
        Member = failure_count,
        Notify = live_changed
    );
    qproperty!("intervalSec", Member = interval_sec, Notify = live_changed);
    // True with a stored token or demo mode. A sync does not prevent live
    // mode, which polls only page 1 and does not change `fully_synced`.
    qproperty!("canEnable", Member = can_enable, Notify = live_changed);

    #[qsignal]
    fn live_changed(&mut self);

    /// Tells the shell to read the library again after a poll saved workouts.
    #[qsignal(qml_name = "libraryRefreshRequested")]
    fn library_refresh_requested(&mut self);

    /// Sets live mode on or off and saves the preference.
    #[qslot]
    fn set_enabled(&mut self, on: bool) {
        self.refresh_can_enable();
        if on {
            if !self.can_enable {
                return;
            }
            let now = SystemClock.now_ms();
            self.session.demo = AppState::get().prefs().demo_mode_enabled;
            self.seed_known_ids();
            self.session.enable(now);
            self.enabled = true;
            self.status_id.clear();
            self.status_retry_secs = 0;
        } else {
            self.session.disable();
            self.enabled = false;
            self.polling = false;
            self.status_id.clear();
            self.status_retry_secs = 0;
        }
        let _ = AppState::get().update_prefs(|prefs| {
            prefs.live_mode_enabled = on && self.can_enable;
        });
        self.sync_from_session();
        self.live_changed();
    }

    /// Sets the poll interval (30, 60, 120 or 300 s) and saves it.
    #[qslot]
    fn set_interval(&mut self, sec: i32) {
        let sec = parse_interval(u32::try_from(sec).unwrap_or(DEFAULT_LIVE_INTERVAL_SEC));
        self.session.state.interval_changed(sec);
        self.interval_sec = i32::try_from(sec).unwrap_or(DEFAULT_LIVE_INTERVAL_SEC as i32);
        let _ = AppState::get().update_prefs(|prefs| {
            prefs.live_interval_sec = sec;
        });
        // An interval change in live mode schedules a poll.
        if self.session.state.enabled && !self.polling {
            let now = SystemClock.now_ms();
            self.session.state.tick_scheduled(now);
        }
        self.sync_from_session();
        self.live_changed();
    }

    /// Polls immediately and does not move `next_poll_at`.
    #[qslot]
    fn refresh(&mut self) {
        if AppState::get().writers.is_signing_out() {
            return;
        }
        match self.session.manual_refresh() {
            LiveAction::StartPoll => self.start_poll_worker(false),
            LiveAction::None | LiveAction::SignedOut => {}
        }
        self.sync_from_session();
        self.live_changed();
    }

    /// Starts a poll when one is due. A QML `Timer` calls it each second.
    #[qslot]
    fn tick(&mut self) {
        // A due poll waits for the end of the log out.
        if AppState::get().writers.is_signing_out() {
            return;
        }
        self.refresh_can_enable();
        self.session.demo = AppState::get().prefs().demo_mode_enabled;
        let now = SystemClock.now_ms();
        match self.session.on_tick(now) {
            LiveAction::StartPoll => self.start_poll_worker(true),
            LiveAction::SignedOut => {
                "liveMode.reauth".clone_into(&mut self.status_id);
                self.status_retry_secs = 0;
                let _ = AppState::get().update_prefs(|prefs| {
                    prefs.live_mode_enabled = false;
                });
            }
            LiveAction::None => {}
        }
        self.sync_from_session();
        self.live_changed();
    }

    /// Reads the events of the worker. The worker queues the call, and a QML
    /// timer calls it also while `polling` is true.
    #[qslot]
    fn pump_events(&mut self) {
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

        let now = SystemClock.now_ms();
        for event in drained {
            match event {
                LiveEvent::Finished {
                    outcome,
                    reschedule,
                } => {
                    self.polling = false;
                    self.events = None;
                    match outcome {
                        // Only a log out cancels a poll. The workouts that a
                        // cancelled poll saved are new, and the subsequent poll
                        // imports the others.
                        Ok(result) => {
                            self.session.on_poll_ok(now, &result.new_ids, reschedule);
                            self.status_id.clear();
                            self.status_retry_secs = 0;
                            self.update_last_poll_text(now);
                            if !result.new_ids.is_empty() {
                                self.library_refresh_requested();
                            }
                        }
                        Err(LivePollError::Unauthorized) => {
                            let _ = self.session.on_poll_err(now, LiveFailureKind::Unauthorized);
                            "liveMode.reauth".clone_into(&mut self.status_id);
                            self.status_retry_secs = 0;
                            self.update_last_poll_text(now);
                            let _ = AppState::get().update_prefs(|prefs| {
                                prefs.live_mode_enabled = false;
                            });
                        }
                        Err(LivePollError::RateLimited { retry_after_secs }) => {
                            let _ = self.session.on_poll_err(
                                now,
                                LiveFailureKind::RateLimited { retry_after_secs },
                            );
                            if let Some(secs) = retry_after_secs {
                                "liveMode.rateLimitRetry".clone_into(&mut self.status_id);
                                self.status_retry_secs = secs as i64;
                            } else {
                                "liveMode.rateLimit".clone_into(&mut self.status_id);
                                self.status_retry_secs = 0;
                            }
                            self.update_last_poll_text(now);
                        }
                        Err(LivePollError::NotImplemented) => {
                            // Demo mode has no poll, and this is not a success.
                            let _ = self.session.on_poll_err(now, LiveFailureKind::Transient);
                            "liveMode.notImplemented".clone_into(&mut self.status_id);
                            self.status_retry_secs = 0;
                            self.update_last_poll_text(now);
                        }
                        Err(_) => {
                            let _ = self.session.on_poll_err(now, LiveFailureKind::Transient);
                            // Each transient failure schedules a retry.
                            // `hasWarning` shows three or more failures.
                            if self.session.state.has_warning() {
                                "liveMode.error".clone_into(&mut self.status_id);
                            } else {
                                "liveMode.errorRetry".clone_into(&mut self.status_id);
                            }
                            self.status_retry_secs = 0;
                            self.update_last_poll_text(now);
                        }
                    }
                    self.sync_from_session();
                    self.live_changed();
                }
            }
        }

        if disconnected && self.polling {
            self.polling = false;
            self.events = None;
            let _ = self
                .session
                .on_poll_err(SystemClock.now_ms(), LiveFailureKind::Transient);
            "liveMode.error".clone_into(&mut self.status_id);
            self.sync_from_session();
            self.live_changed();
        }
    }

    /// Starts a new session after a log out emptied the cache
    /// (`Settings.accountDataCleared`).
    #[qslot]
    fn reset_for_sign_out(&mut self) {
        self.start_fresh_session();
        self.live_changed();
    }
}

impl LiveBackend {
    /// Starts the session of a launch: the live-mode preferences, the ids of
    /// the cache as the known set, no poll and no status. After a log out the
    /// worker is gone, thus the receiver drops a result that was not read.
    fn start_fresh_session(&mut self) {
        let state = AppState::get();
        let prefs = state.prefs();
        self.session = LiveSession {
            demo: prefs.demo_mode_enabled,
            ..LiveSession::default()
        };
        self.session.state.interval_sec = parse_interval(prefs.live_interval_sec);
        self.seed_known_ids();
        self.events = None;
        self.status_id.clear();
        self.status_retry_secs = 0;
        self.last_poll_text.clear();
        self.can_enable = state.has_token() || prefs.demo_mode_enabled;
        // The first `tick` starts the poll, when the QObject has its thread
        // handle.
        if prefs.live_mode_enabled && self.can_enable {
            self.session.enable(SystemClock.now_ms());
        }
        self.sync_from_session();
    }

    fn refresh_can_enable(&mut self) {
        let state = AppState::get();
        let prefs = state.prefs();
        self.can_enable = state.has_token() || prefs.demo_mode_enabled;
    }

    fn seed_known_ids(&mut self) {
        if let Ok(workouts) = AppState::get().cache.list_workouts() {
            for workout in workouts {
                self.session.known_ids.insert(workout.id);
            }
        }
    }

    fn sync_from_session(&mut self) {
        self.enabled = self.session.state.enabled;
        self.polling =
            self.session.state.status == rowplay_viewmodel::live::LiveModeStatus::Polling;
        self.has_warning = self.session.state.has_warning();
        self.failure_count = i64::from(self.session.state.consecutive_failures);
        self.interval_sec = i32::try_from(self.session.state.interval_sec)
            .unwrap_or(DEFAULT_LIVE_INTERVAL_SEC as i32);
        if let Some(at) = self.session.state.last_poll_at_ms {
            self.update_last_poll_text(at);
        }
    }

    fn update_last_poll_text(&mut self, epoch_ms: i64) {
        let state = AppState::get();
        let prefs = state.prefs();
        let language = state.language();
        self.last_poll_text =
            fmt_time_from_epoch_millis(epoch_ms as f64, language, prefs.home_timezone.as_deref());
    }

    /// Starts the worker. `on_poll_ok` gets `reschedule`.
    fn start_poll_worker(&mut self, reschedule: bool) {
        if self.events.is_some() {
            // A worker runs already.
            return;
        }
        self.polling = true;
        self.sync_from_session();
        self.live_changed();

        let state = AppState::get();
        let demo = self.session.demo || state.prefs().demo_mode_enabled;
        let known_ids = self.session.known_ids.clone();
        let (sender, receiver) = channel::<LiveEvent>();
        self.events = Some(receiver);

        let invoker = self.get_thread_handle();
        let cache = Arc::clone(&state.cache);

        if demo {
            // Demo mode does no HTTP and has no mock workout generator. Thus
            // the poll gives a not-implemented error and not an empty success.
            std::thread::Builder::new()
                .name("rowplay-live".to_owned())
                .spawn(move || {
                    let _ = known_ids;
                    finish(
                        &sender,
                        &invoker,
                        Err(LivePollError::NotImplemented),
                        reschedule,
                    );
                })
                .expect("spawn the live worker");
            return;
        }

        // A log out refuses the lease, but `tick` and `refresh` do not start
        // a poll during a log out. A refused poll is a transient failure.
        let Some(lease) = state.writers.lease() else {
            self.events = None;
            self.polling = false;
            let _ = self
                .session
                .on_poll_err(SystemClock.now_ms(), LiveFailureKind::Transient);
            "liveMode.errorRetry".clone_into(&mut self.status_id);
            self.status_retry_secs = 0;
            self.sync_from_session();
            self.live_changed();
            return;
        };
        let token = match state.token_store.load() {
            Ok(Some(token)) => token,
            Ok(None) => {
                // No token outside demo mode: show the reauth status and stop.
                self.events = None;
                self.polling = false;
                let now = SystemClock.now_ms();
                let _ = self.session.on_poll_err(now, LiveFailureKind::Unauthorized);
                "liveMode.reauth".clone_into(&mut self.status_id);
                let _ = state.update_prefs(|prefs| {
                    prefs.live_mode_enabled = false;
                });
                self.sync_from_session();
                self.live_changed();
                return;
            }
            Err(_) => {
                self.events = None;
                self.polling = false;
                let now = SystemClock.now_ms();
                let _ = self.session.on_poll_err(now, LiveFailureKind::Transient);
                "liveMode.error".clone_into(&mut self.status_id);
                self.sync_from_session();
                self.live_changed();
                return;
            }
        };

        // A log out sets the flag, and the poll stops before its next detail.
        let cancel = lease.cancel_flag();
        std::thread::Builder::new()
            .name("rowplay-live".to_owned())
            .spawn(move || {
                run_live_poll(
                    token, &cache, &known_ids, &cancel, reschedule, &sender, &invoker,
                );
                // Release the lease after the writes and the `Finished` event.
                drop(lease);
            })
            .expect("spawn the live worker");
    }
}

fn finish(
    sender: &Sender<LiveEvent>,
    invoker: &QThreadHandle<LiveBackend>,
    outcome: Result<LivePollResult, LivePollError>,
    reschedule: bool,
) {
    let _ = sender.send(LiveEvent::Finished {
        outcome,
        reschedule,
    });
    // `invoke_mut` aborts if the backend is already borrowed, which only a
    // nested event loop in a `LiveBackend` slot can cause. No code in `src/`
    // or `qml/` runs one (see `sync::poke`). `pump_events` mutates the
    // session, thus a shared `invoke` is not sufficient.
    invoker.invoke_mut(LiveBackend::pump_events);
}

fn run_live_poll(
    token: SecretToken,
    cache: &Arc<dyn WorkoutCache>,
    known_ids: &BTreeSet<i64>,
    cancel: &AtomicBool,
    reschedule: bool,
    sender: &Sender<LiveEvent>,
    invoker: &QThreadHandle<LiveBackend>,
) {
    let Ok(client) = Concept2HttpClient::new(token) else {
        finish(
            sender,
            invoker,
            Err(LivePollError::Client("client init failed".into())),
            reschedule,
        );
        return;
    };
    let outcome = poll_recent(&client, cache.as_ref(), known_ids, cancel);
    finish(sender, invoker, outcome, reschedule);
}

// Manual registration keeps the `RowPlay` URI (docs/qt-bridges-notes.md).
impl QmlElement for LiveBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Live";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
