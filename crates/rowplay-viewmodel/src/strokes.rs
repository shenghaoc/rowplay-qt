// SPDX-License-Identifier: GPL-3.0-or-later
//! The view model of the stroke analysis: the chart series of the
//! "Split Focus" panel on the detail screen.
//!
//! The charts show synthesised strokes (`has_stroke_data` clear) the same as
//! recorded strokes.
//!
//! Each series is a flat `[x0, y0, x1, y1, …]` vector that Qt Graphs
//! loads with one `replace`.

use rowplay_core::analytics::{StrokeSummary, stroke_summary};
use rowplay_core::formatting::{fmt_distance_in, fmt_pace};
use rowplay_core::models::{DistanceUnit, Split, Sport, Stroke};
use rowplay_qtcore::Locale;

use crate::chart::{ReadoutRow, nearest_index};
use crate::role::ColorRole;

/// The maximum number of chart samples.
pub const STROKE_CHART_LIMIT: usize = 500;

/// Metres for each mile.
pub use crate::dashboard::{METRES_PER_MILE, distance_axis_label};

/// Returns the chart distance in kilometres or miles.
#[must_use]
pub(crate) fn chart_distance(metres: f64, unit: DistanceUnit) -> f64 {
    match unit {
        DistanceUnit::Metric => metres / 1_000.0,
        DistanceUnit::Imperial => metres / METRES_PER_MILE,
    }
}

/// Returns an even sample of the strokes that keeps the two endpoints.
#[must_use]
pub fn downsample_strokes(strokes: &[Stroke], limit: usize) -> Vec<Stroke> {
    if limit == 0 {
        return Vec::new();
    }
    if strokes.len() <= limit {
        return strokes.to_vec();
    }
    if limit == 1 {
        return vec![strokes[0]];
    }
    let last_index = strokes.len() - 1;
    (0..limit)
        .map(|sample_index| {
            let stroke_index = sample_index * last_index / (limit - 1);
            strokes[stroke_index]
        })
        .collect()
}

/// Returns the negated bounds of the valid paces with 12 % padding and a
/// 3 s minimum. The result is `(-180, -60)` without a valid pace.
pub(crate) fn pace_domain(paces: impl IntoIterator<Item = f64>) -> (f64, f64) {
    let mut fastest = f64::INFINITY;
    let mut slowest = f64::NEG_INFINITY;
    let mut has_valid_pace = false;
    for pace in paces {
        if !pace.is_finite() || pace <= 0.0 {
            continue;
        }
        has_valid_pace = true;
        fastest = fastest.min(pace);
        slowest = slowest.max(pace);
    }
    if !has_valid_pace {
        return (-180.0, -60.0);
    }
    let padding = ((slowest - fastest) * 0.12).max(3.0);
    (-(slowest + padding), -(fastest - padding))
}

/// Returns the negated pace bounds with 12% padding and a 3 s minimum.
/// The result is `(-180, -60)` when no stroke has a valid pace.
#[must_use]
pub fn pace_chart_domain(strokes: &[Stroke]) -> (f64, f64) {
    pace_domain(strokes.iter().map(|stroke| stroke.pace))
}

/// Returns the cumulative distances of all splits but the last, in chart
/// units.
#[must_use]
pub fn split_boundary_distances(splits: &[Split], unit: DistanceUnit) -> Vec<f64> {
    if splits.len() <= 1 {
        return Vec::new();
    }
    let mut cumulative = 0.0;
    splits[..splits.len() - 1]
        .iter()
        .map(|split| {
            cumulative += split.distance;
            chart_distance(cumulative, unit)
        })
        .collect()
}

/// Returns the right end of the distance axis, in chart units: the last
/// distance of the strokes and the boundaries, with 2 % of space. The result
/// is 1 without a distance.
#[must_use]
pub fn distance_axis_end(strokes: &[Stroke], boundaries: &[f64], unit: DistanceUnit) -> f64 {
    let end = strokes
        .iter()
        .map(|stroke| chart_distance(stroke.d, unit))
        .chain(boundaries.iter().copied())
        .fold(0.0, f64::max);
    if end.is_finite() && end > 0.0 {
        end * 1.02
    } else {
        1.0
    }
}

/// Returns the ticks of a distance axis from 0 to `end` and their labels:
/// `max_intervals` round steps (1, 2, 2.5 or 5 × 10^k) at most.
#[must_use]
pub fn distance_ticks(end: f64, max_intervals: usize, locale: &Locale) -> Vec<(f64, String)> {
    if !end.is_finite() || end <= 0.0 || max_intervals == 0 {
        return Vec::new();
    }
    let smallest = end / max_intervals as f64;
    let exponent = smallest.log10().floor() as i32;
    // The factor, and the change of the number of decimals that it makes.
    let steps = [(1.0, 0), (2.0, 0), (2.5, 1), (5.0, 0), (10.0, -1)]
        .map(|(factor, decimals)| (factor * 10_f64.powi(exponent), decimals - exponent));
    // With one interval, no round step is between `smallest` and `end`. The
    // largest step below `end` then also gives one interval.
    let fits = |step: f64| step >= smallest && step <= end;
    let Some((step, decimals)) = steps
        .into_iter()
        .find(|(step, _)| fits(*step))
        .or_else(|| steps.into_iter().rfind(|(step, _)| *step <= end))
    else {
        return Vec::new();
    };
    let decimals = decimals.clamp(0, 6) as u8;
    (0..=(end / step) as usize)
        .map(|index| {
            let value = index as f64 * step;
            (value, locale.number(value, decimals))
        })
        .collect()
}

/// Returns the index of the stroke nearest to a chart distance.
#[must_use]
pub fn nearest_stroke(strokes: &[Stroke], x: f64, unit: DistanceUnit) -> Option<usize> {
    nearest_index(
        strokes.iter().map(|stroke| chart_distance(stroke.d, unit)),
        x,
    )
}

/// Tells if a stroke has a heart rate. A value between two gaps has no line in
/// the chart (`hr_series_segments`), but it counts.
#[must_use]
pub fn has_heart_rate(strokes: &[Stroke]) -> bool {
    strokes
        .iter()
        .filter_map(|stroke| stroke.hr)
        .any(|hr| hr.is_finite() && hr > 0.0)
}

/// One stroke at the cursor of the stroke charts. A value that the charts do
/// not draw is `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeReadout {
    /// The chart distance.
    pub x: f64,
    /// The negated pace.
    pub pace_y: Option<f64>,
    /// The watts.
    pub power_y: Option<f64>,
    /// The stroke rate.
    pub rate_y: Option<f64>,
    /// The heart rate.
    pub heart_rate_y: Option<f64>,
    /// The values as text: distance, pace, power, rate and heart rate.
    pub rows: Vec<ReadoutRow>,
}

/// Returns the readout of a stroke. A workout with no heart rate
/// (`has_heart_rate` clear) has no row for it, and a gap has a dash.
#[must_use]
pub fn stroke_readout(
    stroke: &Stroke,
    sport: Sport,
    unit: DistanceUnit,
    has_heart_rate: bool,
    locale: &Locale,
) -> StrokeReadout {
    let positive = |value: f64| (value.is_finite() && value > 0.0).then_some(value);
    let finite = |value: f64| value.is_finite().then_some(value);
    let whole = |value: Option<f64>, symbol: &str| match value {
        Some(value) => format!("{} {symbol}", value.round() as i64),
        None => "-".to_owned(),
    };
    let power = finite(stroke.watts);
    let rate = finite(stroke.spm);
    let heart_rate = stroke.hr.and_then(positive);
    let mut rows = vec![
        ReadoutRow::new(
            "replay.mDistance",
            fmt_distance_in(stroke.d, unit, locale),
            ColorRole::Distance,
        ),
        ReadoutRow::new(
            "replay.cPace",
            fmt_pace(stroke.pace, locale),
            ColorRole::Pace,
        ),
        ReadoutRow::new("replay.cPower", whole(power, "W"), ColorRole::Watts),
        ReadoutRow::new(
            "replay.cRate",
            whole(rate, sport.cadence_unit()),
            ColorRole::Cadence,
        ),
    ];
    if has_heart_rate {
        rows.push(ReadoutRow::new(
            "replay.cHeart",
            whole(heart_rate, "bpm"),
            ColorRole::HeartRate,
        ));
    }
    StrokeReadout {
        x: chart_distance(stroke.d, unit),
        pace_y: positive(stroke.pace).map(|pace| -pace),
        power_y: power,
        rate_y: rate,
        heart_rate_y: heart_rate,
        rows,
    }
}

/// Returns flat pairs of negated pace against chart distance. The
/// negation puts a fast pace at the top.
#[must_use]
pub fn pace_series(strokes: &[Stroke], unit: DistanceUnit) -> Vec<f64> {
    let mut series = Vec::with_capacity(strokes.len() * 2);
    for stroke in strokes {
        series.push(chart_distance(stroke.d, unit));
        series.push(-stroke.pace);
    }
    series
}

/// Returns flat pairs of watts against chart distance.
#[must_use]
pub fn power_series(strokes: &[Stroke], unit: DistanceUnit) -> Vec<f64> {
    let mut series = Vec::with_capacity(strokes.len() * 2);
    for stroke in strokes {
        series.push(chart_distance(stroke.d, unit));
        series.push(stroke.watts);
    }
    series
}

/// Returns flat pairs of stroke rate against chart distance.
#[must_use]
pub fn rate_series(strokes: &[Stroke], unit: DistanceUnit) -> Vec<f64> {
    let mut series = Vec::with_capacity(strokes.len() * 2);
    for stroke in strokes {
        series.push(chart_distance(stroke.d, unit));
        series.push(stroke.spm);
    }
    series
}

/// Returns flat pairs of heart rate against chart distance, one series
/// for each contiguous run. A stroke without heart rate breaks the line,
/// thus Qt Graphs does not plot a false 0 bpm value.
#[must_use]
pub fn hr_series_segments(strokes: &[Stroke], unit: DistanceUnit) -> Vec<Vec<f64>> {
    let mut segments: Vec<Vec<f64>> = Vec::new();
    let mut current: Vec<f64> = Vec::new();
    for stroke in strokes {
        match stroke.hr {
            Some(hr) if hr.is_finite() && hr > 0.0 => {
                current.push(chart_distance(stroke.d, unit));
                current.push(hr);
            }
            _ => {
                if current.len() >= 4 {
                    segments.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
            }
        }
    }
    if current.len() >= 4 {
        segments.push(current);
    }
    segments
}

/// Returns the largest finite y in a flat series, or 0 if it is empty.
#[must_use]
pub fn series_max(series: &[f64]) -> f64 {
    let mut max = 0.0_f64;
    for value in series.iter().skip(1).step_by(2) {
        if value.is_finite() && *value > max {
            max = *value;
        }
    }
    max
}

/// The summary values of the "Split Focus" panel. QML supplies only the
/// labels.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeOverview {
    /// `true` if the workout has strokes.
    pub has_strokes: bool,
    /// The stroke count.
    pub count: i64,
    /// The split count.
    pub split_count: i64,
    /// The mean pace in seconds per 500 m.
    pub average_pace: f64,
    /// The mean pace as text (`fmt_pace`).
    pub average_pace_text: String,
    /// The peak watts.
    pub peak_watts: f64,
    /// The mean watts.
    pub average_watts: f64,
    /// The mean watts as rounded text.
    pub average_watts_text: String,
    /// The peak watts as rounded text.
    pub peak_watts_text: String,
}

/// Returns the summary for the panel header and screen readers.
#[must_use]
pub fn overview(detail_strokes: &[Stroke], splits: &[Split], locale: &Locale) -> StrokeOverview {
    let summary: StrokeSummary = stroke_summary(detail_strokes);
    StrokeOverview {
        has_strokes: !detail_strokes.is_empty(),
        count: summary.count as i64,
        split_count: splits.len() as i64,
        average_pace: summary.average_pace,
        average_pace_text: fmt_pace(summary.average_pace, locale),
        average_watts: summary.average_watts,
        average_watts_text: summary.average_watts.round().to_string(),
        peak_watts: summary.peak_watts,
        peak_watts_text: summary.peak_watts.round().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use rowplay_core::demo::{demo_details, mock_workout_detail};

    use super::*;

    fn stroke(t: f64, d: f64, pace: f64) -> Stroke {
        Stroke::new(t, d, pace, 24.0, 200.0)
    }

    #[test]
    fn downsample_keeps_endpoints_and_bound() {
        let strokes: Vec<Stroke> = (0..2000)
            .map(|i| stroke(f64::from(i), f64::from(i) * 5.0, 120.0))
            .collect();
        let sampled = downsample_strokes(&strokes, STROKE_CHART_LIMIT);
        assert_eq!(sampled.len(), STROKE_CHART_LIMIT);
        assert_eq!(sampled.first().unwrap().t, 0.0);
        assert_eq!(sampled.last().unwrap().t, 1999.0);

        let short: Vec<Stroke> = (0..10)
            .map(|i| stroke(f64::from(i), f64::from(i), 120.0))
            .collect();
        assert_eq!(downsample_strokes(&short, STROKE_CHART_LIMIT).len(), 10);
        assert!(downsample_strokes(&short, 0).is_empty());
        assert_eq!(downsample_strokes(&short, 1).len(), 1);
    }

    #[test]
    fn pace_domain_pads_and_falls_back() {
        let strokes = vec![stroke(0.0, 0.0, 120.0), stroke(10.0, 50.0, 130.0)];
        let (low, high) = pace_chart_domain(&strokes);
        assert!((low - (-133.0)).abs() < 1e-9);
        assert!((high - (-117.0)).abs() < 1e-9);
        assert_eq!(pace_chart_domain(&[]), (-180.0, -60.0));
        let junk = vec![stroke(0.0, 0.0, 0.0), stroke(1.0, 1.0, f64::NAN)];
        assert_eq!(pace_chart_domain(&junk), (-180.0, -60.0));
    }

    /// The ticks of the detail pace chart show formatted paces, with the
    /// slowest pace on the bottom tick.
    #[test]
    fn pace_axis_ticks_over_the_stroke_domain_read_as_paces() {
        let strokes = vec![
            stroke(0.0, 0.0, 118.0),
            stroke(10.0, 50.0, 125.0),
            stroke(20.0, 100.0, 121.0),
        ];
        let domain = pace_chart_domain(&strokes);
        let ticks = crate::dashboard::pace_axis_labels(domain, 4, &Locale::c());
        assert_eq!(ticks.len(), 4);
        assert_eq!(ticks[0].0, domain.0);
        assert_eq!(ticks[3].0, domain.1);
        for (value, label) in &ticks {
            assert!(*value < 0.0, "axis values stay negated (fast is up)");
            assert_eq!(*label, fmt_pace(-value, &Locale::c()));
            assert!(!label.starts_with('-'), "{label} reads as a pace");
        }
        assert!(-ticks[0].0 > -ticks[3].0, "the bottom tick is the slowest");
        // The placeholder domain also gives pace labels.
        let empty = crate::dashboard::pace_axis_labels(pace_chart_domain(&[]), 4, &Locale::c());
        assert_eq!(
            empty.first().map(|(_, label)| label.as_str()),
            Some("3:00.0/500m")
        );
    }

    #[test]
    fn split_boundaries_accumulate_except_the_last() {
        let splits = vec![
            Split::new(0, 500.0, 120.0, 120.0),
            Split::new(1, 500.0, 121.0, 121.0),
            Split::new(2, 1000.0, 122.0, 122.0),
        ];
        let metric = split_boundary_distances(&splits, DistanceUnit::Metric);
        assert_eq!(metric.len(), 2);
        assert!((metric[0] - 0.5).abs() < 1e-9);
        assert!((metric[1] - 1.0).abs() < 1e-9);
        let imperial = split_boundary_distances(&splits, DistanceUnit::Imperial);
        assert!((imperial[0] - 500.0 / METRES_PER_MILE).abs() < 1e-9);
        assert!(split_boundary_distances(&splits[..1], DistanceUnit::Metric).is_empty());
    }

    #[test]
    fn distance_ticks_are_round_and_fit_the_axis() {
        let labels = |end, max| -> Vec<String> {
            distance_ticks(end, max, &Locale::c())
                .into_iter()
                .map(|(_, label)| label)
                .collect()
        };
        assert_eq!(labels(2.04, 5), ["0.0", "0.5", "1.0", "1.5", "2.0"]);
        assert_eq!(labels(2.04, 2), ["0", "2"]);
        assert_eq!(labels(2.04, 1), ["0", "2"]);
        assert_eq!(labels(0.51, 3), ["0.0", "0.2", "0.4"]);
        assert_eq!(labels(0.98, 4), ["0.00", "0.25", "0.50", "0.75"]);
        assert_eq!(labels(43.0, 5), ["0", "10", "20", "30", "40"]);
        assert_eq!(
            distance_ticks(2.04, 5, &Locale::new("de"))[1],
            (0.5, "0,5".to_owned())
        );
        for max in 1..12 {
            for end in [0.102, 0.51, 1.02, 3.17, 21.5] {
                let ticks = distance_ticks(end, max, &Locale::c());
                assert!((2..=max + 1).contains(&ticks.len()), "{end} km in {max}");
                assert!(ticks.iter().all(|(value, _)| *value <= end));
            }
        }
        assert!(labels(f64::NAN, 5).is_empty());
        assert!(labels(2.0, 0).is_empty());
    }

    #[test]
    fn the_distance_axis_ends_after_the_last_stroke_and_boundary() {
        let strokes = [stroke(0.0, 0.0, 120.0), stroke(10.0, 500.0, 130.0)];
        let end = |rows: &[Stroke], boundaries: &[f64]| {
            distance_axis_end(rows, boundaries, DistanceUnit::Metric)
        };
        assert!((end(&strokes, &[]) - 0.51).abs() < 1e-9);
        assert!((end(&strokes, &[1.0]) - 1.02).abs() < 1e-9);
        assert_eq!(end(&[], &[]), 1.0);
    }

    #[test]
    fn flat_series_interleave_axes() {
        let strokes = vec![stroke(0.0, 0.0, 120.0), stroke(10.0, 500.0, 130.0)];
        let pace = pace_series(&strokes, DistanceUnit::Metric);
        assert_eq!(pace, vec![0.0, -120.0, 0.5, -130.0]);
        let power = power_series(&strokes, DistanceUnit::Metric);
        assert_eq!(power, vec![0.0, 200.0, 0.5, 200.0]);
        let rate = rate_series(&strokes, DistanceUnit::Metric);
        assert_eq!(rate, vec![0.0, 24.0, 0.5, 24.0]);
    }

    #[test]
    fn hr_segments_break_on_missing_samples() {
        let mut strokes = vec![
            stroke(0.0, 0.0, 120.0),
            stroke(5.0, 25.0, 120.0),
            stroke(10.0, 50.0, 120.0),
        ];
        strokes[0].hr = Some(140.0);
        strokes[1].hr = Some(145.0);
        strokes[2].hr = Some(150.0);
        let mut gap = stroke(15.0, 75.0, 120.0); // no HR
        gap.hr = None;
        strokes.push(gap);
        let mut after = stroke(20.0, 100.0, 120.0);
        after.hr = Some(152.0);
        strokes.push(after);
        let mut after2 = stroke(25.0, 125.0, 120.0);
        after2.hr = Some(154.0);
        strokes.push(after2);

        let segments = hr_series_segments(&strokes, DistanceUnit::Metric);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0], vec![0.0, 140.0, 0.025, 145.0, 0.05, 150.0]);
        assert_eq!(segments[1], vec![0.1, 152.0, 0.125, 154.0]);
        assert!(hr_series_segments(&[stroke(0.0, 0.0, 120.0)], DistanceUnit::Metric).is_empty());
    }

    #[test]
    fn a_readout_has_the_values_of_the_nearest_stroke() {
        let mut strokes = vec![stroke(0.0, 0.0, 120.0), stroke(300.0, 1250.0, 118.3)];
        strokes[0].hr = Some(140.0);
        let index = nearest_stroke(&strokes, 0.7, DistanceUnit::Metric).expect("a stroke");
        assert_eq!(index, 1);
        assert_eq!(nearest_stroke(&[], 0.7, DistanceUnit::Metric), None);

        assert!(has_heart_rate(&strokes), "one value between gaps counts");
        assert!(!has_heart_rate(&strokes[1..]));

        let texts = |sport, unit, has_heart_rate| -> Vec<String> {
            stroke_readout(&strokes[index], sport, unit, has_heart_rate, &Locale::c())
                .rows
                .into_iter()
                .map(|row| row.value_text)
                .collect()
        };
        // The second stroke is in a gap of the heart rate.
        assert_eq!(
            texts(Sport::Rower, DistanceUnit::Metric, true),
            ["1.25 km", "1:58.3/500m", "200 W", "24 spm", "-"]
        );
        assert_eq!(
            texts(Sport::Bike, DistanceUnit::Imperial, false),
            ["0.78 mi", "1:58.3/500m", "200 W", "24 rpm"]
        );

        let gap = stroke_readout(
            &strokes[1],
            Sport::Rower,
            DistanceUnit::Metric,
            true,
            &Locale::c(),
        );
        assert_eq!((gap.x, gap.pace_y), (1.25, Some(-118.3)));
        assert_eq!(gap.heart_rate_y, None);
        let still = stroke_readout(
            &stroke(0.0, 0.0, 0.0),
            Sport::Rower,
            DistanceUnit::Metric,
            true,
            &Locale::c(),
        );
        assert_eq!(still.pace_y, None, "the chart does not draw a pace of 0");
    }

    #[test]
    fn series_max_scans_the_y_lane() {
        assert_eq!(series_max(&[]), 0.0);
        assert_eq!(series_max(&[0.0, 120.0, 1.0, 350.5, 2.0, 90.0]), 350.5);
        assert_eq!(series_max(&[0.0, f64::NAN, 1.0, -5.0]), 0.0);
    }

    #[test]
    fn overview_handles_stroke_less_and_synthesised_workouts() {
        let strokeless = demo_details()
            .into_iter()
            .find(|d| d.strokes.is_empty())
            .expect("demo piece without strokes");
        let empty = overview(&strokeless.strokes, &strokeless.splits, &Locale::c());
        assert!(!empty.has_strokes);
        assert_eq!(empty.count, 0);

        let detail = mock_workout_detail(1001).expect("demo 1001");
        let summary = overview(&detail.strokes, &detail.splits, &Locale::c());
        assert!(summary.has_strokes);
        assert!(summary.count > 0);
        assert!(summary.average_watts > 0.0);
        assert!(summary.average_pace_text.contains(':'));
        assert!(
            summary
                .average_watts_text
                .chars()
                .all(|c| c.is_ascii_digit())
        );
        assert_eq!(summary.split_count, detail.splits.len() as i64);
        assert_eq!(distance_axis_label(DistanceUnit::Metric), "km");
    }
}
