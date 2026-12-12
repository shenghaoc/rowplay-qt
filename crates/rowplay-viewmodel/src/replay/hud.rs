// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD strings for the replay route: the clock, the distance and the
//! gauges. Rust formats the values and QML shows the text.

use rowplay_core::formatting::{fmt_distance_in, fmt_pace_bare, fmt_time};
use rowplay_core::models::DistanceUnit;
use rowplay_core::num::{js_round, js_to_fixed};
use rowplay_core::replay::engine::Frame;
use rowplay_core::replay::race_gap::{race_gap_metres, race_gap_seconds};

/// The formatted HUD values for one frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HudStrings {
    /// The elapsed time with tenths.
    pub clock: String,
    /// The total time of the workout.
    pub total: String,
    /// The distance in the preferred unit.
    pub distance: String,
    /// The pace without the `/500m` suffix.
    pub pace: String,
    /// The rate in full strokes or revolutions for each minute.
    pub rate: String,
    /// The power in full watts.
    pub watts: String,
    /// The heart rate in full bpm. Empty if the frame has no heart rate.
    pub heart: String,
}

/// Builds the HUD strings for `frame` of a workout of `total_seconds`.
#[must_use]
pub fn hud_strings(frame: &Frame, total_seconds: f64, unit: DistanceUnit) -> HudStrings {
    HudStrings {
        clock: fmt_time(frame.t, true),
        total: fmt_time(total_seconds, false),
        distance: fmt_distance_in(frame.d, unit),
        pace: fmt_pace_bare(frame.pace, false),
        rate: whole(frame.spm),
        watts: whole(frame.watts),
        heart: frame.hr.map_or_default(whole),
    }
}

/// Joins the seven HUD strings as
/// `clock|total|distance|pace|rate|watts|heart`. Thus one property crosses
/// the bridge for each frame.
#[must_use]
pub fn hud_bundle(strings: &HudStrings) -> String {
    [
        strings.clock.as_str(),
        strings.total.as_str(),
        strings.distance.as_str(),
        strings.pace.as_str(),
        strings.rate.as_str(),
        strings.watts.as_str(),
        strings.heart.as_str(),
    ]
    .join("|")
}

/// Returns the numeric HUD block of the frame bundle (`frame::HUD_DISTANCE`
/// to `frame::HUD_PROGRESS`), in the order and units of the layout. The
/// speed comes from the pace and the ghost gap is NaN.
#[must_use]
pub fn hud_numbers(frame: &Frame, total_seconds: f64) -> [f32; 8] {
    let speed = if frame.pace.is_finite() && frame.pace > 0.0 {
        500.0 / frame.pace
    } else {
        0.0
    };
    let remaining = if total_seconds.is_finite() {
        (total_seconds - frame.t).max(0.0)
    } else {
        0.0
    };
    [
        frame.d as f32,
        frame.pace as f32,
        frame.spm as f32,
        frame.t as f32,
        speed as f32,
        f32::NAN,
        remaining as f32,
        frame.progress as f32,
    ]
}

/// Returns the race gap between the player and the ghost for the bridge, as
/// `ahead|<metres>|<seconds>` or `behind|<metres>|<seconds>`.
///
/// A gap of zero is `ahead`. The function rounds the two numbers as
/// JavaScript does and adds the `s` to the seconds.
#[must_use]
pub fn race_gap_bundle(player: &Frame, ghost: &Frame) -> String {
    let metres = race_gap_metres(player.d, ghost.d);
    let seconds = race_gap_seconds(metres, player.pace);
    let side = if metres >= 0.0 { "ahead" } else { "behind" };
    format!(
        "{side}|{}|{}s",
        js_round(metres).abs(),
        js_to_fixed(seconds.abs(), 1)
    )
}

/// Returns `0` if the value is not finite or not positive.
fn whole(value: f64) -> String {
    if value.is_finite() && value > 0.0 {
        format!("{}", value.round())
    } else {
        "0".to_owned()
    }
}

/// The time before the end of the replay at which the race is complete.
pub(crate) const RACE_FINISH_TOLERANCE_SECONDS: f64 = 0.05;

/// Returns true if the replay of the player is at its finish line, where the
/// race verdict shows. The caller examines the ghost.
/// The two times are those of the player, from its first stroke.
#[must_use]
pub fn race_finished(elapsed_seconds: f64, duration_seconds: f64) -> bool {
    duration_seconds > 0.0 && elapsed_seconds >= duration_seconds - RACE_FINISH_TOLERANCE_SECONDS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame {
            t: 72.34,
            d: 1234.5,
            pace: 118.4,
            spm: 27.6,
            hr: Some(151.2),
            watts: 212.49,
            progress: 0.3,
        }
    }

    #[test]
    fn strings_come_from_the_core_formatters() {
        let hud = hud_strings(&frame(), 480.0, DistanceUnit::Metric);
        assert_eq!(hud.clock, fmt_time(72.34, true));
        assert_eq!(hud.total, fmt_time(480.0, false));
        assert_eq!(hud.distance, fmt_distance_in(1234.5, DistanceUnit::Metric));
        assert_eq!(hud.pace, fmt_pace_bare(118.4, false));
        assert!(!hud.pace.contains("/500m"));
        assert_eq!(hud.rate, "28");
        assert_eq!(hud.watts, "212");
        assert_eq!(hud.heart, "151");
        assert!(hud.clock.contains('.'), "tenths: {}", hud.clock);
    }

    #[test]
    fn missing_heart_rate_and_bad_values_render_empty_or_zero() {
        let mut f = frame();
        f.hr = None;
        f.spm = f64::NAN;
        f.watts = -5.0;
        let hud = hud_strings(&f, 0.0, DistanceUnit::Imperial);
        assert_eq!(hud.heart, "");
        assert_eq!(hud.rate, "0");
        assert_eq!(hud.watts, "0");
        assert_eq!(
            hud.distance,
            fmt_distance_in(1234.5, DistanceUnit::Imperial)
        );
    }

    #[test]
    fn the_numeric_block_follows_the_layout_order() {
        let numbers = hud_numbers(&frame(), 1200.0);
        assert_eq!(numbers.len(), super::super::frame::HUD_PROGRESS);
        assert!((numbers[4] - 500.0 / frame().pace as f32).abs() < 1e-4);
        assert!(numbers[5].is_nan(), "no ghost");
        assert!((numbers[6] - (1200.0 - frame().t) as f32).abs() < 1e-3);
    }

    /// The expected strings are golden outputs from Node. The comparison has
    /// no tolerance.
    #[test]
    fn the_race_gap_follows_the_webs_side_and_rounding() {
        let at = |d: f64, pace: f64| Frame { d, pace, ..frame() };
        for (player, ghost, expected) in [
            (at(520.4, 120.0), at(500.0, 120.0), "ahead|20|4.9s"),
            (at(485.0, 120.0), at(500.0, 120.0), "behind|15|3.6s"),
            // A gap of zero is `ahead`, also at the start line.
            (at(0.0, 120.0), at(0.0, 120.0), "ahead|0|0.0s"),
            // A gap of less than 0.5 m keeps its side.
            (at(499.7, 120.0), at(500.0, 120.0), "behind|0|0.1s"),
            // `Math.round` rounds a half up: -2.5 m is 2 m behind.
            (at(502.5, 120.0), at(500.0, 120.0), "ahead|3|0.6s"),
            (at(497.5, 120.0), at(500.0, 120.0), "behind|2|0.6s"),
            (at(100.0, 110.0), at(1350.5, 110.0), "behind|1250|275.1s"),
            // `toFixed` rounds an exact tie away from zero: 0.25 s is 0.3.
            (at(501.25, 100.0), at(500.0, 100.0), "ahead|1|0.3s"),
            // With no pace, the seconds are zero.
            (at(510.0, 0.0), at(500.0, 120.0), "ahead|10|0.0s"),
            (at(2000.0, 105.2), at(1987.95, 105.2), "ahead|12|2.5s"),
        ] {
            assert_eq!(
                race_gap_bundle(&player, &ghost),
                expected,
                "player at {} m, ghost at {} m",
                player.d,
                ghost.d
            );
        }
    }

    #[test]
    fn the_bundle_keeps_a_fixed_field_order() {
        let hud = hud_strings(&frame(), 480.0, DistanceUnit::Metric);
        let bundle = hud_bundle(&hud);
        let fields: Vec<&str> = bundle.split('|').collect();
        assert_eq!(fields.len(), 7);
        assert_eq!(fields[0], hud.clock);
        assert_eq!(fields[2], hud.distance);
        assert_eq!(fields[6], hud.heart);
        for field in &fields {
            assert!(!field.contains('|'));
        }
    }

    /// The limits have no float margin.
    #[test]
    fn the_race_is_finished_within_the_webs_tolerance_of_the_end() {
        assert!(!race_finished(0.0, 420.0), "the start line");
        assert!(!race_finished(210.0, 420.0), "halfway");
        assert!(!race_finished(419.9, 420.0), "a tenth short");
        assert!(race_finished(419.95, 420.0), "within 0.05 s");
        assert!(race_finished(420.0, 420.0), "the end");
        assert!(!race_finished(0.0, 0.0), "no duration, no race");
        assert!(!race_finished(f64::NAN, 420.0), "no clock, no finish");
    }
}
