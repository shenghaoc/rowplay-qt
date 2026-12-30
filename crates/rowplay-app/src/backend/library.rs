// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Library` QML singleton: the workout set, the list query, the sidebar
//! list model, the dashboard data, the selection and the navigation state.
//!
//! The sidebar list is a qtbridge `QListModel` with one `SidebarRowItem`
//! for each visible row. `reset()` replaces all rows, thus a large library
//! needs no QObject for each row. `rowplay_viewmodel` makes all display
//! strings.

use std::collections::BTreeSet;

use qtbridge::QModelItem;
use qtbridge::QmlElement;
use qtbridge::qobject;
use qtbridge::qtbridge_interfaces::{QListModel, QListModelBase};
use rowplay_core::analytics::dashboard_summary;
use rowplay_core::models::{Sport, Workout, WorkoutDetail};
use rowplay_core::workout_query::{
    SortDir, WorkoutListQuery, filter_and_sort_workouts, pb_workout_ids,
};
use rowplay_platform::library::{WorkoutLibrarySnapshot, WorkoutLibrarySource, load_library};
use rowplay_platform::workout_cache::CacheError;
use rowplay_viewmodel::chart::nearest_index;
use rowplay_viewmodel::dashboard::{
    PacePoint, by_sport_series, distance_axis_label, pace_axis_labels, pace_chart_sport, pb_cards,
    recent_pace_domain, recent_pace_series, tiles,
};
use rowplay_viewmodel::library::{
    normalize_day_key, sidebar_rows, sort_field_id, sort_fields, toggle_sort,
};
use rowplay_viewmodel::nav::{DetailNavigationState, ReplayUnavailability};

use crate::backend::{AppState, trace};

/// The selection id of the dashboard.
const DASHBOARD_SELECTION: i64 = -1;

/// One sidebar row. The field names are the QML role names.
#[derive(Clone, Default, QModelItem)]
pub(crate) struct SidebarRowItem {
    /// The Concept2 result id.
    pub workout_id: i64,
    /// The workout type of the logbook, or the sport name.
    pub title: String,
    /// The short date in the locale format.
    pub date_text: String,
    /// The time of day at the monitor.
    pub time_text: String,
    /// The distance in the preferred unit.
    pub distance_text: String,
    /// The pace.
    pub pace_text: String,
    /// The machine key (`rower`, `skierg` or `bike`).
    pub sport_key: String,
    /// The sport name (a trademark, not translated).
    pub sport_name: String,
    /// True for a personal best.
    pub is_pb: bool,
    /// The `YYYY-MM-DD` day key.
    pub section: String,
    /// The day header, on each row for the QML sections.
    pub section_text: String,
    /// True for the first row of a day section.
    pub is_section_start: bool,
    /// The text for a screen reader.
    pub accessible_text: String,
}

/// The backend for the library sidebar, the dashboard data and the shell
/// navigation.
pub(crate) struct LibraryBackend {
    details: Vec<WorkoutDetail>,
    summaries: Vec<Workout>,
    query: WorkoutListQuery,
    pb_ids: BTreeSet<i64>,
    nav_state: DetailNavigationState,
    rows: Vec<SidebarRowItem>,
    selected_workout_id: i64,
    filtered_count: i64,
    total_count: i64,
    is_demo_library: bool,
    /// True if the library came from a cache that holds a workout.
    has_cached_workouts: bool,
    is_empty: bool,
    cache_error: String,
    sport_names: Vec<String>,
    sport_filter_index: i32,
    search_text: String,
    date_from: String,
    date_to: String,
    /// Today as a day key in the home timezone. The date fields show it as
    /// an example.
    day_key_example: String,
    sort_field_index: i32,
    sort_ascending: bool,
    sort_field_ids: Vec<String>,
    tiles_json: serde_json::Value,
    pb_cards_json: serde_json::Value,
    sport_bar_labels: Vec<String>,
    sport_bar_values: Vec<f64>,
    pace_series: Vec<f64>,
    pace_date_texts: Vec<String>,
    pace_points: Vec<PacePoint>,
    pace_domain_low: f64,
    pace_domain_high: f64,
    pace_axis_values: Vec<f64>,
    pace_axis_labels: Vec<String>,
    distance_axis: String,
    pace_sport_name: String,
    is_replay_presented: bool,
    replay_workout_id: i64,
    /// The reason for a refused replay request, as an int of
    /// `ReplayUnavailability`: 0 = none, 1 = library loading, 2 = no
    /// selection, 3 = no stroke data, 4 = already presented.
    replay_block_reason: i32,
}

impl Default for LibraryBackend {
    fn default() -> Self {
        let sport_names = [Sport::Rower, Sport::Skierg, Sport::Bike]
            .iter()
            .map(|sport| sport.display_name().to_owned())
            .collect();
        let sort_field_ids = sort_fields()
            .iter()
            .map(|field| sort_field_id(*field).to_owned())
            .collect();
        let mut backend = LibraryBackend {
            details: Vec::new(),
            summaries: Vec::new(),
            query: WorkoutListQuery::default(),
            pb_ids: BTreeSet::new(),
            nav_state: DetailNavigationState::new(),
            rows: Vec::new(),
            selected_workout_id: DASHBOARD_SELECTION,
            filtered_count: 0,
            total_count: 0,
            is_demo_library: false,
            has_cached_workouts: false,
            is_empty: true,
            cache_error: String::new(),
            sport_names,
            sport_filter_index: 0,
            search_text: String::new(),
            date_from: String::new(),
            date_to: String::new(),
            day_key_example: String::new(),
            sort_field_index: 0,
            sort_ascending: false,
            sort_field_ids,
            tiles_json: serde_json::Value::Array(Vec::new()),
            pb_cards_json: serde_json::Value::Array(Vec::new()),
            sport_bar_labels: Vec::new(),
            sport_bar_values: Vec::new(),
            pace_series: Vec::new(),
            pace_date_texts: Vec::new(),
            pace_points: Vec::new(),
            pace_domain_low: -180.0,
            pace_domain_high: -60.0,
            pace_axis_values: Vec::new(),
            pace_axis_labels: Vec::new(),
            distance_axis: "km".to_owned(),
            pace_sport_name: Sport::Rower.display_name().to_owned(),
            is_replay_presented: false,
            replay_workout_id: DASHBOARD_SELECTION,
            replay_block_reason: 0,
        };
        backend.reload_data();
        backend
    }
}

impl QListModel for LibraryBackend {
    type Item = SidebarRowItem;

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn get(&self, index: usize) -> Option<&Self::Item> {
        self.rows.get(index)
    }

    fn reset_unnotified(&mut self) {
        // `rebuild` replaced the data.
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase, Base = QListModel)]
impl LibraryBackend {
    qproperty!(
        "selectedWorkoutId",
        Member = selected_workout_id,
        Notify = selection_changed
    );
    qproperty!(
        "filteredCount",
        Member = filtered_count,
        Notify = library_changed
    );
    qproperty!("totalCount", Member = total_count, Notify = library_changed);
    qproperty!(
        "isDemoLibrary",
        Member = is_demo_library,
        Notify = library_changed
    );
    // Settings offers to delete the cached workouts also without a token,
    // because the keychain can lose the token.
    qproperty!(
        "hasCachedWorkouts",
        Member = has_cached_workouts,
        Notify = library_changed
    );
    // The shell shows the empty state if this is true and demo mode is off.
    qproperty!("isEmpty", Member = is_empty, Notify = library_changed);
    // The redacted text of a cache failure, or "". No fallback to demo data.
    qproperty!("cacheError", Member = cache_error, Notify = library_changed);
    // QML adds the localised "All" entry at index 0 of the picker.
    qproperty!("sportNames", Member = sport_names, Constant);
    qproperty!(
        "sportFilterIndex",
        Member = sport_filter_index,
        Notify = library_changed
    );
    qproperty!("searchText", Member = search_text, Notify = library_changed);
    qproperty!("dateFrom", Member = date_from, Notify = library_changed);
    qproperty!("dateTo", Member = date_to, Notify = library_changed);
    qproperty!(
        "dayKeyExample",
        Member = day_key_example,
        Notify = library_changed
    );
    qproperty!(
        "sortFieldIndex",
        Member = sort_field_index,
        Notify = library_changed
    );
    qproperty!(
        "sortAscending",
        Member = sort_ascending,
        Notify = library_changed
    );
    // The locale ids for the sort menu.
    qproperty!("sortFieldIds", Member = sort_field_ids, Constant);
    qproperty!("tilesJson", Member = tiles_json, Notify = library_changed);
    qproperty!(
        "pbCardsJson",
        Member = pb_cards_json,
        Notify = library_changed
    );
    qproperty!(
        "sportBarLabels",
        Member = sport_bar_labels,
        Notify = library_changed
    );
    qproperty!(
        "sportBarValues",
        Member = sport_bar_values,
        Notify = library_changed
    );
    // A flat [x0,y0,x1,y1,…] pace series for the `replace` of Qt Graphs.
    qproperty!("paceSeries", Member = pace_series, Notify = library_changed);
    // One short date for each pace point, for the x-axis tick labels.
    qproperty!(
        "paceDateTexts",
        Member = pace_date_texts,
        Notify = library_changed
    );
    qproperty!(
        "paceDomainLow",
        Member = pace_domain_low,
        Notify = library_changed
    );
    qproperty!(
        "paceDomainHigh",
        Member = pace_domain_high,
        Notify = library_changed
    );
    qproperty!(
        "paceAxisValues",
        Member = pace_axis_values,
        Notify = library_changed
    );
    qproperty!(
        "paceAxisLabels",
        Member = pace_axis_labels,
        Notify = library_changed
    );
    // The unit symbol for the distance axes ("km" or "mi").
    qproperty!(
        "distanceAxis",
        Member = distance_axis,
        Notify = library_changed
    );
    qproperty!(
        "paceSportName",
        Member = pace_sport_name,
        Notify = library_changed
    );
    qproperty!(
        "isReplayPresented",
        Member = is_replay_presented,
        Notify = selection_changed
    );
    qproperty!(
        "replayWorkoutId",
        Member = replay_workout_id,
        Notify = selection_changed
    );
    qproperty!(
        "replayBlockReason",
        Member = replay_block_reason,
        Notify = selection_changed
    );

    #[qsignal]
    fn library_changed(&mut self);
    #[qsignal]
    fn selection_changed(&mut self);

    #[qslot]
    fn reload(&mut self) {
        self.reload_data();
        self.reset();
        self.library_changed();
        self.selection_changed();
    }

    /// Returns the index of the pace point nearest to a position on the x
    /// axis, or -1 without points.
    #[qslot]
    fn nearest_pace_point(&self, x: f64) -> i64 {
        nearest_index(self.pace_points.iter().map(|point| point.x), x)
            .map_or(-1, |index| index as i64)
    }

    /// Returns the values and the workout of a pace point, or `null` for an
    /// index out of the range.
    #[qslot]
    fn pace_readout(&self, index: i64) -> serde_json::Value {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.pace_points.get(index))
            .map_or(serde_json::Value::Null, |point| {
                serde_json::json!({
                    "x": point.x,
                    "y": point.y,
                    "title": point.title,
                    "workoutId": point.workout_id,
                    "rows": super::readout_rows(point.readout_rows()),
                })
            })
    }

    /// Selects a workout. `-1` selects the dashboard. A new selection resets
    /// the route stack.
    #[qslot]
    fn select_workout(&mut self, id: i64) {
        if self.selected_workout_id == id {
            return;
        }
        self.selected_workout_id = id;
        self.nav_state.reset_for_selection_change();
        self.sync_nav();
        self.selection_changed();
    }

    #[qslot]
    fn clear_selection(&mut self) {
        self.select_workout(DASHBOARD_SELECTION);
    }

    /// 0 = all, then one index for each `sportNames` entry.
    #[qslot]
    fn set_sport_filter(&mut self, index: i32) {
        self.sport_filter_index = index;
        self.query.sport = match index {
            1 => Some(Sport::Rower),
            2 => Some(Sport::Skierg),
            3 => Some(Sport::Bike),
            _ => None,
        };
        // The set of personal bests depends on the sport filter.
        self.pb_ids = pb_workout_ids(&self.summaries, self.query.sport);
        self.rebuild();
        self.reset();
        self.library_changed();
    }

    #[qslot]
    fn set_search_text(&mut self, text: String) {
        self.search_text.clone_from(&text);
        self.query.q = if text.trim().is_empty() {
            None
        } else {
            Some(text)
        };
        self.rebuild();
        self.reset();
        self.library_changed();
    }

    /// Returns true if the text of a date field is a date that the range
    /// accepts. Empty text is no bound.
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "qtbridge gives a slot owned arguments, and a slot is a method"
    )]
    #[qslot]
    fn is_day_key(&self, text: String) -> bool {
        normalize_day_key(&text).is_some()
    }

    /// Sets the date range. An empty string clears a bound. Returns false if a
    /// value that is not empty is not a `YYYY-MM-DD` key, and then keeps the
    /// range.
    #[qslot]
    fn set_date_range(&mut self, from: String, to: String) -> bool {
        let (Some(from_key), Some(to_key)) = (normalize_day_key(&from), normalize_day_key(&to))
        else {
            return false;
        };
        self.query.date_from = from_key;
        self.query.date_to = to_key;
        self.date_from = from;
        self.date_to = to;
        self.rebuild();
        self.reset();
        self.library_changed();
        true
    }

    /// Sorts by a field. The same field changes the direction. A new field
    /// starts descending (pace and time start ascending).
    #[qslot]
    fn toggle_sort(&mut self, field_index: i32) {
        let fields = sort_fields();
        let Some(field) = fields.get(field_index as usize) else {
            return;
        };
        self.query = toggle_sort(&self.query, *field);
        self.sort_field_index = field_index;
        self.sort_ascending = self.query.dir == SortDir::Asc;
        self.rebuild();
        self.reset();
        self.library_changed();
    }

    /// Renders each string again after a change of unit, language or timezone.
    #[qslot]
    fn refresh(&mut self) {
        self.rebuild();
        self.reset();
        self.library_changed();
    }

    /// Pushes the replay route for the selection at the time of the call.
    #[qslot]
    fn request_replay(&mut self, is_library_loading: bool) {
        let detail = self.selected_detail();
        // The trace clock of the replay entry starts here. The button, its
        // shortcut and the gate all use this slot.
        if trace::enabled() {
            let sport = detail.map_or("none", |detail| trace::sport_tag(detail.workout.sport));
            trace::mark("press", &format!("sport={sport}"));
        }
        let reason = self
            .nav_state
            .replay_unavailability(detail, is_library_loading);
        let workout_id = detail.map(WorkoutDetail::id);
        self.replay_block_reason = match reason {
            None => {
                // Push by id, because `detail` borrows `self`.
                if let Some(id) = workout_id {
                    self.nav_state.show_replay(id);
                }
                0
            }
            Some(ReplayUnavailability::LibraryLoading) => 1,
            Some(ReplayUnavailability::NoSelection) => 2,
            Some(ReplayUnavailability::NoStrokeData) => 3,
            Some(ReplayUnavailability::AlreadyPresented) => 4,
        };
        self.sync_nav();
        // During this signal, QML changes the route and loads the workout. Thus
        // the GUI thread is free again at `press.end`.
        self.selection_changed();
        trace::mark(
            "press.end",
            &format!("blocked={}", self.replay_block_reason),
        );
    }

    #[qslot]
    fn close_replay(&mut self) {
        self.nav_state.reset_for_selection_change();
        self.sync_nav();
        self.selection_changed();
    }

    /// Clears the selection and the replay route after a log out, then reads
    /// the library again, thus no workout of the account stays in memory. The
    /// sidebar filters and the sort stay.
    #[qslot]
    fn reset_for_sign_out(&mut self) {
        self.selected_workout_id = DASHBOARD_SELECTION;
        self.replay_block_reason = 0;
        self.reload_data();
        self.reset();
        self.library_changed();
        self.selection_changed();
    }
}

impl LibraryBackend {
    fn reload_data(&mut self) {
        let state = AppState::get();
        let prefs = state.prefs();
        self.cache_error = state.cache_error.clone().unwrap_or_default();
        let loaded = load_library(state.cache.as_ref(), prefs.demo_mode_enabled);
        self.has_cached_workouts = holds_cached_workouts(&loaded);
        match loaded {
            Ok(snapshot) => {
                self.is_demo_library = snapshot.source == WorkoutLibrarySource::Demo;
                self.details = snapshot.details;
                if self.is_demo_library {
                    // A demo reload selects the default workout.
                    self.selected_workout_id = rowplay_core::demo::DEFAULT_WORKOUT_ID;
                }
            }
            Err(error) => {
                // No fallback to demo data after a cache failure.
                self.cache_error = rowplay_core::privacy::redact(&error.to_string());
                self.details.clear();
                self.is_demo_library = false;
            }
        }
        state.set_details(self.details.clone());
        self.summaries = self.details.iter().map(|d| d.workout.clone()).collect();
        self.pb_ids = pb_workout_ids(&self.summaries, self.query.sport);
        self.total_count = self.summaries.len() as i64;
        self.is_empty = self.details.is_empty();
        // The new library can be without the selected workout.
        if self.selected_workout_id != DASHBOARD_SELECTION && self.selected_detail().is_none() {
            self.selected_workout_id = DASHBOARD_SELECTION;
        }
        self.nav_state.reset_for_selection_change();
        self.sync_nav();
        self.rebuild();
    }

    /// Calculates the filtered rows and the dashboard data. It sends no Qt
    /// notification.
    fn rebuild(&mut self) {
        let state = AppState::get();
        let prefs = state.prefs();
        let locale = state.locale();
        let unit = prefs.preferred_distance_unit;
        let tz = prefs.home_timezone.as_deref();
        self.day_key_example = rowplay_core::datetime::today_key_for_tz(tz);

        let rendered = sidebar_rows(
            &self.summaries,
            &self.query,
            &self.pb_ids,
            unit,
            &locale,
            tz,
        );
        self.filtered_count = rendered.len() as i64;
        self.rows = rendered
            .into_iter()
            .map(|row| SidebarRowItem {
                workout_id: row.id,
                title: row.title,
                date_text: row.date_text,
                time_text: row.time_text,
                distance_text: row.distance_text,
                pace_text: row.pace_text,
                sport_key: row.sport_key.to_owned(),
                sport_name: row.sport_name.to_owned(),
                is_pb: row.is_pb,
                section: row.section,
                section_text: row.section_text,
                is_section_start: row.is_section_start,
                accessible_text: row.accessible_text,
            })
            .collect();

        let filtered: Vec<Workout> =
            filter_and_sort_workouts(&self.summaries, &self.query, Some(&self.pb_ids))
                .into_iter()
                .cloned()
                .collect();
        let summary = dashboard_summary(&filtered);
        self.tiles_json = serde_json::to_value(
            tiles(&summary, unit, &locale)
                .into_iter()
                .map(|tile| {
                    serde_json::json!({
                        "labelId": tile.label_id,
                        "valueText": tile.value_text,
                        "role": tile.role.index(),
                        "accessibleValue": tile.accessible_value,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();
        self.pb_cards_json = serde_json::to_value(
            pb_cards(&filtered, self.query.sport, unit, &locale, tz)
                .into_iter()
                .map(|card| {
                    serde_json::json!({
                        "id": card.id,
                        "label": card.label,
                        "sportName": card.sport_name,
                        "sportKey": card.sport_key,
                        "timeText": card.time_text,
                        "paceText": card.pace_text,
                        "dateText": card.date_text,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();

        let bars = by_sport_series(&summary, unit);
        self.sport_bar_labels = bars.iter().map(|bar| bar.sport_name.to_owned()).collect();
        self.sport_bar_values = bars.iter().map(|bar| bar.value).collect();
        distance_axis_label(unit).clone_into(&mut self.distance_axis);

        let pace_sport = pace_chart_sport(&filtered, self.query.sport);
        pace_sport
            .display_name()
            .clone_into(&mut self.pace_sport_name);
        let pace_points = recent_pace_series(&filtered, pace_sport, &locale, tz);
        self.pace_series = pace_points
            .iter()
            .flat_map(|point| [point.x, point.y])
            .collect();
        // The X range and the tick labels of the chart come from this list.
        self.pace_date_texts = pace_points
            .iter()
            .map(|point| point.date_text.clone())
            .collect();
        self.pace_points = pace_points;
        let domain = recent_pace_domain(&filtered);
        self.pace_domain_low = domain.0;
        self.pace_domain_high = domain.1;
        let axis = pace_axis_labels(domain, 4, &locale);
        self.pace_axis_values = axis.iter().map(|(value, _)| *value).collect();
        self.pace_axis_labels = axis.into_iter().map(|(_, label)| label).collect();
    }

    fn selected_detail(&self) -> Option<&WorkoutDetail> {
        if self.selected_workout_id == DASHBOARD_SELECTION {
            return None;
        }
        self.details
            .iter()
            .find(|detail| detail.id() == self.selected_workout_id)
    }

    fn sync_nav(&mut self) {
        self.is_replay_presented = self.nav_state.is_replay_presented();
        self.replay_workout_id = match self.nav_state.path.last() {
            Some(rowplay_viewmodel::nav::Route::Replay { workout_id }) => *workout_id,
            None => DASHBOARD_SELECTION,
        };
    }
}

// Manual registration keeps the `RowPlay` URI (docs/qt-bridges-notes.md).
impl QmlElement for LibraryBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Library";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

/// Returns true if a library load found workouts in the cache. Demo data,
/// an empty cache and a cache error give false.
fn holds_cached_workouts(loaded: &Result<WorkoutLibrarySnapshot, CacheError>) -> bool {
    matches!(
        loaded,
        Ok(snapshot)
            if snapshot.source == WorkoutLibrarySource::Cache && !snapshot.details.is_empty()
    )
}

#[cfg(test)]
mod tests {
    use rowplay_core::demo::demo_details;
    use rowplay_platform::library::load_library;
    use rowplay_platform::workout_cache::{CacheError, FailingWorkoutCache, InMemoryWorkoutCache};

    use super::holds_cached_workouts;

    /// The flag is true only for a library from a cache that holds workouts,
    /// with demo mode on or off.
    #[test]
    fn only_workouts_loaded_from_the_cache_count_as_cached() {
        let cached = InMemoryWorkoutCache::with_details(&demo_details()[..3]);
        assert!(holds_cached_workouts(&load_library(&cached, false)));
        assert!(holds_cached_workouts(&load_library(&cached, true)));

        let empty = InMemoryWorkoutCache::default();
        assert!(
            !holds_cached_workouts(&load_library(&empty, true)),
            "demo data"
        );
        assert!(
            !holds_cached_workouts(&load_library(&empty, false)),
            "empty cache"
        );

        let failing = FailingWorkoutCache {
            error: CacheError::Query("disk I/O error".to_owned()),
        };
        assert!(
            !holds_cached_workouts(&load_library(&failing, false)),
            "cache error"
        );
    }
}
