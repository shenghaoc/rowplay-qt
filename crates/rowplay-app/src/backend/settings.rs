// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Settings` QML singleton: the preferences, the token flag and the
//! option lists of the pickers.
//!
//! Privacy: the Concept2 token goes directly into a `SecretToken` and the
//! OS keychain. QML sees only `hasToken`. No property stores the text of
//! the password field and no log line shows it.
//!
//! A log out deletes the cached workouts, the sync state and then the
//! token (`rowplay_platform::account`). It runs on a worker thread, because
//! it waits for a sync or a live poll to stop. The worker posts the result
//! to the Qt thread through a `QThreadHandle`.

use qtbridge::qobject;
use qtbridge::{QmlElement, QmlObject};
use rowplay_platform::account::{SignOut, SignOutError, SignedOut};
use rowplay_platform::logging::logger;
use rowplay_platform::token_store::{SecretToken, TokenStore, TokenStoreError};
use rowplay_platform::workout_cache::WorkoutCache;
use rowplay_viewmodel::settings::{Language, timezone_matches, timezone_options, unit_options};

use crate::backend::capture_check::{self, CaptureCheck, Rect, Refusal, Rgb, parse_ppm};
use crate::backend::gate::{self, GateProfile, GateWalk};
use crate::backend::srgb_probe;
use crate::backend::{AppState, trace};
use strum::VariantArray as _;

/// The ids of the replay quality tiers, in the order of the stored index
/// `replay_quality` (0 Low, 1 Medium, 2 High, 3 Ultra). `SettingsScreen.qml`
/// gives each id its `replay.quality*` label.
const QUALITY_IDS: [&str; 4] = ["low", "medium", "high", "ultra"];

pub(crate) struct SettingsBackend {
    has_token: bool,
    /// True if the OS keychain answered its last call.
    keychain_available: bool,
    /// The log folder as a native path and as a `file:` URL. Empty without a
    /// log file.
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
    /// True if `status_text_id` reports a failure, which has the alert colour.
    status_is_error: bool,
    signing_out: bool,
    gate_mode: bool,
    screenshot_dir: String,
    color_scheme_override: String,
    contrast_override: String,
    sync_mock_mode: bool,
    /// The `Singleton.member` pairs that the gate examines
    /// (`ROWPLAY_GATE_MEMBER_CHECK`).
    gate_member_check: String,
    /// `ROWPLAY_GATE_PROFILE=quick`.
    gate_quick: bool,
    gate_profile: String,
    gate_walk: GateWalk,
    /// The cases of the bench profile (`gate::bench_cases`).
    gate_bench_cases: Vec<String>,
    /// The fault in `ROWPLAY_BENCH`, `ROWPLAY_REPLAY_HIDE` or
    /// `ROWPLAY_BENCH_SHADOWS`, or empty. The gate walk stops with it.
    gate_bench_error: String,
    /// The shadow settings that the bench replaces (`gate::bench_shadows`),
    /// and the same as text for the log.
    bench_shadows: serde_json::Value,
    bench_shadows_text: String,
    /// The parts of the replay that `ROWPLAY_REPLAY_HIDE` turns off.
    replay_hidden: Vec<String>,
    /// The workouts of the entry profile (`gate::entry_workouts`).
    gate_entry_workouts: Vec<i32>,
    /// The URL of the keyboard helper of the gate (`ROWPLAY_GATE_KEYS_QML`).
    /// The helper sends `QtTest` key events and is not in the QML module of
    /// the application.
    gate_keys_url: String,
    /// `ROWPLAY_GATE_GRAB=window`: the gate saves the shell with
    /// `QQuickWindow::grabWindow`, not `grabToImage` (tracked in #102).
    gate_grab_window: bool,
    /// `ROWPLAY_GATE_GRAB=swap`: the gate starts each grab from the next
    /// `frameSwapped`, not from its timer (tracked in #102).
    gate_grab_on_swap: bool,
    /// Whether Qt Quick asks for GPU timestamps (`gate::gpu_timestamps`).
    gate_gpu_timestamps: bool,
    capture_check: CaptureCheck,
    quality_index: i32,
    quality_ids: Vec<String>,
    /// `ROWPLAY_PHASE_SHOTS`: captures of the catch, mid-drive, finish and
    /// mid-recovery for each sport, with the ghost.
    phase_shots: bool,
    /// `ROWPLAY_PHASE_CLOSEUPS`: a second capture of the torso and hands for
    /// each phase shot.
    phase_closeups: bool,
    /// `ROWPLAY_REPLAY_TRACE`: QML calls `trace` only while this is true.
    replay_trace: bool,
    /// The number of rendered frames after which the shell quits (0 = no
    /// quit). All builds read it, because a packaged binary uses it to show
    /// that it starts.
    exit_after_frames: i32,
    app_version: String,
}

impl Default for SettingsBackend {
    fn default() -> Self {
        let state = AppState::get();
        let prefs = state.prefs();

        let languages = Language::VARIANTS;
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
        // Index 0 is the "UTC (default)" entry of QML. The zones start at 1.
        let home_timezone_index = prefs
            .home_timezone
            .as_deref()
            .and_then(|stored| timezone_values.iter().position(|zone| zone == stored))
            .map_or(0, |index| index as i32 + 1);

        // This is `env::var`, not `test_env`, because the launch check of the
        // packages (tools/package/) runs the release bundle (CONTRIBUTING.md).
        // The warning gives the cause of the quit to a user who has the
        // variable set.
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
        let cases = gate::bench_cases(crate::backend::test_env("ROWPLAY_BENCH").as_deref());
        let hidden =
            gate::hidden_layers(crate::backend::test_env("ROWPLAY_REPLAY_HIDE").as_deref());
        let shadows = gate::bench_shadows();
        let gate_bench_error = [
            cases.as_ref().err(),
            hidden.as_ref().err(),
            shadows.as_ref().err(),
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
        let cases = cases.unwrap_or_default();
        let shadows = shadows.unwrap_or_default();
        SettingsBackend {
            has_token: state.has_token(),
            keychain_available: state.keychain_available(),
            log_folder_path,
            log_folder_url,
            demo_mode_enabled: prefs.demo_mode_enabled,
            reduce_replay_motion: prefs.reduce_replay_motion,
            distance_unit_index: unit_index,
            language_index,
            language_code: <&str>::from(language).to_owned(),
            language_codes: languages
                .iter()
                .map(|l| <&str>::from(l).to_owned())
                .collect(),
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
            // Debug builds only. The variable makes the application walk its
            // screens and quit.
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
                cases: cases.clone(),
            },
            gate_bench_cases: cases.into_iter().map(str::to_owned).collect(),
            gate_bench_error,
            bench_shadows: shadows.json(),
            bench_shadows_text: shadows.text(),
            replay_hidden: hidden
                .unwrap_or_default()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            gate_entry_workouts: gate::entry_workouts(
                crate::backend::test_env("ROWPLAY_GATE_ENTRY").as_deref(),
            ),
            gate_keys_url: crate::backend::test_env("ROWPLAY_GATE_KEYS_QML").unwrap_or_default(),
            gate_grab_window: grab_option("window"),
            gate_grab_on_swap: grab_option("swap"),
            gate_gpu_timestamps: gate::gpu_timestamps(
                std::env::var("QSG_RHI_PROFILE").ok().as_deref(),
            ),
            capture_check: CaptureCheck::default(),
            quality_index: i32::from(prefs.replay_quality.unwrap_or(1)),
            quality_ids: QUALITY_IDS.iter().map(|&id| id.to_owned()).collect(),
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
    // False while the OS keychain is not available. Then the token row
    // shows `token.keychainUnavailable`.
    qproperty!(
        "keychainAvailable",
        Member = keychain_available,
        Notify = settings_changed
    );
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
    // `Main.qml` binds `Qt.uiLanguage` to this locale code.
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
    // The locale message ids of the group headers.
    qproperty!("timezoneGroupIds", Member = timezone_group_ids, Constant);
    // The first option index of each group, then the length of the list.
    qproperty!(
        "timezoneGroupStarts",
        Member = timezone_group_starts,
        Constant
    );
    // 0 = the UTC default, n+1 = `timezoneValues[n]`.
    qproperty!(
        "homeTimezoneIndex",
        Member = home_timezone_index,
        Notify = settings_changed
    );
    // A locale message id, or "".
    qproperty!(
        "statusTextId",
        Member = status_text_id,
        Notify = settings_changed
    );
    qproperty!(
        "statusIsError",
        Member = status_is_error,
        Notify = settings_changed
    );
    qproperty!(
        "signingOut",
        Member = signing_out,
        Notify = settings_changed
    );
    // `ROWPLAY_SMOKE_GATE=1`.
    qproperty!("gateMode", Member = gate_mode, Constant);
    // The directory for the gate PNGs, or "".
    qproperty!("screenshotDir", Member = screenshot_dir, Constant);
    // "", "dark" or "light" (ROWPLAY_FORCE_COLOR_SCHEME). "" uses the system.
    qproperty!(
        "colorSchemeOverride",
        Member = color_scheme_override,
        Constant
    );
    // "", "high" or "normal" (ROWPLAY_FORCE_CONTRAST). "" uses the OS.
    qproperty!("contrastOverride", Member = contrast_override, Constant);
    // ROWPLAY_SYNC_MOCK=1: a sync uses the MockConcept2Client and no token.
    qproperty!("syncMockMode", Member = sync_mock_mode, Constant);
    // A qtbridge property that does not exist reads as `undefined` without a
    // QML error. Thus the gate examines each member that QML uses (GateHarness.qml,
    // tests/qml_runtime_gate.rs).
    qproperty!("gateMemberCheck", Member = gate_member_check, Constant);
    qproperty!("gateQuick", Member = gate_quick, Constant);
    qproperty!("gateProfile", Member = gate_profile, Constant);
    qproperty!("gateEntryWorkouts", Member = gate_entry_workouts, Constant);
    // tests/qml/GateKeys.qml.
    qproperty!("gateKeysUrl", Member = gate_keys_url, Constant);
    qproperty!("gateGrabWindow", Member = gate_grab_window, Constant);
    qproperty!("gateGrabOnSwap", Member = gate_grab_on_swap, Constant);
    qproperty!("gateGpuTimestamps", Member = gate_gpu_timestamps, Constant);
    qproperty!(
        "qualityIndex",
        Member = quality_index,
        Notify = settings_changed
    );
    qproperty!("qualityIds", Member = quality_ids, Constant);
    qproperty!("gateBenchCases", Member = gate_bench_cases, Constant);
    qproperty!("gateBenchError", Member = gate_bench_error, Constant);
    qproperty!("replayHidden", Member = replay_hidden, Constant);
    qproperty!("benchShadows", Member = bench_shadows, Constant);
    qproperty!("benchShadowsText", Member = bench_shadows_text, Constant);
    qproperty!("phaseShots", Member = phase_shots, Constant);
    qproperty!("phaseCloseups", Member = phase_closeups, Constant);
    qproperty!("replayTrace", Member = replay_trace, Constant);
    // Main.qml renders this number of frames, then quits with status 0.
    qproperty!("exitAfterFrames", Member = exit_after_frames, Constant);
    qproperty!("appVersion", Member = app_version, Constant);

    #[qsignal]
    fn settings_changed(&mut self);

    /// Reports that a log out emptied the workout cache, before
    /// `settingsChanged`. The shell then resets each copy of the account
    /// data in memory (`Main.qml`). A handler can read `Settings` but must
    /// not call its slots, because `Settings` is mutably borrowed.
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
        let languages = Language::VARIANTS;
        let Some(language) = languages.get(index as usize) else {
            return;
        };
        let code = <&str>::from(language);
        self.apply(|prefs| prefs.language = Some(code.to_owned()));
        self.language_index = index;
        code.clone_into(&mut self.language_code);
        self.settings_changed();
    }

    /// Returns the picker positions that the typed filter `query` keeps, in
    /// order. Position 0 is the "UTC (default)" entry, and QML gives its
    /// translated label.
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "qtbridge gives a slot owned arguments, and a slot is a method"
    )]
    #[qslot]
    fn timezone_matches(&self, query: String, default_label: String) -> Vec<i32> {
        timezone_matches(&query, &default_label)
            .into_iter()
            .map(|index| index as i32)
            .collect()
    }

    /// Returns the gate step after `step`, or -1 when the walk quits
    /// (`gate::next_step`).
    #[qslot]
    fn gate_next_step(&self, step: i32) -> i32 {
        u32::try_from(step)
            .ok()
            .and_then(|step| gate::next_step(&self.gate_walk, step))
            .and_then(|next| i32::try_from(next).ok())
            .unwrap_or(-1)
    }

    /// Returns the draw calls and vertices of the two replay views as the
    /// end of a `replay bench` line (`gate::bench_counts`). A count below
    /// zero reads as zero.
    #[qslot]
    #[expect(clippy::unused_self, reason = "a QML slot is a method")]
    fn gate_bench_counts(
        &self,
        main_draws: i64,
        mirror_draws: i64,
        main_vertices: i64,
        mirror_vertices: i64,
    ) -> String {
        let view = |draws: i64, vertices: i64| gate::ViewCounts {
            draws: u64::try_from(draws).unwrap_or(0),
            vertices: u64::try_from(vertices).unwrap_or(0),
        };
        gate::bench_counts(
            view(main_draws, main_vertices),
            view(mirror_draws, mirror_vertices),
        )
    }

    /// Writes the maps of the sRGB probe (`backend::srgb_probe`) into the
    /// screenshot directory. Returns the URL of the directory that holds the
    /// set, with a final slash, or an empty string when the gate is off.
    #[qslot]
    fn gate_srgb_probe_maps(&self) -> String {
        if !self.gate_mode || self.screenshot_dir.is_empty() {
            return String::new();
        }
        let dir = std::path::Path::new(&self.screenshot_dir).join("srgb-probe");
        // QML logs the failure of an empty URL.
        if srgb_probe::write_maps(&dir).is_err() {
            return String::new();
        }
        let path = format!("{}/", dir.to_string_lossy());
        let url = cxx_qt_lib::QUrl::from_local_file(&cxx_qt_lib::QString::from(path.as_str()));
        String::from_utf8_lossy(url.to_encoded().as_slice()).into_owned()
    }

    /// The 8-bit sRGB colour of the probe texel, as `#rrggbb`
    /// (`backend::srgb_probe`).
    #[qslot]
    #[expect(clippy::unused_self, reason = "a slot is a method")]
    fn gate_srgb_probe_texel(&self) -> String {
        let [r, g, b] = srgb_probe::texel_srgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Compares the two halves of the sRGB probe grab `name`
    /// (`backend::srgb_probe`). Returns the log line.
    #[qslot]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "qtbridge gives a slot owned `String`s, and QML sets the arguments"
    )]
    fn gate_check_srgb_probe(&self, name: String, quick3d: bool) -> String {
        if !self.gate_mode {
            return "not checked: the gate is off".to_owned();
        }
        if !quick3d {
            return "not checked: Qt Quick 3D not functional on this platform".to_owned();
        }
        let path = std::path::Path::new(&self.screenshot_dir).join(format!("{name}.ppm"));
        match std::fs::read(&path) {
            Ok(bytes) => srgb_probe::check(&bytes),
            Err(error) => format!("FAILED: read {}: {error}", path.display()),
        }
    }

    /// Examines the replay capture `name` that the gate saved
    /// (`backend::capture_check`). Returns the log line: the measurements, or
    /// "REFUSED" and the probable cause.
    ///
    /// `sport` is `Replay.sportIndex`. `quick3d` is the `quick3dFunctional` of
    /// the scene. `x`, `y`, `width` and `height` give the replay view as
    /// fractions of the capture.
    #[qslot]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "qtbridge gives a slot owned `String`s, and QML sets the arguments"
    )]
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
        // The software path of Qt Quick draws no Quick 3D
        // (docs/qt-bridges-notes.md).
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

    /// Writes one trace line from QML (`backend::trace`). The slot is not on
    /// `Replay`, because the log points of the scene run in `Replay` slots.
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "qtbridge gives a slot owned arguments, and a slot is a method"
    )]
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

    /// Stores the token in the OS keychain. The raw string is only this
    /// argument. No property or log line shows it.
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
                        // Log out is the confirmation.
                        String::new()
                    }
                    // The keychain failed, not the token. The row shows the
                    // keychain notice.
                    Err(TokenStoreError::Unavailable(_)) => String::new(),
                    Err(TokenStoreError::Invalid(_)) => "token.rejected".to_owned(),
                }
            }
        };
        drop(raw); // The only copy of the token text in Rust.
        self.status_is_error = !outcome.is_empty();
        self.status_text_id = outcome;
        self.keychain_available = state.keychain_available();
        self.settings_changed();
    }

    /// Starts the log out. `signingOut` is true until `sign_out_ended`
    /// reports the result on this thread.
    ///
    /// The log out starts on the Qt thread, where the workers get their
    /// leases. From this call, no sync or poll can start. The worker only
    /// waits and deletes. The [`SignOut`] comes back with the result and
    /// refuses leases until `sign_out_ended` has it, thus no live poll can
    /// write into the empty cache.
    #[qslot]
    fn log_out(&mut self) {
        let state = AppState::get();
        if self.signing_out {
            return;
        }
        let Some(sign_out) = state.writers.begin_sign_out() else {
            return;
        };
        self.signing_out = true;
        self.set_status("", false);
        self.settings_changed();

        let invoker = self.get_thread_handle();
        let cache = std::sync::Arc::clone(&state.cache);
        let tokens = std::sync::Arc::clone(&state.token_store);
        std::thread::Builder::new()
            .name("rowplay-sign-out".to_owned())
            .spawn(move || {
                // `invoke_mut` aborts if this backend is already borrowed.
                // Only a nested event loop in a `SettingsBackend` slot can
                // cause that, and no code runs one (docs/qt-bridges-notes.md).
                invoker.invoke_mut(run_sign_out(sign_out, cache.as_ref(), tokens.as_ref()));
            })
            .expect("spawn the sign-out worker");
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
    /// Reports the end of a log out: the token flag, the status line and, if
    /// the cache is empty, `accountDataCleared`. `outcome` is `None` if the
    /// worker panicked. The copies in memory then also read the cache again.
    fn sign_out_ended(
        &mut self,
        outcome: Option<&Result<SignedOut, SignOutError>>,
        sign_out: SignOut,
    ) {
        // Syncs and polls can start again, but none runs before the resets
        // below. The drop comes first, so that `Sync.refresh` offers a sync on
        // `settingsChanged`.
        drop(sign_out);
        let state = AppState::get();
        self.signing_out = false;
        self.has_token = state.refresh_has_token();
        // The keychain notice also shows a failed token removal.
        if let Some(Err(SignOutError::Token(error))) = outcome {
            state.note_keychain::<()>(&Err(error.clone()));
        }
        self.keychain_available = state.keychain_available();
        let cache_cleared = match outcome {
            // Done, or "nothing was stored" in demo mode.
            Some(Ok(signed_out)) => {
                let id = if signed_out.had_account_data() {
                    "settings.deleteDone"
                } else {
                    "settings.deleteDemo"
                };
                self.set_status(id, false);
                true
            }
            // The local token is removed, but the keychain can still hold
            // the token of an earlier run.
            Some(Err(error @ SignOutError::Token(_))) => {
                logger("settings").warn("log out: the keychain was not cleared:", &[error]);
                self.set_status("settings.deleteKeychainFailed", true);
                error.cache_cleared()
            }
            // Log out stays, and a second log out completes the work.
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

/// Returns the log folder as a native path and as an encoded `file:` URL
/// (`QUrl::fromLocalFile`), or two empty strings without a log file.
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

/// Runs the log out on the worker. The returned closure reports the result on
/// the Qt thread. It holds the sign-out, which refuses new writers until
/// then, also after a panic.
fn run_sign_out(
    sign_out: SignOut,
    cache: &dyn WorkoutCache,
    tokens: &dyn TokenStore,
) -> impl FnOnce(&mut SettingsBackend) + Send + use<> {
    let outcome = super::catch_panic(|| sign_out.run(cache, tokens));
    move |settings| settings.sign_out_ended(outcome.as_ref(), sign_out)
}

// qtbridge makes the module URI from the Cargo package name. The manual
// impl keeps the QML name `RowPlay` (docs/qt-bridges-notes.md).
impl QmlElement for SettingsBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Settings";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

/// Returns true if `ROWPLAY_GATE_GRAB` contains `option`. The value is a
/// list with commas: `window`, `swap` or `window,swap`.
fn grab_option(option: &str) -> bool {
    crate::backend::test_env("ROWPLAY_GATE_GRAB")
        .is_some_and(|value| grab_options_name(&value, option))
}

fn grab_options_name(value: &str, option: &str) -> bool {
    value.split(',').any(|part| part.trim() == option)
}

/// Examines the replay capture that `base` gives as a PNG and a PPM. `view`
/// gives the replay view (x, y, width, height) as fractions of the capture.
/// The function refuses a capture that it cannot measure.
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
    let Some(decoded) = parse_ppm(&bytes) else {
        return unreadable("its PPM is not an 8-bit RGB image");
    };
    let image = Rgb::of(&decoded);
    let [x, y, width, height] = view;
    let Some(rect) = Rect::from_fractions(image.width, image.height, x, y, width, height) else {
        return unreadable("the replay view is outside the capture");
    };
    check.assess(name, sport, &image, rect, transparent)
}

/// Returns true if the PNG at `path` has alpha 0 in each sampled pixel.
/// The PPM cannot show this, because Qt writes a transparent pixel there as
/// black.
fn png_fully_transparent(path: &std::path::Path) -> bool {
    let Some(image) = std::fs::read(path)
        .ok()
        .and_then(|bytes| cxx_qt_lib::QImage::from_data(&bytes, Some("PNG")))
    else {
        return false;
    };
    image_fully_transparent(&image)
}

/// Returns true if each sampled pixel of `image` has alpha 0. The sample
/// is one pixel of eight in each direction.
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

    use cxx_qt_lib::{QColor, QImage, QImageFormat};
    use rowplay_core::demo::demo_details;
    use rowplay_platform::account::AccountWriters;
    use rowplay_platform::concept2::MockConcept2Client;
    use rowplay_platform::live::poll_recent;
    use rowplay_platform::token_store::{
        InMemoryTokenStore, SecretToken, TokenStore, TokenStoreError,
    };
    use rowplay_platform::workout_cache::{InMemoryWorkoutCache, WorkoutCache};

    use super::{
        CaptureCheck, SettingsBackend, check_saved_capture, grab_options_name,
        image_fully_transparent, run_sign_out,
    };

    /// A token store whose clear fails, as with a locked keychain.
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

    /// The token removal fails, thus the account stays signed in with an
    /// empty cache. A live poll that becomes due before the Qt thread
    /// applies the result must not write.
    #[test]
    fn a_live_poll_due_before_the_outcome_is_applied_writes_nothing() {
        let writers = AccountWriters::new();
        let details = demo_details();
        let cache = InMemoryWorkoutCache::with_details(&details[..3]);
        let tokens = StuckTokenStore::default();
        tokens
            .save(&SecretToken::new("settings-test-token").unwrap())
            .unwrap();

        let sign_out = writers.begin_sign_out().expect("sign-out");
        let ended = run_sign_out(sign_out, &cache, &tokens);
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

        let mut settings = SettingsBackend {
            signing_out: true,
            ..SettingsBackend::default()
        };
        ended(&mut settings);
        assert!(!settings.signing_out);
        assert_eq!(settings.status_text_id, "settings.deleteKeychainFailed");
        assert!(
            writers.lease().is_some(),
            "polls may start once it is applied"
        );
    }

    /// A token store that panics in the worker.
    struct PanickingTokenStore;

    impl TokenStore for PanickingTokenStore {
        fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
            panic!("a panic in the worker")
        }
        fn save(&self, _token: &SecretToken) -> Result<(), TokenStoreError> {
            unreachable!()
        }
        fn clear(&self) -> Result<(), TokenStoreError> {
            unreachable!()
        }
    }

    /// The sign-out refuses writers until the Qt thread reports the panic.
    #[test]
    fn a_worker_that_panics_reports_a_failed_log_out() {
        let writers = AccountWriters::new();
        let sign_out = writers.begin_sign_out().expect("sign-out");
        let cache = InMemoryWorkoutCache::default();
        let ended = run_sign_out(sign_out, &cache, &PanickingTokenStore);
        assert!(writers.is_signing_out());

        let mut settings = SettingsBackend {
            signing_out: true,
            ..SettingsBackend::default()
        };
        ended(&mut settings);
        assert!(!settings.signing_out);
        assert_eq!(settings.status_text_id, "settings.deleteFailed");
        assert!(settings.status_is_error);
        assert!(!writers.is_signing_out());
    }

    /// `ROWPLAY_GATE_GRAB` is a list of options, and only full names match.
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

    /// A grab with alpha 0 in each pixel is refused. An opaque grab, a
    /// partly transparent grab and a format without alpha are not.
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

    /// A 1 × 1 PNG whose pixel has alpha 0.
    const TRANSPARENT_PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\
        \x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
        \x0b\x49\x44\x41\x54\x78\x9c\x63\x60\x00\x02\x00\x00\x05\x00\x01\x7a\x5e\xab\x3f\x00\x00\
        \x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

    /// A capture that the check cannot measure is refused. A transparent PNG
    /// is refused also without its PPM.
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
        std::fs::write(dir.join("replay-ski.ppm"), b"P5\n1 1\n255\n\0").expect("write");
        assert!(
            line("replay-ski", whole).starts_with(
                "REFUSED replay-ski: could not be checked: its PPM is not an 8-bit RGB image"
            ),
            "a grey map"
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
