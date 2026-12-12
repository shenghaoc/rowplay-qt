// SPDX-License-Identifier: GPL-3.0-or-later
//! Concept2 domain models.
//!
//! A measurement is an `f64`, as a TypeScript `number` is. An identifier is an
//! integer. The JSON field names are camelCase. A stroke also accepts the
//! names `cadence` and `heartRate`, so that the parity fixtures load.

use serde::{Deserialize, Serialize};

/// The Concept2 machine families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sport {
    /// The Concept2 RowErg.
    Rower,
    /// The Concept2 SkiErg.
    Skierg,
    /// The Concept2 BikeErg.
    Bike,
}

impl Sport {
    /// All sports.
    pub const ALL: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

    /// Returns the sport of a Concept2 result `type`.
    ///
    /// The match is exact and case-sensitive. All other values, and `None`,
    /// give the RowErg.
    #[must_use]
    pub fn from_concept2_type(kind: Option<&str>) -> Sport {
        match kind {
            Some("ski" | "skierg") => Sport::Skierg,
            Some("bike" | "bikeerg") => Sport::Bike,
            _ => Sport::Rower,
        }
    }

    /// Parses the wire spelling (`rower`, `skierg`, `bike`). Returns `None`
    /// for an unknown value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Sport> {
        match value {
            "rower" => Some(Sport::Rower),
            "skierg" => Some(Sport::Skierg),
            "bike" => Some(Sport::Bike),
            _ => None,
        }
    }

    /// Returns the wire spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        }
    }

    /// Returns the Concept2 trademark name. Do not translate it.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Sport::Rower => "RowErg",
            Sport::Skierg => "SkiErg",
            Sport::Bike => "BikeErg",
        }
    }

    /// Returns the short label.
    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Sport::Rower => "Row",
            Sport::Skierg => "Ski",
            Sport::Bike => "Bike",
        }
    }

    /// Returns the cadence unit: `spm`, or `rpm` for the BikeErg.
    #[must_use]
    pub const fn cadence_unit(self) -> &'static str {
        match self {
            Sport::Bike => "rpm",
            Sport::Rower | Sport::Skierg => "spm",
        }
    }
}

impl std::fmt::Display for Sport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The unit that distances show in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistanceUnit {
    /// Metres and kilometres.
    #[default]
    Metric,
    /// Feet and miles.
    Imperial,
}

impl DistanceUnit {
    /// Parses the preference spelling (`metric` or `imperial`).
    #[must_use]
    pub fn parse(value: &str) -> Option<DistanceUnit> {
        match value {
            "metric" => Some(DistanceUnit::Metric),
            "imperial" => Some(DistanceUnit::Imperial),
            _ => None,
        }
    }

    /// Returns the preference spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            DistanceUnit::Metric => "metric",
            DistanceUnit::Imperial => "imperial",
        }
    }
}

/// The heart-rate summary of a workout or a split.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartRateDetail {
    /// The average (bpm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average: Option<f64>,
    /// The minimum (bpm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The maximum (bpm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The bpm at the end of the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<f64>,
    /// The bpm in the rest of a split.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<f64>,
    /// The bpm after the recovery time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<f64>,
}

/// The targets that the athlete set on the monitor.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutTargets {
    /// The target stroke rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_rate: Option<f64>,
    /// The heart-rate zone, 0 to 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heart_rate_zone: Option<f64>,
    /// The target pace (sec/500 m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<f64>,
    /// The target watts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watts: Option<f64>,
    /// The target calories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories: Option<f64>,
}

/// The metadata of the device that logged the workout.
///
/// `serial_number` and `device` identify hardware. Remove them from all data
/// that the app shares or exports.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggingMetadata {
    /// The Performance Monitor generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm_version: Option<f64>,
    /// The firmware version of the monitor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware_version: Option<String>,
    /// The serial number. Sensitive: it identifies hardware.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial_number: Option<String>,
    /// The device name. Sensitive: it identifies hardware.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// The OS of the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_os: Option<String>,
    /// The OS version of the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_os_version: Option<String>,
    /// The Concept2 `erg_model_type`: 0 = D/E/RowErg/Dynamic, 1 = C/B, 2 = A.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erg_model_type: Option<f64>,
    /// The heart-rate transport, for example BT, ANT or Apple.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hr_type: Option<String>,
}

/// The Concept2 weight class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeightClass {
    /// Heavyweight.
    H,
    /// Lightweight.
    L,
}

/// A summary row of the Concept2 results list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workout {
    /// The Concept2 result id.
    pub id: i64,
    /// The logbook timestamp `YYYY-MM-DD HH:MM:SS`, in the local time of the
    /// monitor, with no offset.
    pub date: String,
    /// The machine family.
    pub sport: Sport,
    /// The total distance (m).
    pub distance: f64,
    /// The elapsed time (s).
    pub time: f64,
    /// The average pace (sec/500 m).
    pub pace: f64,
    /// The average stroke rate, in spm (rpm for the BikeErg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_rate: Option<f64>,
    /// The number of strokes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_count: Option<f64>,
    /// The average heart rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heart_rate_avg: Option<f64>,
    /// The minimum heart rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hr_min: Option<f64>,
    /// The maximum heart rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hr_max: Option<f64>,
    /// The heart-rate detail, if the logbook has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heart_rate: Option<HeartRateDetail>,
    /// The total calories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories_total: Option<f64>,
    /// The total watt-minutes. Divide by the elapsed minutes to get the
    /// average power.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watt_minutes: Option<f64>,
    /// The drag factor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag_factor: Option<f64>,
    /// The Concept2 workout type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workout_type: Option<String>,
    /// The athlete's comments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<String>,
    /// The IANA time zone of the monitor, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// The UTC instant of the end of the workout (Concept2 `date_utc`), if
    /// the API gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_utc: Option<String>,
    /// The weight class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_class: Option<WeightClass>,
    /// The Concept2 privacy level: `everyone`, `logged_in`, `partners` or
    /// `private`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy: Option<String>,
    /// The app that logged the workout (Concept2 `source`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// True if Concept2 verified the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    /// The total rest time of an interval piece (s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_time: Option<f64>,
    /// The total rest distance of an interval piece (m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_distance: Option<f64>,
    /// The monitor targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targets: Option<WorkoutTargets>,
    /// The metadata of the device that logged the workout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<LoggingMetadata>,
    /// True if the workout has stroke data for a replay.
    #[serde(default)]
    pub has_stroke_data: bool,
    /// True if the splits are work intervals, not equal splits.
    #[serde(default)]
    pub is_interval: bool,
}

impl Workout {
    /// Makes a workout with each optional field empty.
    #[must_use]
    pub fn new(
        id: i64,
        date: impl Into<String>,
        sport: Sport,
        distance: f64,
        time: f64,
        pace: f64,
    ) -> Self {
        Workout {
            id,
            date: date.into(),
            sport,
            distance,
            time,
            pace,
            stroke_rate: None,
            stroke_count: None,
            heart_rate_avg: None,
            hr_min: None,
            hr_max: None,
            heart_rate: None,
            calories_total: None,
            watt_minutes: None,
            drag_factor: None,
            workout_type: None,
            comments: None,
            timezone: None,
            date_utc: None,
            weight_class: None,
            privacy: None,
            source: None,
            verified: None,
            rest_time: None,
            rest_distance: None,
            targets: None,
            metadata: None,
            has_stroke_data: true,
            is_interval: false,
        }
    }

    /// Returns the `YYYY-MM-DD` part of the logbook date.
    #[must_use]
    pub fn day_key(&self) -> String {
        self.date.chars().take(10).collect()
    }
}

/// One sample on the workout timeline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stroke {
    /// The seconds from the start of the workout.
    pub t: f64,
    /// The cumulative distance (m).
    pub d: f64,
    /// The pace at this sample (sec/500 m).
    pub pace: f64,
    /// The strokes per minute (rpm for the BikeErg).
    #[serde(alias = "cadence")]
    pub spm: f64,
    /// The heart rate in bpm, if recorded.
    #[serde(default, alias = "heartRate", skip_serializing_if = "Option::is_none")]
    pub hr: Option<f64>,
    /// The watts. If the logbook gives none, they come from the pace.
    pub watts: f64,
    /// The logged time, before the cumulative offset of the intervals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_t: Option<f64>,
    /// The logged distance, before the cumulative offset of the intervals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_d: Option<f64>,
}

impl Stroke {
    /// Makes a stroke with no heart rate and no raw values.
    #[must_use]
    pub const fn new(t: f64, d: f64, pace: f64, spm: f64, watts: f64) -> Self {
        Stroke {
            t,
            d,
            pace,
            spm,
            hr: None,
            watts,
            raw_t: None,
            raw_d: None,
        }
    }
}

/// The quantity that defines a split or an interval on the monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitIntervalType {
    /// A fixed time.
    Time,
    /// A fixed distance.
    Distance,
    /// Fixed calories.
    Calorie,
    /// Fixed watt-minutes.
    Wattminute,
}

/// The summary of a split or an interval of a workout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    /// The position in the workout, from 0.
    pub index: u32,
    /// The distance (m).
    pub distance: f64,
    /// The time (s).
    pub time: f64,
    /// The pace (sec/500 m).
    pub pace: f64,
    /// The average stroke rate.
    #[serde(default, alias = "cadence", skip_serializing_if = "Option::is_none")]
    pub spm: Option<f64>,
    /// The average heart rate. If `heart_rate.average` is present, use that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hr: Option<f64>,
    /// The heart-rate detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heart_rate: Option<HeartRateDetail>,
    /// The calories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories_total: Option<f64>,
    /// The watt-minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watt_minutes: Option<f64>,
    /// The quantity that defines the interval.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub interval_type: Option<SplitIntervalType>,
    /// The rest time after the interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_time: Option<f64>,
    /// The rest distance after the interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_distance: Option<f64>,
    /// The machine, for a piece with more than one machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<Sport>,
    /// True if this row is a rest segment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_rest: Option<bool>,
}

impl Split {
    /// Makes a work split with each optional field empty.
    #[must_use]
    pub const fn new(index: u32, distance: f64, time: f64, pace: f64) -> Self {
        Split {
            index,
            distance,
            time,
            pace,
            spm: None,
            hr: None,
            heart_rate: None,
            calories_total: None,
            watt_minutes: None,
            interval_type: None,
            rest_time: None,
            rest_distance: None,
            machine: None,
            is_rest: None,
        }
    }
}

/// The data for a replay: the summary, the strokes and the splits.
///
/// The JSON is flat: the summary fields, then `strokes` and `splits`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutDetail {
    /// The summary row.
    #[serde(flatten)]
    pub workout: Workout,
    /// The stroke samples, with cumulative time and distance.
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    /// The splits or intervals.
    #[serde(default)]
    pub splits: Vec<Split>,
}

impl WorkoutDetail {
    /// Returns the result id.
    #[must_use]
    pub fn id(&self) -> i64 {
        self.workout.id
    }

    /// Returns the summary row.
    #[must_use]
    pub fn summary(&self) -> Workout {
        self.workout.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_concept2_type_is_exact_like_the_web_app() {
        assert_eq!(Sport::from_concept2_type(Some("rower")), Sport::Rower);
        assert_eq!(Sport::from_concept2_type(Some("ski")), Sport::Skierg);
        assert_eq!(Sport::from_concept2_type(Some("skierg")), Sport::Skierg);
        assert_eq!(Sport::from_concept2_type(Some("bike")), Sport::Bike);
        assert_eq!(Sport::from_concept2_type(Some("bikeerg")), Sport::Bike);
        assert_eq!(Sport::from_concept2_type(None), Sport::Rower);
        assert_eq!(Sport::from_concept2_type(Some("unknown")), Sport::Rower);
        assert_eq!(Sport::from_concept2_type(Some("")), Sport::Rower);
        assert_eq!(Sport::from_concept2_type(Some("SKI")), Sport::Rower);
    }

    #[test]
    fn sport_labels_keep_concept2_trademarks() {
        assert_eq!(Sport::Rower.display_name(), "RowErg");
        assert_eq!(Sport::Skierg.display_name(), "SkiErg");
        assert_eq!(Sport::Bike.display_name(), "BikeErg");
        assert_eq!(Sport::Rower.short_name(), "Row");
        assert_eq!(Sport::Skierg.short_name(), "Ski");
        assert_eq!(Sport::Bike.short_name(), "Bike");
        assert_eq!(Sport::Rower.cadence_unit(), "spm");
        assert_eq!(Sport::Skierg.cadence_unit(), "spm");
        assert_eq!(Sport::Bike.cadence_unit(), "rpm");
        assert_eq!(Sport::ALL.len(), 3);
    }

    #[test]
    fn sport_wire_round_trip() {
        for sport in Sport::ALL {
            assert_eq!(Sport::parse(sport.as_str()), Some(sport));
            let json = serde_json::to_string(&sport).unwrap();
            assert_eq!(json, format!("\"{}\"", sport.as_str()));
            assert_eq!(serde_json::from_str::<Sport>(&json).unwrap(), sport);
        }
        assert_eq!(Sport::parse("kayak"), None);
        assert_eq!(DistanceUnit::parse("metric"), Some(DistanceUnit::Metric));
        assert_eq!(
            DistanceUnit::parse("imperial"),
            Some(DistanceUnit::Imperial)
        );
        assert_eq!(DistanceUnit::parse("unknown"), None);
        assert_eq!(DistanceUnit::parse(""), None);
    }

    #[test]
    fn workout_detail_uses_the_web_json_shape() {
        let json = r#"{
            "id": 1001, "date": "2026-05-27 06:12:00", "sport": "rower",
            "distance": 2000, "time": 432.5, "pace": 108.1, "hasStrokeData": true,
            "isInterval": false, "weightClass": "H",
            "strokes": [{"t": 2, "d": 11, "pace": 120, "spm": 28, "hr": 140, "watts": 160}],
            "splits": [{"index": 0, "distance": 500, "time": 108, "pace": 108, "type": "distance"}]
        }"#;
        let detail: WorkoutDetail = serde_json::from_str(json).unwrap();
        assert_eq!(detail.id(), 1001);
        assert_eq!(detail.workout.weight_class, Some(WeightClass::H));
        assert_eq!(detail.strokes[0].spm, 28.0);
        assert_eq!(detail.strokes[0].hr, Some(140.0));
        assert_eq!(
            detail.splits[0].interval_type,
            Some(SplitIntervalType::Distance)
        );
        let back: serde_json::Value = serde_json::to_value(&detail).unwrap();
        assert_eq!(back["hasStrokeData"], true);
        assert_eq!(back["strokes"][0]["spm"], 28.0);
        assert!(
            back.get("comments").is_none(),
            "absent optionals are not serialised"
        );
    }

    #[test]
    fn stroke_accepts_studio_field_spellings() {
        let stroke: Stroke = serde_json::from_str(
            r#"{"t": 2, "d": 11, "pace": 120, "cadence": 28, "heartRate": 140, "watts": 160}"#,
        )
        .unwrap();
        assert_eq!(stroke.spm, 28.0);
        assert_eq!(stroke.hr, Some(140.0));
    }

    #[test]
    fn day_key_is_the_first_ten_characters() {
        let workout = Workout::new(1, "2026-05-01 06:00:00", Sport::Rower, 2000.0, 480.0, 120.0);
        assert_eq!(workout.day_key(), "2026-05-01");
        assert!(workout.has_stroke_data);
    }
}
