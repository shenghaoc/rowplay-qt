// SPDX-License-Identifier: GPL-3.0-or-later
//! The two workout types that the motion needs.

use serde::{Deserialize, Serialize};

/// The Concept2 machine families. The wire spelling (`rower`, `skierg`,
/// `bike`) is the same for serde and strum: `<&str>::from`, `Display` and
/// `FromStr`.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    strum::Display,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::VariantArray,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Sport {
    /// The Concept2 RowErg.
    Rower,
    /// The Concept2 SkiErg.
    Skierg,
    /// The Concept2 BikeErg.
    Bike,
}

impl Sport {
    /// Returns the Concept2 trademark name. Do not translate it.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Sport::Rower => "RowErg",
            Sport::Skierg => "SkiErg",
            Sport::Bike => "BikeErg",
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

/// Returns the logged line on the workout clock: the rows, after an origin
/// at 0 s and 0 m with the figures of the first row.
///
/// A log starts at the start of the workout, thus its first row ends after
/// 0 s. A line that already starts at 0 s, or a row that is not finite or
/// goes back in time or distance, gets no origin.
#[must_use]
pub fn logged_line(strokes: &[Stroke]) -> Vec<Stroke> {
    let mut line = Vec::with_capacity(strokes.len() + 1);
    if let Some(first) = strokes.first()
        && first.t.is_finite()
        && first.d.is_finite()
        && first.t > 0.0
        && first.d >= 0.0
    {
        line.push(Stroke {
            t: 0.0,
            d: 0.0,
            raw_t: None,
            raw_d: None,
            ..*first
        });
    }
    line.extend_from_slice(strokes);
    line
}
