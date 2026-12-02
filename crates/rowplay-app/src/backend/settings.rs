// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Settings` QML singleton: preferences, the keyring token flag and the
//! picker option lists.
//!
//! Privacy: the Concept2 token is written straight into a `SecretToken` and
//! the OS keychain; QML only ever sees `hasToken`. The password field's text
//! arrives as a slot argument and is dropped here — it is never stored in a
//! QML-readable property, echoed back, or logged.

use qtbridge::QmlElement;
use qtbridge::qobject;
use rowplay_core::models::DistanceUnit;
use rowplay_platform::logging::logger;
use rowplay_platform::token_store::{SecretToken, TokenStoreError};
use rowplay_viewmodel::settings::{Language, timezone_matches, timezone_options, unit_options};

use crate::backend::AppState;
use crate::backend::gate::{self, GateProfile, GateWalk};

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
    /// URL of the gate's keyboard helper (`ROWPLAY_GATE_KEYS_QML`, set by
    /// `tests/qml_runtime_gate.rs`): QtTest key events, kept out of the app's
    /// QML module (issue #143). Empty outside the gate.
    gate_keys_url: String,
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
        // needs it to exit on its own. Documented in AGENTS.md next to
        // ROWPLAY_DATA_DIR and ROWPLAY_FORCE_COLOR_SCHEME. Loud on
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
            gate_keys_url: crate::backend::test_env("ROWPLAY_GATE_KEYS_QML").unwrap_or_default(),
            quality_index: i32::from(prefs.replay_quality.unwrap_or(1)),
            quality_ids: QUALITY_IDS.iter().map(|&id| id.to_owned()).collect(),
            bench_mode: crate::backend::test_env("ROWPLAY_REPLAY_BENCH").is_some(),
            phase_shots: crate::backend::test_env("ROWPLAY_PHASE_SHOTS").is_some(),
            phase_closeups: crate::backend::test_env("ROWPLAY_PHASE_CLOSEUPS").is_some(),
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
    // Locale message id of the last save/disconnect outcome ("" = none).
    qproperty!(
        "statusTextId",
        Member = status_text_id,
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
    // replay load (AGENTS.md, "Gate profiles").
    qproperty!("gateQuick", Member = gate_quick, Constant);
    qproperty!("gateProfile", Member = gate_profile, Constant);
    // The gate's keyboard helper (tests/qml/GateKeys.qml): real key events
    // for the date fields' Tab path (issue #143).
    qproperty!("gateKeysUrl", Member = gate_keys_url, Constant);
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
    // Packaged-launch probe (ROWPLAY_EXIT_AFTER_FRAMES): Main.qml drives
    // this many frames, then quits with status 0. Release-safe by design;
    // see the field comment.
    qproperty!("exitAfterFrames", Member = exit_after_frames, Constant);
    qproperty!("appVersion", Member = app_version, Constant);

    /// Emitted after any preference or token flag changed.
    #[qsignal]
    fn settings_changed(&mut self);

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
    /// (`gate::next_step`; AGENTS.md, "Gate profiles").
    #[qslot]
    fn gate_next_step(&self, step: i32) -> i32 {
        u32::try_from(step)
            .ok()
            .and_then(|step| gate::next_step(self.gate_walk, step))
            .and_then(|next| i32::try_from(next).ok())
            .unwrap_or(-1)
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
        self.status_text_id = outcome;
        self.keychain_available = state.keychain_available();
        self.settings_changed();
    }

    /// Removes the stored token (the web header's Log out).
    #[qslot]
    fn clear_token(&mut self) {
        let state = AppState::get();
        let cleared = state.token_store.clear();
        state.note_keychain(&cleared);
        self.status_text_id = match cleared {
            Ok(()) => {
                self.has_token = state.refresh_has_token();
                String::new()
            }
            // The keychain notice explains it (issue #172); "Concept2
            // rejected that token" would not.
            Err(TokenStoreError::Unavailable(_)) => String::new(),
            Err(TokenStoreError::Invalid(_)) => "token.rejected".to_owned(),
        };
        self.keychain_available = state.keychain_available();
        self.settings_changed();
    }

    #[qslot]
    fn set_quality_index(&mut self, index: i32) {
        let clamped = index.clamp(0, 3);
        self.apply(|prefs| prefs.replay_quality = Some(clamped as u8));
        self.quality_index = clamped;
        self.settings_changed();
    }

    /// Removes every cached workout (web `settings.deleteAction`; also used
    /// by the CI gate to leave no mock-synced data behind).
    #[qslot]
    fn clear_cached_workouts(&mut self) {
        let state = AppState::get();
        self.status_text_id = match state.cache.clear() {
            Ok(()) => "settings.deleteDone".to_owned(),
            Err(_) => "settings.deleteFailed".to_owned(),
        };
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
            "settings.deleteFailed".clone_into(&mut self.status_text_id);
        }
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

// qtbridge derives the module URI from the Cargo package name; the manual
// impl keeps the QML-facing name `RowPlay` (qt-bridges-notes #1).
impl QmlElement for SettingsBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Settings";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
