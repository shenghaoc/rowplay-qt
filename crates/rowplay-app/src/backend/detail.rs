// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Detail` QML singleton: the header, metric strip, table of splits
//! and intervals, targets and stroke series of the selected workout.
//!
//! `rowplay_viewmodel::{detail, strokes}` makes each
//! string and series. This adapter converts them to bridge types. A stroke
//! series is a flat `[x0,y0,…]` vector that Qt Graphs loads with one
//! `replace`.

use qtbridge::QmlElement;
use qtbridge::qobject;
use rowplay_core::models::{DistanceUnit, Sport, Stroke, WorkoutDetail};
use rowplay_viewmodel::dashboard::pace_axis_labels;
use rowplay_viewmodel::detail::{
    header, metric_strip, split_column_ids, split_rows, splits_section_id, target_rows,
};
use rowplay_viewmodel::strokes::{
    STROKE_CHART_LIMIT, distance_axis_end, distance_axis_label, distance_ticks, downsample_strokes,
    has_heart_rate, hr_series_segments, nearest_stroke, overview, pace_chart_domain, pace_series,
    power_series, rate_series, series_max, split_boundary_distances, stroke_readout,
};

use crate::backend::AppState;

/// The selection id of the dashboard.
const DASHBOARD_SELECTION: i64 = -1;

pub(crate) struct DetailBackend {
    selected_workout_id: i64,
    has_selection: bool,
    // The header.
    workout_type: String,
    sport_name: String,
    date_text: String,
    time_text: String,
    source_text: String,
    is_interval: bool,
    has_comments: bool,
    comments: String,
    has_stroke_data: bool,
    header_accessible: String,
    // The metric strip, the splits and the targets, as JSON arrays.
    strip_json: serde_json::Value,
    splits_json: serde_json::Value,
    targets_json: serde_json::Value,
    splits_section_id: String,
    split_column_ids: Vec<String>,
    // The stroke analysis.
    has_strokes: bool,
    stroke_count: i64,
    split_count: i64,
    average_pace_rule_y: f64,
    average_pace_text: String,
    average_watts: f64,
    peak_watts: f64,
    average_watts_text: String,
    peak_watts_text: String,
    rate_max: f64,
    hr_max: f64,
    pace_series: Vec<f64>,
    power_series: Vec<f64>,
    rate_series: Vec<f64>,
    hr_segments_json: serde_json::Value,
    pace_domain_low: f64,
    pace_domain_high: f64,
    // The negated values of the pace-axis ticks and their pace labels. Rust
    // formats the labels.
    pace_axis_values: Vec<f64>,
    pace_axis_labels: Vec<String>,
    split_boundaries: Vec<f64>,
    distance_axis: String,
    distance_axis_end: f64,
    /// The strokes that the charts draw, for the readout at the cursor.
    chart_strokes: Vec<Stroke>,
    chart_stroke_count: i64,
    chart_has_heart_rate: bool,
    chart_unit: DistanceUnit,
    chart_sport: Sport,
}

impl Default for DetailBackend {
    fn default() -> Self {
        DetailBackend {
            selected_workout_id: DASHBOARD_SELECTION,
            has_selection: false,
            workout_type: String::new(),
            sport_name: String::new(),
            date_text: String::new(),
            time_text: String::new(),
            source_text: String::new(),
            is_interval: false,
            has_comments: false,
            comments: String::new(),
            has_stroke_data: false,
            header_accessible: String::new(),
            strip_json: serde_json::Value::Array(Vec::new()),
            splits_json: serde_json::Value::Array(Vec::new()),
            targets_json: serde_json::Value::Array(Vec::new()),
            splits_section_id: "replay.splitBreakdown".to_owned(),
            split_column_ids: split_column_ids()
                .iter()
                .map(|id| (*id).to_owned())
                .collect(),
            has_strokes: false,
            stroke_count: 0,
            split_count: 0,
            average_pace_rule_y: f64::NAN,
            average_pace_text: String::new(),
            average_watts: 0.0,
            peak_watts: 0.0,
            average_watts_text: String::new(),
            peak_watts_text: String::new(),
            rate_max: 0.0,
            hr_max: 0.0,
            pace_series: Vec::new(),
            power_series: Vec::new(),
            rate_series: Vec::new(),
            hr_segments_json: serde_json::Value::Array(Vec::new()),
            pace_domain_low: -180.0,
            pace_domain_high: -60.0,
            pace_axis_values: Vec::new(),
            pace_axis_labels: Vec::new(),
            split_boundaries: Vec::new(),
            distance_axis: "km".to_owned(),
            distance_axis_end: 1.0,
            chart_strokes: Vec::new(),
            chart_stroke_count: 0,
            chart_has_heart_rate: false,
            chart_unit: DistanceUnit::Metric,
            chart_sport: Sport::Rower,
        }
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl DetailBackend {
    qproperty!(
        "selectedWorkoutId",
        Member = selected_workout_id,
        Notify = detail_changed
    );
    qproperty!(
        "hasSelection",
        Member = has_selection,
        Notify = detail_changed
    );
    qproperty!(
        "workoutType",
        Member = workout_type,
        Notify = detail_changed
    );
    qproperty!("sportName", Member = sport_name, Notify = detail_changed);
    // A short date in the locale format, from the view-model.
    qproperty!("dateText", Member = date_text, Notify = detail_changed);
    qproperty!("timeText", Member = time_text, Notify = detail_changed);
    qproperty!("sourceText", Member = source_text, Notify = detail_changed);
    qproperty!("isInterval", Member = is_interval, Notify = detail_changed);
    qproperty!(
        "hasComments",
        Member = has_comments,
        Notify = detail_changed
    );
    qproperty!("comments", Member = comments, Notify = detail_changed);
    qproperty!(
        "hasStrokeData",
        Member = has_stroke_data,
        Notify = detail_changed
    );
    qproperty!(
        "headerAccessible",
        Member = header_accessible,
        Notify = detail_changed
    );
    qproperty!("stripJson", Member = strip_json, Notify = detail_changed);
    qproperty!("splitsJson", Member = splits_json, Notify = detail_changed);
    qproperty!(
        "targetsJson",
        Member = targets_json,
        Notify = detail_changed
    );
    qproperty!(
        "splitsSectionId",
        Member = splits_section_id,
        Notify = detail_changed
    );
    qproperty!("splitColumnIds", Member = split_column_ids, Constant);
    qproperty!("hasStrokes", Member = has_strokes, Notify = detail_changed);
    qproperty!(
        "strokeCount",
        Member = stroke_count,
        Notify = detail_changed
    );
    qproperty!("splitCount", Member = split_count, Notify = detail_changed);
    qproperty!(
        "averagePaceText",
        Member = average_pace_text,
        Notify = detail_changed
    );
    qproperty!(
        "averageWattsText",
        Member = average_watts_text,
        Notify = detail_changed
    );
    qproperty!(
        "peakWattsText",
        Member = peak_watts_text,
        Notify = detail_changed
    );
    // The negated mean pace for the average rule. NaN without strokes.
    qproperty!(
        "averagePaceRuleY",
        Member = average_pace_rule_y,
        Notify = detail_changed
    );
    qproperty!("peakWatts", Member = peak_watts, Notify = detail_changed);
    qproperty!(
        "averageWatts",
        Member = average_watts,
        Notify = detail_changed
    );
    // The maxima of the rate and heart-rate charts.
    qproperty!("rateMax", Member = rate_max, Notify = detail_changed);
    qproperty!("hrMax", Member = hr_max, Notify = detail_changed);
    // Flat [x0,y0,…] series in chart units (km or mi), 500 points at most.
    qproperty!("paceSeries", Member = pace_series, Notify = detail_changed);
    qproperty!(
        "powerSeries",
        Member = power_series,
        Notify = detail_changed
    );
    qproperty!("rateSeries", Member = rate_series, Notify = detail_changed);
    qproperty!(
        "hrSegmentsJson",
        Member = hr_segments_json,
        Notify = detail_changed
    );
    qproperty!(
        "paceDomainLow",
        Member = pace_domain_low,
        Notify = detail_changed
    );
    qproperty!(
        "paceDomainHigh",
        Member = pace_domain_high,
        Notify = detail_changed
    );
    // The pace tick values (negated seconds for each 500 m) and their labels.
    // The stroke pace chart shows these labels at its axis ticks.
    qproperty!(
        "paceAxisValues",
        Member = pace_axis_values,
        Notify = detail_changed
    );
    qproperty!(
        "paceAxisLabels",
        Member = pace_axis_labels,
        Notify = detail_changed
    );
    qproperty!(
        "splitBoundaries",
        Member = split_boundaries,
        Notify = detail_changed
    );
    qproperty!(
        "distanceAxis",
        Member = distance_axis,
        Notify = detail_changed
    );
    // The right end of the distance axis of each stroke chart.
    qproperty!(
        "distanceAxisEnd",
        Member = distance_axis_end,
        Notify = detail_changed
    );

    // The number of strokes that the charts draw, 500 at most.
    qproperty!(
        "chartStrokeCount",
        Member = chart_stroke_count,
        Notify = detail_changed
    );

    #[qsignal]
    fn detail_changed(&mut self);

    /// Selects the workout for the detail screen. `-1` clears the selection.
    /// QML calls this slot from `Library.selectionChanged`.
    #[qslot]
    fn select_workout(&mut self, id: i64) {
        self.selected_workout_id = id;
        self.apply_selection();
        self.detail_changed();
    }

    /// Returns the ticks of the distance axis as `values` and `labels`, with
    /// `max_intervals` intervals at most.
    #[qslot]
    fn distance_ticks(&self, max_intervals: i32) -> serde_json::Value {
        let ticks = distance_ticks(
            self.distance_axis_end,
            usize::try_from(max_intervals).unwrap_or(0),
            &AppState::get().locale(),
        );
        let (values, labels): (Vec<f64>, Vec<String>) = ticks.into_iter().unzip();
        serde_json::json!({ "values": values, "labels": labels })
    }

    /// Returns the index of the drawn stroke nearest to a position on the
    /// distance axis, or -1 without strokes.
    #[qslot]
    fn nearest_stroke(&self, x: f64) -> i64 {
        nearest_stroke(&self.chart_strokes, x, self.chart_unit).map_or(-1, |index| index as i64)
    }

    /// Returns the values of a drawn stroke, or `null` for an index out of the
    /// range. `x` and the `…Y` members are in chart units, and a value that a
    /// chart does not draw is `null`.
    #[qslot]
    fn stroke_readout(&self, index: i64) -> serde_json::Value {
        let Some(stroke) = usize::try_from(index)
            .ok()
            .and_then(|index| self.chart_strokes.get(index))
        else {
            return serde_json::Value::Null;
        };
        let readout = stroke_readout(
            stroke,
            self.chart_sport,
            self.chart_unit,
            self.chart_has_heart_rate,
            &AppState::get().locale(),
        );
        serde_json::json!({
            "x": readout.x,
            "paceY": readout.pace_y,
            "powerY": readout.power_y,
            "rateY": readout.rate_y,
            "heartRateY": readout.heart_rate_y,
            "rows": super::readout_rows(readout.rows),
        })
    }

    /// Reads the shared snapshot again and renders it with the current
    /// preferences.
    #[qslot]
    fn refresh(&mut self) {
        self.apply_selection();
        self.detail_changed();
    }
}

impl DetailBackend {
    fn apply_selection(&mut self) {
        let state = AppState::get();
        let details = state.details();
        let selected = details
            .iter()
            .find(|detail| detail.id() == self.selected_workout_id);
        self.has_selection = selected.is_some();
        match selected {
            Some(detail) => {
                let prefs = state.prefs();
                let tz = prefs.home_timezone.as_deref();
                let unit = prefs.preferred_distance_unit;
                self.fill(detail, &state.locale(), tz, unit);
            }
            None => self.clear(),
        }
    }

    fn fill(
        &mut self,
        detail: &WorkoutDetail,
        locale: &rowplay_qtcore::Locale,
        home_timezone: Option<&str>,
        unit: DistanceUnit,
    ) {
        let workout = &detail.workout;
        let header = header(detail, locale, home_timezone);
        self.workout_type = header.title;
        header.sport_name.clone_into(&mut self.sport_name);
        self.date_text = header.date_text;
        self.time_text = header.time_text;
        self.source_text = header.source_text;
        self.is_interval = header.is_interval;
        self.comments = header.comments;
        self.has_comments = !self.comments.is_empty();
        self.has_stroke_data = workout.has_stroke_data;
        self.header_accessible = header.accessible_text;

        self.strip_json = serde_json::to_value(
            metric_strip(detail, unit, locale)
                .into_iter()
                .map(|metric| {
                    serde_json::json!({
                        "labelId": metric.label_id,
                        "valueText": metric.value_text,
                        "role": metric.role.index(),
                        "accessibleLabelId": metric.accessible_label_id,
                        "accessibleValue": metric.accessible_value,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();
        self.splits_json = serde_json::to_value(
            split_rows(detail, unit, locale)
                .into_iter()
                .map(|row| {
                    serde_json::json!({
                        "index": row.index,
                        "numberText": row.number_text,
                        "distanceText": row.distance_text,
                        "timeText": row.time_text,
                        "paceText": row.pace_text,
                        "cadenceText": row.cadence_text,
                        "powerText": row.power_text,
                        "hrText": row.hr_text,
                        "isRest": row.is_rest,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();
        self.targets_json = serde_json::to_value(
            target_rows(detail, locale)
                .into_iter()
                .map(|row| {
                    serde_json::json!({
                        "labelId": row.label_id,
                        "valueText": row.value_text,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();
        splits_section_id(detail.workout.is_interval).clone_into(&mut self.splits_section_id);

        // The stroke analysis uses the downsampled sample.
        let sampled = downsample_strokes(&detail.strokes, STROKE_CHART_LIMIT);
        let summary = overview(&detail.strokes, &detail.splits, locale);
        self.has_strokes = summary.has_strokes;
        self.stroke_count = summary.count;
        self.split_count = summary.split_count;
        self.average_pace_rule_y = if summary.has_strokes && summary.average_pace > 0.0 {
            -summary.average_pace
        } else {
            f64::NAN
        };
        self.peak_watts = summary.peak_watts;
        self.average_pace_text = summary.average_pace_text;
        self.average_watts = summary.average_watts;
        self.average_watts_text = summary.average_watts_text;
        self.peak_watts_text = summary.peak_watts_text;
        self.pace_series = pace_series(&sampled, unit);
        self.power_series = power_series(&sampled, unit);
        self.rate_series = rate_series(&sampled, unit);
        let hr_segments = hr_series_segments(&sampled, unit);
        self.rate_max = series_max(&self.rate_series);
        self.hr_max = hr_segments
            .iter()
            .map(|segment| series_max(segment))
            .fold(0.0_f64, f64::max);
        self.hr_segments_json = serde_json::to_value(hr_segments).unwrap_or_default();
        let domain = pace_chart_domain(&detail.strokes);
        self.pace_domain_low = domain.0;
        self.pace_domain_high = domain.1;
        let axis = pace_axis_labels(domain, 4, locale);
        self.pace_axis_values = axis.iter().map(|(value, _)| *value).collect();
        self.pace_axis_labels = axis.into_iter().map(|(_, label)| label).collect();
        self.split_boundaries = split_boundary_distances(&detail.splits, unit);
        distance_axis_label(unit).clone_into(&mut self.distance_axis);
        self.distance_axis_end = distance_axis_end(&sampled, &self.split_boundaries, unit);
        self.chart_stroke_count = sampled.len() as i64;
        self.chart_has_heart_rate = has_heart_rate(&sampled);
        self.chart_strokes = sampled;
        self.chart_unit = unit;
        self.chart_sport = workout.sport;
    }

    fn clear(&mut self) {
        self.workout_type.clear();
        self.sport_name.clear();
        self.date_text.clear();
        self.time_text.clear();
        self.source_text.clear();
        self.is_interval = false;
        self.has_comments = false;
        self.comments.clear();
        self.has_stroke_data = false;
        self.header_accessible.clear();
        self.strip_json = serde_json::Value::Array(Vec::new());
        self.splits_json = serde_json::Value::Array(Vec::new());
        self.targets_json = serde_json::Value::Array(Vec::new());
        "replay.splitBreakdown".clone_into(&mut self.splits_section_id);
        self.has_strokes = false;
        self.stroke_count = 0;
        self.split_count = 0;
        self.average_pace_rule_y = f64::NAN;
        self.average_pace_text.clear();
        self.average_watts = 0.0;
        self.average_watts_text.clear();
        self.peak_watts = 0.0;
        self.peak_watts_text.clear();
        self.rate_max = 0.0;
        self.hr_max = 0.0;
        self.pace_series.clear();
        self.power_series.clear();
        self.rate_series.clear();
        self.hr_segments_json = serde_json::Value::Array(Vec::new());
        self.pace_domain_low = -180.0;
        self.pace_domain_high = -60.0;
        self.pace_axis_values.clear();
        self.pace_axis_labels.clear();
        self.split_boundaries.clear();
        self.distance_axis_end = 1.0;
        self.chart_strokes.clear();
        self.chart_stroke_count = 0;
    }
}

// Manual registration keeps the `RowPlay` URI (docs/qt-bridges-notes.md).
impl QmlElement for DetailBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Detail";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
