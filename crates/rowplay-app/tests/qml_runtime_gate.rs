// SPDX-License-Identifier: GPL-3.0-or-later
//! QML runtime-error gate.
//!
//! The test starts the app in gate mode (`ROWPLAY_SMOKE_GATE=1`): demo data,
//! no token. A timer in the shell walks each screen, all six languages and
//! the preference slots, then the app exits with 0. The test fails if the
//! output contains one of `FORBIDDEN_PATTERNS`. The compiler and `qmllint`
//! cannot find these run-time errors, because the Rust types have no
//! `.qmltypes` (docs/qt-bridges-notes.md).
//!
//! The default platform is `offscreen`, which renders the 2D shell without
//! GL. A `QT_QPA_PLATFORM` from the caller stays. The gate then depends on
//! the session: other apps that render can stop a walk
//! (`docs/parity-coverage.md`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use glam::{DQuat, DVec3};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use rowplay_geometry::row_equipment::HULL_STERN;
use url::Url;

mod common;
// The titles of the macOS application menu, as `build.rs` compiles them.
#[allow(dead_code, reason = "the gate uses only the menu titles")]
#[path = "../src/macos_app_menu.rs"]
mod macos_app_menu;

const FORBIDDEN_PATTERNS: [&str; 13] = [
    "TypeError",
    // The wake of the rower found no hull Model (`WaterEffects.qml`).
    "replay water: no hull",
    "ReferenceError",
    "Binding loop",
    "Unable to assign",
    "is not defined",
    // `%1` is not in the text, or the catalogue is not loaded.
    "QString::arg: Argument missing",
    // `createObject` made a Quick 3D object below a 2D parent.
    "was not placed in the graphics scene",
    // Quick 3D found no file for the `source` of a Model. A url property
    // resolves a relative path in the context of its object. Quick 3D logs
    // this only where it renders.
    "Failed to find file",
    "Failed to load mesh",
    // A `FileInstancing` cannot open its table. Logged only where Quick 3D
    // renders.
    "QQuick3DFileInstancing::getInstanceBuffer",
    // A CustomMaterial whose shader does not compile draws nothing. Logged
    // only where Quick 3D renders.
    "Failed to compile fragment shader",
    "Failed to compile vertex shader",
];

/// The line that `ReplayScene.qml` logs one time about Qt Quick 3D. Quick 3D
/// draws only where Qt Quick renders through QRhi. On other platforms the
/// test skips the checks of the drawn scene.
const QUICK3D_FUNCTIONAL: &str = "replay 3D: functional";
const QUICK3D_SKIPPED: &str =
    "replay 3D checks skipped: Qt Quick 3D not functional on this platform";

/// Returns true if Qt Quick 3D drew in the walk. The scene must log exactly
/// one of the two lines.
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

/// Each app log line starts with the seconds from the first message.
const MESSAGE_PATTERN: &str = "%{time process} %{if-category}%{category}: %{endif}%{message}";

/// The gate steps that open each phase of the walk (the gate timer of
/// `GateHarness.qml`), in step order. The water walk (110 to 114) runs between the
/// tier cycle (65) and the phase shots (66).
const PHASES: [(u32, &str); 12] = [
    (1, "shell and languages"),
    (44, "sorting, dates, detail captures"),
    (52, "replay loads and captures"),
    (61, "tier cycling"),
    (66, "phase shots (row, ski)"),
    (79, "phase shots (bike)"),
    (84, "teardown"),
    (85, "bench (bench profile only)"),
    (110, "water walk"),
    (200, "menus, settings over a replay, dialogs"),
    (213, "width classes"),
    (232, "compact gap per language"),
];

/// The budget for replay entry with llvmpipe, from the request to the first
/// frame (docs/roadmap.md). Above it the test gives a warning only, because
/// shared CI runners can be much slower.
const ENTRY_BUDGET_SECONDS: f64 = 30.0;

/// The smallest number of indices that the levels of detail must save in a
/// view that draws the athlete at the chase camera. The full athlete has
/// 145,896 indices.
const LOD_MIN_SAVED: u64 = 10_000;

/// Deletes the `.ppm` captures that the assertions read. A skipped grab does
/// not fail the walk, thus the files of an earlier run must not stay.
fn remove_stale_captures(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".ppm")
            && ["replay-", "phase-", "water-", "srgb-probe."]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        {
            std::fs::remove_file(entry.path())
                .unwrap_or_else(|error| panic!("remove the stale capture {name}: {error}"));
        }
    }
}

/// The profile of the walk, `ROWPLAY_GATE_PROFILE` (CONTRIBUTING.md). The
/// steps of each profile are in `backend::gate`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    /// The full walk (the default).
    Full,
    /// The shell, all six languages, the member check and the first replay
    /// load.
    Quick,
    /// Start-up, the rower, the phase shots and their close-ups.
    /// `ROWPLAY_PHASE_SHOTS` is necessary.
    Captures,
    /// Start-up and the replay bench. It asserts that each selected case
    /// gave its figures, not what they are.
    Bench,
}

impl Profile {
    fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Quick => "quick",
            Self::Captures => "captures",
            Self::Bench => "bench",
        }
    }
}

fn gate_profile() -> Profile {
    let profile = match std::env::var("ROWPLAY_GATE_PROFILE").as_deref() {
        Err(_) | Ok("full") => Profile::Full,
        Ok("quick") => Profile::Quick,
        Ok("captures") => Profile::Captures,
        Ok("bench") => Profile::Bench,
        Ok("entry") => panic!(
            "the entry profile is the replay-entry measurement and asserts \
             nothing: run the app with it by hand (ROWPLAY_REPLAY_TRACE=1)"
        ),
        Ok(other) => panic!(
            "unknown ROWPLAY_GATE_PROFILE {other:?}: use \"full\", \"quick\", \"captures\" \
             or \"bench\""
        ),
    };
    assert!(
        profile != Profile::Captures || std::env::var_os("ROWPLAY_PHASE_SHOTS").is_some(),
        "the captures profile takes the phase shots: set ROWPLAY_PHASE_SHOTS=1"
    );
    profile
}

/// Prints the bench lines and examines that each selected case has one.
fn assert_bench(log: &str, quick3d: bool) {
    assert!(
        quick3d,
        "the bench needs a platform where Qt Quick 3D draws"
    );
    let lines: Vec<&str> = log
        .lines()
        .filter_map(|line| line.find("replay bench ").map(|at| line[at..].trim_end()))
        .collect();
    for line in &lines {
        eprintln!("{line}");
    }
    let cases = lines
        .iter()
        .find_map(|line| line.strip_prefix("replay bench cases: "))
        .expect("the walk logged no bench cases");
    for case in cases.split(',') {
        // `bike-switch` logs one line for each of its two switches, one to
        // dark and one to light: a platform that keeps its palette logs a
        // `FAILED` line instead of a figure.
        let results = match case {
            "bike-switch" => vec![
                format!("replay bench {case} to dark: "),
                format!("replay bench {case} to light: "),
            ],
            _ => vec![format!("replay bench {case}: ")],
        };
        for result in results {
            assert_eq!(
                lines
                    .iter()
                    .filter(|line| line.starts_with(&result))
                    .count(),
                1,
                "the figures of the bench case {case}: {result}"
            );
        }
    }
}

/// The accent rule (ADR 0018, `Theme.resolveAccent`). The rule uses the
/// accent, unless it is the Fusion `#308cc6` or the `#000000` of the
/// uninitialised palette. Then it uses the highlight, unless that is the
/// Fusion colour. Then the result is transparent.
fn expected_accent<'a>(accent: &'a str, highlight: &'a str) -> &'a str {
    const FUSION: &str = "#308cc6";
    // A transparent accent (`#00000000`) is also unset.
    let transparent = |c: &str| c.len() == 9 && c.starts_with("#00"); // #AARRGGBB with alpha 00
    if accent != FUSION && accent != "#000000" && !transparent(accent) {
        accent
    } else if highlight != FUSION && !transparent(highlight) {
        highlight
    } else {
        "#00000000"
    }
}

/// Examines the `gate accent` lines: the fixed cases and the palette of this
/// platform.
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

/// Returns the WCAG 2.x relative luminance of an opaque `#rrggbb` colour.
/// The test has its own arithmetic, independent of `Theme.contrastRatio`.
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

/// Formats a ratio truncated, because WCAG does not round (CONTRIBUTING.md).
fn truncated(ratio: f64, decimals: i32) -> String {
    let scale = 10_f64.powi(decimals);
    let places = usize::try_from(decimals).unwrap_or(0);
    format!("{:.places$}", (ratio * scale).floor() / scale)
}

#[test]
fn contrast_arithmetic_matches_wcag_reference_pairs() {
    assert!((contrast_ratio("#ffffff", "#000000") - 21.0).abs() < 1e-9);
    assert!((contrast_ratio("#e0383e", "#e0383e") - 1.0).abs() < 1e-12);
    // The lightest grey that gets 4.5:1 on white, and the next grey.
    assert_eq!(truncated(contrast_ratio("#767676", "#ffffff"), 2), "4.54");
    assert_eq!(truncated(contrast_ratio("#777777", "#ffffff"), 2), "4.47");
    assert_eq!(truncated(contrast_ratio("#ffffff", "#e0383e"), 2), "4.37");
    assert_eq!(truncated(contrast_ratio("#0e1014", "#e0383e"), 2), "4.35");
    assert_eq!(truncated(contrast_ratio("#ffffff", "#e8403f"), 2), "4.01");
    assert_eq!(truncated(contrast_ratio("#0e1014", "#e8403f"), 2), "4.74");
    assert_eq!(truncated(4.499_999, 2), "4.49");
    assert_eq!(truncated(2.999_95, 4), "2.9999");
}

/// One contrast floor and its measured pairs.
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

    /// Measures `colour` on `surface`. `case` names the pair.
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

/// The contrast floors for the content that the app draws on the system
/// colours (`logGateContrast` in `GateHarness.qml`): the PB capsule label on its
/// fill at 4.5:1, and the focus ring and the scrubber fill on their surfaces
/// at 3:1. The style owns the text on the accent (ADR 0015).
fn assert_contrast_floors(log: &str) {
    const PALETTES: [&str; 6] = [
        "macos-light",
        "macos-dark",
        "breeze-light",
        "fusion-light",
        "white",
        "black",
    ];
    // These three accents must stay in the sweep.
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

/// The keyboard contract: each chord that the shell documents.
/// `tests/qml/GateKeys.qml` sends each one as a real key event. The walk
/// logs `gate keys: <chord> ok` or `FAILED`. Each line here must be in the
/// log, thus a skipped step fails the test.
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

/// The access-key contract (ADR 0019, `gateAccessKeys*` in `GateHarness.qml`). Each
/// access key triggers its control. The walk does not press Log out, because
/// that clears the stored token. macOS has no access keys.
const ACCESS_KEY_CONTRACT: [&str; 14] = [
    "the application menu access key nav.dashboard triggers it",
    "the application menu access key workoutList.search triggers it",
    "the application menu access key pwa.reload triggers it",
    "the application menu access key settings.title triggers it",
    "the application menu access key nav.about triggers it",
    "the application menu access keys leave keyboard focus where they found it",
    "the About dialog access key common.dismiss triggers it",
    "the sort menu access key workoutList.sortDate triggers it",
    "the sort menu access key workoutList.sortDistance triggers it",
    "the sort menu access key workoutList.sortTime triggers it",
    "the sort menu access key workoutList.sortPace triggers it",
    "the sort menu access key workoutList.sortPower triggers it",
    "the sort menu access keys leave the sort order and focus as they found them",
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
    // Shortcuts operate only in the active window, and a display with no
    // window manager (Xvfb) activates none. The skip is permitted only on xcb
    // with `ROWPLAY_GATE_NO_WINDOW_MANAGER=1`.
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
        // Qt has a Preferences chord on macOS, where the application menu
        // owns it, and on KDE.
        if name == "the Preferences chord opens the settings"
            && lines
                .iter()
                .any(|line| line.contains("gate keys: no Preferences chord"))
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
    // Only Windows and Linux have access keys.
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
    // The sidebar is adjacent to the content, or it is a modal drawer at the
    // compact and medium widths. One of the two check sets must be complete.
    let drawer = lines
        .iter()
        .any(|line| line.contains("gate keys: the sidebar button opens the sidebar drawer"));
    let layout: &[&str] = if drawer {
        &[
            "Esc closes the sidebar drawer",
            "the sidebar drawer has finished closing",
            "the sidebar button opens the sidebar drawer",
            "Esc closes the sidebar drawer again",
        ]
    } else {
        &[
            "the sidebar button hides the sidebar",
            "the sidebar button shows the sidebar again",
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
    // The walk ends with a real Ctrl+Q where the platform has the chord. The
    // offscreen platform and Windows have none, and on macOS the application
    // menu owns it.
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

/// Returns `(seconds, text)` for each log line that has the time stamp.
fn timed_lines(log: &str) -> Vec<(f64, &str)> {
    log.lines()
        .filter_map(|line| {
            let (stamp, rest) = line.trim_start().split_once(' ')?;
            Some((stamp.parse::<f64>().ok()?, rest))
        })
        .collect()
}

/// The log lines of a gate hold that stopped at its tick bound (60 ticks for
/// a replay load or a scene settle, 40 for a grab). A good walk has none.
const BOUND_HITS: [&str; 3] = ["frames never settled", "load timed out", "grab timed out"];

/// Returns the timing report of the walk and the latency of replay entry
/// (step 52), if the log has it. The report gives the seconds for each
/// phase, the steps whose first frame came more than 1 s later, the holds
/// that stopped at their tick bound and the longest silence. A silence much
/// longer than the 18 s of a bound shows timer throttling.
fn walk_timing(log: &str, profile: &str) -> (String, Option<f64>) {
    let lines = timed_lines(log);
    let mut steps: Vec<(f64, u32)> = Vec::new();
    let mut latencies: Vec<(u32, f64)> = Vec::new();
    let mut step_now = 0;
    let mut bound_hits: Vec<u32> = Vec::new();
    let mut silence = (0.0_f64, 0_u32);
    let mut previous: Option<f64> = None;
    for &(at, text) in &lines {
        if let Some(before) = previous
            && at - before > silence.0
        {
            silence = (at - before, step_now);
        }
        previous = Some(at);
        if BOUND_HITS.iter().any(|needle| text.contains(needle)) {
            bound_hits.push(step_now);
        }
        if let Some(rest) = text.split("gate frame after step ").nth(1) {
            if let Ok(step) = rest.trim().parse::<u32>()
                && let Some(&(started, _)) = steps.iter().rev().find(|(_, n)| *n == step)
            {
                latencies.push((step, at - started));
            }
        } else if let Some(rest) = text.split("gate step ").nth(1)
            && let Ok(step) = rest.trim().parse::<u32>()
        {
            steps.push((at, step));
            step_now = step;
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
    // The time of a step goes to the phase that opened last before it in step
    // order, independent of the run order.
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

/// Tests each line of the timing report with a synthetic log.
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
        "shell and languages                          9.5 s",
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
    // The water walk runs between the tier cycle and the phase shots.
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

/// Returns `tests/qml/GateKeys.qml` as a `file:` URL. Do not use
/// `canonicalize`: it adds the `\\?\` prefix on Windows.
fn gate_keys_url() -> String {
    let path = format!("{}/tests/qml/GateKeys.qml", env!("CARGO_MANIFEST_DIR"));
    file_url(&path, cfg!(windows))
}

/// The bytes that the path of a `file:` URL percent-encodes: all but `/` and
/// the `pchar` of RFC 3986. Thus `#`, `?`, `%`, spaces and backslashes of a
/// checkout path stay path data. The WHATWG path set of `url` is not strict
/// enough: it leaves `%`, `[`, `]` and `|` as they are, so a `%` in a path
/// reads back as an escape, and it makes a `\` a separator.
const FILE_URL_PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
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

/// Returns an absolute native path as a `file:` URL. With `windows`, `\`
/// also separates segments, and a drive path becomes `file:///C:/…`.
fn file_url(path: &str, windows: bool) -> String {
    let path = if windows {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    };
    let path = path.strip_prefix('/').unwrap_or(&path);
    format!("file:///{}", utf8_percent_encode(path, FILE_URL_PATH))
}

/// Parses `uri` with the WHATWG URL parser of `url`, which splits the scheme,
/// host, path, query and fragment.
fn parse_url(uri: &str) -> Url {
    Url::parse(uri).unwrap_or_else(|error| panic!("{uri:?} is not a URL: {error}"))
}

/// Returns true if `uri` is RFC 3986 text.
fn is_uri_text(uri: &str) -> bool {
    let bytes = uri.as_bytes();
    bytes.iter().enumerate().all(|(at, &byte)| match byte {
        b'%' => bytes
            .get(at + 1..at + 3)
            .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)),
        _ => byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=".contains(&byte),
    })
}

/// `file_url` escapes spaces, URL syntax, `%`, `\`, the other bytes that are
/// not RFC 3986 `pchar`, and non-ASCII (as UTF-8). It keeps the `pchar` and
/// the separators.
#[test]
fn file_url_escapes_all_but_the_path_characters() {
    for (native, windows, expected) in [
        (
            "/home/runner/work/rowplay-qt/tests/qml/GateKeys.qml",
            false,
            "file:///home/runner/work/rowplay-qt/tests/qml/GateKeys.qml",
        ),
        (
            "/tmp/issue #143/why?/GateKeys.qml",
            false,
            "file:///tmp/issue%20%23143/why%3F/GateKeys.qml",
        ),
        (
            "/tmp/100% done/a%20b/back\\slash",
            false,
            "file:///tmp/100%25%20done/a%2520b/back%5Cslash",
        ),
        (
            "/tmp/a[b]|c^d`e{f}\"g<h>",
            false,
            "file:///tmp/a%5Bb%5D%7Cc%5Ed%60e%7Bf%7D%22g%3Ch%3E",
        ),
        (
            "/tmp/!$&'()*+,;=:@-._~",
            false,
            "file:///tmp/!$&'()*+,;=:@-._~",
        ),
        (
            "/Users/José/日本語 🚣",
            false,
            "file:///Users/Jos%C3%A9/%E6%97%A5%E6%9C%AC%E8%AA%9E%20%F0%9F%9A%A3",
        ),
        (
            r"D:\a\rowplay-qt\crates\rowplay-app/tests/qml/GateKeys.qml",
            true,
            "file:///D:/a/rowplay-qt/crates/rowplay-app/tests/qml/GateKeys.qml",
        ),
        (
            r"C:\Users\Jane Doe\#143\GateKeys.qml",
            true,
            "file:///C:/Users/Jane%20Doe/%23143/GateKeys.qml",
        ),
    ] {
        assert_eq!(file_url(native, windows), expected, "{native:?}");
    }
}

/// The URL-syntax characters of a checkout path must stay path data.
#[test]
fn gate_keys_url_keeps_path_characters_out_of_url_syntax() {
    // The oracle must find URL syntax, or the checks below prove nothing.
    assert_eq!(
        parse_url("file:///tmp/issue #143/GateKeys.qml").fragment(),
        Some("143/GateKeys.qml")
    );
    assert_eq!(
        parse_url("file:///tmp/why?/GateKeys.qml").query(),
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
        let parts = parse_url(&url);
        assert_eq!(
            (
                parts.scheme(),
                parts.has_host(),
                parts.query(),
                parts.fragment()
            ),
            ("file", false, None, None),
            "{native:?} gave {url:?}"
        );
        let decoded = percent_decode_str(parts.path())
            .decode_utf8()
            .expect("UTF-8 path");
        let expected = if windows {
            format!("/{}", native.replace('\\', "/"))
        } else {
            native.to_owned()
        };
        assert_eq!(decoded, expected, "{native:?} gave {url:?}");
        if windows {
            // `QUrl::toLocalFile` removes the slash before a literal drive.
            assert!(
                parts.path().starts_with(&format!("/{}/", &native[..2])),
                "{native:?} gave {url:?}"
            );
        }
    }

    let url = gate_keys_url();
    let decoded = percent_decode_str(parse_url(&url).path())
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

/// Removes `//` and `/* … */` comments from QML source.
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
                // Keep the newlines.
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

/// Returns each `Singleton.member` reference in `qml/`, in a stable order.
/// A chained access keeps only its first member.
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
                // The name must be a full identifier, not the end of a longer
                // one.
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

/// `Font.TabularNumbers` is not an enum in Qt 6.11. A font object drops the
/// undefined member with no warning (docs/qt-bridges-notes.md). Use
/// `features: { "tnum": 1 }`.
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

/// Returns the `<translation>` of message `id` in `i18n/rowplay_<lang>.ts`.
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

/// Examines the log file of the app: the start line with a UTC time stamp,
/// the messages of QML, and the exit line at the end.
fn assert_log_file(log: Option<&str>) {
    let log = log.expect("the walk left no logs/rowplay-qt.log under ROWPLAY_DATA_DIR");
    let started = log
        .lines()
        .find(|line| line.contains("[INFO] [rowplay_app] rowplay-qt started:"));
    let started = started.unwrap_or_else(|| panic!("no start line in the log file:\n{log}"));
    // `2026-12-02T21:45:03.123Z [INFO] …`: UTC, with milliseconds.
    let stamp = started.split(' ').next().unwrap_or_default();
    assert!(
        stamp.len() == 24 && stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T',
        "the log line carries no UTC timestamp: {started}"
    );
    // The file has the category and not the time of `MESSAGE_PATTERN`.
    for (level, message) in [
        ("[WARN] [qt] ", "qml: gate log: a warning"),
        ("[DEBUG] [qt] ", "qml: gate log: a console.log line"),
    ] {
        assert!(
            log.lines()
                .filter_map(|line| line.split_once(level))
                .any(|(_, rest)| rest == message),
            "the log file has no line {message:?} of level {level}:\n{log}"
        );
    }
    assert!(
        log.lines().last().is_some_and(
            |line| line.ends_with("[INFO] [rowplay_app] rowplay-qt exited with status 0")
        ),
        "the log file does not end with the exit line:\n{log}"
    );
}

/// Examines the keychain notice and the token note of Settings and the log
/// folder of the About dialog, which must be `log_dir`.
fn assert_log_and_keychain_lines(combined: &str, log_dir: &Path) {
    let keychain = combined
        .lines()
        .find_map(|line| {
            line.split_once("gate keychain: available ")
                .map(|(_, rest)| rest)
        })
        .unwrap_or_else(|| panic!("the walk logged no keychain line\n{combined}"));
    let shown = match keychain {
        "true notice false note true" => false,
        "false notice true note true" => true,
        other => {
            panic!("the keychain notice or the token note disagrees with the keychain: {other}")
        }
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

/// Asserts that `url` is a `file:` URL of `dir`. Two encoders can escape the
/// same byte differently, thus this compares the decoded parts.
fn assert_file_url_names(url: &str, dir: &Path) {
    let native = dir.to_string_lossy();
    let expected = if cfg!(windows) {
        format!("/{}", native.replace('\\', "/"))
    } else {
        native.into_owned()
    };
    let names = Url::parse(url).is_ok_and(|parts| {
        (
            parts.scheme(),
            parts.has_host(),
            parts.query(),
            parts.fragment(),
        ) == ("file", false, None, None)
            && percent_decode_str(parts.path()).decode_utf8_lossy() == expected
    });
    assert!(
        is_uri_text(url) && names,
        "the About dialog's log folder is not ROWPLAY_DATA_DIR/logs ({expected}): {url}"
    );
}

/// The URL check accepts any escapes of the folder URL and refuses other
/// folders, the raw path, a host, a query and a fragment.
#[test]
fn file_url_check_names_one_folder() {
    let dir = Path::new(if cfg!(windows) {
        r"C:\Temp\rowplay gate #1\logs"
    } else {
        "/tmp/rowplay gate #1/logs"
    });
    let url = file_url(&dir.to_string_lossy(), cfg!(windows));
    assert_file_url_names(&url, dir);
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

/// One `replay venue <tag> draws <tier>:` line: the draw inventory of the
/// live venue.
#[derive(Debug, PartialEq)]
struct VenueDraws {
    tier: String,
    /// The instance groups and instances drawn.
    drawn: [usize; 2],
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
        broken: *counts.get(2).filter(|_| counts.len() == 3)?,
    })
}

#[test]
fn parse_venue_draws_reads_the_scene_line() {
    let line = "  19.711 qml: replay venue ski draws medium: 10 instanced groups, 106 \
                instances drawn; 0 broken";
    assert_eq!(
        parse_venue_draws(line, "ski"),
        Some(VenueDraws {
            tier: "medium".to_owned(),
            drawn: [10, 106],
            broken: 0,
        })
    );
    assert_eq!(parse_venue_draws(line, "bike"), None);
    assert_eq!(
        parse_venue_draws(&line.replace("; 0 broken", ""), "ski"),
        None,
        "a short count list must not parse"
    );
}

/// The draw check fails a walk that did not draw each tier of its profile.
#[test]
fn venue_draws_require_every_tier_the_profile_visits() {
    let log = "replay venue ski draws medium: 10 instanced groups, 106 instances drawn; 0 broken";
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

/// Examines the venue draw inventory against the vendored contract of each
/// tier. The counts of the plan prove nothing, because the scene can log
/// them while it instances no group.
/// - Each venue load (`loads`) has its draws line, and no group is broken.
/// - The walk drew each tier in `tiers`.
/// - The drawn groups and instances are the instancing of the contract.
///
/// A group is drawn if its Model has the table of the group and is visible.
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
            draws.drawn,
            [groups.len(), instances],
            "the drawn groups must be the contract's instancing, {context}"
        );
    }
}

/// Examines the titles of the macOS application menu in each language. The
/// walk reads them from the `MAC_APPLICATION_MENU` context after each
/// language switch, as the Cocoa plugin does. The "Preferences..." title of
/// the app must win, and `qtbase_<lang>.qm` must translate About and Quit.
///
/// The walk logs each title percent-encoded, because Qt on Windows writes
/// its log in the ANSI code page.
fn assert_app_menu_titles(combined: &str) {
    for entry in &macos_app_menu::APP_MENU {
        let prefix = format!("gate app menu {}: ", entry.language);
        let lines: Vec<&str> = combined
            .lines()
            .filter_map(|line| line.split_once(&prefix).map(|(_, rest)| rest))
            .collect();
        // English two times: at start-up and after the switch from Japanese.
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
                // A Qt translation proves that `qtbase_<lang>.qm` loaded.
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

/// The Qt key names in the tooltips follow a language switch. A `Shortcut`
/// does not signal a language change. Thus the walk logs the shortcut text
/// of the Back button and the `nativeText` of Escape, which must agree.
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
    // macOS writes the key as a glyph in each language.
    if seen["en"] == "Esc" {
        assert_ne!(
            seen["fr"], seen["en"],
            "Escape's name did not follow the switch to French: qtbase_fr.qm did not load"
        );
    }
}

/// The assertions of the shell walk. Each profile but `captures` runs them.
/// The check of the colour decode of `MapMaterial` (steps 20 and 21,
/// `backend/srgb_probe.rs`): the full and the quick walk measure it once
/// where Quick 3D draws and the walk saves grabs.
fn assert_srgb_probe(combined: &str, profile: Profile, quick3d: bool) {
    let lines: Vec<&str> = combined
        .lines()
        .filter(|line| line.contains("gate srgb probe: "))
        .collect();
    let failed: Vec<&&str> = lines
        .iter()
        .filter(|line| line.contains("FAILED"))
        .collect();
    assert!(
        failed.is_empty(),
        "the sRGB decode of MapMaterial differs from PrincipledMaterial:\n{}\n\napp log:\n{}",
        lines.join("\n"),
        common::gate_log_lines(combined)
    );
    let walked = matches!(profile, Profile::Full | Profile::Quick)
        && std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_some();
    if walked && quick3d {
        assert!(
            lines
                .iter()
                .filter(|line| line.contains("gate srgb probe: ok"))
                .count()
                == 1,
            "the walk must measure the sRGB decode once (\"gate srgb probe: ok\"); it logged:\n{}\n\napp log:\n{}",
            lines.join("\n"),
            common::gate_log_lines(combined)
        );
    }
}

fn assert_shell_walk(combined: &str, quick: bool, log_dir: &Path) {
    assert_log_and_keychain_lines(combined, log_dir);
    assert!(
        combined.contains("gate i18n en: Dashboard"),
        "translations did not load (qsTrId fell back to ids)\noutput:\n{combined}"
    );
    assert!(
        combined.contains(
            "gate i18n plural: Live sync has failed 1 time in a row | \
             Live sync has failed 2 times in a row"
        ),
        "a count did not select its numerus form\noutput:\n{combined}"
    );
    assert!(
        combined.contains("gate i18n zh:") && !combined.contains("gate i18n zh: nav.dashboard"),
        "live language switch to zh did not retranslate\noutput:\n{combined}"
    );
    // The replay quality control uses the catalogue ids, not English literals.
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
    // A language switch replaces the model of the control. The picker must
    // keep the stored tier (High).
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
    // A member without registration reads as `undefined` with no QML
    // warning, thus only this check finds it.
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
    // The gate timer must drop a tick that fires while a step runs, because
    // the key contracts process events.
    assert!(
        combined.contains("gate tick re-entrancy: ok")
            && !combined.contains("gate tick re-entrancy: FAILED"),
        "the gate timer let a tick run inside another\noutput:\n{combined}"
    );

    // Settings that open over a replay close it. Replay must then open
    // again, not be refused as already presented (block reason 4).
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

    // Each Tab emits `editingFinished`, and `setDateRange` resets the list
    // model while the view calls `roleNames()`. The app must not abort.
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

    // In a medium window the sidebar is a drawer, and a selected workout
    // closes it.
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

#[test]
fn shell_walk_produces_no_qml_runtime_errors() {
    // The directory is git-ignored. If it does not exist, each `grabToImage`
    // save fails and the walk continues.
    if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR") {
        std::fs::create_dir_all(&dir).expect("create screenshot directory");
        remove_stale_captures(Path::new(&dir));
    }
    let profile = gate_profile();
    let quick = profile == Profile::Quick;
    // The captures and bench profiles run no shell screen.
    let bench = profile == Profile::Bench;
    let shell = !bench && profile != Profile::Captures;
    let mut command = Command::new(env!("CARGO_BIN_EXE_rowplay-app"));
    command
        .env("ROWPLAY_SMOKE_GATE", "1")
        .env("QT_MESSAGE_PATTERN", MESSAGE_PATTERN)
        // On Windows, Qt sends the log to `OutputDebugString` when stderr is
        // a pipe.
        .env("QT_FORCE_STDERR_LOGGING", "1")
        // The mock sync client and an in-memory token store: the walk uses no
        // network and no keychain.
        .env("ROWPLAY_SYNC_MOCK", "1")
        .env("LANG", "C.UTF-8")
        // A QtTest helper outside the QML module of the app sends real key
        // events.
        .env("ROWPLAY_GATE_KEYS_QML", gate_keys_url())
        // The scan of `qml/` makes the member checklist, thus no manual list is
        // necessary.
        .env(
            "ROWPLAY_GATE_MEMBER_CHECK",
            referenced_members()
                .into_iter()
                .collect::<Vec<_>>()
                .join(","),
        );
    // Keep a platform that the caller sets. The default is offscreen, where
    // Qt Quick 3D draws nothing, thus the bench takes the platform's own.
    if !bench && std::env::var_os("QT_QPA_PLATFORM").is_none() {
        command.env("QT_QPA_PLATFORM", "offscreen");
    }
    // With vsync, the frame time includes the wait for the display.
    if bench && std::env::var_os("QSG_NO_VSYNC").is_none() {
        command.env("QSG_NO_VSYNC", "1");
    }
    // The timestamps of the GPU, for the `gpu` figures of the bench.
    if bench && std::env::var_os("QSG_RHI_PROFILE").is_none() {
        command.env("QSG_RHI_PROFILE", "1");
    }
    // Hermetic: the walk must not touch the real data of the developer.
    let temp = std::env::temp_dir().join(format!("rowplay-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    command.env("ROWPLAY_DATA_DIR", &temp);
    let output = command.output().expect("launch rowplay-app in gate mode");
    let log_file = std::fs::read_to_string(temp.join("logs").join("rowplay-qt.log"));
    let _ = std::fs::remove_dir_all(&temp);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    // `console.log` can go to stdout or stderr.
    let combined = format!("{stdout}\n{stderr}");
    // Save the log and the timing before an assertion can fail.
    if let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_ARTIFACT_DIR") {
        std::fs::create_dir_all(&dir).expect("create artifact directory");
        std::fs::write(Path::new(&dir).join("gate-log.txt"), &combined).expect("save the gate log");
    }
    let (timing, entry) = walk_timing(&combined, profile.name());
    eprintln!("{timing}");
    if let Some(entry) = entry
        && entry > ENTRY_BUDGET_SECONDS
    {
        eprintln!(
            "::warning title=Replay entry over budget::the first replay entry took \
                 {entry:.1} s, over the {ENTRY_BUDGET_SECONDS:.0} s llvmpipe budget \
                 (docs/roadmap.md); informational, not a failure"
        );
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
    // The walk logs "gate capture REFUSED <name>: <why>" for a grab that is
    // transparent, flat or the frame of the sport before, and the app exits
    // with status 3. Report the refusal before the status.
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
    // Where Quick 3D draws, the check must run on each replay capture. The
    // bench takes none.
    let quick3d = quick3d_functional(&combined);
    if quick3d && !bench && std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_some() {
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
    assert_srgb_probe(&combined, profile, quick3d);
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
    if bench {
        assert_bench(&combined, quick3d);
        return;
    }
    if shell {
        assert_shell_walk(&combined, quick, &temp.join("logs"));
    }

    // The equipment inventory, after each `applySceneRules`. The expected
    // counts come from the anchor table of the V3 contract, because the
    // oracle must be external to the app.
    //
    //   RowErg:  1 boat + its hull + 2 oars + 2 blades + 1 seat = 7
    //   SkiErg:  2 skis + 2×3 pole-parts                        = 8
    //   BikeErg: 1 frame + 1 drivetrain + 2 wheels               = 4
    //
    // The wake starts at the hull, which is the Model of the boat.
    let expected_equipment: [(&str, usize); 3] = [("row", 7), ("ski", 8), ("bike", 4)];
    for (sport, expected) in expected_equipment {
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

    // The finger grip contacts, after each `applySceneRules`.
    assert!(
        !combined.contains("replay grip FAILED"),
        "a sport's finger helpers did not resolve\n\napp log:\n{}",
        common::gate_log_lines(&combined)
    );
    // The quick profile loads only the rower.
    let sports: &[&str] = if quick {
        &["row"]
    } else {
        &["row", "ski", "bike"]
    };
    // The expected count is the closure of the athlete on the grip surfaces
    // of the drawn equipment (`the_grip_seats_the_recorded_digits` in
    // `athlete_body.rs`). The RowErg seats all five digits of each hand. The
    // SkiErg and BikeErg seat the four fingers and no thumb. The SkiErg
    // thumb wraps the front of the grip and rests near the backs of the
    // index and middle fingers, 20 mm off them on the skin: not seated. The
    // BikeErg thumb does not touch the drop ("Thumbs" and "Open work" in
    // docs/athlete.md). A count does not prove contact of the deformed skin.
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
    // The texture sets for each tier, from the payload table of
    // `assets/replay/environments/README.md`.
    let expected_textures: [(&str, [usize; 4]); 3] = [
        ("row", [0, 0, 0, 0]),
        ("ski", [0, 0, 1, 1]),
        ("bike", [0, 0, 0, 0]),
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

    // The venue inventory. The oracle is the vendored contracts, by sport
    // and tier. A venue that does not load must fail the gate.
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
    // The rower and the BikeErg have no baked venue: the authored assets
    // draw their scenes (`assets/replay/venues/README.md`).
    for (sport, tag) in [("rower", "row"), ("bike", "bike")] {
        assert!(
            !combined.contains(&format!("replay venue {tag}")),
            "the {sport} loaded a baked venue\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
    }
    {
        let (sport, tag) = ("skierg", "ski");
        let expected = venue_inventory(sport);
        let needle = format!("replay venue {tag}:");
        let lines: Vec<&str> = combined
            .lines()
            .filter(|line| line.contains(&needle))
            .collect();
        assert!(
            quick || !lines.is_empty(),
            "no venue log for {sport}; the walk must load a venue per sport\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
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
        // The full walk puts the SkiErg through all four tiers. The captures
        // walk loads it at Medium, and the quick walk only the rower, which
        // has no venue.
        let tiers: &[&str] = match profile {
            Profile::Full => &["low", "medium", "high", "ultra"],
            _ if quick => &[],
            _ => &["medium"],
        };
        assert_venue_draws(&combined, &venue_dir, sport, tag, lines.len(), tiers);
    }

    // A scheme change on the rower reaches the generated SkiErg materials
    // (`gateVenueSchemeChange`, step 57 of the full walk).
    if matches!(profile, Profile::Full) {
        let report = combined
            .lines()
            .find_map(|line| line.split("gate venue scheme: ").nth(1))
            .unwrap_or("");
        let counts: Vec<usize> = report
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|part| part.parse().ok())
            .collect();
        assert!(
            matches!(counts.as_slice(), [total, two_tone, 0] if *total > 0 && *two_tone > 0),
            "the SkiErg venue did not follow the scheme change: {report:?}\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );
    }

    // The venue texture counts: the number of texture bindings in the
    // contract of the tier. Low binds none, and only the Ultra contracts
    // have normal bindings (`assets/replay/environments/README.md`).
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
    {
        let (sport, tag) = ("skierg", "ski");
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

    // The replay capture of each sport must be a real render. Keep this in
    // the same test as the walk: a different `#[test]` runs at the same
    // time and reads the directory too early. Only where Qt Quick 3D draws.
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
            common::assert_rendered(width, height, &pixels, &label);
        }
    }

    // The verdict of the ghost race names the rival by date and distance
    // (demo 1002: 5000 m on 24 May 2026), with one unit. Only the full walk
    // races a ghost.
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

    // The velodrome ghost framing (`camera::GHOST_FRAME_ENGAGE`): the walk
    // probes the demo race of the BikeErg (1004 against 1016) through seeks
    // and logs `<lap gap>:<framed>` fields. The framing must hold only
    // inside the release gap, must not engage past the engage gap, and the
    // probe must see both states. Only the full walk probes it.
    if profile == Profile::Full {
        use rowplay_viewmodel::replay::camera::{GHOST_FRAME_ENGAGE, GHOST_FRAME_RELEASE};
        let report = combined
            .lines()
            .find_map(|line| {
                line.split_once("gate velodrome camera: ")
                    .map(|(_, v)| v.trim_end())
            })
            .unwrap_or_else(|| {
                panic!(
                    "the walk logged no velodrome camera probe\n\napp log:\n{}",
                    common::gate_log_lines(&combined)
                )
            });
        let mut seen = [false; 2];
        for field in report.split_whitespace() {
            let (gap, framed) = field
                .split_once(':')
                .unwrap_or_else(|| panic!("a probe field has no colon: {report}"));
            let gap: f64 = gap
                .parse()
                .unwrap_or_else(|_| panic!("a probe gap is not a number: {report}"));
            let framed = framed == "1";
            seen[usize::from(framed)] = true;
            if framed {
                assert!(
                    gap <= GHOST_FRAME_RELEASE,
                    "the pair is framed with the ghost {gap} m away along the lap: {report}"
                );
            } else {
                assert!(
                    gap > GHOST_FRAME_ENGAGE,
                    "the rider is alone with the ghost {gap} m away along the lap: {report}"
                );
            }
        }
        assert!(
            seen[0] && seen[1],
            "the probe must frame the pair and release it: {report}"
        );
    }

    // The reflection roles of the BikeErg scene (`gateReflectionReport`):
    // each model of the hall but the track and the infield, the athletes
    // and the equipment receive the light of the hall probe, the track and
    // the infield do not (a shaded CustomMaterial receiver drew dark into
    // the cube), and no visible model that moves is in its cube. Only the
    // full walk logs them.
    if profile == Profile::Full {
        let report = combined
            .lines()
            .find_map(|line| {
                line.split_once("gate reflections bike: ")
                    .map(|(_, v)| v.trim_end())
            })
            .unwrap_or_else(|| {
                panic!(
                    "the walk logged no reflection roles\n\napp log:\n{}",
                    common::gate_log_lines(&combined)
                )
            });
        let count = |key: &str| -> u32 {
            report
                .split_whitespace()
                .find_map(|field| field.strip_prefix(key)?.parse().ok())
                .unwrap_or_else(|| panic!("`{report}` has no {key}"))
        };
        assert!(
            count("receivers=") > 0 && count("movers=") > 0,
            "the reflection check found no models: {report}"
        );
        assert_eq!(
            count("faults="),
            0,
            "a model of the BikeErg scene has an incorrect reflection role: {report}"
        );
    }

    // The water effects are Qt Quick 3D Particles with the budgets of the
    // quality tier. Qt draws the window again on each frame while a
    // `ParticleSystem3D` exists. Thus one exists only while the replay plays
    // and for 1 s after. The system has the Ultra budget, because Qt resets
    // a particle whose `maxAmount` changes.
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
        // The water walk plays the rower and a rival through a catch.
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
        // Each wake starts below the stern of its hull as the scene draws
        // it: on the centre line, `row_equipment::HULL_STERN` astern of the
        // rig origin, which the stroke surge moves along the lane, and
        // `water::WAKE_HEIGHT` above the water. The wake is on the water,
        // thus the heave and the pitch of the hull do not change its height.
        // Where Qt Quick 3D does not draw, the hull has no bounds.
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
        let number_in = |line: &str, key: &str| -> f64 {
            line.split(", ")
                .find_map(|part| part.strip_prefix(key))
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or_else(|| panic!("no `{key}number` in {line:?}"))
        };
        let sterns: &[(&str, &str)] = if quick3d {
            &[("wake at ", "surge "), ("ghost wake at ", "ghost surge ")]
        } else {
            &[]
        };
        for (key, surge) in sterns {
            let [x, y, z] = at_in(&walk, key);
            let surge = number_in(&walk, surge);
            assert!(
                x.abs() < 0.01 && (z - HULL_STERN - surge).abs() < 0.01 && (y - 0.02).abs() < 5e-4,
                "the {key}{x},{y},{z} is not below the hull's stern ({HULL_STERN} m astern of \
                 the rig at {surge} m, on the centre line, 0.02 m over the water): {walk:?}"
            );
        }
        // The catch spray has the speed of the blade through the water at
        // its entry (`water::blade_entry_speed`). That is the speed of the
        // blade about the pin and the hull speed together: no less than the
        // part of the turn away from the boat at a slow rate (20 spm), and
        // no more than the turn at a fast rate (40 spm) and the hull speed
        // of a fast single (6 m/s) together. It is not the constant of the
        // SkiErg pole, which is in that range. The backend test
        // `the_spray_has_the_speed_of_the_blade_entry_or_of_the_pole` has
        // the value for the hull speed and the drive time of a frame.
        {
            use rowplay_geometry::stroke_model::rower_drive_share;
            use rowplay_viewmodel::replay::water::{
                BLADE_LEVER, ENTRY_OAR_ANGLE, ENTRY_OAR_RATE, POLE_SPRAY_SPEED,
            };
            let turn =
                |rate: f64| ENTRY_OAR_RATE / (60.0 / rate * rower_drive_share(rate)) * BLADE_LEVER;
            let (least, most) = (turn(20.0) * ENTRY_OAR_ANGLE.sin(), turn(40.0) + 6.0);
            let spray = number_in(&walk, "spray speed ");
            assert!(
                (least..most).contains(&spray) && (spray - POLE_SPRAY_SPEED).abs() > 0.01,
                "the spray speed {spray} m/s is not that of a blade entry ({least:.3} m/s to \
                 {most:.3} m/s, and not the {POLE_SPRAY_SPEED} m/s of the pole): {walk:?}"
            );
        }
        // The walk pauses in the middle of the drive with the mist on. The two
        // blade leaves are then below the water plane (y < 0).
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
        if let Err(fault) = check_idle(&report("idle")) {
            panic!("{fault}");
        }
        // The SkiErg plays through a pole plant. The counts start at the end of
        // the rower walk.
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
        // The skier has no hull. Its trail starts on the lane 1.6 m behind the
        // skier (`water::WAKE_OFFSET_OTHER`), whom the surge of the stroke
        // moves along the lane, 0.02 m above the snow.
        let [x, y, z] = at_in(&ski, "wake at ");
        let ski_surge = ski
            .split(", ")
            .find_map(|part| part.strip_prefix("surge "))
            .and_then(|value| value.trim().parse::<f64>().ok())
            .unwrap_or_else(|| panic!("no surge in {ski:?}"));
        assert!(
            x.abs() < 0.01 && (z + 1.6 - ski_surge).abs() < 0.01 && (y - 0.02).abs() < 0.001,
            "the SkiErg's trail {x},{y},{z} does not start 1.6 m behind the skier on the lane: {ski:?}"
        );
        // Compare the mid-drive capture with its twin without the particles.
        // Random particles have no pixel bound, thus this is a minimum. Only
        // with a real GPU backend.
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
            common::assert_rendered(width, height, &pixels, "water-ski-plant");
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

    // The shadow of the key light. Only High and Ultra cast shadows, thus
    // the walk grabs each sport at those tiers with and without the shadow.
    // The offscreen QPA does not render `View3D` content, thus this runs
    // only with a real GPU backend. The venue draw and corrective shape
    // checks below have the same conditions.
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
        // Write to the stream directly: the harness captures `eprintln!`.
        use std::io::Write as _;
        let _ = writeln!(
            std::io::stderr(),
            "pixel checks skipped (shadow, venue draw, corrective shapes): {}",
            unmet.join(", ")
        );
    }
    if profile == Profile::Full
        && quick3d
        && std::env::var("QSG_RHI_BACKEND").is_ok()
        && let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR")
    {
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
        // The least part of the capture that the shadow of the athlete and
        // the equipment must darken. The twin has all other shadows, thus a
        // shadow of the venue or the scenery does not count. Each floor is
        // approximately half of the measured part: 0.6 % for the rower and
        // the boat, 0.8 % for the skier and the poles, 0.5 % for the rider
        // and the bike, whom the camera sees from 5.4 m.
        //
        // The least part of their luminance that those pixels must lose.
        // The rower's shadow is on the rower in the overcast light, and it
        // takes 5.5 % to 5.7 %, thus its limit is 3 %. The skier (8 %) and
        // the rider (17 %) keep 5 %.
        for (case, min_area, min_loss) in [
            ("row-high", 0.003, 0.03),
            ("row-ultra", 0.003, 0.03),
            ("ski-high", 0.005, 0.05),
            ("ski-ultra", 0.005, 0.05),
            ("bike-high", 0.0025, 0.05),
            ("bike-ultra", 0.0025, 0.05),
        ] {
            let (name, twin) = (
                format!("replay-{case}"),
                format!("replay-{case}-athlete-unshadowed"),
            );
            let (shadowed, unshadowed) = (read(&name), read(&twin));
            let (width, height, with) = common::parse_ppm(&shadowed);
            let (twin_width, twin_height, without) = common::parse_ppm(&unshadowed);
            assert_eq!(
                (width, height),
                (twin_width, twin_height),
                "the shadow check's twins of {case} differ in size"
            );
            common::assert_rendered(width, height, &with, &name);
            // A black shadowed viewport looks like a strong shadow. Thus the
            // two viewports must render first.
            common::assert_viewport_rendered(width, height, &with, &name);
            common::assert_viewport_rendered(width, height, &without, &twin);
            common::assert_shadows(width, height, &with, &without, min_area, min_loss, &name);
        }

        // The instanced draws of the venue. The SkiErg venue draws its
        // groups. The authored assets replace those of the rower.
        let (drawn, hidden) = (read("replay-ski"), read("replay-ski-uninstanced"));
        let (width, height, with) = common::parse_ppm(&drawn);
        let (twin_width, twin_height, without) = common::parse_ppm(&hidden);
        assert_eq!(
            (width, height),
            (twin_width, twin_height),
            "the venue draw check's twins differ in size"
        );
        common::assert_viewport_rendered(width, height, &with, "replay-ski");
        common::assert_viewport_rendered(width, height, &without, "replay-ski-uninstanced");
        common::assert_instanced_draws(
            width,
            height,
            &with,
            &without,
            common::INSTANCED_DRAW_MIN_PX,
            "replay-ski",
        );
        assert!(
            combined.contains("replay venue instanced draws hidden: "),
            "the venue draw check's twin hid nothing\n\napp log:\n{}",
            common::gate_log_lines(&combined)
        );

        // ADR 0025: the same SkiErg frame with the shoulder shapes forced.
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
            &with,
            &shaped,
            &common::shape_region(&combined, "replay-ski-shapes"),
            common::CORRECTIVE_SHAPES_MIN_PX,
            "replay-ski",
        );

        // The same on the rower at the chase camera, whose smaller athlete
        // draws a coarser level still. Not on the frame with the rival: at
        // 1:1 that frame holds two lanes 12.5 m apart (ADR 0030).
        let (posed, forced) = (read("replay-row"), read("replay-row-shapes"));
        let (width, height, with) = common::parse_ppm(&posed);
        let (twin_width, twin_height, shaped) = common::parse_ppm(&forced);
        assert_eq!(
            (width, height),
            (twin_width, twin_height),
            "the rower's corrective shape check's twins differ in size"
        );
        common::assert_viewport_rendered(width, height, &with, "replay-row");
        common::assert_corrective_shapes_draw(
            width,
            height,
            &with,
            &shaped,
            &common::shape_region(&combined, "replay-row-shapes"),
            common::CORRECTIVE_SHAPES_ROWER_MIN_PX,
            "replay-row",
        );

        // The levels of detail of the athlete (build.rs). The walk draws
        // one paused frame as the scene sets it up, and again with one
        // athlete at full detail. The difference is what the levels of
        // that athlete save. At the chase camera the athlete, the ghost
        // and their reflection draw coarser meshes. The close-up lens
        // draws the full meshes. A state with no drawn frame logs
        // `failed` and fails the gate.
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

    // With `ROWPLAY_PHASE_SHOTS=1` the walk captures catch, mid-drive,
    // finish and mid-recovery for each sport at fixed stroke fractions.
    if !quick
        && quick3d
        && std::env::var("ROWPLAY_PHASE_SHOTS").is_ok()
        && let Some(dir) = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR")
    {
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
                common::assert_rendered(width, height, &pixels, &name);
                // On macOS with Metal, `grabToImage` gives a black viewport
                // (docs/qt-bridges-notes.md), and the sidebar makes the
                // whole-window check pass.
                if std::env::var("QSG_RHI_BACKEND").is_ok() {
                    common::assert_viewport_rendered(width, height, &pixels, &name);
                }
            }
        }
        // With the close-ups on, each rower shot has a twin that shows
        // the two blades.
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
                common::assert_rendered(width, height, &pixels, &name);
                if std::env::var("QSG_RHI_BACKEND").is_ok() {
                    common::assert_viewport_rendered(width, height, &pixels, &name);
                }
            }
        }
    }

    // The blade leaves of the rower as rendered. Each rower grab logs them.
    if std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT_DIR").is_some() {
        // The captures profile skips the grabs for each sport (from step 54).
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

/// One blade leaf from a `gate blades <grab>:` line (`gateBladeReport` in
/// `ReplayScene`): the node as rendered and the frame values that
/// `placeLeaf7` composed. Quaternions are x, y, z, w.
struct BladeLeaf {
    rendered: [f64; 4],
    scale: [f64; 3],
    frame: [f64; 4],
    roll_degrees: f64,
    sign: f64,
    /// The origin of the leaf in metres. The water plane is y = 0.
    position: [f64; 3],
}

/// Checks the `gate water idle:` line of a paused replay: the particle system
/// unloads 1 s after the pause, and then the application stops drawing.
///
/// The harness counts the started frames from two times:
///
/// - Since the unload, at least one frame must start: the frame that removes
///   the particles. It also shows that the count operates in this walk.
/// - Since the settle, two frames can start at most: that same frame, and one
///   that Qt asks for after it advances an animation
///   (`QSGThreadedRenderLoop::polishAndSync`). The settle ends when the system
///   is unloaded and the frames that the scene draws after each pause
///   (`settle` in `ReplayScene.qml`) are done.
///
/// Zero frames since the settle are correct. When the system unloads before
/// the last frame of the pause, that frame removes the particles. And when Qt
/// finds that vsync does not operate, as with Xvfb, it advances the animations
/// from a timer and does not ask for the second frame.
///
/// Thus the second bound alone can miss one stray frame. The harness also
/// counts the frames that start after the settled scene was quiet, and none is
/// correct.
///
/// The bounds are numbers of frames, thus they are the same on a slow
/// renderer.
fn check_idle(line: &str) -> Result<(), String> {
    let parsed = line.strip_prefix("idle, unloaded ").and_then(|rest| {
        let (when, rest) = rest.split_once(", frames since the unload ")?;
        let (unload, rest) = rest.split_once(", since the settle ")?;
        let (settle, rest) = rest.split_once(", strays ")?;
        let (strays, _) = rest.split_once(';')?;
        let count = |text: &str| text.parse::<u32>().ok();
        Some((when, count(unload)?, count(settle)?, count(strays)?))
    });
    let Some((when, since_unload, since_settle, strays)) = parsed else {
        return Err(format!(
            "a paused replay does not stop drawing, or keeps its particle system: {line:?}"
        ));
    };
    let in_time = when == "before the hold"
        || when
            .strip_prefix("after ")
            .and_then(|rest| rest.strip_suffix(" ms"))
            .and_then(|ms| ms.parse::<u32>().ok())
            .is_some_and(|ms| ms < 2400);
    if !in_time {
        return Err(format!(
            "a paused replay unloads its particle system too late: {line:?}"
        ));
    }
    if !line.contains(", system none,") {
        return Err(format!(
            "a paused replay keeps its particle system: {line:?}"
        ));
    }
    if since_unload == 0 {
        return Err(format!(
            "no frame removed the particles of a paused replay, or the frame count does not \
             operate: {line:?}"
        ));
    }
    if since_settle > 2 || strays > 0 {
        return Err(format!(
            "a paused replay must draw 2 frames at most after it settles, and no stray: {line:?}"
        ));
    }
    Ok(())
}

#[test]
fn a_paused_replay_is_idle_after_two_frames_at_most() {
    let line = |when: &str, unload: u32, settle: u32, strays: u32| {
        format!(
            "{when}, frames since the unload {unload}, since the settle {settle}, \
             strays {strays}; on true, \
             per catch 7, system none, catches 1"
        )
    };
    for (when, unload, settle) in [
        ("idle, unloaded after 1131 ms", 1, 1),
        ("idle, unloaded after 1131 ms", 2, 2),
        // The unload came before the last frame of the settle.
        ("idle, unloaded after 219 ms", 1, 0),
        ("idle, unloaded after 0 ms", 4, 0),
        // A slow capture: the scene was idle before the hold.
        ("idle, unloaded before the hold", 2, 0),
    ] {
        assert_eq!(check_idle(&line(when, unload, settle, 0)), Ok(()));
    }
    for (when, unload, settle, strays) in [
        // One stray frame, which the bound of two frames does not find.
        ("idle, unloaded after 319 ms", 2, 2, 1),
        // The count does not operate.
        ("idle, unloaded after 219 ms", 0, 0, 0),
        ("idle, unloaded before the hold", 0, 0, 0),
        ("idle, unloaded after 1131 ms", 3, 3, 0),
        ("idle, unloaded before the hold", 5, 3, 0),
        ("idle, unloaded after 2400 ms", 2, 2, 0),
        ("not idle, unloaded before the hold", 1, 0, 0),
        ("not idle, unloaded after 1131 ms", 2, 2, 0),
        ("not idle, not unloaded", 1, 0, 0),
    ] {
        let bad = line(when, unload, settle, strays);
        assert!(check_idle(&bad).is_err(), "{bad} must fail");
    }
    let kept = line("idle, unloaded after 1131 ms", 2, 2, 0)
        .replace("system none", "system allocated 52/52/112");
    assert!(check_idle(&kept).is_err());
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

/// Examines the blade roll in each `gate blades <grab>:` line of `grabs`.
///
/// The rotation of each leaf is the oar-rig quaternion of the frame, then
/// `sign · roll` about the x of the leaf (the shaft). The left leaf has sign
/// −1 (`equipment::BLADE_ROLL_SIGNS`), and its mesh is the mirror image in z
/// of the right one. No fixture pins the signs (ADR 0020), thus the
/// shots examine them:
/// - at mid-drive (roll 90°) the drive face (+y) is level and points to the
///   stern (+z), and the long edge points down;
/// - at mid-recovery (roll 0°) the face points up.
fn assert_blade_roll(combined: &str, grabs: &[&str]) {
    // Rendered quaternions go through f32 (the frame and `QQuaternion`).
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
            // The sign is also the side of the long edge of the mesh in z.
            let (sign, scale) = (if left { -1.0 } else { 1.0 }, [1.0; 3]);
            assert!(
                (leaf.sign - sign).abs() < f64::EPSILON && leaf.scale == scale,
                "{grab} {side}: roll sign {} and scale {:?}, expected {sign} and {scale:?}",
                leaf.sign,
                leaf.scale
            );
            let half = (leaf.sign * leaf.roll_degrees).to_radians() / 2.0;
            let expected = (DQuat::from_array(leaf.frame)
                * DQuat::from_xyzw(half.sin(), 0.0, 0.0, half.cos()))
            .to_array();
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
            // The ghost rows its own workout, at a different stroke point.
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
            let rendered = DQuat::from_array(leaf.rendered);
            let face = rendered * DVec3::Y;
            let edge = rendered * DVec3::new(0.0, 0.0, sign);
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

/// Examines the hull roll at the mid-drive shot. The two blades are buried
/// there, and the hull roll decreases by 80 %. The leaves are level in the
/// rig frame, thus the roll is `asin(Δy / span)`.
///
/// The limit of 0.0145 rad is above the largest damped roll in 54 buried
/// samples of the source (0.01446 rad). No fixture holds the samples
/// (ADR 0020).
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
