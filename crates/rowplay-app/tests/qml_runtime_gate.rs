// SPDX-License-Identifier: GPL-3.0-or-later
//! QML runtime-error gate (Phase 4, spec R8).
//!
//! Launches the app in gate mode (`ROWPLAY_SMOKE_GATE=1`): demo data, no
//! token, offscreen platform. The shell walks every screen, flips through all
//! six languages and exercises the preference slots on a timer, then exits 0.
//! The test fails when stderr contains a QML `TypeError`, `ReferenceError`,
//! `Binding loop`, `Unable to assign`, `is not defined` or `was not placed in
//! the graphics scene`, or Quick 3D's `Failed to find file`, `Failed to load
//! mesh` or a `FileInstancing` that could not read its table — the classes
//! of silent breakage QML bindings and dynamically created Quick 3D objects
//! produce at runtime, which the compiler and `qmllint` (no `.qmltypes` for
//! Rust types, qt-bridges-notes #9) cannot see.
//!
//! Unlike the 3D smoke screenshot test this needs no GL: the shell is pure
//! Qt Quick 2D, so `offscreen` renders it and the gate runs in every
//! `cargo test -p rowplay-app` invocation, including CI on all three OSes.
//!
//! Hermeticity: the gate **defaults** to `offscreen` but keeps a
//! caller-provided `QT_QPA_PLATFORM` (the headless recipe uses xcb under
//! Xvfb). With an override it runs against a real window system and is
//! session-dependent — concurrent rendering apps have frozen gate walks
//! before (`docs/parity-coverage.md`, capture caveat). CI's display is
//! always clean; local runs after visual work are the risk case.
//! Recorded 2026-09-20: one per-commit-gate execution failed once and
//! passed unchanged on immediate re-run — cause **unproven**, recorded as
//! unexplained rather than dismissed as flake. Two facts narrow it: the
//! failing exec's environment had `QT_QPA_PLATFORM` unset (`.envrc` does
//! not set it), so the gate ran on the hermetic `offscreen` default and
//! the session-dependence above is *excluded* as that incident's cause;
//! and the failing step's output was not retained — the gate chain pipes
//! `cargo test` through a counting grep, which kept the failure count and
//! discarded the failing test's name and output, so a recurrence has
//! nothing to be compared against.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use rowplay_core::replay::row_equipment::HULL_STERN;
use rowplay_platform::workout_cache::{SqliteWorkoutCache, WorkoutCache};

mod common;
// The macOS application menu's titles, as build.rs compiles them (#80).
#[allow(dead_code)]
#[path = "../src/macos_app_menu.rs"]
mod macos_app_menu;

const FORBIDDEN_PATTERNS: [&str; 10] = [
    "TypeError",
    // The rower's wake found no hull Model to start from (Blender Phase 7,
    // `WaterEffects.qml` `sternOnLane`); the scene never falls back to the
    // lane offset silently.
    "replay water: no hull",
    "ReferenceError",
    "Binding loop",
    "Unable to assign",
    "is not defined",
    // A Quick 3D object created with `createObject` under a 2D parent never
    // reaches the scene graph (Phase 5a: the rebuilt sky texture data).
    "was not placed in the graphics scene",
    // Quick 3D found no file behind a Model's `source`, and the Model draws
    // nothing. A url property keeps a relative path as written and resolves
    // it in the context of the object that holds it, so a mesh path copied
    // out of a balsam component points elsewhere. Logged only where Quick 3D
    // renders, not offscreen.
    "Failed to find file",
    "Failed to load mesh",
    // A FileInstancing could not open its table, and draws nothing. Logged
    // at the scene sync that reads it, so only where Quick 3D renders.
    "QQuick3DFileInstancing::getInstanceBuffer",
];

/// What the replay scene logs once, on every platform, about Qt Quick 3D
/// (`ReplayScene.qml`, issue #263): it draws where Qt Quick renders through
/// QRhi, and nowhere else (the offscreen platform, `QT_QUICK_BACKEND=software`),
/// where no mesh gets bounds and the checks that read what it drew are
/// skipped. The scene reads `GraphicsInfo.api`, so the test takes its word
/// rather than guessing from the environment.
const QUICK3D_FUNCTIONAL: &str = "replay 3D: functional";
const QUICK3D_SKIPPED: &str =
    "replay 3D checks skipped: Qt Quick 3D not functional on this platform";

/// Whether Qt Quick 3D drew during the walk, from the scene's one line about
/// it. A walk that logged neither line, or both, fails.
fn quick3d_functional(log: &str) -> bool {
    let reports: Vec<&str> = log
        .lines()
        .filter(|line| line.contains(QUICK3D_FUNCTIONAL) || line.contains(QUICK3D_SKIPPED))
        .collect();
    assert!(
        reports.len() == 1,
        "the replay scene must say once whether Qt Quick 3D draws (\"{QUICK3D_FUNCTIONAL}\" \
         or \"{QUICK3D_SKIPPED}\"); it said so {} times:\n{}\n\napp log:\n{}",
        reports.len(),
        reports.join("\n"),
        common::gate_log_lines(log)
    );
    reports[0].contains(QUICK3D_FUNCTIONAL)
}

/// The Qt-bridge singletons whose members QML must resolve.
const SINGLETONS: [&str; 5] = ["Library", "Detail", "Settings", "Sync", "Replay"];

/// Every app log line starts with the seconds since the app's first message,
/// so the walk can be timed from its log alone.
const MESSAGE_PATTERN: &str = "%{time process} %{if-category}%{category}: %{endif}%{message}";

/// The gate steps that open each phase of the walk (`Main.qml`'s gate timer),
/// in step order. The walk is not: the water walk (110–114) runs after the
/// tier cycle (65) and before the phase shots (66), so `walk_timing` gives
/// each step's time to the phase that opened last before it, in step order.
const PHASES: [(u32, &str); 14] = [
    (1, "shell, languages, filters"),
    (24, "mock syncs"),
    (44, "sorting, dates, detail captures"),
    (52, "replay loads and captures"),
    (61, "tier cycling"),
    (66, "phase shots (row, ski)"),
    (77, "step-529 strip"),
    (79, "phase shots (bike)"),
    (84, "teardown"),
    (85, "bench (ROWPLAY_REPLAY_BENCH only)"),
    (110, "water walk"),
    (200, "menus, settings over a replay, dialogs"),
    (213, "width classes"),
    (230, "timezone filter"),
];

/// Replay entry, request to first presented frame, under llvmpipe: measured
/// at 13.4-15.6 s (docs/roadmap.md). Over this the test warns, but does
/// not fail: shared CI runners have produced walks 4x and 30x slower.
const ENTRY_BUDGET_SECONDS: f64 = 30.0;

/// The fewest vertices an athlete's level of detail must save a view that
/// draws it at the chase camera (the full athlete is 145,896 indices).
const LOD_MIN_SAVED: u64 = 10_000;

/// Deletes the captures the assertions below read (the replay's, the phase
/// shots' and the water walk's `.ppm` twins) before a walk. A reused
/// directory would otherwise hand them a previous run's files whenever this
/// run's grab was skipped, timed out or failed to save, none of which fails
/// the walk.
fn remove_stale_captures(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".ppm")
            && ["replay-", "phase-", "water-"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        {
            std::fs::remove_file(entry.path())
                .unwrap_or_else(|error| panic!("remove the stale capture {name}: {error}"));
        }
    }
}

/// The walk's profile, `ROWPLAY_GATE_PROFILE` (CONTRIBUTING.md, "Gate profiles";
/// the app's `backend::gate` holds each profile's steps).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    /// The whole walk (the default).
    Full,
    /// The shell, all six languages, the member check, the mock syncs and
    /// the first replay load.
    Quick,
    /// Start-up, the rower, the phase shots, their close-ups and the
    /// step-529 strip; needs `ROWPLAY_PHASE_SHOTS`. CI runs it beside the
    /// full walk with the phase shots off.
    Captures,
}

impl Profile {
    fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Quick => "quick",
            Self::Captures => "captures",
        }
    }
}

fn gate_profile() -> Profile {
    let profile = match std::env::var("ROWPLAY_GATE_PROFILE").as_deref() {
        Err(_) | Ok("full") => Profile::Full,
        Ok("quick") => Profile::Quick,
        Ok("captures") => Profile::Captures,
        Ok("entry") => panic!(
            "the entry profile is the replay-entry measurement (issue #67) and asserts \
             nothing: run the app with it by hand (ROWPLAY_REPLAY_TRACE=1)"
        ),
        Ok(other) => panic!(
            "unknown ROWPLAY_GATE_PROFILE {other:?}: use \"full\", \"quick\" or \"captures\""
        ),
    };
    assert!(
        profile != Profile::Captures || std::env::var_os("ROWPLAY_PHASE_SHOTS").is_some(),
        "the captures profile takes the phase shots: set ROWPLAY_PHASE_SHOTS=1"
    );
    profile
}

/// The accent rule (ADR 0018, `Theme.resolveAccent`), stated over Qt's
/// palette defaults and never over a desktop: an accent that is neither
/// Fusion's `#308cc6` nor the uninitialised palette's `#000000` is the
/// platform's and is used; otherwise the highlight is, Qt's documented
/// default for an unset accent, unless it is Fusion's too; otherwise none
/// (transparent, and `Theme` falls back to the brand blue).
fn expected_accent<'a>(accent: &'a str, highlight: &'a str) -> &'a str {
    const FUSION: &str = "#308cc6";
    // A transparent accent (`#00000000`) is unset too, as it always was.
    let transparent = |c: &str| c.len() == 9 && c.starts_with("#00"); // #AARRGGBB with alpha 00
    if accent != FUSION && accent != "#000000" && !transparent(accent) {
        accent
    } else if highlight != FUSION && !transparent(highlight) {
        highlight
    } else {
        "#00000000"
    }
}

/// Checks the gate's `gate accent` lines: the fixed cases every platform
/// runs, and this platform's own palette (whatever it is: the rule, not a
/// colour, is the invariant).
fn assert_accent_rule(log: &str) {
    const CASES: [(&str, &str, &str); 7] = [
        ("#3d7eff", "#aabbcc", "#3d7eff"),
        ("#308cc6", "#308cc6", "#00000000"),
        ("#000000", "#f67400", "#f67400"),
        ("#000000", "#308cc6", "#00000000"),
        ("#308cc6", "#f67400", "#f67400"),
        ("#00000000", "#f67400", "#f67400"),
        ("#00000000", "#308cc6", "#00000000"),
    ];
    let lines = |tag: &str| -> Vec<Vec<String>> {
        log.lines()
            .filter_map(|line| line.split_once(tag))
            .map(|(_, rest)| {
                rest.split_whitespace()
                    .map(str::to_ascii_lowercase)
                    .collect()
            })
            .collect()
    };
    let cases = lines("gate accent case:");
    assert_eq!(
        cases.len(),
        CASES.len(),
        "the gate logged {} accent cases",
        cases.len()
    );
    for (words, (accent, highlight, want)) in cases.iter().zip(CASES) {
        assert_eq!(
            words,
            &[accent, highlight, "->", want],
            "Theme.resolveAccent({accent}, {highlight})"
        );
        assert_eq!(
            expected_accent(accent, highlight),
            want,
            "the test's own rule"
        );
    }
    let system = lines("gate accent system:");
    let [words] = system.as_slice() else {
        panic!("the gate logged {} system accent lines", system.len());
    };
    let (accent, highlight, resolved) = (&words[0], &words[1], &words[3]);
    assert_eq!(
        resolved,
        expected_accent(accent, highlight),
        "this platform's palette (accent {accent}, highlight {highlight}) resolved to {resolved}"
    );
    println!("accent: palette accent {accent}, highlight {highlight}, resolved {resolved}");
}

/// WCAG 2.x relative luminance of an opaque `#rrggbb` colour. The test's own
/// arithmetic, so `Theme.contrastRatio` is not checked against itself. (WCAG
/// 2.2's 0.04045 knee and 2.1's 0.03928 agree on every 8-bit value.)
fn relative_luminance(colour: &str) -> f64 {
    let hex = colour
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6)
        .unwrap_or_else(|| panic!("not an opaque #rrggbb colour: {colour:?}"));
    let channel = |at: usize| {
        let byte = u8::from_str_radix(&hex[at..at + 2], 16)
            .unwrap_or_else(|_| panic!("not an opaque #rrggbb colour: {colour:?}"));
        let value = f64::from(byte) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)
}

fn contrast_ratio(a: &str, b: &str) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// A measured ratio as the docs state it: truncated, never rounded up
/// (CONTRIBUTING.md: WCAG does not round).
fn truncated(ratio: f64, decimals: i32) -> String {
    let scale = 10_f64.powi(decimals);
    let places = usize::try_from(decimals).unwrap_or(0);
    format!("{:.places$}", (ratio * scale).floor() / scale)
}

#[test]
fn contrast_arithmetic_matches_wcag_reference_pairs() {
    assert!((contrast_ratio("#ffffff", "#000000") - 21.0).abs() < 1e-9);
    assert!((contrast_ratio("#e0383e", "#e0383e") - 1.0).abs() < 1e-12);
    // The lightest grey that reaches 4.5:1 on white, and the next one.
    assert_eq!(truncated(contrast_ratio("#767676", "#ffffff"), 2), "4.54");
    assert_eq!(truncated(contrast_ratio("#777777", "#ffffff"), 2), "4.47");
    // #76's red rows: white and #0e1014 on #e0383e both under 4.5:1, and
    // #0e1014 over it on #e8403f.
    assert_eq!(truncated(contrast_ratio("#ffffff", "#e0383e"), 2), "4.37");
    assert_eq!(truncated(contrast_ratio("#0e1014", "#e0383e"), 2), "4.35");
    assert_eq!(truncated(contrast_ratio("#ffffff", "#e8403f"), 2), "4.01");
    assert_eq!(truncated(contrast_ratio("#0e1014", "#e8403f"), 2), "4.74");
    // Truncation never rounds up.
    assert_eq!(truncated(4.499_999, 2), "4.49");
    assert_eq!(truncated(2.999_95, 4), "2.9999");
}

/// One contrast floor and what the gate's lines measured against it.
struct Floor {
    what: &'static str,
    target: f64,
    checked: usize,
    worst: Option<(f64, String)>,
    failures: Vec<String>,
}

impl Floor {
    fn new(what: &'static str, target: f64) -> Self {
        Self {
            what,
            target,
            checked: 0,
            worst: None,
            failures: Vec::new(),
        }
    }

    /// Measures `colour` on `surface`, unrounded; `case` names the pair.
    fn check(&mut self, colour: &str, surface: &str, case: &dyn Fn() -> String) {
        let ratio = contrast_ratio(colour, surface);
        self.checked += 1;
        if ratio < self.target {
            self.failures.push(format!(
                "{}: {} {colour} on {surface} is {}:1, under {}:1",
                self.what,
                case(),
                truncated(ratio, 4),
                self.target
            ));
        }
        if self.worst.as_ref().is_none_or(|(worst, _)| ratio < *worst) {
            self.worst = Some((ratio, format!("{} {colour} on {surface}", case())));
        }
    }

    fn summary(&self) -> String {
        let (ratio, case) = self.worst.as_ref().expect("a floor with no checks");
        format!(
            "{} >= {}:1 in {} pairs, the lowest {}:1 ({case})",
            self.what,
            self.target,
            self.checked,
            truncated(*ratio, 2)
        )
    }
}

/// The contrast floors on what our own content draws on the system's colours
/// (`Main.qml`'s `logGateContrast`, #76): the PB capsule's label on its fill
/// at 4.5:1, the focus ring on every text surface and the scrubber's fill on
/// its track and on the HUD at 3:1. Every fixed palette is checked normal and
/// under high contrast, with every accent of the sweep, and then the live
/// tokens of the palette this run has. Text on the accent itself is the
/// style's, in the platform's own pairs (ADR 0015), and is not ours to check.
fn assert_contrast_floors(log: &str) {
    const PALETTES: [&str; 6] = [
        "macos-light",
        "macos-dark",
        "breeze-light",
        "fusion-light",
        "white",
        "black",
    ];
    // #76's table stays in the sweep.
    const ISSUE_ROWS: [&str; 3] = ["#0a60ff", "#e0383e", "#e8403f"];
    let lines = |tag: &str| -> Vec<Vec<String>> {
        log.lines()
            .filter_map(|line| line.split_once(tag))
            .map(|(_, rest)| {
                rest.split_whitespace()
                    .map(str::to_ascii_lowercase)
                    .collect()
            })
            .collect()
    };
    let accents = lines("gate contrast accents:");
    let [accents] = accents.as_slice() else {
        panic!("the gate logged {} accent sweeps", accents.len());
    };
    assert!(
        accents.len() >= 200,
        "the accent sweep has only {} accents",
        accents.len()
    );
    for row in ISSUE_ROWS {
        assert!(
            accents.iter().any(|accent| accent == row),
            "the sweep lost {row}"
        );
    }

    let expected: Vec<(String, String)> = PALETTES
        .iter()
        .flat_map(|name| ["normal", "high"].map(|mode| ((*name).to_owned(), mode.to_owned())))
        .collect();
    let named = |rows: &[Vec<String>]| -> Vec<(String, String)> {
        rows.iter()
            .map(|words| (words[0].clone(), words[1].clone()))
            .collect()
    };
    let pb_lines = lines("gate contrast pb:");
    let ring_lines = lines("gate contrast ring:");
    let scrubber_lines = lines("gate contrast scrubber:");
    assert_eq!(named(&pb_lines), expected, "the gate's PB capsule lines");
    assert_eq!(named(&ring_lines), expected, "the gate's focus ring lines");
    assert_eq!(
        named(&scrubber_lines),
        expected,
        "the gate's scrubber lines"
    );

    let mut pb = Floor::new("PB capsule label", 4.5);
    let mut ring = Floor::new("focus ring", 3.0);
    let mut scrubber = Floor::new("scrubber fill", 3.0);
    // `<name> <mode> <fill> <label>`
    for words in &pb_lines {
        let [name, mode, fill, label] = words.as_slice() else {
            panic!("a PB capsule line reads {words:?}");
        };
        pb.check(label, fill, &|| format!("{name} {mode}:"));
    }
    // `<name> <mode> <surface>… -> <drawn colour per accent>…`
    let sweep = |floor: &mut Floor, rows: &[Vec<String>], surfaces: usize| {
        for words in rows {
            let (name, mode) = (&words[0], &words[1]);
            assert_eq!(
                words[2 + surfaces],
                "->",
                "a {} line reads {words:?}",
                floor.what
            );
            let drawn = &words[3 + surfaces..];
            assert_eq!(
                drawn.len(),
                accents.len(),
                "{name} {mode}: {} colours for {} accents",
                drawn.len(),
                accents.len()
            );
            for (accent, colour) in accents.iter().zip(drawn) {
                for surface in &words[2..2 + surfaces] {
                    floor.check(colour, surface, &|| {
                        format!("{name} {mode}, accent {accent}:")
                    });
                }
            }
        }
    };
    sweep(&mut ring, &ring_lines, 3);
    sweep(&mut scrubber, &scrubber_lines, 2);

    // `<mode> pb <fill> <label> ring <ring> <window> <sidebar> <group>
    //  scrubber <fill> <track> <hud> accent <accent>`
    let live = lines("gate contrast live:");
    let [words] = live.as_slice() else {
        panic!("the gate logged {} live contrast lines", live.len());
    };
    let [
        mode,
        pb_tag,
        fill,
        label,
        ring_tag,
        ring_colour,
        window,
        sidebar,
        group,
        scrubber_tag,
        scrubber_fill,
        track,
        hud,
        accent_tag,
        accent,
    ] = words.as_slice()
    else {
        panic!("the live contrast line reads {words:?}");
    };
    assert_eq!(
        [pb_tag, ring_tag, scrubber_tag, accent_tag].map(String::as_str),
        ["pb", "ring", "scrubber", "accent"],
        "the live contrast line reads {words:?}"
    );
    let case = || format!("this platform's palette ({mode}, accent {accent}):");
    pb.check(label, fill, &case);
    for surface in [window, sidebar, group] {
        ring.check(ring_colour, surface, &case);
    }
    for surface in [track, hud] {
        scrubber.check(scrubber_fill, surface, &case);
    }

    let failures: Vec<&str> = [&pb, &ring, &scrubber]
        .iter()
        .flat_map(|floor| floor.failures.iter().map(String::as_str))
        .collect();
    assert!(
        failures.is_empty(),
        "{} pairs under their contrast floor:\n{}",
        failures.len(),
        failures.join("\n")
    );
    println!(
        "contrast: {} palettes x 2 modes x {} accents, and this platform's \
         palette ({mode}, accent {accent})",
        PALETTES.len(),
        accents.len()
    );
    for floor in [&pb, &ring, &scrubber] {
        println!("  {}", floor.summary());
    }
}

/// The keyboard contract (`Main.qml`'s `gateKeyContractShell` and
/// `gateKeyContractReplay`, and the walk's own Esc, Alt+Left and Ctrl+Q):
/// every chord the shell documents, sent as a real key event by
/// `tests/qml/GateKeys.qml`. Each line is `gate keys: <chord> ok`; a check
/// that fails says `FAILED` and why. Every line here must be present, so a
/// contract step the walk skipped fails the test instead of passing silently.
const KEYBOARD_CONTRACT: [&str; 19] = [
    "the gate window is the active window",
    "Ctrl+F focuses the search field",
    "Tab reaches the From date field",
    "Tab moves from From to To",
    "Shift+Tab moves from To back to From",
    "Tab out of both date fields resets the list without aborting",
    "the Refresh chord reloads the library",
    "Esc leaves the settings",
    "the Preferences chord opens the settings",
    "the Back chord goes back from the settings",
    "Space toggles play and pause",
    "Space toggles it back",
    "Right seeks forward",
    "Left seeks back",
    "[ slows the replay",
    "] speeds it up",
    "Esc closes the replay",
    "the shell contract leaves keyboard focus where it found it",
    "the replay contract leaves keyboard focus where it found it",
];

/// The access-key contract (#104, ADR 0019; `Main.qml`'s `gateAccessKeys*`): every access key of
/// the shell's menus and dialogs triggers its control when sent as a real key event, and a
/// dialog's underlines show only while Alt is held. The keys are the web keys of
/// the shell's access-key contexts (ADR 0019). The logout dialog's Log out is not pressed: it clears the stored
/// token. macOS has no access keys, and there the walk says so instead.
const ACCESS_KEY_CONTRACT: [&str; 20] = [
    "the application menu access key nav.dashboard triggers it",
    "the application menu access key workoutList.search triggers it",
    "the application menu access key pwa.reload triggers it",
    "the application menu access key settings.title triggers it",
    "the application menu access key nav.about triggers it",
    "the application menu access keys leave keyboard focus where they found it",
    "the About dialog's access keys rest hidden",
    "Alt shows the About dialog's access keys",
    "releasing Alt hides the About dialog's access keys again",
    "the About dialog access key common.dismiss triggers it",
    "the sort menu access key workoutList.sortDate triggers it",
    "the sort menu access key workoutList.sortDistance triggers it",
    "the sort menu access key workoutList.sortTime triggers it",
    "the sort menu access key workoutList.sortPace triggers it",
    "the sort menu access key workoutList.sortPower triggers it",
    "the sort menu access keys leave the sort order and focus as they found them",
    "the logout dialog's access keys rest hidden",
    "Alt shows the logout dialog's access keys",
    "releasing Alt hides the logout dialog's access keys again",
    "the logout dialog access key workoutList.compareCancel triggers it",
];

fn assert_keyboard_contract(log: &str) {
    let lines: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("gate keys: "))
        .collect();
    let failed: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.contains("FAILED"))
        .collect();
    assert!(
        failed.is_empty(),
        "the keyboard contract failed:\n{}",
        failed.join("\n")
    );
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("gate keys: unavailable")
                || line.contains("replay contract unavailable")),
        "the gate's key helper did not load, so no key was sent:\n{}",
        lines.join("\n")
    );
    let platform = std::env::var("QT_QPA_PLATFORM").unwrap_or_default();
    // Shortcuts fire only in the active window. A display with no window manager (Xvfb, CI's
    // generic path) never activates one, so there the shortcut contract says it was skipped.
    // That is excused only where the caller says the display has no window manager
    // (`ROWPLAY_GATE_NO_WINDOW_MANAGER=1`, set by CI's Xvfb steps and the Xvfb recipes) and the
    // platform is xcb. On a real X11 desktop, under Wayland and offscreen the window is active,
    // and a skip there is a failure: a window that did not activate, not something to excuse.
    let no_window_manager = std::env::var("ROWPLAY_GATE_NO_WINDOW_MANAGER").is_ok_and(|v| v == "1");
    let skipped = lines
        .iter()
        .any(|line| line.contains("gate keys: window not active, shortcut contract skipped"));
    if skipped {
        assert!(
            platform.starts_with("xcb") && no_window_manager,
            "the gate window was not active under {platform} (ROWPLAY_GATE_NO_WINDOW_MANAGER={}): \
             the shortcut contract cannot run there. Set ROWPLAY_GATE_NO_WINDOW_MANAGER=1 only on \
             a display that has no window manager:\n{}",
            if no_window_manager { "1" } else { "unset" },
            lines.join("\n")
        );
        println!(
            "keyboard contract: skipped, no active window under {platform} (no window manager)"
        );
        return;
    }
    for name in KEYBOARD_CONTRACT {
        // The application menu owns the Preferences chord on macOS: the shortcut is disabled there
        // and the walk says so (and opens the settings directly).
        if name == "the Preferences chord opens the settings"
            && cfg!(target_os = "macos")
            && lines.iter().any(|line| {
                line.ends_with("gate keys: the Preferences chord belongs to the application menu on this platform")
            })
        {
            continue;
        }
        let want = format!("gate keys: {name} ok");
        assert!(
            lines.iter().any(|line| line.ends_with(&want)),
            "no \"{want}\" in the walk's key checks:\n{}",
            lines.join("\n")
        );
    }
    // Access keys exist on Windows and Linux only; on macOS each context says it has none.
    let access_keys_off = lines
        .iter()
        .any(|line| line.contains("gate keys: access keys are off on this platform"));
    assert_eq!(
        access_keys_off,
        cfg!(target_os = "macos"),
        "access keys must be on exactly where the platform is not macOS:\n{}",
        lines.join("\n")
    );
    if !access_keys_off {
        for name in ACCESS_KEY_CONTRACT {
            let want = format!("gate keys: {name} ok");
            assert!(
                lines.iter().any(|line| line.ends_with(&want)),
                "no \"{want}\" in the walk's access-key checks:\n{}",
                lines.join("\n")
            );
        }
    }
    // The sidebar is beside the content or, at the compact and medium widths (a large window at
    // large text is medium), a modal drawer that holds the shortcuts behind it until Escape
    // closes it. Each mode has its own checks and one of the two sets must be complete.
    let drawer = lines
        .iter()
        .any(|line| line.contains("gate keys: the sidebar chord opens the sidebar drawer"));
    let layout: &[&str] = if drawer {
        &[
            "Esc closes the sidebar drawer",
            "the sidebar drawer has finished closing",
            "the sidebar chord opens the sidebar drawer",
            "Esc closes the sidebar drawer again",
        ]
    } else {
        &[
            "the sidebar chord hides the sidebar",
            "the sidebar chord shows the sidebar again",
        ]
    };
    for name in layout {
        let want = format!("gate keys: {name} ok");
        assert!(
            lines.iter().any(|line| line.ends_with(&want)),
            "no \"{want}\" ({} layout) in the walk's key checks:\n{}",
            if drawer { "drawer" } else { "beside" },
            lines.join("\n")
        );
    }
    // The walk ends with a real Ctrl+Q where the platform has the chord,
    // and the process must then exit 0 (the exit status assertion above).
    // The offscreen platform and Windows define none (StandardKey.Quit is
    // empty there) and macOS's application menu owns it: the walk says so
    // and exits directly.
    let sent = lines
        .iter()
        .any(|line| line.contains("gate keys: Ctrl+Q sent"));
    let absent = lines
        .iter()
        .any(|line| line.contains("gate keys: no Quit chord"));
    assert!(
        sent != absent,
        "the walk must end one way, sent={sent} absent={absent}"
    );
    if platform.starts_with("xcb") || platform.starts_with("wayland") {
        assert!(
            sent,
            "under {platform} the walk must end with Ctrl+Q:\n{}",
            lines.join("\n")
        );
    }
    println!(
        "keyboard contract: {} lines, all ok, ended by {}",
        lines.len(),
        if sent {
            "Ctrl+Q"
        } else {
            "a direct exit (no Quit chord)"
        }
    );
}

/// `(seconds, text)` for every log line that carries the pattern's stamp.
fn timed_lines(log: &str) -> Vec<(f64, &str)> {
    log.lines()
        .filter_map(|line| {
            let (stamp, rest) = line.trim_start().split_once(' ')?;
            Some((stamp.parse::<f64>().ok()?, rest))
        })
        .collect()
}

/// The log lines of a gate hold that gave up at its tick bound (`Main.qml`'s
/// gate timer: 60 ticks for a replay load or a scene settle, 40 for a grab).
/// A healthy walk has none, because frames keep arriving and every hold
/// releases early.
const BOUND_HITS: [&str; 3] = ["frames never settled", "load timed out", "grab timed out"];

/// The walk's timing: seconds per phase, and for every gate step whose first
/// presented frame came more than a second later, that latency (replay
/// entry is step 52; the llvmpipe IBL bake shows up as each sport switch).
/// It also names the stall signatures: holds that ran out their tick bound
/// (no frames came, as for a covered window) and the longest silence in
/// the log. A silence well past a bound's nominal 18 s means the gate timer
/// itself ran slow (timer throttling). Returns the report and the entry
/// latency, if the log carried one.
fn walk_timing(log: &str, profile: &str) -> (String, Option<f64>) {
    let lines = timed_lines(log);
    let mut steps: Vec<(f64, u32)> = Vec::new();
    let mut latencies: Vec<(u32, f64)> = Vec::new();
    let mut step_now = 0;
    let mut bound_hits: Vec<u32> = Vec::new();
    let mut silence = (0.0_f64, 0_u32);
    let mut previous: Option<f64> = None;
    for &(at, text) in &lines {
        if let Some(before) = previous {
            if at - before > silence.0 {
                silence = (at - before, step_now);
            }
        }
        previous = Some(at);
        if BOUND_HITS.iter().any(|needle| text.contains(needle)) {
            bound_hits.push(step_now);
        }
        if let Some(rest) = text.split("gate frame after step ").nth(1) {
            if let Ok(step) = rest.trim().parse::<u32>() {
                if let Some(&(started, _)) = steps.iter().rev().find(|(_, n)| *n == step) {
                    latencies.push((step, at - started));
                }
            }
        } else if let Some(rest) = text.split("gate step ").nth(1) {
            if let Ok(step) = rest.trim().parse::<u32>() {
                steps.push((at, step));
                step_now = step;
            }
        }
    }
    let Some(&(end, _)) = lines.last() else {
        return (
            "gate timing: the log carried no timestamps".to_owned(),
            None,
        );
    };
    let mut report = String::new();
    let _ = writeln!(
        report,
        "gate walk ({profile} profile): {end:.1} s of app log"
    );
    // Each step runs until the next step's mark (the last until the log's
    // end), and its time goes to the phase that opened last before it in
    // step order, whatever order the walk ran them in.
    let mut durations = vec![0.0_f64; PHASES.len()];
    for (index, &(at, step)) in steps.iter().enumerate() {
        let until = steps.get(index + 1).map_or(end, |(next, _)| *next);
        if let Some(phase) = PHASES.iter().rposition(|(first, _)| *first <= step) {
            durations[phase] += until - at;
        }
    }
    for ((_, name), seconds) in PHASES.iter().zip(&durations) {
        if *seconds > 0.0 {
            let _ = writeln!(report, "  {name:40} {seconds:7.1} s");
        }
    }
    let entry = latencies
        .iter()
        .find(|(step, _)| *step == 52)
        .map(|(_, seconds)| *seconds);
    if let Some(entry) = entry {
        let _ = writeln!(
            report,
            "  replay entry, step 52 to first frame: {entry:.1} s \
             (budget {ENTRY_BUDGET_SECONDS:.0} s)"
        );
    }
    let slow: Vec<String> = latencies
        .iter()
        .filter(|(_, seconds)| *seconds > 1.0)
        .map(|(step, seconds)| format!("{step} ({seconds:.1} s)"))
        .collect();
    if !slow.is_empty() {
        let _ = writeln!(
            report,
            "  steps whose first frame took over 1 s: {}",
            slow.join(", ")
        );
    }
    if !bound_hits.is_empty() {
        let hits: Vec<String> = bound_hits.iter().map(u32::to_string).collect();
        let _ = writeln!(
            report,
            "  holds that ran out their tick bound: {} (steps {})",
            hits.len(),
            hits.join(", ")
        );
    }
    let _ = writeln!(
        report,
        "  longest silence in the app log: {:.1} s, during step {}",
        silence.0, silence.1
    );
    (report, entry)
}

/// The timing summary reads its numbers from the log alone; a synthetic log
/// with a starved settle checks every line of it without launching the app.
#[test]
fn walk_timing_reads_phases_entry_and_stall_signatures() {
    let log = "\
     0.500 qml: gate profile: full
     0.500 qml: gate step 1
     0.520 qml: gate frame after step 1
     1.000 qml: gate step 24
    10.000 qml: gate step 44
    12.000 qml: gate step 52
    25.500 qml: gate frame after step 52
    26.000 qml: gate step 53
    26.100 qml: gate scene: settling replay-row from 184 frames
    44.100 qml: gate scene: frames never settled, grabbing anyway
    45.000 qml: gate step 84
    46.000 qml: gate step 85
    47.000 qml: gate bench: done
";
    let (report, entry) = walk_timing(log, "full");
    assert_eq!(entry, Some(13.5), "{report}");
    for expected in [
        "gate walk (full profile): 47.0 s of app log",
        "mock syncs                                   9.0 s",
        "replay loads and captures                   33.0 s",
        "replay entry, step 52 to first frame: 13.5 s (budget 30 s)",
        "steps whose first frame took over 1 s: 52 (13.5 s)",
        "holds that ran out their tick bound: 1 (steps 53)",
        "longest silence in the app log: 18.0 s, during step 53",
    ] {
        assert!(
            report.contains(expected),
            "missing {expected:?} in\n{report}"
        );
    }
    // The water walk runs between the tier cycle and the phase shots: its
    // steps' time is its own, and the phases round it keep theirs.
    let log = "\
     0.000 qml: gate step 61
     4.000 qml: gate step 65
     5.000 qml: gate step 110
     9.000 qml: gate step 112
    11.000 qml: gate step 114
    14.000 qml: gate step 66
    20.000 qml: gate step 84
    21.000 qml: gate step 200
";
    let (report, _) = walk_timing(log, "full");
    for expected in [
        "tier cycling                                 5.0 s",
        "water walk                                   9.0 s",
        "phase shots (row, ski)                       6.0 s",
        "teardown                                     1.0 s",
    ] {
        assert!(
            report.contains(expected),
            "missing {expected:?} in\n{report}"
        );
    }
    assert!(
        !report.contains("bench"),
        "the water walk is not the bench:\n{report}"
    );
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

/// `tests/qml/GateKeys.qml` as the `file:` URL the gate's `Loader` takes.
/// `CARGO_MANIFEST_DIR` is absolute already; `canonicalize` would add
/// Windows' `\\?\` prefix, which is no URL.
fn gate_keys_url() -> String {
    let path = format!("{}/tests/qml/GateKeys.qml", env!("CARGO_MANIFEST_DIR"));
    file_url(&path, cfg!(windows))
}

/// Bytes a `file:` URL path segment percent-encodes: all but RFC 3986's
/// `pchar` (unreserved, sub-delims, `:` and `@`). A checkout path's `#`,
/// `?`, `%`, spaces, backslashes and non-ASCII bytes stay path data instead
/// of starting a fragment or query or reading as an escape; a drive's `C:`
/// stays literal.
const FILE_URL_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'!')
    .remove(b'$')
    .remove(b'&')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*')
    .remove(b'+')
    .remove(b',')
    .remove(b';')
    .remove(b'=')
    .remove(b':')
    .remove(b'@');

/// An absolute native path as a `file:` URL, each segment percent-encoded.
/// With `windows`, `\` separates segments too and a drive path becomes
/// `file:///C:/…`; elsewhere a backslash is a file-name character.
fn file_url(path: &str, windows: bool) -> String {
    let path = if windows {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    };
    let mut url = String::from("file://");
    for segment in path.strip_prefix('/').unwrap_or(&path).split('/') {
        url.push('/');
        url.extend(utf8_percent_encode(segment, FILE_URL_SEGMENT));
    }
    url
}

/// RFC 3986's five URI components, as its Appendix B parser splits them:
/// `^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?`.
struct UriParts<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn uri_parts(uri: &str) -> UriParts<'_> {
    let (rest, fragment) = uri
        .split_once('#')
        .map_or((uri, None), |(r, f)| (r, Some(f)));
    let (rest, query) = rest
        .split_once('?')
        .map_or((rest, None), |(r, q)| (r, Some(q)));
    let (scheme, rest) = match rest.split_once(':') {
        Some((scheme, rest)) if !scheme.is_empty() && !scheme.contains('/') => (Some(scheme), rest),
        _ => (None, rest),
    };
    let (authority, path) = match rest.strip_prefix("//") {
        Some(rest) => {
            let end = rest.find('/').unwrap_or(rest.len());
            (Some(&rest[..end]), &rest[end..])
        }
        None => (None, rest),
    };
    UriParts {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

/// Whether `uri` is RFC 3986 text: every `%` opens a two-hex-digit escape
/// and every other byte is unreserved or reserved.
fn is_uri_text(uri: &str) -> bool {
    let bytes = uri.as_bytes();
    bytes.iter().enumerate().all(|(at, &byte)| match byte {
        b'%' => bytes
            .get(at + 1..at + 3)
            .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)),
        _ => byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=".contains(&byte),
    })
}

/// A checkout path's URL-syntax characters must stay path data: an RFC 3986
/// parser finds scheme `file`, an empty host and no query or fragment, and
/// the percent-decoded path is the native path.
#[test]
fn gate_keys_url_keeps_path_characters_out_of_url_syntax() {
    // The oracle must see URL syntax, or the checks below prove nothing: the
    // raw interpolation this helper replaced made `#` start a fragment and
    // `?` a query.
    assert_eq!(
        uri_parts("file:///tmp/issue #143/GateKeys.qml").fragment,
        Some("143/GateKeys.qml")
    );
    assert_eq!(
        uri_parts("file:///tmp/why?/GateKeys.qml").query,
        Some("/GateKeys.qml")
    );

    for (native, windows) in [
        (
            "/home/runner/work/rowplay-qt/crates/rowplay-app/tests/qml/GateKeys.qml",
            false,
        ),
        ("/Users/Jane Doe/rowplay-qt/tests/qml/GateKeys.qml", false),
        ("/tmp/issue #143/rowplay-qt/tests/qml/GateKeys.qml", false),
        ("/tmp/100% done/a%20b/GateKeys.qml", false),
        ("/tmp/why?/GateKeys.qml", false),
        ("/tmp/back\\slash/GateKeys.qml", false),
        ("/Users/José/rowplay-qt/tests/qml/GateKeys.qml", false),
        (
            r"D:\a\rowplay-qt\crates\rowplay-app/tests/qml/GateKeys.qml",
            true,
        ),
        (r"C:\Users\Jane Doe\#143\GateKeys.qml", true),
    ] {
        let url = file_url(native, windows);
        assert!(is_uri_text(&url), "{native:?} gave {url:?}, not URI text");
        let parts = uri_parts(&url);
        assert_eq!(
            (parts.scheme, parts.authority, parts.query, parts.fragment),
            (Some("file"), Some(""), None, None),
            "{native:?} gave {url:?}"
        );
        let decoded = percent_decode_str(parts.path)
            .decode_utf8()
            .expect("UTF-8 path");
        let expected = if windows {
            format!("/{}", native.replace('\\', "/"))
        } else {
            native.to_owned()
        };
        assert_eq!(decoded, expected, "{native:?} gave {url:?}");
        if windows {
            // QUrl::toLocalFile drops the slash before a literal drive.
            assert!(
                parts.path.starts_with(&format!("/{}/", &native[..2])),
                "{native:?} gave {url:?}"
            );
        }
    }

    // This checkout's own URL names the helper file.
    let url = gate_keys_url();
    let decoded = percent_decode_str(uri_parts(&url).path)
        .decode_utf8()
        .expect("UTF-8 path")
        .into_owned();
    let local = if cfg!(windows) {
        decoded.trim_start_matches('/')
    } else {
        decoded.as_str()
    };
    assert!(Path::new(local).is_file(), "{url} names no file");
}

/// Strips `//` line comments and `/* … */` blocks so commented-out examples
/// cannot produce false positives.
fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                // Keep newlines so line-based diagnostics stay sensible.
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn qml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read qml dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            qml_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "qml") {
            out.push(path);
        }
    }
}

/// Every `Singleton.member` reference in `qml/`, in stable order.
///
/// Signal-handler names (`onLibraryChanged`) and bare identifiers are not
/// member accesses and are skipped; chained accesses keep only the first hop
/// (`Library.tilesJson[0].labelId` → `Library.tilesJson`).
fn referenced_members() -> BTreeSet<String> {
    let mut files = Vec::new();
    qml_files(&repo_root().join("qml"), &mut files);
    assert!(!files.is_empty(), "no QML files found");

    let mut found = BTreeSet::new();
    for path in files {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let source = strip_comments(&source);
        let bytes = source.as_bytes();
        for singleton in SINGLETONS {
            let mut start = 0;
            while let Some(hit) = source[start..].find(&format!("{singleton}.")) {
                let at = start + hit;
                // Must be a standalone identifier, not a suffix of a longer
                // one (e.g. `MyLibrary.` or `Synchroniser.`).
                let boundary =
                    at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
                let mut end = at + singleton.len() + 1;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                let member = &source[at + singleton.len() + 1..end];
                if boundary && !member.is_empty() {
                    found.insert(format!("{singleton}.{member}"));
                }
                start = at + singleton.len() + 1;
            }
        }
    }
    found
}

/// `Font.TabularNumbers` is not a Qt 6.11 enum. It reads as `undefined`, and
/// a font object (`font: ({ …, features: Font.TabularNumbers })`) drops the
/// undefined member without a word, so the text loses its tabular figures
/// where the walk below cannot see it (docs/qt-bridges-notes.md). Tabular
/// digits are the OpenType tag: `features: { "tnum": 1 }`.
#[test]
fn qml_names_no_font_tabular_numbers_enum() {
    let mut files = Vec::new();
    qml_files(&repo_root().join("qml"), &mut files);
    assert!(!files.is_empty(), "no QML files found");
    let offenders: Vec<String> = files
        .iter()
        .filter(|path| {
            let source = std::fs::read_to_string(path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            strip_comments(&source).contains("Font.TabularNumbers")
        })
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "Font.TabularNumbers is undefined in Qt 6.11 and a font object drops it \
         silently; use `features: {{ \"tnum\": 1 }}`:\n{}",
        offenders.join("\n")
    );
}

/// The `<translation>` of message `id` in `i18n/rowplay_<lang>.ts` (the
/// generated catalogue the app bundles).
fn catalogue_translation(lang: &str, id: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../i18n")
        .join(format!("rowplay_{lang}.ts"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let message = text
        .split(&format!("id=\"{id}\""))
        .nth(1)
        .unwrap_or_else(|| panic!("{id} missing from {}", path.display()));
    let start = message.find("<translation>").expect("translation start") + "<translation>".len();
    let end = message[start..]
        .find("</translation>")
        .expect("translation end");
    message[start..start + end].to_owned()
}

/// The app's log file (issue #172): written under `ROWPLAY_DATA_DIR/logs`,
/// opened by the start line and closed by the exit line, one timestamped
/// line each.
fn assert_log_file(log: Option<&str>) {
    let log = log.expect("the walk left no logs/rowplay-qt.log under ROWPLAY_DATA_DIR");
    let started = log
        .lines()
        .find(|line| line.contains("[INFO] [app] rowplay-qt started:"));
    let started = started.unwrap_or_else(|| panic!("no start line in the log file:\n{log}"));
    // `2026-12-02T21:45:03.123Z [INFO] …`: UTC, to the millisecond.
    let stamp = started.split(' ').next().unwrap_or_default();
    assert!(
        stamp.len() == 24 && stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T',
        "the log line carries no UTC timestamp: {started}"
    );
    assert!(
        log.lines()
            .last()
            .is_some_and(|line| line.ends_with("[INFO] [app] rowplay-qt exited with status 0")),
        "the log file does not end with the exit line:\n{log}"
    );
}

/// The Settings keychain notice follows the keychain, and the About
/// dialog's log folder is the walk's own (issue #172): `log_dir`, the
/// `ROWPLAY_DATA_DIR/logs` this test set.
fn assert_log_and_keychain_lines(combined: &str, log_dir: &Path) {
    let keychain = combined
        .lines()
        .find_map(|line| {
            line.split_once("gate keychain: available ")
                .map(|(_, rest)| rest)
        })
        .unwrap_or_else(|| panic!("the walk logged no keychain line\n{combined}"));
    let shown = match keychain {
        "true notice false" => false,
        "false notice true" => true,
        other => panic!("the keychain notice disagrees with the keychain: {other}"),
    };
    eprintln!("gate: keychain notice shown: {shown}");
    let about = combined
        .lines()
        .find_map(|line| {
            line.split_once("gate about: log folder ")
                .map(|(_, rest)| rest)
        })
        .unwrap_or_else(|| panic!("the walk logged no About log-folder line\n{combined}"));
    let (visible, url) = about.split_once(' ').unwrap_or((about, ""));
    assert_eq!(
        visible, "true",
        "the About dialog shows no log folder button"
    );
    assert_file_url_names(url, log_dir);
}

/// `url` is a `file:` URL of exactly `dir`. Qt's `QUrl::fromLocalFile` built
/// it, not `file_url`, and two encoders may escape the same byte
/// differently, so this compares what names the folder, as
/// `gate_keys_url_keeps_path_characters_out_of_url_syntax` does: scheme
/// `file`, an empty host, no query or fragment, and the decoded path.
fn assert_file_url_names(url: &str, dir: &Path) {
    let native = dir.to_string_lossy();
    let expected = if cfg!(windows) {
        format!("/{}", native.replace('\\', "/"))
    } else {
        native.into_owned()
    };
    let parts = uri_parts(url);
    let decoded = percent_decode_str(parts.path).decode_utf8_lossy();
    assert!(
        is_uri_text(url)
            && (parts.scheme, parts.authority, parts.query, parts.fragment)
                == (Some("file"), Some(""), None, None)
            && decoded == expected,
        "the About dialog's log folder is not ROWPLAY_DATA_DIR/logs ({expected}): {url}"
    );
}

/// The About URL check takes the folder's own URL however its bytes are
/// escaped, and no other folder's: not another `logs`, not the raw path, not
/// the right path behind a host or with a query or fragment.
#[test]
fn file_url_check_names_one_folder() {
    let dir = Path::new(if cfg!(windows) {
        r"C:\Temp\rowplay gate #1\logs"
    } else {
        "/tmp/rowplay gate #1/logs"
    });
    let url = file_url(&dir.to_string_lossy(), cfg!(windows));
    assert_file_url_names(&url, dir);
    // The same folder with one more byte escaped (`e` as `%65`).
    assert_file_url_names(&url.replace("gate", "gat%65"), dir);
    let raw = format!("file://{}", dir.to_string_lossy());
    let hosted = url.replacen("file:///", "file://host/", 1);
    let queried = format!("{url}?x");
    let fragment = format!("{url}#x");
    for other in [
        "file:///unrelated/logs",
        raw.as_str(),
        hosted.as_str(),
        queried.as_str(),
        fragment.as_str(),
    ] {
        let result = std::panic::catch_unwind(|| assert_file_url_names(other, dir));
        assert!(result.is_err(), "{other:?} passed as {dir:?}");
    }
}

/// One `replay venue <tag> draws <tier>:` line (#121): the scene's draw
/// inventory, read back from the live venue after its walk.
#[derive(Debug, PartialEq)]
struct VenueDraws {
    tier: String,
    /// Instance groups and instances drawn: every group's Model visible
    /// below the variant root, instancing its table, which holds the
    /// group's instances.
    drawn: [usize; 2],
    /// Groups and instances hidden because the authored rowing assets
    /// (Blender Phases 3–4) draw them instead.
    replaced: [usize; 2],
    broken: usize,
}

fn parse_venue_draws(line: &str, tag: &str) -> Option<VenueDraws> {
    let rest = line.split(&format!("replay venue {tag} draws ")).nth(1)?;
    let (tier, counts) = rest.split_once(": ")?;
    let counts: Vec<usize> = counts
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    Some(VenueDraws {
        tier: tier.to_owned(),
        drawn: [*counts.first()?, *counts.get(1)?],
        replaced: [*counts.get(2)?, *counts.get(3)?],
        broken: *counts.get(4).filter(|_| counts.len() == 5)?,
    })
}

#[test]
fn parse_venue_draws_reads_the_scene_line() {
    let line = "  19.711 qml: replay venue ski draws medium: 14 instanced groups, 146 \
                instances drawn; 0 groups, 0 instances replaced; 0 broken";
    assert_eq!(
        parse_venue_draws(line, "ski"),
        Some(VenueDraws {
            tier: "medium".to_owned(),
            drawn: [14, 146],
            replaced: [0, 0],
            broken: 0,
        })
    );
    assert_eq!(parse_venue_draws(line, "row"), None);
    assert_eq!(
        parse_venue_draws(&line.replace("; 0 broken", ""), "ski"),
        None,
        "a short count list must not parse"
    );
}

/// The draw check fails a walk that never reached a tier its profile visits,
/// before it reads any contract: one Medium load must not stand for four.
#[test]
fn venue_draws_require_every_tier_the_profile_visits() {
    let log = "replay venue ski draws medium: 14 instanced groups, 146 instances drawn; \
               0 groups, 0 instances replaced; 0 broken";
    let result = std::panic::catch_unwind(|| {
        assert_venue_draws(
            log,
            Path::new("/nonexistent"),
            "skierg",
            "ski",
            1,
            &["low", "medium", "high", "ultra"],
        );
    });
    let error = result.expect_err("a Medium-only walk passed the full profile's tiers");
    let message = error
        .downcast_ref::<String>()
        .map_or_default(String::as_str);
    assert!(
        message.contains(r#"never drew the skierg venue at ["low", "high", "ultra"]"#),
        "the check failed for another reason: {message}"
    );
}

/// The venue draw inventory (#121): the scene once logged the plan's counts
/// while no instance group was ever instanced, so counts alone proved
/// nothing. Each venue load logs what its walk left drawable, and the
/// vendored contract of the tier it was served at is the oracle:
/// - every venue load (`loads`) has its draws line and nothing is broken;
/// - every tier the profile visits (`tiers`) was drawn: a load count alone
///   passes a full walk whose tier cycle stopped at Medium;
/// - drawn and replaced partition the contract's groups and instances;
/// - the rower draws none of them: Blender Phases 3–4 replace every web
///   rower venue node with the authored environment and dressing;
/// - SkiErg and BikeErg replace none.
///
/// A group counts as drawn when the walk gave its Model the group's table
/// and the Model is visible. Whether Qt could read the table is Qt's own
/// warning, which `FORBIDDEN_PATTERNS` holds.
fn assert_venue_draws(
    combined: &str,
    venue_dir: &Path,
    sport: &str,
    tag: &str,
    loads: usize,
    tiers: &[&str],
) {
    let needle = format!("replay venue {tag} draws ");
    let lines: Vec<&str> = combined
        .lines()
        .filter(|line| line.contains(&needle))
        .collect();
    assert_eq!(
        lines.len(),
        loads,
        "every {sport} venue load must log its draw inventory\n\napp log:\n{}",
        common::gate_log_lines(combined)
    );
    let all = lines
        .iter()
        .map(|line| {
            parse_venue_draws(line, tag)
                .unwrap_or_else(|| panic!("unreadable {sport} venue draws line: {line}"))
        })
        .collect::<Vec<_>>();
    let missing: Vec<&str> = tiers
        .iter()
        .copied()
        .filter(|tier| !all.iter().any(|draws| draws.tier == *tier))
        .collect();
    assert!(
        missing.is_empty(),
        "the walk never drew the {sport} venue at {missing:?}, which its profile visits\n\n\
         app log:\n{}",
        common::gate_log_lines(combined)
    );
    for (line, draws) in lines.into_iter().zip(all) {
        let text = std::fs::read_to_string(
            venue_dir.join(format!("rowplay-venue-{sport}-{}.json", draws.tier)),
        )
        .unwrap_or_else(|error| panic!("read {sport} {} contract: {error}", draws.tier));
        let contract: serde_json::Value = serde_json::from_str(&text).expect("contract JSON");
        let groups = contract["instancing"].as_object().expect("instancing");
        let instances: usize = groups
            .values()
            .map(|records| records.as_array().expect("instance records").len())
            .sum();
        let context = format!("{sport} {}: {line}", draws.tier);
        assert_eq!(draws.broken, 0, "instance groups not drawn, {context}");
        assert_eq!(
            [
                draws.drawn[0] + draws.replaced[0],
                draws.drawn[1] + draws.replaced[1]
            ],
            [groups.len(), instances],
            "drawn and replaced must cover the contract's instancing, {context}"
        );
        if sport == "rower" {
            assert_eq!(
                draws.drawn,
                [0, 0],
                "the authored rowing assets replace every rower venue group, {context}"
            );
        } else {
            assert_eq!(
                draws.replaced,
                [0, 0],
                "nothing replaces this venue, {context}"
            );
        }
    }
}

/// The macOS application menu's titles in every language (#80). The walk
/// asks Qt's `MAC_APPLICATION_MENU` context for them exactly as the Cocoa
/// plugin does, after each live language switch, so this checks the whole
/// catalogue chain on every platform: the app's own "Preferences..." title
/// wins over Qt's, Qt's `qtbase_<lang>.qm` loaded as the catalogue's
/// dependency (About and Quit translated), and the switch back to English
/// dropped the Japanese titles. The wording itself is
/// `macos_app_menu::APP_MENU`'s, verified against macOS's own apps.
///
/// The walk logs each title percent-encoded: Qt on Windows writes its log in
/// the ANSI code page, so the German title once arrived as
/// "Einstellungen \u{FFFD}" (a code-page byte that is not UTF-8).
fn assert_app_menu_titles(combined: &str) {
    for entry in &macos_app_menu::APP_MENU {
        let prefix = format!("gate app menu {}: ", entry.language);
        let lines: Vec<&str> = combined
            .lines()
            .filter_map(|line| line.split_once(&prefix).map(|(_, rest)| rest))
            .collect();
        // English twice: at start-up and after the switch back from Japanese.
        let expected_lines = if entry.language == "en" { 2 } else { 1 };
        assert_eq!(
            lines.len(),
            expected_lines,
            "the walk logged {} application-menu probe(s) for {}, not {expected_lines}\n{combined}",
            lines.len(),
            entry.language
        );
        for line in lines {
            let titles: Vec<String> = line
                .split(" | ")
                .map(|title| {
                    percent_decode_str(title)
                        .decode_utf8()
                        .unwrap_or_else(|error| panic!("probe {line:?}: {error}"))
                        .into_owned()
                })
                .collect();
            assert_eq!(titles.len(), 3, "malformed probe {line:?}");
            let (about, settings, quit) =
                (titles[0].as_str(), titles[1].as_str(), titles[2].as_str());
            assert_eq!(
                settings, entry.settings,
                "{}: the Preferences item would read {settings:?}, not the app's {:?}",
                entry.language, entry.settings
            );
            if entry.language == "en" {
                assert_eq!((about, quit), ("About %1", "Quit %1"), "en: {line:?}");
            } else {
                // Qt's own translation: proves qtbase_<lang>.qm loaded.
                for (title, source) in [(about, "About %1"), (quit, "Quit %1")] {
                    assert!(
                        title != source && title.contains("%1"),
                        "{}: {source:?} came back as {title:?}: qtbase_{}.qm did not load",
                        entry.language,
                        entry.qtbase
                    );
                }
            }
        }
    }
}

/// Qt's key names follow a live language switch in our tooltips too (#80).
/// Qt translates `nativeText` from its own catalogue, but a `Shortcut` does
/// not notify a language change, so a tooltip bound to it kept the start-up
/// language's name. After each switch the walk logs the Back button's
/// shortcut text beside Escape's current `nativeText` (percent-encoded, as
/// the application-menu probe is): they must agree, and where Qt names keys
/// in words the French one is Qt's own translation, not English.
fn assert_shortcut_texts_follow_the_language(combined: &str) {
    let mut seen = std::collections::BTreeMap::new();
    for line in combined.lines() {
        let Some((_, rest)) = line.split_once("gate shortcut text ") else {
            continue;
        };
        let (language, texts) = rest
            .split_once(": ")
            .unwrap_or_else(|| panic!("malformed shortcut probe {line:?}"));
        let decoded: Vec<String> = texts
            .split(" | ")
            .map(|text| {
                percent_decode_str(text)
                    .decode_utf8()
                    .unwrap_or_else(|error| panic!("shortcut probe {line:?}: {error}"))
                    .into_owned()
            })
            .collect();
        assert_eq!(decoded.len(), 2, "malformed shortcut probe {line:?}");
        assert_eq!(
            decoded[0], decoded[1],
            "{language}: the Back button's tooltip names Escape {:?}, the shortcut says {:?}",
            decoded[0], decoded[1]
        );
        seen.insert(language.to_owned(), decoded[1].clone());
    }
    let languages: Vec<&str> = seen.keys().map(String::as_str).collect();
    assert_eq!(
        languages,
        ["de", "en", "es", "fr", "ja", "zh"],
        "the walk logged no shortcut probe for some language"
    );
    // macOS writes the key as a glyph ("⎋") in every language; elsewhere
    // Qt's French catalogue names it "Échap".
    if seen["en"] == "Esc" {
        assert_ne!(
            seen["fr"], seen["en"],
            "Escape's name did not follow the switch to French: qtbase_fr.qm did not load"
        );
    }
}

/// The shell walk's assertions: languages, members, accent, keys, syncs,
/// settings over a replay, the date range, timezones and width classes.
/// Every profile but `captures` runs these steps.
fn assert_shell_walk(combined: &str, quick: bool, log_dir: &Path) {
    assert_log_and_keychain_lines(combined, log_dir);
    // The gate logs its language probes; their presence proves the walk ran
    // and that translations loaded and retranslated live instead of falling
    // back to message ids.
    assert!(
        combined.contains("gate i18n en: Dashboard"),
        "translations did not load (qsTrId fell back to ids)\noutput:\n{combined}"
    );
    assert!(
        combined.contains("gate i18n zh:") && !combined.contains("gate i18n zh: nav.dashboard"),
        "live language switch to zh did not retranslate\noutput:\n{combined}"
    );
    // The replay quality control is worded by the web's keys, not English
    // literals (#78): in German its four options are the catalogue's
    // translations of `replay.qualityLow` … `replay.qualityUltra`, in order.
    let options_de = ["Low", "Medium", "High", "Ultra"]
        .map(|tier| catalogue_translation("de", &format!("replay.quality{tier}")))
        .join("|");
    assert_ne!(
        options_de, "Low|Medium|High|Ultra",
        "the de catalogue must translate the quality keys"
    );
    assert!(
        combined.lines().any(|line| line
            .trim_end()
            .ends_with(&format!("gate i18n quality de: {options_de}"))),
        "the replay quality control is not translated in German (expected {options_de:?})\n\
         output:\n{combined}"
    );
    // Each language switch replaces the control's translated model; the
    // picker must still show the stored tier (High, set before the switches)
    // rather than fall back to the first option (#78 review).
    assert!(
        combined.lines().any(|line| line
            .trim_end()
            .ends_with("gate i18n quality selection: 2 stored 2")),
        "the replay quality picker lost the stored tier when the language changed\n\
         output:\n{combined}"
    );
    assert_app_menu_titles(combined);
    assert_shortcut_texts_follow_the_language(combined);
    assert!(
        combined.contains("gate speed focus: true"),
        "the checked playback speed did not take keyboard focus\noutput:\n{combined}"
    );
    if !quick {
        for locale in ["en", "zh", "de", "es", "fr", "ja"] {
            let expected = format!("gate compact gap: {locale} fits true");
            assert!(
                combined.contains(&expected),
                "localized gap or metric chips overflow the compact HUD ({locale})\n{combined}"
            );
        }
    }
    // Singleton properties: every member QML references must resolve on the
    // qtbridge object. A missing registration reads as `undefined` and
    // produces no QML warning at all, so this is the only thing that catches
    // it.
    let members = referenced_members();
    assert!(
        members.len() > 50,
        "member scan found only {} references — the scanner is stale",
        members.len()
    );
    assert!(
        !combined.contains("gate members unresolved:"),
        "QML references singleton members that do not resolve (a missing \
         qproperty! registration reads as `undefined` with no QML error):\n{}",
        combined
            .lines()
            .filter(|line| line.contains("gate members"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        combined.contains("gate members:") && combined.contains("resolved"),
        "the member check did not run\noutput:\n{combined}"
    );

    assert_accent_rule(combined);
    assert_contrast_floors(combined);
    assert_keyboard_contract(combined);
    // A gate tick that fires while a step runs must be dropped (Main.qml, gateTimer): the key contracts
    // process events, and a slow machine once ran the next step in the middle of one.
    assert!(
        combined.contains("gate tick re-entrancy: ok")
            && !combined.contains("gate tick re-entrancy: FAILED"),
        "the gate timer let a tick run inside another\noutput:\n{combined}"
    );

    // The mock sync must complete and land in the cache, not the demo data.
    assert!(
        combined.contains("gate sync: sync.done"),
        "end-to-end mock sync did not complete\noutput:\n{combined}"
    );
    assert!(
        combined.contains("library 17 cache"),
        "mock sync did not populate the cache with the 17 demo workouts\noutput:\n{combined}"
    );
    // Incremental behaviour, end to end through the worker thread: the first
    // sync saves everything, the second skips everything (fetching no
    // details) and reports the web's "caught up" result, and a full re-sync
    // ignores the cache again.
    assert!(
        combined.contains("gate resync: sync.incrementalDone added 0 skipped 17"),
        "an incremental re-sync over an unchanged library must skip every \
         detail\noutput:\n{combined}"
    );
    assert!(
        combined.contains("gate full: sync.done added 17 skipped 0"),
        "a full re-sync must re-download every detail\noutput:\n{combined}"
    );
    // Issue #188: the first sync runs without a token, as when the keychain
    // lost it, and the cached workouts it leaves can still be deleted.
    assert!(
        combined.contains("gate cached without token: token false delete offered true"),
        "cached workouts without a token must still be offered for deletion\noutput:\n{combined}"
    );
    // Issue #77: logging out in the middle of a fourth sync cancels it,
    // empties the cache and removes the token, and the shell is signed out
    // without a restart: the demo library (demo mode is on), no token, no
    // sync status. `run_gate` then finds the database file empty.
    assert!(
        combined.contains("gate token: true"),
        "the walk must hold a token for the log out to remove\noutput:\n{combined}"
    );
    assert!(
        combined.contains("gate logout begins: sync running canSync false signingOut true"),
        "the log out must begin while the fourth sync runs, and refuse new syncs \
         until it is done\noutput:\n{combined}"
    );
    assert!(
        combined.contains(
            "gate logout: settings.deleteDone token false library 17 demo sync idle \
             status \"\" total 0"
        ),
        "logging out must cancel the sync, delete the cache and the token, and \
         reset the shell to the signed-out state\noutput:\n{combined}"
    );

    // Settings opened over a replay close it on the way in: Back then lands
    // on the workout with no replay left presented, and Replay opens again
    // instead of being refused as already presented (block reason 4).
    assert!(
        combined.contains("gate settings over the replay: screen 1 closed"),
        "settings opened over a replay must close it, and Back return to the \
         workout\n\napp log:\n{}",
        common::gate_log_lines(combined)
    );
    assert!(
        combined.contains("gate replay reopened: screen 3 block 0"),
        "Replay must open again after settings closed it\n\napp log:\n{}",
        common::gate_log_lines(combined)
    );

    // Issue #64: a workout without per-stroke data says why Replay is
    // disabled, as text beside the button (which a screen reader reaches
    // without the disabled button's focus) and as the button's accessible
    // description; a workout with strokes shows no reason.
    assert!(
        combined.contains(
            "gate replay hint 9001: shown true, enabled false, described true, \
             text Replay needs per-stroke data"
        ),
        "demo 9001 (no strokes) must show why Replay is disabled\n\napp log:\n{}",
        common::gate_log_lines(combined)
    );
    assert!(
        combined.contains("gate replay hint 1005: shown false, enabled true, described false"),
        "demo 1005 (strokes) must show no Replay reason\n\napp log:\n{}",
        common::gate_log_lines(combined)
    );

    // Issue #143: the range typed into the date fields and committed with
    // Tab. Each Tab emits editingFinished, whose setDateRange resets the
    // list model while the view re-enters roleNames(); a release build
    // aborted there. The list must then show exactly the filtered rows.
    let tab_line = combined
        .lines()
        .find_map(|line| {
            line.split_once("gate date range via Tab: ")
                .map(|(_, rest)| rest)
        })
        .unwrap_or_else(|| {
            panic!(
                "the date range Tab step did not run\n\napp log:\n{}",
                common::gate_log_lines(combined)
            )
        });
    let fields: Vec<&str> = tab_line.split_whitespace().collect();
    let count = |label: &str| -> i64 {
        fields
            .iter()
            .position(|field| *field == label)
            .and_then(|at| fields.get(at + 1))
            .and_then(|value| value.parse().ok())
            .unwrap_or_else(|| panic!("no {label} count in \"{tab_line}\""))
    };
    assert!(
        tab_line.starts_with("focus moved | range 2026-05-20 2026-05-31 |"),
        "Tab did not move the focus to the To field, or the typed range did \
         not reach Library: \"{tab_line}\""
    );
    let (rows, total, view) = (count("rows"), count("of"), count("view"));
    assert!(
        rows > 0 && rows < total && view == rows,
        "the typed range must filter some rows, and the list must show them \
         after the reset: \"{tab_line}\""
    );

    // A date the range refuses marks its own field, and the timezone
    // picker's filter keeps New York alone for "york".
    for expected in [
        "gate date range: from refused to accepted",
        "gate timezone filter: york keeps 1 of 48",
    ] {
        assert!(
            combined.contains(expected),
            "missing \"{expected}\"\n\napp log:\n{}",
            common::gate_log_lines(combined)
        );
    }

    // The width classes: in a medium window the sidebar is a drawer, which
    // a chosen workout closes on its way to the workout; a compact window
    // reaches the replay; back at full width the sidebar is beside the
    // content again.
    for expected in [
        "gate width classes: medium 1 drawer closed screen 1",
        "gate width classes: compact 0 drawer closed screen 3",
        "gate width classes: full expanded or wider sidebar beside the content",
    ] {
        assert!(
            combined.contains(expected),
            "missing \"{expected}\"\n\napp log:\n{}",
            common::gate_log_lines(combined)
        );
    }
}

/// The workout count and the sync checkpoint in the walk's cache file, or
/// why they could not be read.
fn read_walk_cache(path: &Path) -> Result<(usize, bool), String> {
    let cache = SqliteWorkoutCache::open(path).map_err(|error| format!("open: {error}"))?;
    cache
        .migrate()
        .map_err(|error| format!("migrate: {error}"))?;
    let workouts = cache
        .list_workouts()
        .map_err(|error| format!("list the workouts: {error}"))?
        .len();
    let fully_synced = cache
        .is_fully_synced()
        .map_err(|error| format!("read the sync checkpoint: {error}"))?;
    Ok((workouts, fully_synced))
}

#[test]
fn shell_walk_produces_no_qml_runtime_errors() {
    // The walk saves per-screen captures here; on a fresh CI checkout the
    // (git-ignored) directory does not exist and every grabToImage save
    // silently fails (saveToFile returns false, the walk logs FAILED and
    // continues). The smoke test creates its own artifact directory; this
    // one must too, or the capture assertions below are unrunnable.
    if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR") {
        std::fs::create_dir_all(&dir).expect("create screenshot directory");
        remove_stale_captures(Path::new(&dir));
    }
    let profile = gate_profile();
    let quick = profile == Profile::Quick;
    // The captures profile runs no shell screen: only the scan, the replay
    // inventories and the phase shots apply to it.
    let shell = profile != Profile::Captures;
    let mut command = Command::new(env!("CARGO_BIN_EXE_rowplay-app"));
    command
        .env("ROWPLAY_SMOKE_GATE", "1")
        .env("QT_MESSAGE_PATTERN", MESSAGE_PATTERN)
        // On Windows Qt routes logging to OutputDebugString when stderr is a
        // pipe, which would blind both the error scan and the walk's own
        // console.log probes; force stderr everywhere (no-op on Unix).
        .env("QT_FORCE_STDERR_LOGGING", "1")
        // The walk ends with an end-to-end sync against the deterministic
        // mock client: worker thread, mpsc events, cross-thread invoker,
        // cache writes and the completion path, then a log out — no
        // network, and the token the walk saves stays in memory.
        .env("ROWPLAY_SYNC_MOCK", "1")
        // Keep a caller-provided platform (e.g. xcb under Xvfb); default to
        // offscreen, which is enough for the 2D shell.
        .env(
            "QT_QPA_PLATFORM",
            std::env::var_os("QT_QPA_PLATFORM").unwrap_or_else(|| "offscreen".into()),
        )
        .env("LANG", "C.UTF-8")
        // The date fields are driven by real key events (issue #143) from a
        // QtTest helper that stays out of the app's QML module.
        .env("ROWPLAY_GATE_KEYS_QML", gate_keys_url())
        // The member checklist is scanned from qml/ right here, so a property
        // reference added to any screen is probed on the next gate run without
        // anybody maintaining a hand-written list.
        .env(
            "ROWPLAY_GATE_MEMBER_CHECK",
            referenced_members()
                .into_iter()
                .collect::<Vec<_>>()
                .join(","),
        );
    // Hermetic state: the walk syncs and logs out, so it must never
    // touch the developer's real logbook data directory.
    let temp = std::env::temp_dir().join(format!("rowplay-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    command.env("ROWPLAY_DATA_DIR", &temp);
    let output = command.output().expect("launch rowplay-app in gate mode");
    // The log file (issue #172) lands under the override, like the cache.
    let log_file = std::fs::read_to_string(temp.join("logs").join("rowplay-qt.log"));
    // What the log out left on disk (issue #77), read before the directory
    // goes and asserted only once the log is saved below, so a cache that
    // cannot be read still leaves the app's own output behind.
    let cache_after_walk =
        shell.then(|| read_walk_cache(&temp.join("data").join("workouts.sqlite")));
    let _ = std::fs::remove_dir_all(&temp);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Scan both streams: console.log may land on either depending on the
    // platform and Qt version.
    let combined = format!("{stdout}\n{stderr}");
    // Keep the whole log and the walk's timing before any assertion can
    // fail: a slow or failing walk is only diagnosable from them (CI
    // uploads the log from passing walks too).
    if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_ARTIFACT_DIR") {
        std::fs::create_dir_all(&dir).expect("create artifact directory");
        std::fs::write(Path::new(&dir).join("gate-log.txt"), &combined).expect("save the gate log");
    }
    let (timing, entry) = walk_timing(&combined, profile.name());
    eprintln!("{timing}");
    if let Some(entry) = entry {
        if entry > ENTRY_BUDGET_SECONDS {
            eprintln!(
                "::warning title=Replay entry over budget::the first replay entry took \
                 {entry:.1} s, over the {ENTRY_BUDGET_SECONDS:.0} s llvmpipe budget \
                 (docs/roadmap.md); informational, not a failure"
            );
        }
    }
    for pattern in FORBIDDEN_PATTERNS {
        for line in combined.lines() {
            assert!(
                !line.contains(pattern),
                "QML runtime error ({pattern}) during the gate walk:\n{line}\n\n\
                 full stderr:\n{stderr}"
            );
        }
    }
    // Issue #102: the walk checks every replay grab once it is saved and
    // logs "gate capture REFUSED <name>: <why>" for one that is fully
    // transparent, flat or the previous sport's frame; the app then exits
    // with status 3. Reported before the status, so the failure names the
    // capture and the likely cause.
    let refused: Vec<&str> = combined
        .lines()
        .filter(|line| line.contains("gate capture REFUSED"))
        .collect();
    assert!(
        refused.is_empty(),
        "the walk refused {} 3D capture(s) (issue #102):\n{}\n\napp log:\n{}",
        refused.len(),
        refused.join("\n"),
        common::gate_log_lines(&combined)
    );
    // Where Quick 3D draws, the check must have run, on every replay
    // capture: a broken hook would otherwise pass captures unseen. Where it
    // does not, every capture says it was not checked.
    let quick3d = quick3d_functional(&combined);
    if quick3d && std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_some() {
        assert!(
            combined
                .lines()
                .any(|line| line.contains("gate capture ") && line.contains(" ok: opaque")),
            "no replay capture was checked (\"gate capture <name> ok\")\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
        let unchecked: Vec<&str> = combined
            .lines()
            .filter(|line| line.contains("gate capture ") && line.contains(" not checked"))
            .collect();
        assert!(
            unchecked.is_empty(),
            "{} replay capture(s) were not checked:\n{}\n\napp log:\n{}",
            unchecked.len(),
            unchecked.join("\n"),
            common::gate_log_lines(&combined)
        );
    }
    if !quick3d {
        let checked: Vec<&str> = combined
            .lines()
            .filter(|line| line.contains("gate capture ") && line.contains(" ok: "))
            .collect();
        assert!(
            checked.is_empty(),
            "the scene says Qt Quick 3D does not draw, yet {} capture(s) were checked:\n{}",
            checked.len(),
            checked.join("\n")
        );
    }
    assert!(
        output.status.success(),
        "gate walk exited with {}\nstderr:\n{stderr}",
        output.status
    );
    assert_log_file(log_file.as_deref().ok());
    if shell {
        assert_shell_walk(&combined, quick, &temp.join("logs"));
    }
    if let Some(cache_after_walk) = cache_after_walk {
        let (workouts, fully_synced) = cache_after_walk.unwrap_or_else(|error| {
            panic!(
                "the walk's workout cache could not be read: {error}\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            )
        });
        assert_eq!(
            (workouts, fully_synced),
            (0, false),
            "the log out must leave the cache file with no workout and no sync \
             checkpoint (issue #77)"
        );
    }

    // Phase 5b: structural equipment inventory check. The scene logs
    // "replay equipment: N of M" after each applySceneRules. The expected
    // counts are fixed here from the V3 contract's anchor table — the app's
    // own count is the thing under test, so the oracle must be external.
    //
    //   RowErg:  1 boat + its hull + 2 oars + 2 blades + 1 seat = 7
    //   SkiErg:  2 skis + 2×3 pole-parts                        = 8
    //   BikeErg: 1 frame + 1 drivetrain + 2 wheels               = 4
    //
    // The hull is the boat's Model the wake starts from (Blender Phase 7).
    let expected_equipment: [(&str, usize); 3] = [("row", 7), ("ski", 8), ("bike", 4)];
    for (sport, expected) in expected_equipment {
        // "replay equipment row: 5 of 5" — filter to this sport's lines.
        let sport_needle = format!("replay equipment {sport}:");
        let ok = combined
            .lines()
            .filter(|line| line.contains(&sport_needle))
            .all(|line| {
                let rest = line.split(&sport_needle).nth(1).unwrap_or("");
                let present: usize = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                present >= expected
            });
        assert!(
            ok,
            "replay equipment inventory for {sport}: expected at least {expected} \
             nodes in every \"{sport_needle}\" log line\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
    }

    // Phase 7: finger grip contacts. The scene logs
    // "replay grip <sport>: N/M digit contacts" from the applied table after
    // each applySceneRules. Every line must match the athlete's recorded
    // closure: 10/10 on the RowErg and 8/10 on the others. A FAILED
    // line anywhere fails the walk: an unsolved hand must fail loudly.
    assert!(
        !combined.contains("replay grip FAILED"),
        "a sport's finger helpers did not resolve\n\napp log:\n{}",
        common::gate_log_lines(&combined)
    );
    // The quick profile loads one replay (the rower); the full walk loads
    // all three sports.
    let sports: &[&str] = if quick {
        &["row"]
    } else {
        &["row", "ski", "bike"]
    };
    // Each sport's expected count is the athlete's own closure, holding each
    // digit by its measured flesh on the grip surfaces measured on the drawn
    // equipment (`athlete_body.rs`, `the_grip_seats_the_recorded_digits`):
    //   - RowErg: all five digits of each hand. The thumb's opposition is
    //     derived from the athlete's hand (`grip::row_thumb_on_the_end_face`),
    //     where the web's 0.3 rad carries the knuckle inside the flat
    //     handle-end stop.
    //   - SkiErg: the four fingers, and no thumb: laid toward the top of the
    //     grip it reaches past the drawn grip's top, where the measured
    //     surface ends (it seated on the web's endless pole).
    //   - BikeErg: the four fingers, and no thumb: the web's opposition
    //     leaves the thumb's pad off the drawn hood, which lies away from
    //     where the web's 18 mm cylinder put it.
    // The SkiErg and BikeErg thumbs are open Layer C items. The web's own
    // counts describe the web's hand; the pure closure keeps its web parity
    // in rowplay-core's `grip_closure_parity`. A count does not prove
    // contact of the deformed skin.
    let expected_for = |sport: &str| if sport == "row" { "10/10" } else { "8/10" };
    for sport in sports {
        let grip_needle = format!("replay grip {sport}:");
        let lines: Vec<&str> = combined
            .lines()
            .filter(|line| line.contains(&grip_needle))
            .collect();
        assert!(
            !lines.is_empty(),
            "no \"{grip_needle}\" log line — the grip walk did not run for {sport}\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
        for line in lines {
            let rest = line.split(&grip_needle).nth(1).unwrap_or("");
            let count = rest.split_whitespace().next().unwrap_or("");
            let expected = expected_for(sport);
            assert!(
                count == expected,
                "replay grip contacts for {sport}: expected {expected} digit contacts \
                 (the athlete's own closure), got \"{count}\" in {line}\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            );
        }
    }
    // Phase 5c: per-tier texture set assertion. The gate cycles through all
    // four quality tiers on every sport's scene (the rower at steps 62-65,
    // SkiErg and BikeErg in steps 57 and 59). The expected texture set counts
    // per sport are from the environments README's per-tier payload table
    // (Sets, High / Ultra), hardcoded here as the oracle.
    let expected_textures: [(&str, [usize; 4]); 3] = [
        ("row", [0, 0, 8, 8]),
        ("ski", [0, 0, 4, 5]),
        ("bike", [0, 0, 4, 4]),
    ];
    for (sport, counts) in expected_textures {
        for (tier, expected_count) in ["low", "medium", "high", "ultra"].into_iter().zip(counts) {
            let tier_needle = format!("replay textures {sport} {tier}:");
            let ok = combined
                .lines()
                .filter(|l| l.contains(&tier_needle))
                .all(|l| {
                    let rest = l.split(&tier_needle).nth(1).unwrap_or("");
                    let count: usize = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(usize::MAX);
                    count == expected_count
                });
            assert!(
                ok,
                "replay texture inventory for {sport} at {tier}: expected {expected_count} \
                 sets in every \"{tier_needle}\" log line\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            );
        }
    }

    // Phase 6b: venue inventory. The scene logs one line per venue load with
    // the structural counts, and one per tier texture readback. The oracle is
    // the vendored contracts themselves (external to the app), keyed by
    // (sport, tier): every venue line must exactly match the tier it was
    // served at, a FAILED line anywhere fails the walk — a venue that does
    // not load must fail the gate, not fall back to the bare ground plane.
    let venue_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("replay")
        .join("venues");
    let venue_inventory = |sport: &str| -> Vec<[usize; 4]> {
        ["low", "medium", "high", "ultra"]
            .iter()
            .map(|tier| {
                let text = std::fs::read_to_string(
                    venue_dir.join(format!("rowplay-venue-{sport}-{tier}.json")),
                )
                .unwrap_or_else(|error| {
                    panic!("read vendored venue contract {sport}/{tier}: {error}")
                });
                let contract: serde_json::Value =
                    serde_json::from_str(&text).expect("vendored venue contract is valid JSON");
                let inventory = &contract["inventory"];
                [
                    inventory["nodes"].as_u64().expect("nodes") as usize,
                    contract["instancing"]
                        .as_object()
                        .map_or(0, serde_json::Map::len),
                    inventory["instances"].as_u64().expect("instances") as usize,
                    inventory["materials"].as_u64().expect("materials") as usize,
                ]
            })
            .collect()
    };
    assert!(
        !combined.contains("replay venue FAILED"),
        "a venue failed to load; there is no silent fallback\n\napp log:\n{}",
        common::gate_log_lines(&combined)
    );
    for (sport, tag) in [("rower", "row"), ("skierg", "ski"), ("bike", "bike")] {
        let expected = venue_inventory(sport);
        let needle = format!("replay venue {tag}:");
        let lines: Vec<&str> = combined
            .lines()
            .filter(|line| line.contains(&needle))
            .collect();
        // Every venue the walk loads must match a tier inventory, and every
        // sport the profile loads must load one (the quick walk loads only
        // the rower).
        assert!(
            (quick && tag != "row") || !lines.is_empty(),
            "no venue log for {sport}; the walk must load a venue per sport\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
        // The first rower entry has its venue: it must load before the first
        // sport switch (step 55, SkiErg). Until #84 it came only from the
        // later rower + ghost entry, after a switch had set a plan.
        if tag == "row" {
            let first_venue = combined.lines().position(|line| line.contains(&needle));
            let first_switch = combined
                .lines()
                .position(|line| line.trim_end().ends_with("gate step 55"));
            assert!(
                matches!((first_venue, first_switch), (Some(venue), Some(switch)) if venue < switch)
                    || (first_venue.is_some() && first_switch.is_none()),
                "the first rower entry has no venue: none loaded before the first sport switch\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            );
        }
        for line in &lines {
            let rest = line.split(&needle).nth(1).unwrap_or("");
            let numbers: Vec<usize> = rest
                .split(|c: char| !c.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .filter_map(|part| part.parse().ok())
                .collect();
            assert!(
                expected.iter().any(|inv| inv == numbers.as_slice()),
                "{sport} venue load {numbers:?} matches no tier inventory {expected:?}\n\n\
                 app log:\n{}",
                common::gate_log_lines(&combined)
            );
        }
        // The full walk cycles every sport through all four tiers; the
        // captures walk loads each sport at Medium, and the quick walk only
        // the rower (R4.4).
        let tiers: &[&str] = match profile {
            Profile::Full => &["low", "medium", "high", "ultra"],
            _ if quick && tag != "row" => &[],
            _ => &["medium"],
        };
        assert_venue_draws(&combined, &venue_dir, sport, tag, lines.len(), tiers);
    }

    // Per-tier venue texture counts. Every sport's tiers cycle in the full
    // walk; the captures profile loads each sport at Medium. The expected
    // counts are the texture bindings the contract carries at that
    // tier (Low binds none — the environments README rule; Ultra's normal
    // bindings only exist in the Ultra contracts, matching the resolver's
    // normalMaps flag). Texture *objects* are shared across variants by
    // source; the logged count is the bindings a walk applied.
    let venue_texture_counts = |sport: &str| -> Vec<(String, usize)> {
        ["low", "medium", "high", "ultra"]
            .iter()
            .map(|tier| {
                let text = std::fs::read_to_string(
                    venue_dir.join(format!("rowplay-venue-{sport}-{tier}.json")),
                )
                .expect("venue contract");
                let contract: serde_json::Value =
                    serde_json::from_str(&text).expect("venue contract JSON");
                let bindings: usize = contract["materials"]
                    .as_object()
                    .expect("materials")
                    .values()
                    .filter_map(|material| material["textures"].as_object())
                    .map(serde_json::Map::len)
                    .sum();
                (tier.to_string(), bindings)
            })
            .collect()
    };
    for (sport, tag) in [("rower", "row"), ("skierg", "ski"), ("bike", "bike")] {
        let expected = venue_texture_counts(sport);
        let needle = format!("replay venue {tag} textures ");
        for line in combined.lines().filter(|line| line.contains(&needle)) {
            let rest = line.split(&needle).nth(1).unwrap_or("");
            let mut parts = rest.split_whitespace();
            let tier = parts.next().unwrap_or("").trim_end_matches(':');
            let count: usize = parts
                .next()
                .and_then(|c| c.parse().ok())
                .unwrap_or(usize::MAX);
            let expected_count = expected.iter().find(|(name, _)| name == tier).map_or_else(
                || panic!("{tag}: unknown venue tier {tier}"),
                |(_, count)| *count,
            );
            assert_eq!(
                count,
                expected_count,
                "{sport} venue textures at {tier}: expected {expected_count} unique \
                 sources\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            );
        }
    }

    // Phase 5a spec R6.1/R6.2: when this walk ran with a screenshot
    // directory, each sport's replay capture must be a real render — loaded
    // equipment, not a blank or single-colour frame. This must live in the
    // same test as the walk: a separate #[test] runs in its own process
    // concurrently and reads the directory before the walk has saved the
    // captures (CI Linux, fresh checkout, fails deterministically). Only
    // where Qt Quick 3D draws: elsewhere the replay view is the window colour.
    if let (true, Some(dir)) = (
        shell && quick3d,
        std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR"),
    ) {
        for sport in sports {
            let ppm = Path::new(&dir).join(format!("replay-{sport}.ppm"));
            let bytes = std::fs::read(&ppm).unwrap_or_else(|error| {
                panic!(
                    "read {}: {error} — the gate walk must reach the replay route \
                     and save the per-sport captures\n\napp log:\n{}",
                    ppm.display(),
                    common::gate_log_lines(&combined)
                )
            });
            let (width, height, pixels) = common::parse_ppm(&bytes);
            let label = format!("replay-{sport}");
            common::assert_rendered(width, height, pixels, &label);
        }
    }

    // #79: the finished ghost race's verdict names the rival session by its
    // date and distance, as the web's `fmtDate` / `fmtDistance` (demo 1002:
    // the 5000 m steady piece of 24 May 2026); empty labels read "You beat
    // your   by …". The whole English sentence is the web's template: the
    // rival's distance in km and the margin in metres, never a second unit.
    // Only the full walk races a ghost.
    if profile == Profile::Full {
        let verdict = combined
            .lines()
            .find_map(|line| line.split_once("gate verdict: ").map(|(_, v)| v.trim_end()))
            .unwrap_or_else(|| {
                panic!(
                    "the walk logged no race verdict\n\napp log:\n{}",
                    common::gate_log_lines(&combined)
                )
            });
        let rival = "May 24, 2026 5.00 km";
        let (head, tail) = if verdict.starts_with("You beat") {
            (format!("You beat your {rival} by "), " m ahead)")
        } else {
            (format!("Your {rival} beat you by "), " m behind)")
        };
        assert!(
            verdict.starts_with(&head) && verdict.ends_with(tail),
            "the verdict must name the rival by date and distance, as the web's \
             template with fmtDate / fmtDistance: {verdict:?}"
        );
        assert!(
            !verdict.contains("  ") && !verdict.contains(" mi") && !verdict.contains(" ft"),
            "the verdict has an empty substitution or a second unit: {verdict:?}"
        );
    }

    // Blender Phase 7: the water effects are Qt Quick 3D Particles. The
    // tier cycle logs the tier's budgets, which are the web's
    // (`renderer3d.ts` `QUALITY`: wake 0/20/32/52, spray pool 0/64/80/112,
    // per side per catch 0/7/8/10); Low draws none. Qt redraws the window
    // on every frame while a ParticleSystem3D exists, so there is one only
    // while the replay plays and for a second after: none through the tier
    // cycle, whose replay has not played since its load, and none once the
    // water walk's pause has settled. The water walk's holds both lanes'
    // wakes and the spray, allocated at the Ultra budget (Qt resets a
    // particle whose `maxAmount` changes), and the gate fixes its seed.
    if profile == Profile::Full {
        let report = |tag: &str| {
            let marker = format!("gate water {tag}: ");
            combined
                .lines()
                .find_map(|line| {
                    line.split_once(&marker)
                        .map(|(_, v)| v.trim_end().to_owned())
                })
                .unwrap_or_else(|| {
                    panic!(
                        "the walk logged no `{marker}` line\n\napp log:\n{}",
                        common::gate_log_lines(&combined)
                    )
                })
        };
        for (tier, wake, spray, per_catch) in [
            ("low", 0, 0, 0),
            ("medium", 20, 64, 7),
            ("high", 32, 80, 8),
            ("ultra", 52, 112, 10),
        ] {
            let line = report(&format!("tier {tier}"));
            let expected = format!(
                "on {}, wake {wake}, ghost wake {wake}, spray {spray}, per catch {per_catch},",
                wake > 0
            );
            assert!(
                line.starts_with(&expected),
                "the {tier} tier's water budgets: {line:?}, expected {expected:?}"
            );
            assert!(
                line.contains(", system none,"),
                "a replay that has not played has a particle system at {tier}: {line:?}"
            );
        }
        // The water walk plays the rower and a rival through a catch into
        // the drive: the scene bursts for the catch Rust reported, lays the
        // trail after the walk's seek, and runs on the fixed seed.
        let walk = report("walk");
        let count_in = |line: &str, key: &str| -> u32 {
            line.split(", ")
                .find_map(|part| part.strip_prefix(key))
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or_else(|| panic!("no `{key}` count in {line:?}"))
        };
        let count = |key: &str| count_in(&walk, key);
        let (catches, bursts) = (count("catches "), count("bursts "));
        assert!(
            catches >= 1 && bursts >= 1 && bursts <= catches,
            "the water walk plays through a catch and bursts at it: {walk:?}"
        );
        assert!(
            count("trails ") >= 1,
            "the wake is laid again after the walk's seek: {walk:?}"
        );
        assert!(
            walk.contains("seed fixed 7"),
            "the gate fixes the particle seed: {walk:?}"
        );
        assert!(
            walk.contains(", system allocated 52/52/112,"),
            "the particles are allocated at the Ultra budget: {walk:?}"
        );
        // Each wake starts at its hull's stern as the scene has placed it
        // (Blender Phase 7 on Phase 6's hull): on the centre line, 3.9 m
        // astern of the rig's origin (`row_equipment::HULL_STERN`, which
        // `the_hull_is_the_7_8_m_shell` holds to the drawn hull), 0.02 m over
        // the water plus the hull's bob, which stays under 0.02 m
        // (`the_ends_stay_above_the_water`). Where Qt Quick 3D draws nothing
        // the hull has no bounds, and the wake starts at the lane offset
        // (issue #263).
        let at_in = |line: &str, key: &str| -> [f64; 3] {
            line.split(", ")
                .find_map(|part| part.strip_prefix(key))
                .and_then(|value| {
                    value
                        .split(',')
                        .map(|n| n.trim().parse().ok())
                        .collect::<Option<Vec<f64>>>()
                })
                .and_then(|v| v.try_into().ok())
                .unwrap_or_else(|| panic!("no `{key}x,y,z` in {line:?}"))
        };
        let sterns: &[&str] = if quick3d {
            &["wake at ", "ghost wake at "]
        } else {
            &[]
        };
        for key in sterns {
            let [x, y, z] = at_in(&walk, key);
            assert!(
                x.abs() < 0.01 && (z - HULL_STERN).abs() < 0.01 && y > 0.0 && y <= 0.045,
                "the {key}{x},{y},{z} is not on the hull's stern ({HULL_STERN} m astern, \
                 on the centre line, 0.02 m over the water plus the bob): {walk:?}"
            );
        }
        // The in-water signal: the walk pauses mid-drive with the mist on,
        // and both blade leaves are then under the water plane (y < 0; the
        // drive mist is the web's window of the drive, and the blades bury
        // where the web's do: `the_real_rig_holds_the_webs_blade_height`).
        assert!(
            walk.contains(", mist true,"),
            "the mist is off at the mid-drive pause: {walk:?}"
        );
        let blades = combined
            .lines()
            .rev()
            .find_map(|line| {
                line.split_once("gate blades water-row-middrive: ")
                    .map(|(_, rest)| rest.trim().to_owned())
            })
            .unwrap_or_else(|| {
                panic!(
                    "the water walk logged no `gate blades water-row-middrive:` line\n\napp log:\n{}",
                    common::gate_log_lines(&combined)
                )
            });
        let leaves: Vec<(String, BladeLeaf)> =
            blades.split("; ").filter_map(parse_blade_leaf).collect();
        for side in ["left", "right"] {
            let (_, leaf) = leaves
                .iter()
                .find(|(name, _)| name == side)
                .unwrap_or_else(|| panic!("no {side} blade in {blades:?}"));
            assert!(
                leaf.position[1] < 0.0,
                "the mist is on with the {side} blade leaf at y {} over the water: {blades:?}",
                leaf.position[1]
            );
        }
        // A paused replay idles: a second after the pause the particle
        // system is gone, and no frame is presented in the three ticks the
        // walk then holds without asking for one.
        let idle = report("idle");
        assert!(
            idle.starts_with("0 frames in three ticks,") && idle.contains(", system none,"),
            "a paused replay still presents frames, or keeps its particle system: {idle:?}"
        );
        // The SkiErg (slice 7.2) plays through a pole plant: a new system,
        // the trail laid and a burst at the plant, counted from where the
        // rower's walk ended.
        let ski = report("walk ski");
        assert!(
            ski.starts_with(
                "on true, wake 20, ghost wake 20, spray 64, per catch 7, \
                 system allocated 52/52/112,"
            ),
            "the SkiErg draws its snow trail and pole spray at Medium: {ski:?}"
        );
        let since_row = |key: &str| count_in(&ski, key) - count(key);
        assert!(
            since_row("catches ") >= 1 && since_row("bursts ") >= 1,
            "the SkiErg's walk bursts at its pole plant: {ski:?} after {walk:?}"
        );
        assert!(
            since_row("trails ") >= 1 && since_row("systems ") >= 1,
            "the SkiErg's walk makes a system and lays the snow trail: {ski:?} after {walk:?}"
        );
        // The skier has no hull: its trail starts on the lane at the web's
        // offset, 1.6 m behind the placement (`water::WAKE_OFFSET_OTHER`,
        // `renderer3d.ts:2813`), the lane's −z pointing astern, 0.02 m over
        // the snow with no bob to add.
        let [x, y, z] = at_in(&ski, "wake at ");
        assert!(
            x.abs() < 0.01 && (z + 1.6).abs() < 0.01 && (y - 0.02).abs() < 0.001,
            "the SkiErg's trail {x},{y},{z} does not start 1.6 m behind the skier on the lane: {ski:?}"
        );
        // The mid-drive capture against its twin without the particles, the
        // same paused frame: the effects must have drawn something.
        // Random particles have no pixel bound of their own, so this is a
        // floor, not a comparison. Only under a real GPU backend.
        if let (true, Some(dir)) = (
            quick3d && std::env::var("QSG_RHI_BACKEND").is_ok(),
            std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR"),
        ) {
            let read = |name: &str| {
                let ppm = Path::new(&dir).join(format!("{name}.ppm"));
                std::fs::read(&ppm).unwrap_or_else(|error| {
                    panic!(
                        "read {}: {error} — the water walk must save {name}\n\napp log:\n{}",
                        ppm.display(),
                        common::gate_log_lines(&combined)
                    )
                })
            };
            let plant = read("water-ski-plant");
            let (width, height, pixels) = common::parse_ppm(&plant);
            common::assert_rendered(width, height, pixels, "water-ski-plant");
            let (on, off) = (read("water-row-middrive"), read("water-row-middrive-off"));
            let (width, height, on) = common::parse_ppm(&on);
            let (off_width, off_height, off) = common::parse_ppm(&off);
            assert_eq!((width, height), (off_width, off_height), "the twin's size");
            let changed = (0..on.len() / 3)
                .filter(|pixel| {
                    (0..3).any(|channel| {
                        let at = pixel * 3 + channel;
                        on[at].abs_diff(off[at]) > 6
                    })
                })
                .count();
            println!("water-row-middrive: {changed} pixels differ from its twin");
            assert!(
                changed >= 40,
                "the water effects drew almost nothing: {changed} pixels of \
                 water-row-middrive differ from its twin without the particles"
            );
        }
    }

    // Phase 5b: the key light's shadow renders. Only High and Ultra cast
    // shadows, so the tier cycle grabs the rower at High twice: as the tier
    // sets the light and with its shadow off (the quick profile skips the
    // cycle). Only checked under a real GPU backend — the offscreen QPA
    // does not render View3D content, so its captures are flat.
    // The venue draw (#121) and corrective shape (ADR 0025) checks below
    // share these conditions. A run that skips them says so.
    let unmet: Vec<&str> = [
        (profile != Profile::Full, "the gate profile is not full"),
        (!quick3d, "the replay scene says Qt Quick 3D does not draw"),
        (
            std::env::var("QSG_RHI_BACKEND").is_err(),
            "QSG_RHI_BACKEND is unset",
        ),
        (
            std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_none(),
            "ROWPLAY_SMOKE_SCREENSHOT_DIR is unset",
        ),
    ]
    .into_iter()
    .filter_map(|(missing, why)| missing.then_some(why))
    .collect();
    if !unmet.is_empty() {
        // Written to the stream itself: the harness captures `eprintln!`
        // from a passing test, which is the run to tell apart.
        use std::io::Write as _;
        let _ = writeln!(
            std::io::stderr(),
            "pixel checks skipped (shadow, venue draw, corrective shapes): {}",
            unmet.join(", ")
        );
    }
    if profile == Profile::Full && quick3d && std::env::var("QSG_RHI_BACKEND").is_ok() {
        if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR") {
            let read = |name: &str| {
                let ppm = Path::new(&dir).join(format!("{name}.ppm"));
                std::fs::read(&ppm).unwrap_or_else(|error| {
                    panic!(
                        "read {}: {error} — the walk must save the shadow check's and \
                         the venue draw check's twins\n\napp log:\n{}",
                        ppm.display(),
                        common::gate_log_lines(&combined)
                    )
                })
            };
            let (shadowed, unshadowed) =
                (read("replay-row-high"), read("replay-row-high-unshadowed"));
            let (width, height, with) = common::parse_ppm(&shadowed);
            let (twin_width, twin_height, without) = common::parse_ppm(&unshadowed);
            assert_eq!(
                (width, height),
                (twin_width, twin_height),
                "the shadow check's twins differ in size"
            );
            common::assert_rendered(width, height, with, "replay-row-high");
            // A black shadowed viewport beside a normal twin would read as
            // a strong shadow everywhere: both viewports must render first.
            common::assert_viewport_rendered(width, height, with, "replay-row-high");
            common::assert_viewport_rendered(width, height, without, "replay-row-high-unshadowed");
            common::assert_shadows(width, height, with, without, "replay-row-high");

            // #121: the venue's instanced draws rasterise. SkiErg's Medium
            // venue draws every one of its 14 instance groups (the rower's
            // are replaced by the authored rowing assets, so its twin would
            // not differ).
            let (drawn, hidden) = (read("replay-ski"), read("replay-ski-uninstanced"));
            let (width, height, with) = common::parse_ppm(&drawn);
            let (twin_width, twin_height, without) = common::parse_ppm(&hidden);
            assert_eq!(
                (width, height),
                (twin_width, twin_height),
                "the venue draw check's twins differ in size"
            );
            common::assert_viewport_rendered(width, height, with, "replay-ski");
            common::assert_viewport_rendered(width, height, without, "replay-ski-uninstanced");
            common::assert_instanced_draws(
                width,
                height,
                with,
                without,
                common::INSTANCED_DRAW_MIN_PX,
                "replay-ski",
            );
            assert!(
                combined.contains("replay venue instanced draws hidden: "),
                "the venue draw check's twin hid nothing\n\napp log:\n{}",
                common::gate_log_lines(&combined)
            );

            // ADR 0025: Qt draws the athlete's corrective shapes on every
            // primitive. The same SkiErg frame again, the shoulder shapes
            // forced.
            let forced = read("replay-ski-shapes");
            let (twin_width, twin_height, shaped) = common::parse_ppm(&forced);
            assert_eq!(
                (width, height),
                (twin_width, twin_height),
                "the corrective shape check's twins differ in size"
            );
            common::assert_corrective_shapes_draw(
                width,
                height,
                with,
                shaped,
                &common::shape_region(&combined, "replay-ski-shapes"),
                common::CORRECTIVE_SHAPES_MIN_PX,
                "replay-ski",
            );

            // The same on the rower with its rival, whose smaller athlete
            // draws a coarser level still.
            let (posed, forced) = (read("replay-ghost"), read("replay-ghost-shapes"));
            let (width, height, with) = common::parse_ppm(&posed);
            let (twin_width, twin_height, shaped) = common::parse_ppm(&forced);
            assert_eq!(
                (width, height),
                (twin_width, twin_height),
                "the rower's corrective shape check's twins differ in size"
            );
            common::assert_viewport_rendered(width, height, with, "replay-ghost");
            common::assert_corrective_shapes_draw(
                width,
                height,
                with,
                shaped,
                &common::shape_region(&combined, "replay-ghost-shapes"),
                common::CORRECTIVE_SHAPES_ROWER_MIN_PX,
                "replay-ghost",
            );

            // The athlete's levels of detail (build.rs): one paused frame,
            // drawn as the scene sets it up and again with one athlete at
            // full detail; the difference is what that athlete's levels
            // save. At the chase camera the athlete, the ghost and the
            // water's reflection of both all draw coarser meshes, the SkiErg
            // frame above (its shapes forced, and drawn) among them. The
            // close-up lens draws the full meshes.
            // A state whose frame was never drawn logs `failed`: its counts
            // would be an earlier frame's, so it fails the gate.
            let drawn = |name: &str| -> (u64, u64) {
                let tag = format!("gate lod {name}: ");
                let rest = combined
                    .lines()
                    .rev()
                    .find_map(|line| line.split_once(&tag).map(|(_, rest)| rest.trim()))
                    .unwrap_or_else(|| {
                        panic!(
                            "the walk logged no `{tag}` line\n\napp log:\n{}",
                            common::gate_log_lines(&combined)
                        )
                    });
                assert!(
                    !rest.starts_with("failed"),
                    "the level-of-detail measurement {name} {rest}\n\napp log:\n{}",
                    common::gate_log_lines(&combined)
                );
                rest.strip_prefix("main=")
                    .and_then(|rest| rest.split_once(" mirror="))
                    .and_then(|(main, mirror)| Some((main.parse().ok()?, mirror.parse().ok()?)))
                    .unwrap_or_else(|| panic!("`{tag}{rest}` is not a draw count"))
            };
            for (chase, full) in [
                ("ski-chase", "ski-chase-athlete-full"),
                ("row-chase", "row-chase-athlete-full"),
                ("row-chase", "row-chase-ghost-full"),
            ] {
                let (levels, whole) = (drawn(chase), drawn(full));
                assert!(
                    whole.0 >= levels.0 + LOD_MIN_SAVED,
                    "{full}: the main view draws {} vertices against {} with the levels; \
                     the athlete is not drawing a coarser level at the chase camera",
                    whole.0,
                    levels.0
                );
                if chase == "row-chase" {
                    assert!(
                        whole.1 >= levels.1 + LOD_MIN_SAVED,
                        "{full}: the reflection draws {} vertices against {} with the levels; \
                         it is not drawing a coarser level",
                        whole.1,
                        levels.1
                    );
                }
            }
            for sport in ["ski", "row"] {
                let as_drawn = drawn(&format!("{sport}-closeup"));
                let full = drawn(&format!("{sport}-closeup-athlete-full"));
                assert_eq!(
                    as_drawn.0, full.0,
                    "the {sport} close-up does not draw the athlete's full mesh"
                );
            }
        }
    }

    // Phase 7 T8 baseline: with ROWPLAY_PHASE_SHOTS=1 the walk captures
    // catch / mid-drive / finish / mid-recovery per sport (ghost loaded),
    // at deterministic mid-workout stroke fractions. Every shot must be a
    // real render — the visual baseline future budget/weight changes
    // compare against. Only where Qt Quick 3D draws.
    if !quick && quick3d && std::env::var("ROWPLAY_PHASE_SHOTS").is_ok() {
        if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR") {
            for sport in ["row", "ski", "bike"] {
                for phase in ["catch", "middrive", "finish", "midrecovery"] {
                    let name = format!("phase-{sport}-{phase}");
                    let ppm = Path::new(&dir).join(format!("{name}.ppm"));
                    let bytes = std::fs::read(&ppm).unwrap_or_else(|error| {
                        panic!(
                            "read {}: {error} — the phase-shot walk must save {name}\n\napp log:\n{}",
                            ppm.display(),
                            common::gate_log_lines(&combined)
                        )
                    });
                    let (width, height, pixels) = common::parse_ppm(&bytes);
                    common::assert_rendered(width, height, pixels, &name);
                    // The whole-window check passes on a black 3D viewport
                    // (the sidebar supplies the colours), which is exactly how
                    // a capture path that returns no scene went unnoticed:
                    // macOS/Metal `grabToImage` yields a black viewport while
                    // the live window renders correctly (qt-bridges-notes #16),
                    // so assert the viewport region itself — under a real GL
                    // capture backend, like the shadow check.
                    if std::env::var("QSG_RHI_BACKEND").is_ok() {
                        common::assert_viewport_rendered(width, height, pixels, &name);
                    }
                }
            }
            // With the close-ups on, each rower shot has a blade-lens twin:
            // both blades in frame, so the roll reads in the capture (#129).
            if std::env::var("ROWPLAY_PHASE_CLOSEUPS").is_ok() {
                for phase in ["catch", "middrive", "finish", "midrecovery"] {
                    let name = format!("phase-row-{phase}-blades");
                    let ppm = Path::new(&dir).join(format!("{name}.ppm"));
                    let bytes = std::fs::read(&ppm).unwrap_or_else(|error| {
                        panic!(
                            "read {}: {error} — the close-up walk must save {name}\n\napp log:\n{}",
                            ppm.display(),
                            common::gate_log_lines(&combined)
                        )
                    });
                    let (width, height, pixels) = common::parse_ppm(&bytes);
                    common::assert_rendered(width, height, pixels, &name);
                    if std::env::var("QSG_RHI_BACKEND").is_ok() {
                        common::assert_viewport_rendered(width, height, pixels, &name);
                    }
                }
            }
        }
    }

    // Issue #129: the rower's blade leaves as rendered. Every rower grab
    // logs both leaves (and the ghost's, when loaded); QML must compose the
    // frame's oar-rig quaternion with the blade roll about the leaf's own x,
    // and the phase shots must show the drive squared and the recovery
    // feathered on both sides.
    if std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_some() {
        // The captures profile skips the per-sport grabs (step 54 onward).
        let mut expected = Vec::new();
        if shell {
            expected.push("replay-row");
        }
        if profile == Profile::Full {
            expected.push("replay-ghost");
        }
        if !quick && std::env::var("ROWPLAY_PHASE_SHOTS").is_ok() {
            expected.extend([
                "phase-row-catch",
                "phase-row-middrive",
                "phase-row-finish",
                "phase-row-midrecovery",
            ]);
        }
        assert_blade_roll(&combined, &expected);
    }
}

/// One blade leaf from a `gate blades <grab>:` line (`ReplayScene`'s
/// `gateBladeReport`): the node's rotation and scale as rendered, and the
/// frame values `placeLeaf7` composed it from, and where the node sits in
/// the scene. Quaternions are x, y, z, w.
struct BladeLeaf {
    rendered: [f64; 4],
    scale: [f64; 3],
    frame: [f64; 4],
    roll_degrees: f64,
    sign: f64,
    /// The leaf's origin in the scene, metres (the water plane is y = 0).
    position: [f64; 3],
}

fn parse_blade_leaf(text: &str) -> Option<(String, BladeLeaf)> {
    let mut words = text.split_whitespace();
    let side = words.next()?.to_owned();
    let mut field = |key: &str| -> Option<Vec<f64>> {
        let value = words.next()?.strip_prefix(key)?.strip_prefix('=')?;
        value.split(',').map(|n| n.parse().ok()).collect()
    };
    let rendered = field("q")?;
    let scale = field("s")?;
    let frame = field("frame")?;
    let roll = field("roll")?;
    let sign = field("sign")?;
    let position = field("p")?;
    Some((
        side,
        BladeLeaf {
            rendered: rendered.try_into().ok()?,
            scale: scale.try_into().ok()?,
            frame: frame.try_into().ok()?,
            roll_degrees: *roll.first()?,
            sign: *sign.first()?,
            position: position.try_into().ok()?,
        },
    ))
}

/// The Hamilton product `a ⊗ b` (apply `b` first), quaternions as x, y, z, w.
fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// `v` turned by the unit quaternion `q` (x, y, z, w).
fn quat_rotate(quat: [f64; 4], vector: [f64; 3]) -> [f64; 3] {
    let [qx, qy, qz, qw] = quat;
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let axis = [qx, qy, qz];
    let twice = cross(axis, vector).map(|c| 2.0 * c);
    let again = cross(axis, twice);
    [0, 1, 2].map(|i| vector[i] + qw * twice[i] + again[i])
}

/// Issue #129's runtime check, over every `gate blades <grab>:` line named
/// in `grabs` (each must be logged).
///
/// Every leaf, player and ghost: the node's rotation is the frame's
/// oar-rig quaternion followed by `sign · roll` about the leaf's x (the
/// shaft), with the left leaf's sign −1 and z reflection, the right's +1
/// and no reflection (`equipment::BLADE_ROLL_SIGNS`, `BLADE_LEAF_SCALES`).
/// Those signs are taken as reported — no run-derived fixture pins them
/// against the web's rendered blades (ADR 0020) —
/// and the shots' anatomy checks them independently:
/// at mid-drive (roll 90°) each blade is squared — its drive face (the
/// leaf's +y) level and turned to the stern (+z) and its long edge (the
/// authored +z, reflected on the left) pointing down — and at mid-recovery
/// (roll 0°) each is feathered, its face up. A wrong left sign squares the
/// left face toward the bow with the edge to the sky.
fn assert_blade_roll(combined: &str, grabs: &[&str]) {
    // Rendered quaternions pass through f32 (the frame and QQuaternion).
    const COMPOSITION_TOLERANCE: f64 = 1e-4;
    const ANATOMY_TOLERANCE: f64 = 1e-3;
    for grab in grabs {
        let needle = format!("gate blades {grab}: ");
        let line = combined
            .lines()
            .rev()
            .find_map(|line| {
                line.split_once(&needle)
                    .map(|(_, rest)| rest.trim().to_owned())
            })
            .unwrap_or_else(|| {
                panic!(
                    "no \"{needle}\" line — every rower grab logs its blades\n\napp log:\n{}",
                    common::gate_log_lines(combined)
                )
            });
        let leaves: Vec<(String, BladeLeaf)> = line
            .split("; ")
            .map(|part| {
                parse_blade_leaf(part)
                    .unwrap_or_else(|| panic!("{grab}: unparsable blade leaf {part:?}"))
            })
            .collect();
        let sides: Vec<&str> = leaves.iter().map(|(side, _)| side.as_str()).collect();
        assert!(
            sides.starts_with(&["left", "right"]),
            "{grab}: expected the player's left and right blades, got {sides:?}"
        );
        if *grab == "replay-ghost" {
            assert!(
                sides.contains(&"ghost-left") && sides.contains(&"ghost-right"),
                "{grab}: expected the ghost's blades too, got {sides:?}"
            );
        }
        for (side, leaf) in &leaves {
            let left = side.ends_with("left");
            let (sign, scale) = if left {
                (-1.0, [1.0, 1.0, -1.0])
            } else {
                (1.0, [1.0, 1.0, 1.0])
            };
            assert!(
                (leaf.sign - sign).abs() < f64::EPSILON && leaf.scale == scale,
                "{grab} {side}: roll sign {} and scale {:?}, expected {sign} and {scale:?}",
                leaf.sign,
                leaf.scale
            );
            let half = (leaf.sign * leaf.roll_degrees).to_radians() / 2.0;
            let expected = quat_mul(leaf.frame, [half.sin(), 0.0, 0.0, half.cos()]);
            let same = if leaf
                .rendered
                .iter()
                .zip(expected)
                .map(|(a, b)| a * b)
                .sum::<f64>()
                < 0.0
            {
                -1.0
            } else {
                1.0
            };
            let worst = leaf
                .rendered
                .iter()
                .zip(expected)
                .map(|(r, e)| (r - same * e).abs())
                .fold(0.0, f64::max);
            assert!(
                worst < COMPOSITION_TOLERANCE,
                "{grab} {side}: the rendered blade {:?} is not the frame's oar quaternion \
                 {:?} rolled {}° about its shaft ({expected:?}; worst component {worst:e})",
                leaf.rendered,
                leaf.frame,
                leaf.sign * leaf.roll_degrees
            );
            // The ghost rows its own workout, at another point of its stroke.
            let state = match *grab {
                _ if side.starts_with("ghost") => None,
                "phase-row-middrive" => Some(90.0),
                "phase-row-midrecovery" => Some(0.0),
                _ => None,
            };
            let Some(roll) = state else { continue };
            assert!(
                (leaf.roll_degrees - roll).abs() < ANATOMY_TOLERANCE,
                "{grab} {side}: blade roll {}°, expected {roll}°",
                leaf.roll_degrees
            );
            let face = quat_rotate(leaf.rendered, [0.0, leaf.scale[1], 0.0]);
            let edge = quat_rotate(leaf.rendered, [0.0, 0.0, leaf.scale[2]]);
            if roll > 45.0 {
                assert!(
                    face[1].abs() < ANATOMY_TOLERANCE && face[2] > 0.1 && edge[1] < -0.9,
                    "{grab} {side}: not squared — drive face {face:?} must be level and \
                     turned to the stern (+z), long edge {edge:?} pointing down"
                );
            } else {
                assert!(
                    face[1] > 0.95,
                    "{grab} {side}: not feathered — drive face {face:?} must point up"
                );
            }
        }
        if *grab == "phase-row-middrive" {
            assert_buried_hull_roll(grab, &leaves);
        }
    }
}

/// Issue #186's runtime check, at the mid-drive shot: both blades are buried
/// there (`bladeWater` 1), where the hull roll is cut by 80 % (the web's
/// `rollDamp`, read from `renderer3dRowAvatar.ts`). The two
/// leaves sit level with each other in the rig frame and the oars sweep
/// symmetrically, so the line between them runs across the hull and the
/// hull roll alone tilts it: the roll is `asin(Δy / span)`.
///
/// The bound, 0.0145 rad (0.83°), is this port's own limit, set from the
/// largest damped roll measured over 54 buried samples of the driven web
/// (0.01446 rad; a route ADR 0020 closes — the repository holds no such
/// fixture). Undamped, the same samples rolled up to
/// 0.0723 rad, and the port's undamped mid-drive shot rolled 0.037 rad,
/// sinking the left blade 0.13 m and floating the right. The positions pass
/// through f32, under 1e-6 rad over the 5 m span.
fn assert_buried_hull_roll(grab: &str, leaves: &[(String, BladeLeaf)]) {
    const BURIED_ROLL_LIMIT: f64 = 0.0145;
    let at = |name: &str| {
        let (_, leaf) = leaves
            .iter()
            .find(|(side, _)| side == name)
            .unwrap_or_else(|| panic!("{grab}: no {name} blade"));
        leaf.position
    };
    let (left, right) = (at("left"), at("right"));
    let span = [0, 1, 2].map(|i| left[i] - right[i]);
    let length = span.iter().map(|c| c * c).sum::<f64>().sqrt();
    let roll = (span[1] / length).asin();
    assert!(
        roll.abs() <= BURIED_ROLL_LIMIT,
        "{grab}: with both blades buried the hull rolls {roll} rad (left blade at y {}, \
         right at {} over a {length} m span); the limit is \
         {BURIED_ROLL_LIMIT} rad",
        left[1],
        right[1]
    );
}
