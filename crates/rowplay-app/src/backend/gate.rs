// SPDX-License-Identifier: GPL-3.0-or-later
//! The step sequence of the gate walk for each profile (CONTRIBUTING.md).
//! `GateHarness.qml` runs one step for each gate tick and gets the subsequent step
//! from [`next_step`], a pure function that a unit test can enumerate.
//!
//! The loop of the entry walk (302 → 299) and the work of each bench step
//! stay in `GateHarness.qml`.

use rowplay_viewmodel::replay::venue_runtime::VenueCasters;

/// The walk that the gate runs (`ROWPLAY_GATE_PROFILE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GateProfile {
    /// The full walk (the default).
    Full,
    /// The shell, the languages, the member check, the syncs and one replay
    /// load, then the steps from 200.
    Quick,
    /// The steps for the phase shots and their close-ups: start-up, the route
    /// to the replay, the rower load, the tier of the shots, steps 66 to 83
    /// and the teardown. CI runs it with a `full` walk that has the phase
    /// shots off.
    Captures,
    /// The measurement of the replay entry. After start-up, for each workout
    /// of [`entry_workouts`], the walk selects it, presses Replay, holds for
    /// the first frames and closes the replay. Use it with
    /// `ROWPLAY_REPLAY_TRACE`. It asserts nothing, thus the gate test does
    /// not run it.
    Entry,
    /// The replay bench: after start-up, steps 85 to 102 for the cases of
    /// `ROWPLAY_BENCH` (CONTRIBUTING.md, "The replay bench").
    Bench,
}

impl GateProfile {
    /// Returns the profile for an environment value. An unknown value gives
    /// the full walk. The gate test refuses unknown names before the launch.
    #[must_use]
    pub(crate) fn parse(value: Option<&str>) -> Self {
        match value {
            Some("quick") => Self::Quick,
            Some("captures") => Self::Captures,
            Some("entry") => Self::Entry,
            Some("bench") => Self::Bench,
            _ => Self::Full,
        }
    }

    /// Returns the name that the walk logs (`gate profile: …`).
    #[must_use]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Quick => "quick",
            Self::Captures => "captures",
            Self::Entry => "entry",
            Self::Bench => "bench",
        }
    }
}

/// Returns the demo workout that the entry walk opens for a sport name:
/// rower 1001, SkiErg 1003 and BikeErg 1004.
fn entry_workout(sport: &str) -> Option<i32> {
    match sport {
        "row" => Some(1001),
        "ski" => Some(1003),
        "bike" => Some(1004),
        _ => None,
    }
}

/// Returns the workouts that the entry walk opens, in order, from the sport
/// names in `ROWPLAY_GATE_ENTRY` (`row`, `ski`, `bike`, with commas). The
/// default opens each sport and then the rower again, with warm caches. The
/// function ignores unknown names.
#[must_use]
pub(crate) fn entry_workouts(value: Option<&str>) -> Vec<i32> {
    value
        .unwrap_or("row,ski,bike,row")
        .split(',')
        .filter_map(|name| entry_workout(name.trim()))
        .collect()
}

/// The bench cases, each with its step in `GateHarness.qml`. The step before the
/// first case of a sport (86, 91 and 96) loads that sport and its rival.
/// `bike-switch` switches the colour scheme two times on the BikeErg at
/// Ultra and logs the longest frame after each switch.
const BENCH_CASES: [(u32, &str); 13] = [
    (87, "row-low"),
    (88, "row-medium"),
    (89, "row-high"),
    (90, "row-ultra"),
    (92, "ski-low"),
    (93, "ski-medium"),
    (94, "ski-high"),
    (95, "ski-ultra"),
    (97, "bike-low"),
    (98, "bike-medium"),
    (99, "bike-high"),
    (100, "bike-ultra"),
    (101, "bike-switch"),
];

/// The parts of the replay scene that `ROWPLAY_REPLAY_HIDE` can turn off.
/// `ReplayScene.qml` has one `shows` call for each.
const REPLAY_LAYERS: [&str; 9] = [
    "venue",
    "course",
    "environment",
    "dressing",
    "water",
    "mirror",
    "shadows",
    "athlete",
    "ghost",
];

/// The names of a list with commas, without blanks and empty entries.
fn list(value: Option<&str>) -> impl Iterator<Item = &str> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// Returns the cases of `ROWPLAY_BENCH` in the order of the walk. No name
/// gives all the cases. An unknown name is an error, because a run that
/// silently measures something else misleads.
pub(crate) fn bench_cases(value: Option<&str>) -> Result<Vec<&'static str>, String> {
    let names: Vec<&str> = list(value).collect();
    let known = BENCH_CASES.map(|(_, case)| case);
    if let Some(unknown) = names.iter().find(|name| !known.contains(name)) {
        return Err(format!(
            "ROWPLAY_BENCH: unknown case {unknown:?}, use {}",
            known.join(", ")
        ));
    }
    Ok(known
        .into_iter()
        .filter(|case| names.is_empty() || names.contains(case))
        .collect())
}

/// Returns the layers of `ROWPLAY_REPLAY_HIDE`. An unknown name is an error.
pub(crate) fn hidden_layers(value: Option<&str>) -> Result<Vec<&'static str>, String> {
    list(value)
        .map(|name| {
            REPLAY_LAYERS
                .into_iter()
                .find(|&layer| layer == name)
                .ok_or_else(|| {
                    format!(
                        "ROWPLAY_REPLAY_HIDE: unknown layer {name:?}, use {}",
                        REPLAY_LAYERS.join(", ")
                    )
                })
        })
        .collect()
}

/// The key-light shadow settings that `ROWPLAY_BENCH_SHADOWS` replaces in a
/// bench walk, to measure them without a rebuild. `None` keeps the setting
/// of the tier.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShadowOverride {
    /// `csmNumSplits`, 0 to 3. The light has one cascade more.
    pub splits: Option<u8>,
    /// `shadowMapFar`, in m.
    pub far: Option<f64>,
    /// The index of the `softShadowQuality` value ([`SOFT_SHADOWS`]).
    pub soft: Option<usize>,
    /// The index of the `shadowMapQuality` value ([`SHADOW_MAPS`]).
    pub map: Option<usize>,
    /// `use32BitShadowmap`.
    pub depth32: Option<bool>,
    /// The venue meshes that cast.
    pub casters: Option<VenueCasters>,
}

/// The names of `soft`, in the order of `Light.softShadowQuality`.
const SOFT_SHADOWS: [&str; 6] = ["hard", "pcf4", "pcf8", "pcf16", "pcf32", "pcf64"];

/// The names of `map` (the size of the map in pixels), in the order of
/// `Light.shadowMapQuality`.
const SHADOW_MAPS: [&str; 5] = ["256", "512", "1024", "2048", "4096"];

impl ShadowOverride {
    /// The settings for the scene, which reads only the members that are
    /// present. `soft` and `map` are the Qt enumeration values.
    pub(crate) fn json(&self) -> serde_json::Value {
        let mut settings = serde_json::Map::new();
        let mut set = |key: &str, value: Option<serde_json::Value>| {
            if let Some(value) = value {
                settings.insert(key.to_owned(), value);
            }
        };
        set("splits", self.splits.map(Into::into));
        set("far", self.far.map(Into::into));
        set("soft", self.soft.map(Into::into));
        set("map", self.map.map(Into::into));
        set("depth32", self.depth32.map(Into::into));
        settings.into()
    }

    /// The settings as the bench logs them, in the form of the variable.
    pub(crate) fn text(&self) -> String {
        let casters = self.casters.and_then(|casters| {
            VenueCasters::NAMES
                .into_iter()
                .find_map(|(name, set)| (set == casters).then_some(name))
        });
        let entries: Vec<String> = [
            self.splits.map(|splits| format!("splits={splits}")),
            self.far.map(|far| format!("far={far}")),
            self.soft.map(|soft| format!("soft={}", SOFT_SHADOWS[soft])),
            self.map.map(|map| format!("map={}", SHADOW_MAPS[map])),
            self.depth32
                .map(|depth32| format!("depth={}", if depth32 { 32 } else { 16 })),
            casters.map(|casters| format!("casters={casters}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        entries.join(",")
    }
}

/// Returns the settings of `ROWPLAY_BENCH_SHADOWS`: a list of `key=value`
/// with commas. An unknown key or value is an error.
pub(crate) fn shadow_override(value: Option<&str>) -> Result<ShadowOverride, String> {
    let fault = |entry: &str, wanted: &str| {
        format!("ROWPLAY_BENCH_SHADOWS: {entry:?} is not correct, use {wanted}")
    };
    let index = |names: &[&str], entry: &str, value: &str| {
        names
            .iter()
            .position(|&name| name == value)
            .ok_or_else(|| fault(entry, &names.join(", ")))
    };
    let mut settings = ShadowOverride::default();
    for entry in list(value) {
        let (key, value) = entry
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
            .ok_or_else(|| fault(entry, "key=value"))?;
        match key {
            "splits" => {
                settings.splits = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|splits| *splits <= 3)
                        .ok_or_else(|| fault(entry, "0 to 3"))?,
                );
            }
            "far" => {
                settings.far = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|far: &f64| far.is_finite() && *far > 0.0)
                        .ok_or_else(|| fault(entry, "a distance in m above 0"))?,
                );
            }
            "soft" => settings.soft = Some(index(&SOFT_SHADOWS, entry, value)?),
            "map" => settings.map = Some(index(&SHADOW_MAPS, entry, value)?),
            "depth" => {
                settings.depth32 = Some(index(&["16", "32"], entry, value)? == 1);
            }
            "casters" => {
                settings.casters = Some(
                    VenueCasters::NAMES
                        .into_iter()
                        .find_map(|(name, casters)| (name == value).then_some(casters))
                        .ok_or_else(|| fault(entry, "all, structures, none"))?,
                );
            }
            _ => {
                return Err(fault(
                    entry,
                    "the keys splits, far, soft, map, depth, casters",
                ));
            }
        }
    }
    Ok(settings)
}

/// Returns the shadow settings of the bench. Only the bench profile reads
/// `ROWPLAY_BENCH_SHADOWS`: no other walk and no user build has it.
pub(crate) fn bench_shadows() -> Result<ShadowOverride, String> {
    let profile = GateProfile::parse(crate::backend::test_env("ROWPLAY_GATE_PROFILE").as_deref());
    if profile != GateProfile::Bench {
        return Ok(ShadowOverride::default());
    }
    shadow_override(crate::backend::test_env("ROWPLAY_BENCH_SHADOWS").as_deref())
}

/// Whether Qt Quick asks the QRhi for GPU timestamps, from the value of
/// `QSG_RHI_PROFILE`: an integer that is not zero, as
/// `QQuickGraphicsConfiguration` reads it. The application sets no graphics
/// configuration, thus the variable is the only source.
#[must_use]
pub(crate) fn gpu_timestamps(value: Option<&str>) -> bool {
    value
        .and_then(|value| value.trim().parse::<i64>().ok())
        .is_some_and(|value| value != 0)
}

/// The draw calls and the vertices of a view in one frame, as Qt Quick 3D
/// counts them (`View3D.renderStats`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewCounts {
    pub draws: u64,
    pub vertices: u64,
}

/// Returns the counts of the main view and of the mirror view as the end of
/// a `replay bench` line.
#[must_use]
pub(crate) fn bench_counts(main: ViewCounts, mirror: ViewCounts) -> String {
    format!(
        "draws main={} mirror={} vertices main={} mirror={}",
        main.draws, mirror.draws, main.vertices, mirror.vertices
    )
}

/// The switches that change the sequence of the walk.
#[derive(Clone, Debug)]
pub(crate) struct GateWalk {
    pub profile: GateProfile,
    /// `ROWPLAY_PHASE_SHOTS`: steps 66 to 83 (the phase shots).
    pub phase_shots: bool,
    /// The cases of the bench profile ([`bench_cases`]).
    pub cases: Vec<&'static str>,
}

impl GateWalk {
    /// Whether the bench walk passes over `step`: a case that is not
    /// selected, or the load of a sport with no selected case.
    #[must_use]
    fn skips(&self, step: u32) -> bool {
        let selected = |number: u32| {
            BENCH_CASES
                .iter()
                .any(|&(at, case)| at == number && self.cases.contains(&case))
        };
        match step {
            86 | 91 => !(step + 1..=step + 4).any(selected),
            96 => !(97..=101).any(selected),
            _ => BENCH_CASES.iter().any(|&(at, _)| at == step) && !selected(step),
        }
    }
}

/// The water steps, which the full walk does between steps 65 and 66:
///
/// - the rower and a rival, paused in the drive for `water-row-middrive`;
/// - the check that the paused replay presents no more frames;
/// - the same capture without the particles;
/// - the skier, paused after a pole plant for `water-ski-plant`.
pub(crate) const WATER_STEPS: std::ops::RangeInclusive<u32> = 110..=114;

/// Step numbers that have no step in `GateHarness.qml`, as first and last of each
/// run: the walk passes over them. A check of one screen's logic is a QML
/// test, not a gate step (CONTRIBUTING.md, "QML component tests").
pub(crate) const NO_STEP: &[(u32, u32)] = &[(14, 19), (24, 43), (46, 46), (230, 231)];

/// Whether `GateHarness.qml` has no step numbered `number`.
fn has_no_step(number: u32) -> bool {
    NO_STEP
        .iter()
        .any(|&(first, last)| (first..=last).contains(&number))
}

/// Returns the step after `step`, or `None` when the walk quits.
#[must_use]
pub(crate) fn next_step(walk: &GateWalk, step: u32) -> Option<u32> {
    let mut next = sequence_step(walk, step)?;
    while has_no_step(next) || walk.skips(next) {
        next = sequence_step(walk, next)?;
    }
    Some(next)
}

/// The number after `step` in the profile's sequence, a number in
/// [`NO_STEP`] included.
fn sequence_step(walk: &GateWalk, step: u32) -> Option<u32> {
    // The start and glide shots of the BikeErg and the RowErg (103 to 107)
    // and the rest of an interval workout (108, 109) follow the phase shots,
    // then the teardown (84).
    match step {
        83 if walk.phase_shots => return Some(103),
        103..=108 => return Some(step + 1),
        109 => return Some(84),
        _ => {}
    }
    if walk.profile == GateProfile::Full && step == 65 {
        return Some(*WATER_STEPS.start());
    }
    let next = if step == *WATER_STEPS.end() {
        66
    } else {
        step + 1
    };
    match walk.profile {
        // The last step of the quick walk is 229.
        GateProfile::Quick if step >= 229 => return None,
        // The quick walk does the teardown after the first replay capture (54).
        GateProfile::Quick if (55..84).contains(&next) => return Some(84),
        // Start-up (1), the workout for the replay (50), the route push (52),
        // the rower (53) and the tier of the shots (65).
        GateProfile::Captures if next == 2 => return Some(50),
        GateProfile::Captures if next == 51 => return Some(52),
        GateProfile::Captures if (54..65).contains(&next) => return Some(65),
        GateProfile::Captures if step >= 84 => return None,
        // Start-up, then select (300), press (301) and close (302). `GateHarness.qml`
        // sends 302 back to 299 while workouts remain.
        GateProfile::Entry => {
            return match step {
                1 | 299 => Some(300),
                300 | 301 => Some(next),
                _ => None,
            };
        }
        // Start-up, then the bench: its replay route (85), its cases and its
        // teardown (102).
        GateProfile::Bench => {
            return match step {
                1 => Some(85),
                85..=101 => Some(next),
                _ => None,
            };
        }
        _ => {}
    }
    if !walk.phase_shots && (66..84).contains(&next) {
        return Some(84);
    }
    // Steps 85 to 102 are the bench profile's.
    if next == 85 {
        return Some(200);
    }
    // The last step of the full walk is 246.
    if next > 246 {
        return None;
    }
    Some(next)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        GateProfile, GateWalk, NO_STEP, REPLAY_LAYERS, ShadowOverride, VenueCasters, ViewCounts,
        bench_cases, bench_counts, entry_workouts, gpu_timestamps, has_no_step, hidden_layers,
        next_step, shadow_override,
    };

    const SCENE: &str = include_str!("../../../../qml/RowPlay/Replay/ReplayScene.qml");

    fn shows(layer: &str) -> String {
        format!("replayRoot.shows(\"{layer}\")")
    }

    /// A layer, and the test for the type names of its components.
    type Kind = (&'static str, fn(&str) -> bool);

    /// Returns each object of a type that `wanted` accepts, from its type
    /// name to its closing brace.
    fn objects(wanted: fn(&str) -> bool) -> Vec<&'static str> {
        let mut found = Vec::new();
        let mut at = 0;
        for line in SCENE.split_inclusive('\n') {
            if let Some((name, _)) = line.trim_start().split_once(" {")
                && wanted(name)
            {
                let object = &SCENE[at..];
                let mut depth = 0;
                let end = object.find(|c| {
                    depth += match c {
                        '{' => 1,
                        '}' => -1,
                        _ => 0,
                    };
                    c == '}' && depth == 0
                });
                found.push(&object[..=end.expect("a closing brace")]);
            }
            at += line.len();
        }
        found
    }

    fn steps(profile: GateProfile, phase_shots: bool) -> BTreeSet<u32> {
        walk_steps(&GateWalk {
            profile,
            phase_shots,
            cases: Vec::new(),
        })
    }

    fn walk_steps(walk: &GateWalk) -> BTreeSet<u32> {
        let mut visited = BTreeSet::new();
        let mut step = Some(1);
        while let Some(current) = step {
            assert!(visited.insert(current), "step {current} visited twice");
            step = next_step(walk, current);
        }
        visited
    }

    fn range(from: u32, to: u32) -> BTreeSet<u32> {
        (from..=to).collect()
    }

    /// `numbers` without the numbers that have no step.
    fn with_steps(numbers: BTreeSet<u32>) -> BTreeSet<u32> {
        numbers
            .into_iter()
            .filter(|&number| !has_no_step(number))
            .collect()
    }

    /// The two CI walks together must run each step of the full walk with
    /// the phase shots on (CONTRIBUTING.md).
    #[test]
    fn the_two_ci_walks_cover_the_full_walk_with_phase_shots() {
        let whole = steps(GateProfile::Full, true);
        assert_eq!(
            whole,
            with_steps(
                &(&(&range(1, 84) | &range(103, 109)) | &range(110, 114)) | &range(200, 246)
            )
        );
        let split = &steps(GateProfile::Full, false) | &steps(GateProfile::Captures, true);
        assert_eq!(
            split,
            whole,
            "steps missing from both CI walks: {:?}",
            whole.difference(&split).collect::<Vec<_>>()
        );
    }

    /// The captures profile keeps the route push (52), the rower (53) and
    /// step 65, which sets the tier (Medium) of each phase shot.
    #[test]
    fn the_captures_walk_is_start_up_the_replay_and_the_shots() {
        let expected = &(&BTreeSet::from([1, 50, 52, 53]) | &range(65, 84)) | &range(103, 109);
        assert_eq!(steps(GateProfile::Captures, true), expected);
    }

    /// Only the full walk has the water steps, after the tier cycle.
    #[test]
    fn the_water_walk_follows_the_tier_cycle_in_the_full_walk() {
        let walk = GateWalk {
            profile: GateProfile::Full,
            phase_shots: false,
            cases: Vec::new(),
        };
        assert_eq!(next_step(&walk, 65), Some(110));
        assert_eq!(next_step(&walk, 113), Some(114));
        assert_eq!(next_step(&walk, 114), Some(84));
        let shots = GateWalk {
            phase_shots: true,
            ..walk
        };
        assert_eq!(next_step(&shots, 114), Some(66));
        assert!(!steps(GateProfile::Captures, true).contains(&110));
        assert!(!steps(GateProfile::Quick, false).contains(&110));
    }

    #[test]
    fn the_quick_walk_skips_the_replay_after_the_rower() {
        let expected = with_steps(&(&range(1, 54) | &BTreeSet::from([84])) | &range(200, 229));
        assert_eq!(steps(GateProfile::Quick, false), expected);
        assert_eq!(steps(GateProfile::Quick, true), expected);
    }

    /// No profile visits a number that has no step.
    #[test]
    fn no_profile_visits_a_number_without_a_step() {
        for profile in [GateProfile::Full, GateProfile::Quick, GateProfile::Captures] {
            for phase_shots in [false, true] {
                let visited = steps(profile, phase_shots);
                for &(first, last) in NO_STEP {
                    assert!(
                        (first..=last).all(|number| !visited.contains(&number)),
                        "{profile:?} visits a number of {first}-{last}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_entry_walk_is_start_up_and_the_press_cycle() {
        assert_eq!(
            steps(GateProfile::Entry, false),
            BTreeSet::from([1, 300, 301, 302])
        );
        let walk = GateWalk {
            profile: GateProfile::Entry,
            phase_shots: false,
            cases: Vec::new(),
        };
        assert_eq!(next_step(&walk, 299), Some(300));
    }

    #[test]
    fn entry_workouts_name_the_gate_demo_workouts() {
        assert_eq!(entry_workouts(None), [1001, 1003, 1004, 1001]);
        assert_eq!(entry_workouts(Some("bike")), [1004]);
        assert_eq!(entry_workouts(Some(" ski , nope,row")), [1003, 1001]);
        assert!(entry_workouts(Some("")).is_empty());
    }

    fn bench_walk(value: Option<&str>) -> BTreeSet<u32> {
        walk_steps(&GateWalk {
            profile: GateProfile::Bench,
            phase_shots: false,
            cases: bench_cases(value).expect("known cases"),
        })
    }

    #[test]
    fn the_bench_counts_name_each_view() {
        let main = ViewCounts {
            draws: 310,
            vertices: 870_354,
        };
        let mirror = ViewCounts {
            draws: 163,
            vertices: 415_023,
        };
        assert_eq!(
            bench_counts(main, mirror),
            "draws main=310 mirror=163 vertices main=870354 mirror=415023"
        );
    }

    #[test]
    fn the_bench_walk_is_start_up_and_the_bench_steps() {
        assert_eq!(bench_walk(None), &BTreeSet::from([1]) | &range(85, 102));
        assert_eq!(
            steps(GateProfile::Bench, true),
            BTreeSet::from([1, 85, 102])
        );
    }

    #[test]
    fn the_bench_filter_loads_only_the_selected_sports() {
        assert_eq!(
            bench_walk(Some("ski-ultra")),
            BTreeSet::from([1, 85, 91, 95, 102])
        );
        assert_eq!(
            bench_walk(Some(" bike-low , row-high,")),
            BTreeSet::from([1, 85, 86, 89, 96, 97, 102])
        );
        assert_eq!(
            bench_walk(Some("bike-switch")),
            BTreeSet::from([1, 85, 96, 101, 102])
        );
    }

    #[test]
    fn an_unknown_bench_case_or_layer_is_an_error() {
        assert!(bench_cases(Some("ski-ulta")).is_err());
        assert!(hidden_layers(Some("water,sky")).is_err());
        assert_eq!(
            hidden_layers(Some("water, mirror")),
            Ok(vec!["water", "mirror"])
        );
        assert_eq!(hidden_layers(None), Ok(Vec::new()));
    }

    #[test]
    fn the_shadow_override_reads_each_key() {
        assert_eq!(shadow_override(None), Ok(ShadowOverride::default()));
        assert_eq!(ShadowOverride::default().json(), serde_json::json!({}));
        let settings = shadow_override(Some(
            "splits=1, far=40,soft=pcf8,map=1024,depth=16,casters=structures",
        ))
        .expect("known settings");
        assert_eq!(settings.casters, Some(VenueCasters::Structures));
        assert_eq!(
            settings.text(),
            "splits=1,far=40,soft=pcf8,map=1024,depth=16,casters=structures"
        );
        // `soft` and `map` are the values of the Qt enumerations.
        assert_eq!(
            settings.json(),
            serde_json::json!({
                "splits": 1, "far": 40.0, "soft": 2, "map": 2, "depth32": false,
            })
        );
        assert_eq!(
            shadow_override(Some("soft=hard")).map(|s| s.json()),
            Ok(serde_json::json!({ "soft": 0 }))
        );
    }

    #[test]
    fn the_gpu_timestamps_follow_the_qt_variable() {
        assert!(gpu_timestamps(Some("1")));
        assert!(gpu_timestamps(Some(" 2 ")));
        for off in [None, Some("0"), Some(""), Some("on")] {
            assert!(!gpu_timestamps(off), "{off:?}");
        }
    }

    #[test]
    fn a_fault_in_the_shadow_override_is_an_error() {
        for fault in [
            "splits",
            "splits=4",
            "far=0",
            "far=inf",
            "soft=pcss",
            "map=1000",
            "depth=24",
            "casters=some",
            "bias=0.1",
        ] {
            assert!(shadow_override(Some(fault)).is_err(), "{fault}");
        }
    }

    /// The scene reads each member of the override, and falls back to its
    /// own setting.
    #[test]
    fn each_shadow_setting_is_wired_in_the_scene() {
        let all = shadow_override(Some("splits=0,far=1,soft=hard,map=256,depth=16"))
            .expect("known settings")
            .json();
        for key in all.as_object().expect("an object").keys() {
            assert!(
                SCENE.contains(&format!("benchShadows.{key} ??")),
                "ReplayScene.qml does not read the shadow setting {key:?}"
            );
        }
    }

    #[test]
    fn each_replay_layer_is_wired_to_a_scene_part() {
        for layer in REPLAY_LAYERS {
            assert!(
                SCENE.contains(&shows(layer)),
                "ReplayScene.qml has no part for the layer {layer:?}"
            );
        }
    }

    /// A wired name does not show that all its parts are wired: a new course
    /// or water component must have its layer too.
    #[test]
    fn each_course_and_water_component_has_its_layer() {
        let kinds: [Kind; 2] = [
            ("course", |name| name.ends_with("Course")),
            ("water", |name| name.starts_with("RowingWater")),
        ];
        for (layer, wanted) in kinds {
            let found = objects(wanted);
            assert!(!found.is_empty(), "no {layer} component");
            for object in found {
                assert!(
                    object.contains(&shows(layer)),
                    "not under the layer {layer:?}:\n{object}"
                );
            }
        }
    }

    #[test]
    fn profile_names_round_trip() {
        for profile in [
            GateProfile::Full,
            GateProfile::Quick,
            GateProfile::Captures,
            GateProfile::Entry,
            GateProfile::Bench,
        ] {
            assert_eq!(GateProfile::parse(Some(profile.name())), profile);
        }
        assert_eq!(GateProfile::parse(None), GateProfile::Full);
    }
}
