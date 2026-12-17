// SPDX-License-Identifier: GPL-3.0-or-later
//! Golden tests against the fixtures in `tests/fixtures/`: redacted Concept2
//! payloads with manual expectations, and the replay helpers. Sources:
//! `PROVENANCE.md` and ADR 0020.

#![warn(clippy::shadow_unrelated)]

use std::collections::BTreeMap;

use rowplay_core::analytics::duration_band;
use rowplay_core::concept2::{DetailResponse, StrokesResponse, assemble_detail};
use rowplay_core::formatting::pace_to_watts_for_sport;
use rowplay_core::models::{Sport, Stroke, Workout};
use rowplay_core::performance_predictor::{
    PredictionRule, PredictionStatus, build_prediction_table, predict_times,
};
use rowplay_core::replay::engine::logged_line;
use rowplay_core::replay::race_gap::{
    ghost_distance, race_gap_metres, race_gap_seconds, workout_duration,
};
use rowplay_core::replay::race_result::{RaceOutcome, race_result};
use rowplay_core::replay::rivals::{ParsedTrace, constant_pace_strokes, parse_rival_file};
use rowplay_fixtures::load_json;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PredictorFixture {
    name: String,
    input: PredictorInput,
    expected: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PredictorInput {
    known_distance: f64,
    known_seconds: f64,
}

/// The expected values are Paul's Law, calculated by hand and rounded to
/// 0.01 s (`tests/fixtures/PROVENANCE.md`). Tolerance: 0.006 s.
#[test]
fn performance_predictor_matches_pauls_law() {
    let fixtures: Vec<PredictorFixture> =
        load_json("performance-predictor-parity.json").expect("fixture");
    assert!(!fixtures.is_empty(), "should load at least one fixture");
    for fixture in &fixtures {
        let predictions = predict_times(fixture.input.known_distance, fixture.input.known_seconds);
        if fixture.expected.is_empty() {
            assert!(
                predictions.is_empty(),
                "{}: expected empty predictions for zero inputs",
                fixture.name
            );
            continue;
        }
        assert_eq!(
            predictions.len(),
            fixture.expected.len(),
            "{}: distance count",
            fixture.name
        );
        for (key, expected) in &fixture.expected {
            let distance: u32 = key
                .parse()
                .unwrap_or_else(|_| panic!("{}: invalid distance key {key}", fixture.name));
            let actual = predictions
                .get(&distance)
                .copied()
                .unwrap_or_else(|| panic!("{}: missing {distance}m", fixture.name));
            let tolerance = 0.006;
            assert!(
                (actual - expected).abs() <= tolerance,
                "{}: {distance}m predicted {actual}, expected {expected} (±{tolerance})",
                fixture.name
            );
        }
    }
}

#[test]
fn prediction_table_status_parity() {
    let table = build_prediction_table(
        2000.0,
        420.0,
        &[(2000.0, 410.0), (5000.0, 1200.0)],
        PredictionRule::PAUL,
    );
    let status = |d: u32| table.iter().find(|r| r.distance == d).map(|r| r.status);
    assert_eq!(
        status(2000),
        Some(PredictionStatus::Beaten),
        "2k PB of 410s beats the 420s prediction"
    );
    assert_eq!(
        status(5000),
        Some(PredictionStatus::Behind),
        "5k PB of 1200s is behind Paul's 1116.1s"
    );
    assert_eq!(
        status(10000),
        Some(PredictionStatus::Untried),
        "10k has no PB"
    );
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DurationBandFixture {
    name: String,
    input_seconds: f64,
    expected_key: String,
    expected_label: String,
    expected_nominal_seconds: f64,
}

/// Tolerance: keys and labels exact (with the en dash), nominal seconds
/// 1e-4.
#[test]
fn duration_band_matches_web_verified_values() {
    let fixtures: Vec<DurationBandFixture> =
        load_json("duration-band-parity.json").expect("fixture");
    assert!(!fixtures.is_empty());
    for fixture in &fixtures {
        let band = duration_band(fixture.input_seconds);
        assert_eq!(
            band.key, fixture.expected_key,
            "{} [{}s]: key",
            fixture.name, fixture.input_seconds
        );
        assert_eq!(
            band.label, fixture.expected_label,
            "{} [{}s]: label",
            fixture.name, fixture.input_seconds
        );
        assert!(
            (band.nominal - fixture.expected_nominal_seconds).abs() <= 1e-4,
            "{} [{}s]: nominal {} != {}",
            fixture.name,
            fixture.input_seconds,
            band.nominal,
            fixture.expected_nominal_seconds
        );
    }
}

// --- Concept2 and replay fixtures --------------------------------------------

#[derive(Deserialize)]
struct Concept2Fixture {
    description: String,
    #[serde(rename = "rawResult")]
    raw_result: serde_json::Value,
    #[serde(rename = "rawStrokes", default)]
    raw_strokes: Vec<serde_json::Value>,
    expected: serde_json::Value,
}

const CONCEPT2_FIXTURES: [&str; 4] = [
    "Concept2/rower-steady.fixture.json",
    "Concept2/rower-interval.fixture.json",
    "Concept2/ski-steady.fixture.json",
    "Concept2/bike-steady.fixture.json",
];

#[test]
fn concept2_fixtures_are_redacted_and_well_formed() {
    for name in CONCEPT2_FIXTURES {
        let fixture: Concept2Fixture = load_json(name).expect(name);
        assert!(!fixture.description.is_empty(), "{name}: description");
        assert!(
            fixture.raw_result.get("id").is_some(),
            "{name}: rawResult.id"
        );
        assert!(
            fixture.expected.get("result").is_some(),
            "{name}: expected.result"
        );
        let text = rowplay_fixtures::read_string(name).expect(name);
        for forbidden in [
            "serial_number",
            "\"device\"",
            "first_name",
            "last_name",
            "username",
            "@",
            "Bearer",
            "token",
        ] {
            assert!(
                !text.contains(forbidden),
                "{name}: contains forbidden field {forbidden}"
            );
        }
        if let Some(comments) = fixture.raw_result.get("comments") {
            assert_eq!(comments, "REDACTED", "{name}: comments must be redacted");
        }
        for stroke in &fixture.raw_strokes {
            for key in ["t", "d", "p", "spm"] {
                assert!(
                    stroke.get(key).is_some(),
                    "{name}: raw stroke missing {key}"
                );
            }
        }
    }
}

#[test]
fn concept2_mapper_matches_fixture_expectations() {
    // The fixtures are manual calculations from the wire units. Each value
    // is an exact quotient, and 1e-9 is for float noise only.
    const TOLERANCE: f64 = 1e-9;

    for name in CONCEPT2_FIXTURES {
        let fixture: Concept2Fixture = load_json(name).expect(name);

        // Put the raw fixture values in the API response envelopes.
        let detail_bytes =
            serde_json::to_vec(&serde_json::json!({ "data": fixture.raw_result })).expect(name);
        let detail = DetailResponse::from_slice(&detail_bytes).expect(name);

        let strokes_bytes =
            serde_json::to_vec(&serde_json::json!({ "data": fixture.raw_strokes })).expect(name);
        let raw_strokes = StrokesResponse::from_slice(&strokes_bytes).expect(name);

        let mapped = assemble_detail(&detail, Some(&raw_strokes.data));

        let expected = &fixture.expected;
        let result = &expected["result"];

        assert_eq!(
            <&str>::from(mapped.workout.sport),
            result["sport"].as_str().expect(name),
            "{name}: sport"
        );
        for (field, actual) in [
            ("time", mapped.workout.time),
            ("distance", mapped.workout.distance),
            ("pace", mapped.workout.pace),
        ] {
            let want = result[field]
                .as_f64()
                .unwrap_or_else(|| panic!("{name}: expected.result.{field}"));
            assert!(
                (actual - want).abs() <= TOLERANCE,
                "{name}: {field}: {actual} != {want}"
            );
        }

        let expected_strokes = expected["strokes"].as_array().expect(name);
        assert_eq!(
            mapped.strokes.len(),
            fixture.raw_strokes.len(),
            "{name}: stroke count"
        );
        assert!(
            mapped.workout.has_stroke_data,
            "{name}: a fixture with strokes keeps stroke data"
        );
        for entry in expected_strokes {
            let index = entry["_index"].as_u64().expect(name) as usize;
            let stroke = &mapped.strokes[index];
            for (field, actual) in [("t", stroke.t), ("d", stroke.d), ("pace", stroke.pace)] {
                let want = entry[field]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{name}: expected.strokes[{index}].{field}"));
                assert!(
                    (actual - want).abs() <= TOLERANCE,
                    "{name}: strokes[{index}].{field}: {actual} != {want}"
                );
            }
            // The interval fixture also has the logged values without the
            // cumulative offsets.
            for (field, actual) in [("rawT", stroke.raw_t), ("rawD", stroke.raw_d)] {
                if let Some(want) = entry.get(field).and_then(serde_json::Value::as_f64) {
                    let actual = actual
                        .unwrap_or_else(|| panic!("{name}: strokes[{index}].{field} missing"));
                    assert!(
                        (actual - want).abs() <= TOLERANCE,
                        "{name}: strokes[{index}].{field}: {actual} != {want}"
                    );
                }
            }
        }

        let expected_splits = expected["splits"].as_array().expect(name);
        assert_eq!(mapped.splits.len(), expected_splits.len(), "{name}: splits");
        for entry in expected_splits {
            let index = entry["_index"].as_u64().expect(name) as usize;
            let split = &mapped.splits[index];
            for (field, actual) in [
                ("time", split.time),
                ("distance", split.distance),
                ("pace", split.pace),
            ] {
                let want = entry[field]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{name}: expected.splits[{index}].{field}"));
                assert!(
                    (actual - want).abs() <= TOLERANCE,
                    "{name}: splits[{index}].{field}: {actual} != {want}"
                );
            }
        }
    }
}

#[test]
fn replay_fixtures_load() {
    let gap = rowplay_fixtures::load_value("replay-race-gap-parity.json").expect("race-gap");
    assert!(gap["cases"].as_array().is_some_and(|c| !c.is_empty()));
    let result =
        rowplay_fixtures::load_value("replay-race-result-parity.json").expect("race-result");
    assert!(result["cases"].as_array().is_some_and(|c| !c.is_empty()));
    let sources =
        rowplay_fixtures::load_value("replay-rival-sources-parity.json").expect("rival-sources");
    assert!(
        sources["constantPace"]
            .as_array()
            .is_some_and(|c| !c.is_empty())
    );
}

// --- Replay golden parity ----------------------------------------------------

/// Tolerance: gap metres, gap seconds and ghost distances 1e-6.
#[test]
fn race_gap_parity() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        #[serde(default)]
        label: String,
        #[serde(default)]
        player_d: serde_json::Value,
        #[serde(default)]
        ghost_d: serde_json::Value,
        #[serde(default)]
        expected_gap_m: serde_json::Value,
        #[serde(default)]
        t: Option<f64>,
        #[serde(default)]
        player_strokes: Option<Vec<Stroke>>,
        #[serde(default)]
        ghost_strokes: Option<Vec<Stroke>>,
        #[serde(default)]
        expected_gap_sec: Option<f64>,
        #[serde(default)]
        expected_ghost_distance: Option<f64>,
        #[serde(default)]
        expected_workout_duration: Option<f64>,
    }

    fn number(value: &serde_json::Value) -> Option<f64> {
        match value {
            serde_json::Value::Number(n) => n.as_f64(),
            serde_json::Value::String(s) => match s.as_str() {
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                "NaN" => Some(f64::NAN),
                _ => s.parse().ok(),
            },
            _ => None,
        }
    }

    #[derive(Deserialize)]
    struct Wrapper {
        cases: Vec<Case>,
    }
    let cases: Wrapper =
        rowplay_fixtures::load_json("replay-race-gap-parity.json").expect("fixture");
    let cases = &cases.cases;
    assert!(!cases.is_empty());
    let (mut gaps, mut ghosts) = (0, 0);
    for case in cases {
        if let (Some(player), Some(ghost)) = (number(&case.player_d), number(&case.ghost_d)) {
            let gap = race_gap_metres(player, ghost);
            let expected = number(&case.expected_gap_m).unwrap();
            assert!(
                (gap - expected).abs() <= 1e-6,
                "{}: gap {gap} != {expected}",
                case.label
            );
        }
        if let (Some(t), Some(player), Some(ghost), Some(expected)) = (
            case.t,
            &case.player_strokes,
            &case.ghost_strokes,
            case.expected_gap_sec,
        ) {
            let seconds = race_gap_seconds(&logged_line(player), &logged_line(ghost), t);
            assert!(
                (seconds - expected).abs() <= 1e-6,
                "{}: gap seconds {seconds} != {expected}",
                case.label
            );
            gaps += 1;
        }
        if let (Some(t), Some(strokes), Some(expected)) =
            (case.t, &case.ghost_strokes, case.expected_ghost_distance)
        {
            let distance = ghost_distance(t, strokes);
            assert!(
                (distance - expected).abs() <= 1e-6,
                "{}: ghost distance {distance} != {expected}",
                case.label
            );
            ghosts += 1;
        }
        if let Some(strokes) = &case.ghost_strokes
            && let Some(expected) = case.expected_workout_duration
        {
            let duration = workout_duration(strokes);
            assert!(
                (duration - expected).abs() <= 1e-6,
                "{}: workout duration {duration} != {expected}",
                case.label
            );
        }
    }
    assert_eq!((gaps, ghosts), (5, 4));
}

/// Tolerance: outcome exact, margins 0.05 s and 0.5 m, finish times 0.05 s.
#[test]
fn race_result_parity() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        label: String,
        axis: String,
        #[serde(default)]
        target_distance: serde_json::Value,
        #[serde(default)]
        target_duration: serde_json::Value,
        #[serde(default)]
        workout_type: Option<String>,
        player_strokes: Vec<Stroke>,
        rival_strokes: Vec<Stroke>,
        #[serde(default)]
        expect_outcome: Option<String>,
        #[serde(default)]
        expect_time_margin: Option<f64>,
        #[serde(default)]
        expect_distance_margin: Option<f64>,
        #[serde(default)]
        expect_player_finish_time: Option<f64>,
        #[serde(default)]
        expect_rival_finish_time: Option<f64>,
        #[serde(default)]
        expect_rival_dnf: Option<bool>,
        #[serde(default)]
        expect_time_margin_absent: Option<bool>,
        #[serde(default)]
        expect_nil: Option<bool>,
    }

    fn number(value: &serde_json::Value) -> f64 {
        match value {
            serde_json::Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
            serde_json::Value::String(s) if s == "NaN" => f64::NAN,
            _ => f64::NAN,
        }
    }

    #[derive(Deserialize)]
    struct Wrapper {
        cases: Vec<Case>,
    }
    let cases: Wrapper =
        rowplay_fixtures::load_json("replay-race-result-parity.json").expect("fixture");
    let cases = &cases.cases;
    assert!(!cases.is_empty());
    for case in cases {
        let mut workout = Workout::new(
            1,
            "2026-01-01 00:00:00",
            Sport::Rower,
            number(&case.target_distance),
            case.target_duration.as_f64().unwrap_or(480.0),
            120.0,
        );
        workout.workout_type = case
            .workout_type
            .clone()
            .or_else(|| match case.axis.as_str() {
                "time" => Some("FixedTimeInterval".to_string()),
                _ => None,
            });
        let result = race_result(&case.player_strokes, &case.rival_strokes, &workout);

        if case.expect_nil == Some(true) {
            assert!(result.is_none(), "{}: expected no result", case.label);
            continue;
        }
        let result = result.unwrap_or_else(|| panic!("{}: expected a result", case.label));
        let outcome = match case.expect_outcome.as_deref() {
            Some("playerWon") => RaceOutcome::PlayerWon,
            Some("rivalWon") => RaceOutcome::RivalWon,
            Some("tie") => RaceOutcome::Tie,
            other => panic!("{}: unexpected outcome {other:?}", case.label),
        };
        assert_eq!(result.outcome, outcome, "{}: outcome", case.label);
        if let Some(expected) = case.expect_time_margin {
            let actual = result.time_margin.unwrap_or(-1.0);
            assert!(
                (actual - expected).abs() <= 0.05,
                "{}: time margin {actual} != {expected}",
                case.label
            );
        }
        if case.expect_time_margin_absent == Some(true) {
            assert!(
                result.time_margin.is_none(),
                "{}: time margin absent",
                case.label
            );
        }
        if let Some(expected) = case.expect_distance_margin {
            let actual = result.distance_margin.unwrap_or(-1.0);
            assert!(
                (actual - expected).abs() <= 0.5,
                "{}: distance margin {actual} != {expected}",
                case.label
            );
        }
        if let Some(expected) = case.expect_player_finish_time {
            let actual = result.player_finish_time.unwrap_or(-1.0);
            assert!(
                (actual - expected).abs() <= 0.05,
                "{}: player finish {actual} != {expected}",
                case.label
            );
        }
        if let Some(expected) = case.expect_rival_finish_time {
            let actual = result.rival_finish_time.unwrap_or(-1.0);
            assert!(
                (actual - expected).abs() <= 0.05,
                "{}: rival finish {actual} != {expected}",
                case.label
            );
        }
        if let Some(expected) = case.expect_rival_dnf {
            assert_eq!(
                result.rival_did_not_finish, expected,
                "{}: rival DNF",
                case.label
            );
        }
    }
}

/// Tolerance: constant-pace end points 1e-3, bike divisor exact.
#[test]
fn rival_sources_parity() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fixture {
        constant_pace: Vec<ConstantPaceCase>,
        csv: Vec<TextCase>,
        tcx: Vec<TextCase>,
        fit: Vec<BinaryCase>,
        normalization: Vec<TextCase>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ConstantPaceCase {
        label: String,
        pace_per_500m: f64,
        total_distance: f64,
        sport: String,
        expected_stroke_count: usize,
        expected_end_time: Option<f64>,
        expected_end_distance: Option<f64>,
        expected_pace: Option<f64>,
        expect_positive_watts: Option<bool>,
        expect_bike_watts_divisor: Option<bool>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TextCase {
        label: String,
        file_name: String,
        content: String,
        expect_success: bool,
        min_strokes: Option<usize>,
        expected_time_at_index0: Option<f64>,
        expected_time_at_index1: Option<f64>,
        expected_time_at_index2: Option<f64>,
        expected_distance_at_index1: Option<f64>,
        expected_pace_at_index1: Option<f64>,
        expect_derived_pace: Option<bool>,
        expect_derived_watts: Option<bool>,
        expect_hr: Option<bool>,
        expect_cadence: Option<bool>,
        expect_watts: Option<bool>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct BinaryCase {
        label: String,
        file_name: String,
        base64: String,
        expect_success: bool,
        min_strokes: Option<usize>,
        expected_time_at_index0: Option<f64>,
        expected_time_at_index1: Option<f64>,
        expected_distance_at_index1: Option<f64>,
        expect_derived_pace: Option<bool>,
        expect_derived_watts: Option<bool>,
        expect_hr: Option<bool>,
    }

    fn assert_expectations(label: &str, trace: &ParsedTrace, case: &dyn CaseExpectations) {
        assert!(
            trace.strokes.len() >= case.min_strokes().unwrap_or(2),
            "{label}: stroke count {}",
            trace.strokes.len()
        );
        if let Some(t0) = case.time_at_index0() {
            assert!(
                (trace.strokes[0].t - t0).abs() <= 1e-3,
                "{label}: t0 {}",
                trace.strokes[0].t
            );
        }
        if let Some(t1) = case.time_at_index1() {
            assert!(
                (trace.strokes[1].t - t1).abs() <= 1e-3,
                "{label}: t1 {} != {t1}",
                trace.strokes[1].t
            );
        }
        if let Some(t2) = case.time_at_index2() {
            assert!(
                (trace.strokes[2].t - t2).abs() <= 1e-3,
                "{label}: t2 {} != {t2}",
                trace.strokes[2].t
            );
        }
        if let Some(d1) = case.distance_at_index1() {
            assert!(
                (trace.strokes[1].d - d1).abs() <= 1e-2,
                "{label}: d1 {} != {d1}",
                trace.strokes[1].d
            );
        }
        if let Some(p1) = case.pace_at_index1() {
            assert!(
                (trace.strokes[1].pace - p1).abs() <= 1e-3,
                "{label}: pace1 {} != {p1}",
                trace.strokes[1].pace
            );
        }
        if case.derived_pace() == Some(true) {
            assert!(trace.strokes[1].pace > 0.0, "{label}: derived pace");
        }
        if case.derived_watts() == Some(true) {
            assert!(
                trace.strokes.iter().skip(1).all(|s| s.watts > 0.0),
                "{label}: derived watts"
            );
        }
        if case.hr() == Some(true) {
            assert!(
                trace.strokes.iter().any(|s| s.hr.is_some()),
                "{label}: heart rate"
            );
        }
        if case.cadence() == Some(true) {
            assert!(
                trace.strokes.iter().any(|s| s.spm > 0.0),
                "{label}: cadence"
            );
        }
        if case.watts() == Some(true) {
            assert!(
                trace.strokes.iter().any(|s| s.watts > 0.0),
                "{label}: watts"
            );
        }
    }

    trait CaseExpectations {
        fn min_strokes(&self) -> Option<usize>;
        fn time_at_index0(&self) -> Option<f64>;
        fn time_at_index1(&self) -> Option<f64>;
        fn time_at_index2(&self) -> Option<f64>;
        fn distance_at_index1(&self) -> Option<f64>;
        fn pace_at_index1(&self) -> Option<f64>;
        fn derived_pace(&self) -> Option<bool>;
        fn derived_watts(&self) -> Option<bool>;
        fn hr(&self) -> Option<bool>;
        fn cadence(&self) -> Option<bool>;
        fn watts(&self) -> Option<bool>;
    }

    impl CaseExpectations for TextCase {
        fn min_strokes(&self) -> Option<usize> {
            self.min_strokes
        }
        fn time_at_index0(&self) -> Option<f64> {
            self.expected_time_at_index0
        }
        fn time_at_index1(&self) -> Option<f64> {
            self.expected_time_at_index1
        }
        fn time_at_index2(&self) -> Option<f64> {
            self.expected_time_at_index2
        }
        fn distance_at_index1(&self) -> Option<f64> {
            self.expected_distance_at_index1
        }
        fn pace_at_index1(&self) -> Option<f64> {
            self.expected_pace_at_index1
        }
        fn derived_pace(&self) -> Option<bool> {
            self.expect_derived_pace
        }
        fn derived_watts(&self) -> Option<bool> {
            self.expect_derived_watts
        }
        fn hr(&self) -> Option<bool> {
            self.expect_hr
        }
        fn cadence(&self) -> Option<bool> {
            self.expect_cadence
        }
        fn watts(&self) -> Option<bool> {
            self.expect_watts
        }
    }

    impl CaseExpectations for BinaryCase {
        fn min_strokes(&self) -> Option<usize> {
            self.min_strokes
        }
        fn time_at_index0(&self) -> Option<f64> {
            self.expected_time_at_index0
        }
        fn time_at_index1(&self) -> Option<f64> {
            self.expected_time_at_index1
        }
        fn time_at_index2(&self) -> Option<f64> {
            None
        }
        fn distance_at_index1(&self) -> Option<f64> {
            self.expected_distance_at_index1
        }
        fn pace_at_index1(&self) -> Option<f64> {
            None
        }
        fn derived_pace(&self) -> Option<bool> {
            self.expect_derived_pace
        }
        fn derived_watts(&self) -> Option<bool> {
            self.expect_derived_watts
        }
        fn hr(&self) -> Option<bool> {
            self.expect_hr
        }
        fn cadence(&self) -> Option<bool> {
            None
        }
        fn watts(&self) -> Option<bool> {
            None
        }
    }

    /// The fixture payloads are standard base64.
    fn decode_base64(input: &str) -> Vec<u8> {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(input)
            .expect("valid base64")
    }

    let fixture: Fixture =
        rowplay_fixtures::load_json("replay-rival-sources-parity.json").expect("fixture");

    for case in &fixture.constant_pace {
        let sport = case.sport.parse::<Sport>().ok().unwrap_or(Sport::Rower);
        let strokes = constant_pace_strokes(case.pace_per_500m, case.total_distance, sport);
        assert_eq!(strokes.len(), case.expected_stroke_count, "{}", case.label);
        if case.expected_stroke_count == 2 {
            assert!((strokes[0].t - 0.0).abs() <= 1e-3, "{}", case.label);
            assert!((strokes[0].d - 0.0).abs() <= 1e-3, "{}", case.label);
            if let Some(end_t) = case.expected_end_time {
                assert!((strokes[1].t - end_t).abs() <= 1e-3, "{}", case.label);
            }
            if let Some(end_d) = case.expected_end_distance {
                assert!((strokes[1].d - end_d).abs() <= 1e-3, "{}", case.label);
            }
            if let Some(pace) = case.expected_pace {
                assert!((strokes[0].pace - pace).abs() <= 1e-3, "{}", case.label);
            }
            if case.expect_positive_watts == Some(true) {
                assert!(strokes[0].watts > 0.0, "{}", case.label);
            }
            if case.expect_bike_watts_divisor == Some(true) {
                let rower =
                    constant_pace_strokes(case.pace_per_500m, case.total_distance, Sport::Rower);
                assert!(strokes[0].watts < rower[0].watts, "{}", case.label);
                let expected = pace_to_watts_for_sport(Sport::Bike, case.pace_per_500m);
                assert!(
                    (strokes[0].watts - expected).abs() <= 1e-9,
                    "{}",
                    case.label
                );
            }
            assert_eq!(strokes[0].spm, 0.0, "{}", case.label);
        }
    }

    let text_sections: [(&str, &[TextCase]); 3] = [
        ("csv", &fixture.csv),
        ("tcx", &fixture.tcx),
        ("normalization", &fixture.normalization),
    ];
    for (section, cases) in text_sections {
        for case in cases {
            if case.expect_success {
                let trace = parse_rival_file(case.content.as_bytes(), &case.file_name)
                    .unwrap_or_else(|error| panic!("{}: {error}", case.label));
                assert_eq!(trace.file_name, case.file_name, "{}", case.label);
                assert_expectations(&case.label, &trace, case);
            } else {
                assert!(
                    parse_rival_file(case.content.as_bytes(), &case.file_name).is_err(),
                    "{}: expected failure ({section})",
                    case.label
                );
            }
        }
    }

    for case in &fixture.fit {
        let data = decode_base64(&case.base64);
        if case.expect_success {
            let trace = parse_rival_file(&data, &case.file_name)
                .unwrap_or_else(|error| panic!("{}: {error}", case.label));
            assert_expectations(&case.label, &trace, case);
        } else {
            assert!(
                parse_rival_file(&data, &case.file_name).is_err(),
                "{}: expected failure",
                case.label
            );
        }
    }
}
