// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Settings` QML singleton: preferences, the keyring token flag and the
//! picker option lists.
//!
//! Privacy: the Concept2 token is written straight into a `SecretToken` and
//! the OS keychain; QML only ever sees `hasToken`. The password field's text
//! arrives as a slot argument and is dropped here — it is never stored in a
//! QML-readable property, echoed back, or logged.
//!
//! Log out (issue #77) deletes what the confirmation promises: every cached
//! workout with its replay detail and the sync state, then the token
//! (`rowplay_platform::account`). It runs on a worker thread, because it
//! first waits for a running sync or live poll to stop; the outcome comes
//! back like the sync's, over a channel and a `QThreadHandle` poke, with a
//! QML timer as the safety net while `signingOut` holds.

use std::sync::mpsc::{Receiver, Sender, channel};

use qtbridge::qobject;
use qtbridge::{QmlElement, QmlObject};
use rowplay_core::models::DistanceUnit;
use rowplay_platform::account::{SignOut, SignOutError, SignedOut};
use rowplay_platform::logging::logger;
use rowplay_platform::token_store::{SecretToken, TokenStore, TokenStoreError};
use rowplay_platform::workout_cache::WorkoutCache;
use rowplay_viewmodel::settings::{Language, timezone_matches, timezone_options, unit_options};

use crate::backend::capture_check::{self, CaptureCheck, Rect, Refusal, parse_ppm};
use crate::backend::gate::{self, GateProfile, GateWalk};
use crate::backend::{AppState, trace};

/// The replay quality tiers' ids, in the order of the stored index
/// (`replay_quality`: 0 Low, 1 Medium, 2 High, 3 Ultra). Ids, not labels:
/// `SettingsScreen.qml` maps each to the web's `replay.quality*` key (#78).
const QUALITY_IDS: [&str; 4] = ["low", "medium", "high", "ultra"];

/// Backend for the settings screen (Studio's `SettingsView` state).
pub struct SettingsBackend {
    has_token: bool,
    /// Whether the OS keychain answered its last call; the token row says
    /// so when it did not (issue #172).
    keychain_available: bool,
    /// The log folder (issue #172) as a native path for the About dialog,
    /// and as a `file:` URL for `Qt.openUrlExternally`; empty when the app
    /// keeps no log file (no log folder could be created).
    log_folder_path: String,
    log_folder_url: String,
    demo_mode_enabled: bool,
    reduce_replay_motion: bool,
    distance_unit_index: i32,
    language_index: i32,
    language_code: String,
    language_codes: Vec<String>,
    language_names: Vec<String>,
    unit_labels: Vec<String>,
    timezone_values: Vec<String>,
    timezone_labels: Vec<String>,
    timezone_group_ids: Vec<String>,
    timezone_group_starts: Vec<i32>,
    home_timezone_index: i32,
    status_text_id: String,
    /// Whether `status_text_id` reports a failure (drawn in the alert
    /// colour) rather than an outcome (the secondary text colour).
    status_is_error: bool,
    /// A log out is running: its worker waits for the cache's writers,
    /// then deletes.
    signing_out: bool,
    /// The running log out's outcome, sent once by its worker.
    sign_out_events: Option<Receiver<SignOutEvent>>,
    gate_mode: bool,
    screenshot_dir: String,
    color_scheme_override: String,
    contrast_override: String,
    sync_mock_mode: bool,
    /// Comma-separated `Singleton.member` pairs the gate probes (from
    /// `ROWPLAY_GATE_MEMBER_CHECK`); empty outside the gate.
    gate_member_check: String,
    /// The quick gate profile (`ROWPLAY_GATE_PROFILE=quick`): the walk stops
    /// after the first replay capture. The default is the full walk.
    gate_quick: bool,
    /// The gate profile's name (`full`, `quick` or `captures`), for the log.
    gate_profile: String,
    /// The switches that set the walk's step sequence (`gate::next_step`).
    gate_walk: GateWalk,
    /// The workouts the entry walk opens (`ROWPLAY_GATE_ENTRY`,
    /// `gate::entry_workouts`); read only by the entry profile.
    gate_entry_workouts: Vec<i32>,
    /// URL of the gate's keyboard helper (`ROWPLAY_GATE_KEYS_QML`, set by
    /// `tests/qml_runtime_gate.rs`): QtTest key events, kept out of the app's
    /// QML module (issue #143). Empty outside the gate.
    gate_keys_url: String,
    /// `ROWPLAY_GATE_GRAB=window` (issue #102): the gate saves the shell
    /// through `QQuickWindow::grabWindow` (QtTest's `grabImage`, in the
    /// keyboard helper) instead of `grabToImage`. Off outside the gate.
    gate_grab_window: bool,
    /// `ROWPLAY_GATE_GRAB=swap` (issue #102): the gate issues each grab from
    /// the next `frameSwapped` instead of its timer's tick. Off outside the
    /// gate.
    gate_grab_on_swap: bool,
    /// The walk's checks of its replay captures (issue #102).
    capture_check: CaptureCheck,
    /// Replay quality tier index (0 Low, 1 Medium, 2 High, 3 Ultra).
    quality_index: i32,
    /// Quality tier ids for the Settings picker, in index order. QML words
    /// each with the web's locale key (`replay.qualityLow` …), so the ids
    /// are never shown (#78).
    quality_ids: Vec<String>,
    /// Bench mode: run 600-tick measurements per sport per tier.
    bench_mode: bool,
    /// Phase-shot mode: capture catch / mid-drive / finish / mid-recovery
    /// per sport with the ghost loaded (T8 visual baseline).
    phase_shots: bool,
    /// Close-up twins for the phase shots: a second, torso-and-hands
    /// framing per capture (the wrist/posture judgement shots, T8).
    phase_closeups: bool,
    /// The replay-entry trace (`ROWPLAY_REPLAY_TRACE`, issue #67): QML adds
    /// its log points through `trace` only while this is set.
    replay_trace: bool,
    /// Quit after this many rendered frames of the shell (`0` = never).
    /// Read in every build, unlike the gate hooks: a packaged binary has
    /// no other way to prove it starts, and an early quit is the one
    /// override that cannot alter or expose data.
    exit_after_frames: i32,
    /// Application version for the Settings screen (`CARGO_PKG_VERSION`).
    /// A release you cannot identify from inside the app makes every
    /// future bug report worse (Phase 9, R6.5).
    app_version: String,
}

impl Default for SettingsBackend {
    fn default() -> Self {
        let state = AppState::get();
        let prefs = state.prefs();

        let languages = Language::all();
        let language = Language::from_preference(prefs.language.as_deref());
        let language_index = languages
            .iter()
            .position(|candidate| *candidate == language)
            .unwrap_or(0) as i32;

        let unit_index = unit_options()
            .iter()
            .position(|(unit, _)| *unit == prefs.preferred_distance_unit)
            .unwrap_or(0) as i32;

        let groups = timezone_options();
        let mut timezone_values = Vec::new();
        let mut timezone_labels = Vec::new();
        let mut timezone_group_ids = Vec::new();
        let mut timezone_group_starts = Vec::new();
        for group in &groups {
            timezone_group_ids.push(group.group_id.to_owned());
            timezone_group_starts.push(timezone_values.len() as i32);
            for option in &group.options {
                timezone_values.push(option.value.to_owned());
                timezone_labels.push(option.label.to_owned());
            }
        }
        // Index 0 is the "UTC (default)" entry (settings.timezoneUtcDefault in
        // QML); curated zones start at 1.
        let home_timezone_index = prefs
            .home_timezone
            .as_deref()
            .and_then(|stored| timezone_values.iter().position(|zone| zone == stored))
            .map_or(0, |index| index as i32 + 1);

        // Deliberately plain `env::var`, not `test_env`: the packaged
        // launch check (tools/package/*) runs the *release* bundle and
        // needs it to exit on its own. Documented in CONTRIBUTING.md
        // ("Test and QA hooks"). Loud on
        // purpose: the probe also engages in any *user* environment where
        // the variable happens to be set (a leftover from packaging
        // work), and a mysterious quit must explain itself on stderr.
        let exit_after_frames = std::env::var("ROWPLAY_EXIT_AFTER_FRAMES")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .filter(|frames| *frames > 0)
            .unwrap_or(0);
        if exit_after_frames > 0 {
            logger("settings").warn(
                "ROWPLAY_EXIT_AFTER_FRAMES is set; the shell will quit after this many rendered frames:",
                &[&exit_after_frames],
            );
        }

        let profile =
            GateProfile::parse(crate::backend::test_env("ROWPLAY_GATE_PROFILE").as_deref());
        let (log_folder_path, log_folder_url) = log_folder();
        SettingsBackend {
            has_token: state.has_token(),
            keychain_available: state.keychain_available(),
            log_folder_path,
            log_folder_url,
            demo_mode_enabled: prefs.demo_mode_enabled,
            reduce_replay_motion: prefs.reduce_replay_motion,
            distance_unit_index: unit_index,
            language_index,
            language_code: language.as_str().to_owned(),
            language_codes: languages.iter().map(|l| l.as_str().to_owned()).collect(),
            language_names: languages.iter().map(|l| l.endonym().to_owned()).collect(),
            unit_labels: unit_options()
                .iter()
                .map(|(_, label)| (*label).to_owned())
                .collect(),
            timezone_values,
            timezone_labels,
            timezone_group_ids,
            timezone_group_starts,
            home_timezone_index,
            status_text_id: String::new(),
            status_is_error: false,
            signing_out: false,
            sign_out_events: None,
            // Debug-only like the other hooks: in a release build this
            // variable would make the app walk its screens and quit.
            gate_mode: crate::backend::test_env("ROWPLAY_SMOKE_GATE").is_some(),
            screenshot_dir: std::env::var("ROWPLAY_SMOKE_SCREENSHOT_DIR").unwrap_or_default(),
            color_scheme_override: std::env::var("ROWPLAY_FORCE_COLOR_SCHEME").unwrap_or_default(),
            contrast_override: std::env::var("ROWPLAY_FORCE_CONTRAST").unwrap_or_default(),
            sync_mock_mode: crate::backend::test_env("ROWPLAY_SYNC_MOCK").is_some(),
            gate_member_check: crate::backend::test_env("ROWPLAY_GATE_MEMBER_CHECK")
                .unwrap_or_default(),
            gate_quick: profile == GateProfile::Quick,
            gate_profile: profile.name().to_owned(),
            gate_walk: GateWalk {
                profile,
                phase_shots: crate::backend::test_env("ROWPLAY_PHASE_SHOTS").is_some(),
                bench: crate::backend::test_env("ROWPLAY_REPLAY_BENCH").is_some(),
            },
            gate_entry_workouts: gate::entry_workouts(
                crate::backend::test_env("ROWPLAY_GATE_ENTRY").as_deref(),
            ),
            gate_keys_url: crate::backend::test_env("ROWPLAY_GATE_KEYS_QML").unwrap_or_default(),
            gate_grab_window: grab_option("window"),
            gate_grab_on_swap: grab_option("swap"),
            capture_check: CaptureCheck::default(),
            quality_index: i32::from(prefs.replay_quality.unwrap_or(1)),
            quality_ids: QUALITY_IDS.iter().map(|&id| id.to_owned()).collect(),
            bench_mode: crate::backend::test_env("ROWPLAY_REPLAY_BENCH").is_some(),
            phase_shots: crate::backend::test_env("ROWPLAY_PHASE_SHOTS").is_some(),
            phase_closeups: crate::backend::test_env("ROWPLAY_PHASE_CLOSEUPS").is_some(),
            replay_trace: trace::enabled(),
            exit_after_frames,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl SettingsBackend {
    qproperty!("hasToken", Member = has_token, Notify = settings_changed);
    // False while the OS keychain is unusable (issue #172): the token row
    // shows `token.keychainUnavailable`.
    qproperty!(
        "keychainAvailable",
        Member = keychain_available,
        Notify = settings_changed
    );
    // The log folder for the About dialog (issue #172); "" without one.
    qproperty!("logFolderPath", Member = log_folder_path, Constant);
    qproperty!("logFolderUrl", Member = log_folder_url, Constant);
    qproperty!(
        "demoModeEnabled",
        Member = demo_mode_enabled,
        Notify = settings_changed
    );
    qproperty!(
        "reduceReplayMotion",
        Member = reduce_replay_motion,
        Notify = settings_changed
    );
    qproperty!(
        "distanceUnitIndex",
        Member = distance_unit_index,
        Notify = settings_changed
    );
    qproperty!(
        "languageIndex",
        Member = language_index,
        Notify = settings_changed
    );
    // The active locale code; `Main.qml` binds `Qt.uiLanguage` to it.
    qproperty!(
        "languageCode",
        Member = language_code,
        Notify = settings_changed
    );
    qproperty!("languageCodes", Member = language_codes, Constant);
    qproperty!("languageNames", Member = language_names, Constant);
    qproperty!("unitLabels", Member = unit_labels, Constant);
    qproperty!("timezoneValues", Member = timezone_values, Constant);
    qproperty!("timezoneLabels", Member = timezone_labels, Constant);
    // Locale message ids for the three group headers, parallel to
    // `timezoneGroupStarts`.
    qproperty!("timezoneGroupIds", Member = timezone_group_ids, Constant);
    // First option index of each group (one extra entry: the list length).
    qproperty!(
        "timezoneGroupStarts",
        Member = timezone_group_starts,
        Constant
    );
    // 0 = UTC default, n+1 = `timezoneValues[n]`.
    qproperty!(
        "homeTimezoneIndex",
        Member = home_timezone_index,
        Notify = settings_changed
    );
    // Locale message id of the last token or log-out outcome ("" = none).
    qproperty!(
        "statusTextId",
        Member = status_text_id,
        Notify = settings_changed
    );
    // Whether that outcome is a failure (alert colour) or not.
    qproperty!(
        "statusIsError",
        Member = status_is_error,
        Notify = settings_changed
    );
    // A log out is waiting for a sync or live poll to stop, or deleting.
    qproperty!(
        "signingOut",
        Member = signing_out,
        Notify = settings_changed
    );
    // True under the CI runtime-error gate (`ROWPLAY_SMOKE_GATE=1`).
    qproperty!("gateMode", Member = gate_mode, Constant);
    // Where the gate saves per-screen PNGs ("" = off).
    qproperty!("screenshotDir", Member = screenshot_dir, Constant);
    // Test/CI override for the palette: "", "dark" or "light"
    // (ROWPLAY_FORCE_COLOR_SCHEME); empty follows the system.
    qproperty!(
        "colorSchemeOverride",
        Member = color_scheme_override,
        Constant
    );
    // Test/CI override for the contrast preference: "", "high" or "normal"
    // (ROWPLAY_FORCE_CONTRAST); empty follows the OS
    // (QStyleHints::accessibility()->contrastPreference()).
    qproperty!("contrastOverride", Member = contrast_override, Constant);
    // True under ROWPLAY_SYNC_MOCK=1: syncs run against the deterministic
    // MockConcept2Client (demo details) instead of the live Logbook, with no
    // token required. Lets CI exercise the whole worker-thread sync path.
    qproperty!("syncMockMode", Member = sync_mock_mode, Constant);
    // The gate's singleton-property checklist (see Main.qml and
    // crates/rowplay-app/tests/qml_runtime_gate.rs): a missing qtbridge
    // property reads as `undefined` with no QML error, so the runtime gate
    // probes every member QML references and fails on any miss.
    qproperty!("gateMemberCheck", Member = gate_member_check, Constant);
    // Quick gate profile: shell, languages, member check, mock syncs and one
    // replay load (CONTRIBUTING.md, "Gate profiles").
    qproperty!("gateQuick", Member = gate_quick, Constant);
    qproperty!("gateProfile", Member = gate_profile, Constant);
    // The entry profile's workouts, in order (issue #67).
    qproperty!("gateEntryWorkouts", Member = gate_entry_workouts, Constant);
    // The gate's keyboard helper (tests/qml/GateKeys.qml): real key events
    // for the date fields' Tab path (issue #143).
    qproperty!("gateKeysUrl", Member = gate_keys_url, Constant);
    // The gate's grab path (ROWPLAY_GATE_GRAB=window): QQuickWindow's
    // grabWindow instead of grabToImage (issue #102).
    qproperty!("gateGrabWindow", Member = gate_grab_window, Constant);
    // ROWPLAY_GATE_GRAB=swap: each grab waits for the next presented frame.
    qproperty!("gateGrabOnSwap", Member = gate_grab_on_swap, Constant);
    // Replay quality: 0 Low, 1 Medium, 2 High, 3 Ultra.
    qproperty!(
        "qualityIndex",
        Member = quality_index,
        Notify = settings_changed
    );
    // The tiers' ids in index order; SettingsScreen.qml words them.
    qproperty!("qualityIds", Member = quality_ids, Constant);
    qproperty!("benchMode", Member = bench_mode, Constant);
    // Phase-shot mode (ROWPLAY_PHASE_SHOTS): stroke-phase captures per
    // sport for the T8 visual baseline.
    qproperty!("phaseShots", Member = phase_shots, Constant);
    // Close-up twins for the phase shots (ROWPLAY_PHASE_CLOSEUPS): each
    // phase grab also saves a torso-and-hands framing (the wrist/posture
    // judgement captures; T8).
    qproperty!("phaseCloseups", Member = phase_closeups, Constant);
    // The replay-entry trace (ROWPLAY_REPLAY_TRACE): read in every build,
    // it only adds stderr lines (backend::trace).
    qproperty!("replayTrace", Member = replay_trace, Constant);
    // Packaged-launch probe (ROWPLAY_EXIT_AFTER_FRAMES): Main.qml drives
    // this many frames, then quits with status 0. Release-safe by design;
    // see the field comment.
    qproperty!("exitAfterFrames", Member = exit_after_frames, Constant);
    qproperty!("appVersion", Member = app_version, Constant);

    /// Emitted after any preference or token flag changed.
    #[qsignal]
    fn settings_changed(&mut self);

    /// Emitted when a log out has emptied the workout cache, before
    /// `settingsChanged`: the shell resets every in-memory copy of the
    /// account's data (`Main.qml`). A handler may read `Settings` but must
    /// not call its slots: it is still mutably borrowed while they run.
    #[qsignal(qml_name = "accountDataCleared")]
    fn account_data_cleared(&mut self);

    #[qslot]
    fn set_demo_mode_enabled(&mut self, enabled: bool) {
        self.apply(|prefs| prefs.demo_mode_enabled = enabled);
        self.demo_mode_enabled = enabled;
        self.settings_changed();
    }

    #[qslot]
    fn set_reduce_replay_motion(&mut self, enabled: bool) {
        self.apply(|prefs| prefs.reduce_replay_motion = enabled);
        self.reduce_replay_motion = enabled;
        self.settings_changed();
    }

    #[qslot]
    fn set_distance_unit_index(&mut self, index: i32) {
        let options = unit_options();
        let Some((unit, _)) = options.get(index as usize) else {
            return;
        };
        let unit = *unit;
        self.apply(|prefs| prefs.preferred_distance_unit = unit);
        self.distance_unit_index = index;
        self.settings_changed();
    }

    #[qslot]
    fn set_language_index(&mut self, index: i32) {
        let languages = Language::all();
        let Some(language) = languages.get(index as usize) else {
            return;
        };
        let code = language.as_str();
        self.apply(|prefs| prefs.language = Some(code.to_owned()));
        self.language_index = index;
        code.clone_into(&mut self.language_code);
        self.settings_changed();
    }

    /// The timezone picker's type-to-filter: the picker positions a typed
    /// filter keeps (0 is the "UTC (default)" entry, whose translated label
    /// QML passes), in order.
    // A slot is a method, and qtbridge hands it its arguments owned.
    #[allow(clippy::unused_self, clippy::needless_pass_by_value)]
    #[qslot]
    fn timezone_matches(&self, query: String, default_label: String) -> Vec<i32> {
        timezone_matches(&query, &default_label)
            .into_iter()
            .map(|index| index as i32)
            .collect()
    }

    /// The gate step after `step`, or -1 when the walk quits
    /// (`gate::next_step`; CONTRIBUTING.md, "Gate profiles").
    #[qslot]
    fn gate_next_step(&self, step: i32) -> i32 {
        u32::try_from(step)
            .ok()
            .and_then(|step| gate::next_step(self.gate_walk, step))
            .and_then(|next| i32::try_from(next).ok())
            .unwrap_or(-1)
    }

    /// Checks the replay capture `name` the gate just saved
    /// (`backend::capture_check`, issue #102) and returns the line the walk
    /// logs after "gate capture": its measurements, or "REFUSED" and the
    /// likely cause, also for a capture the check cannot measure. A walk
    /// leaves a capture unchecked only where Qt Quick 3D draws nothing.
    /// `sport` is `Replay.sportIndex`, `quick3d` the scene's
    /// `quick3dFunctional` (Qt Quick renders through QRhi, issue #263), and
    /// `x`, `y`, `width` and `height` the replay view as fractions of the
    /// capture.
    #[qslot]
    // qtbridge passes QML strings to a slot as owned `String`s (bridge notes
    // #20), and the slot's arguments are QML's call.
    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
    fn gate_check_capture(
        &mut self,
        name: String,
        sport: i32,
        quick3d: bool,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> String {
        if !self.gate_mode {
            return format!("{name} not checked: the gate is off");
        }
        // Qt Quick's software path (the offscreen platform, bridge notes
        // #17) draws no Quick 3D: every replay view is the window colour, by
        // design rather than defect.
        if !quick3d {
            return format!("{name} not checked: Qt Quick 3D not functional on this platform");
        }
        let base = std::path::Path::new(&self.screenshot_dir).join(&name);
        check_saved_capture(
            &mut self.capture_check,
            &name,
            sport,
            &base,
            [x, y, width, height],
        )
    }

    /// One replay-entry trace line from QML, on the trace's own clock
    /// (`backend::trace`). QML reads `replayTrace` first, so an untraced run
    /// never crosses the bridge for it. It lives here, not on `Replay`,
    /// because the scene's log points run inside `Replay`'s own slots.
    // A slot takes an owned String and a receiver it does not read
    // (qt-bridges-notes #20).
    #[allow(clippy::unused_self, clippy::needless_pass_by_value)]
    #[qslot]
    fn trace(&self, event: String, detail: String) {
        trace::mark(&event, &detail);
    }

    #[qslot]
    fn set_home_timezone_index(&mut self, index: i32) {
        let zone = if index <= 0 {
            None
        } else {
            self.timezone_values.get(index as usize - 1).cloned()
        };
        let zone_clone = zone.clone();
        self.apply(move |prefs| prefs.home_timezone = zone_clone);
        self.home_timezone_index = index;
        self.settings_changed();
    }

    /// Stores the token in the OS keychain. The raw string exists only as
    // this slot's argument; it is dropped here and never echoed back,
    /// logged or exposed as a property.
    #[qslot]
    fn save_token(&mut self, raw: String) {
        let state = AppState::get();
        let outcome = match SecretToken::new(&raw) {
            Err(_) => "token.rejected".to_owned(),
            Ok(token) => {
                let saved = state.token_store.save(&token);
                state.note_keychain(&saved);
                match saved {
                    Ok(()) => {
                        self.has_token = state.refresh_has_token();
                        // The web shows no "saved" toast: the header switching
                        // to the Log-out control is the confirmation. Same here.
                        String::new()
                    }
                    // The keychain failed, not the token: the row's
                    // keychain notice says so (issue #172).
                    Err(TokenStoreError::Unavailable(_)) => String::new(),
                    Err(TokenStoreError::Invalid(_)) => "token.rejected".to_owned(),
                }
            }
        };
        drop(raw); // the slot argument is the only Rust-side copy; consume it
        self.status_is_error = !outcome.is_empty();
        self.status_text_id = outcome;
        self.keychain_available = state.keychain_available();
        self.settings_changed();
    }

    /// Log out, as the confirmation says (web `settings.deleteConfirm`):
    /// cancel a running sync or live poll and wait for it, delete every
    /// cached workout with its replay detail and the sync state, then remove
    /// the token. `signingOut` holds until the outcome is back on this
    /// thread; `pumpEvents` reports it.
    ///
    /// The sign-out begins here, on the Qt thread, where the workers take
    /// their leases: from this call on no sync or poll can start, and every
    /// running one is told to stop. Only the waiting and deleting run on the
    /// worker. The begun [`SignOut`] comes back with the outcome and keeps
    /// refusing leases until `pumpEvents` has it: a live poll falling due
    /// before the outcome is applied cannot write into the emptied cache.
    #[qslot]
    fn log_out(&mut self) {
        let state = AppState::get();
        if self.signing_out {
            return;
        }
        let Some(sign_out) = state.writers.begin_sign_out() else {
            return;
        };
        let (sender, receiver) = channel();
        self.sign_out_events = Some(receiver);
        self.signing_out = true;
        self.set_status("", false);
        self.settings_changed();

        let invoker = self.get_thread_handle();
        let cache = std::sync::Arc::clone(&state.cache);
        let tokens = std::sync::Arc::clone(&state.token_store);
        std::thread::Builder::new()
            .name("rowplay-sign-out".to_owned())
            .spawn(move || {
                run_sign_out(sign_out, cache.as_ref(), tokens.as_ref(), &sender);
                // `invoke_mut` aborts if this backend is mutably borrowed when
                // the closure runs, which needs a nested event loop inside a
                // `SettingsBackend` slot. None spins one: the same reasoning
                // as `sync::poke`, and the handlers of the signals
                // `pump_events` emits spin none either.
                invoker.invoke_mut(SettingsBackend::pump_events);
            })
            .expect("spawn the sign-out worker");
    }

    /// Reports a finished log out: the token flag, the outcome line and, when
    /// the cache was emptied, `accountDataCleared`. Called through the
    /// worker's poke and, as a safety net, by a QML timer while
    /// `signingOut`.
    #[qslot]
    fn pump_events(&mut self) {
        let Some(receiver) = self.sign_out_events.take() else {
            return;
        };
        let (outcome, sign_out) = match receiver.try_recv() {
            Ok((outcome, sign_out)) => (Some(outcome), Some(sign_out)),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.sign_out_events = Some(receiver);
                return;
            }
            // The worker ended without an outcome (it panicked). Whether it
            // deleted anything is unknown, so the in-memory copies are
            // reset all the same: they re-read the cache, whatever it holds.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => (None, None),
        };
        // New syncs and polls may start again. They start on this thread, so
        // none can run before the resets below (`accountDataCleared`'s
        // handlers run inside this call); ending the sign-out first lets
        // `Sync.refresh`, on `settingsChanged`, offer syncing again.
        drop(sign_out);
        let state = AppState::get();
        self.signing_out = false;
        self.has_token = state.refresh_has_token();
        // The keychain notice follows the token removal, as it follows a
        // save (issue #172): a locked keychain that kept the token says so.
        if let Some(Err(SignOutError::Token(error))) = &outcome {
            state.note_keychain::<()>(&Err(error.clone()));
        }
        self.keychain_available = state.keychain_available();
        let cache_cleared = match &outcome {
            // The web's answers: done, or demo mode's "nothing was stored".
            Some(Ok(signed_out)) => {
                let id = if signed_out.had_account_data() {
                    "settings.deleteDone"
                } else {
                    "settings.deleteDemo"
                };
                self.set_status(id, false);
                true
            }
            // One failure line for the whole action, as the web's toast had:
            // the Log out control stays (the token does), and running it
            // again finishes the job.
            Some(Err(error)) => {
                logger("settings").warn("log out stopped part-way:", &[error]);
                self.set_status("settings.deleteFailed", true);
                error.cache_cleared()
            }
            None => {
                logger("settings")
                    .warn("log out: the sign-out worker ended without an outcome", &[]);
                self.set_status("settings.deleteFailed", true);
                true
            }
        };
        if cache_cleared {
            self.account_data_cleared();
        }
        self.settings_changed();
    }

    #[qslot]
    fn set_quality_index(&mut self, index: i32) {
        let clamped = index.clamp(0, 3);
        self.apply(|prefs| prefs.replay_quality = Some(clamped as u8));
        self.quality_index = clamped;
        self.settings_changed();
    }
}

impl SettingsBackend {
    /// The active distance unit, for other backends (4b detail formatting).
    #[allow(dead_code)]
    #[must_use]
    pub fn unit(&self) -> DistanceUnit {
        unit_options()
            .get(self.distance_unit_index as usize)
            .map_or(DistanceUnit::Metric, |(unit, _)| *unit)
    }

    fn apply(&mut self, update: impl FnOnce(&mut rowplay_platform::preferences::Preferences)) {
        if let Err(message) = AppState::get().update_prefs(update) {
            logger("settings").warn("could not persist preferences:", &[&message]);
            self.set_status("settings.deleteFailed", true);
        }
    }

    fn set_status(&mut self, id: &str, is_error: bool) {
        id.clone_into(&mut self.status_text_id);
        self.status_is_error = is_error;
    }
}

/// The log folder as a native path and as an encoded `file:` URL (Qt's
/// `QUrl::fromLocalFile`, so spaces, `%` and non-ASCII names survive), or
/// two empty strings when no log file is open.
fn log_folder() -> (String, String) {
    let Some(folder) = rowplay_platform::logging::log_file_path()
        .as_deref()
        .and_then(std::path::Path::parent)
        .map(std::path::Path::to_path_buf)
    else {
        return (String::new(), String::new());
    };
    let path = folder.to_string_lossy().into_owned();
    let url = cxx_qt_lib::QUrl::from_local_file(&cxx_qt_lib::QString::from(path.as_str()));
    let url = String::from_utf8_lossy(url.to_encoded().as_slice()).into_owned();
    (path, url)
}

/// What the sign-out worker sends back: the outcome, and the begun sign-out,
/// which refuses new writers until `pumpEvents` drops it.
type SignOutEvent = (Result<SignedOut, SignOutError>, SignOut);

/// The sign-out worker's job: wait for the writers, delete, remove the token,
/// then send the outcome back with the sign-out still refusing writers. A
/// live poll that falls due before `pumpEvents` applies the outcome cannot
/// write into the emptied cache, even with the token still stored after a
/// failed removal. Were the receiver gone, dropping the sign-out here ends
/// the refusal.
fn run_sign_out(
    sign_out: SignOut,
    cache: &dyn WorkoutCache,
    tokens: &dyn TokenStore,
    sender: &Sender<SignOutEvent>,
) {
    let outcome = sign_out.run(cache, tokens);
    let _ = sender.send((outcome, sign_out));
}

// qtbridge derives the module URI from the Cargo package name; the manual
// impl keeps the QML-facing name `RowPlay` (qt-bridges-notes #1).
impl QmlElement for SettingsBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Settings";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

/// Whether `ROWPLAY_GATE_GRAB` names `option` (issue #102). It takes a
/// comma-separated list: `window`, `swap` or `window,swap`.
fn grab_option(option: &str) -> bool {
    crate::backend::test_env("ROWPLAY_GATE_GRAB")
        .is_some_and(|value| grab_options_name(&value, option))
}

fn grab_options_name(value: &str, option: &str) -> bool {
    value.split(',').any(|part| part.trim() == option)
}

/// Whether the PNG at `path` has alpha 0 in every sampled pixel (one in
/// eight in each direction); false when it cannot be read or has no alpha.
/// The PPM twin cannot tell: Qt writes a transparent pixel there as black.
/// Checks the replay capture saved as `base`'s PNG and PPM, whose replay
/// view is `view` (x, y, width and height as fractions of the capture).
/// Called only where Quick 3D draws, so a capture the check cannot measure
/// is refused too: a fully transparent PNG as such, even without its PPM.
fn check_saved_capture(
    check: &mut CaptureCheck,
    name: &str,
    sport: i32,
    base: &std::path::Path,
    view: [f64; 4],
) -> String {
    let transparent = png_fully_transparent(&base.with_extension("png"));
    let unreadable = |why| {
        let refusal = if transparent {
            Refusal::Transparent
        } else {
            Refusal::Unreadable { why }
        };
        capture_check::refuse(name, &refusal)
    };
    let Ok(bytes) = std::fs::read(base.with_extension("ppm")) else {
        return unreadable("its PPM could not be read");
    };
    let Some(image) = parse_ppm(&bytes) else {
        return unreadable("its PPM is not an 8-bit P6 image");
    };
    let [x, y, width, height] = view;
    let Some(rect) = Rect::from_fractions(image.width, image.height, x, y, width, height) else {
        return unreadable("the replay view is outside the capture");
    };
    check.assess(name, sport, &image, rect, transparent)
}

fn png_fully_transparent(path: &std::path::Path) -> bool {
    let Some(image) = std::fs::read(path)
        .ok()
        .and_then(|bytes| cxx_qt_lib::QImage::from_data(&bytes, Some("PNG")))
    else {
        return false;
    };
    image_fully_transparent(&image)
}

/// Whether every sampled pixel of `image` has alpha 0; an opaque capture
/// answers on its first pixel.
fn image_fully_transparent(image: &cxx_qt_lib::QImage) -> bool {
    image.has_alpha_channel()
        && (0..image.height()).step_by(8).all(|y| {
            (0..image.width())
                .step_by(8)
                .all(|x| image.pixel_color(x, y).alpha() == 0)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::mpsc::channel;

    use cxx_qt_lib::{QColor, QImage, QImageFormat};
    use rowplay_core::demo::demo_details;
    use rowplay_platform::account::{AccountWriters, SignOutError};
    use rowplay_platform::concept2::MockConcept2Client;
    use rowplay_platform::live::poll_recent;
    use rowplay_platform::token_store::{
        InMemoryTokenStore, SecretToken, TokenStore, TokenStoreError,
    };
    use rowplay_platform::workout_cache::{InMemoryWorkoutCache, WorkoutCache};

    use super::{
        CaptureCheck, check_saved_capture, grab_options_name, image_fully_transparent, run_sign_out,
    };

    /// A token store whose clear fails (a locked keychain, say).
    #[derive(Default)]
    struct StuckTokenStore(InMemoryTokenStore);

    impl TokenStore for StuckTokenStore {
        fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
            self.0.load()
        }
        fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError> {
            self.0.save(token)
        }
        fn clear(&self) -> Result<(), TokenStoreError> {
            Err(TokenStoreError::Unavailable("locked".to_owned()))
        }
    }

    /// The token removal fails, so the account is still signed in with an
    /// emptied cache, and a live poll falls due after the worker has
    /// finished but before `pumpEvents` has applied the outcome. The poll
    /// starts the way the backend starts one (`tick` skips while a log out
    /// runs, `start_poll_worker` needs a lease), and must not write. When the
    /// worker ended the sign-out itself, this poll imported every workout.
    #[test]
    fn a_live_poll_due_before_the_outcome_is_applied_writes_nothing() {
        let writers = AccountWriters::new();
        let details = demo_details();
        let cache = InMemoryWorkoutCache::with_details(&details[..3]);
        let tokens = StuckTokenStore::default();
        tokens
            .save(&SecretToken::new("settings-test-token").unwrap())
            .unwrap();
        let (sender, receiver) = channel();

        let sign_out = writers.begin_sign_out().expect("sign-out");
        run_sign_out(sign_out, &cache, &tokens, &sender);
        assert!(tokens.load().unwrap().is_some(), "the token removal failed");
        assert!(cache.list_workouts().unwrap().is_empty(), "cache emptied");

        let client = MockConcept2Client::new(details);
        if !writers.is_signing_out()
            && let Some(lease) = writers.lease()
        {
            let _ = poll_recent(&client, &cache, &BTreeSet::new(), &lease.cancel_flag());
        }
        assert_eq!(
            cache.list_workouts().unwrap().len(),
            0,
            "a poll wrote into the emptied cache before the outcome was applied"
        );

        // What `pumpEvents` does: apply the outcome, then end the sign-out.
        let (outcome, sign_out) = receiver.try_recv().expect("the outcome");
        assert!(matches!(outcome, Err(SignOutError::Token(_))));
        drop(sign_out);
        assert!(
            writers.lease().is_some(),
            "polls may start once it is applied"
        );
    }

    /// `ROWPLAY_GATE_GRAB` is a list of options, and only whole names count.
    #[test]
    fn the_grab_options_are_a_list_of_whole_names() {
        assert!(grab_options_name("window", "window"));
        assert!(!grab_options_name("window", "swap"));
        assert!(grab_options_name("window, swap", "swap"));
        assert!(grab_options_name("swap,window", "window"));
        assert!(!grab_options_name("windows", "window"));
        assert!(!grab_options_name("", "swap"));
    }

    fn filled(format: QImageFormat, colour: &QColor) -> QImage {
        let mut image = QImage::from_width_height_and_format(40, 30, format);
        image.fill(colour);
        image
    }

    /// The issue #102 grabs: alpha 0 everywhere is refused, an opaque or a
    /// partly transparent grab is not, and a format without alpha never is.
    #[test]
    fn a_fully_transparent_grab_is_told_from_an_opaque_one() {
        let clear = QColor::from_rgba(0, 0, 0, 0);
        assert!(image_fully_transparent(&filled(
            QImageFormat::Format_ARGB32,
            &clear
        )));
        assert!(!image_fully_transparent(&filled(
            QImageFormat::Format_ARGB32,
            &QColor::from_rgba(246, 246, 246, 255)
        )));
        let mut corner = filled(QImageFormat::Format_ARGB32, &clear);
        corner.set_pixel_color(16, 8, &QColor::from_rgba(10, 20, 30, 255));
        assert!(!image_fully_transparent(&corner));
        assert!(!image_fully_transparent(&filled(
            QImageFormat::Format_RGB32,
            &clear
        )));
    }

    /// A 1 × 1 PNG whose only pixel has alpha 0.
    const TRANSPARENT_PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\
        \x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
        \x0b\x49\x44\x41\x54\x78\x9c\x63\x60\x00\x02\x00\x00\x05\x00\x01\x7a\x5e\xab\x3f\x00\x00\
        \x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

    /// Where Quick 3D draws, a replay capture the check cannot measure is
    /// refused, never passed unchecked (issue #102); a transparent PNG is
    /// refused as such even without its PPM.
    #[test]
    fn a_capture_the_check_cannot_measure_is_refused() {
        let dir =
            std::env::temp_dir().join(format!("rowplay-capture-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create the capture folder");
        let mut check = CaptureCheck::default();
        let whole = [0.0, 0.0, 1.0, 1.0];
        let mut line = |name: &str, view: [f64; 4]| {
            check_saved_capture(&mut check, name, 0, &dir.join(name), view)
        };
        assert!(
            line("replay-row", whole)
                .starts_with("REFUSED replay-row: could not be checked: its PPM could not be read"),
            "a missing PPM"
        );
        std::fs::write(dir.join("replay-ski.ppm"), b"P3\n1 1\n255\n0 0 0\n").expect("write");
        assert!(
            line("replay-ski", whole).starts_with(
                "REFUSED replay-ski: could not be checked: its PPM is not an 8-bit P6 image"
            ),
            "a PPM that is not P6"
        );
        std::fs::write(dir.join("replay-bike.ppm"), b"P6\n1 1\n255\n\x10\x20\x30").expect("write");
        assert!(
            line("replay-bike", [1.5, 0.0, 0.5, 1.0]).starts_with(
                "REFUSED replay-bike: could not be checked: the replay view is outside the capture"
            ),
            "a view outside the capture"
        );
        std::fs::write(dir.join("replay-ghost.png"), TRANSPARENT_PNG).expect("write");
        assert!(
            line("replay-ghost", whole).starts_with("REFUSED replay-ghost: fully transparent"),
            "a transparent PNG without its PPM"
        );
        std::fs::remove_dir_all(&dir).expect("remove the capture folder");
    }
}
