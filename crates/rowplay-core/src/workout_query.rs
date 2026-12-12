// SPDX-License-Identifier: GPL-3.0-or-later
//! Workout list query: filter and sort. A query uses the URL search
//! parameters of the web app. The filter and the sort run in memory.

use std::collections::BTreeSet;

use crate::analytics::distance_band;
use crate::models::{Sport, Workout};
use crate::personal_bests::{STANDARD_DISTANCES, matches_standard_distance};
use crate::workout_tag::{TagContext, WorkoutTag, athlete_median_pace, resolve_tag};

/// Sort fields of the list.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum WorkoutSortField {
    /// Logbook date.
    #[default]
    Date,
    /// Distance (m).
    Distance,
    /// Elapsed time.
    Time,
    /// Average pace.
    Pace,
    /// Average power.
    Power,
}

impl WorkoutSortField {
    /// All fields.
    pub const ALL: [WorkoutSortField; 5] = [
        WorkoutSortField::Date,
        WorkoutSortField::Distance,
        WorkoutSortField::Time,
        WorkoutSortField::Pace,
        WorkoutSortField::Power,
    ];

    /// Wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            WorkoutSortField::Date => "date",
            WorkoutSortField::Distance => "distance",
            WorkoutSortField::Time => "time",
            WorkoutSortField::Pace => "pace",
            WorkoutSortField::Power => "power",
        }
    }

    /// Parses the wire name.
    #[must_use]
    pub fn parse(value: &str) -> Option<WorkoutSortField> {
        WorkoutSortField::ALL
            .into_iter()
            .find(|field| field.as_str() == value)
    }
}

/// Sort direction.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    /// Ascending.
    Asc,
    /// Descending.
    #[default]
    Desc,
}

impl SortDir {
    /// Wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            SortDir::Asc => "asc",
            SortDir::Desc => "desc",
        }
    }
}

/// Parsed list query: one field for each URL search parameter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorkoutListQuery {
    /// Sport tab.
    pub sport: Option<Sport>,
    /// rowplay workout tag.
    pub tag: Option<WorkoutTag>,
    /// Concept2 workout type.
    pub workout_type: Option<String>,
    /// First day (`YYYY-MM-DD`).
    pub date_from: Option<String>,
    /// Last day (`YYYY-MM-DD`).
    pub date_to: Option<String>,
    /// Metres of a distance chip.
    pub distance_m: Option<f64>,
    /// Band key from [`distance_band`].
    pub distance_band_key: Option<String>,
    /// Stroke data present or absent.
    pub has_stroke: Option<bool>,
    /// Text to find in `comments`.
    pub q: Option<String>,
    /// Only personal bests.
    pub pbs_only: bool,
    /// Minimum time (s).
    pub duration_min: Option<f64>,
    /// Maximum time (s).
    pub duration_max: Option<f64>,
    /// Sort field.
    pub sort: WorkoutSortField,
    /// Sort direction.
    pub dir: SortDir,
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.is_empty())
}

/// Average watts from watt-minutes and time.
#[must_use]
pub(crate) fn avg_power_watts(w: &Workout) -> Option<f64> {
    match w.watt_minutes {
        Some(watt_minutes) if w.time > 0.0 => Some((watt_minutes * 60.0) / w.time),
        _ => None,
    }
}

/// Returns the ids of the personal bests at the standard distances (±2 %).
/// With no sport filter the fastest workout of all sports applies
/// ([`crate::personal_bests::pb_workout_ids`] differs).
#[must_use]
pub fn pb_workout_ids(workouts: &[Workout], sport: Option<Sport>) -> BTreeSet<i64> {
    let mut ids = BTreeSet::new();
    for target in STANDARD_DISTANCES {
        let mut best: Option<&Workout> = None;
        for w in workouts {
            if !matches_standard_distance(w.distance, target)
                || w.time <= 0.0
                || sport.is_some_and(|s| w.sport != s)
            {
                continue;
            }
            // On equal times the first workout stays.
            best = match best {
                Some(current) if current.time <= w.time => Some(current),
                _ => Some(w),
            };
        }
        if let Some(best) = best {
            ids.insert(best.id);
        }
    }
    ids
}

/// Filters and sorts in memory.
#[must_use]
pub fn filter_and_sort_workouts<'a>(
    workouts: &'a [Workout],
    q: &WorkoutListQuery,
    pb_ids: Option<&BTreeSet<i64>>,
) -> Vec<&'a Workout> {
    let computed_pbs = if pb_ids.is_none() && q.pbs_only {
        Some(pb_workout_ids(workouts, q.sport))
    } else {
        None
    };
    let pbs = pb_ids.or(computed_pbs.as_ref());
    let tag_ctx = q.tag.map(|_| TagContext {
        median_pace_secs: athlete_median_pace(workouts),
    });
    let workout_type = non_empty(q.workout_type.as_deref());
    let date_from = non_empty(q.date_from.as_deref());
    let date_to = non_empty(q.date_to.as_deref());
    let band_key = non_empty(q.distance_band_key.as_deref());
    let text = non_empty(q.q.as_deref()).map(str::to_lowercase);

    let mut out: Vec<&Workout> = workouts
        .iter()
        .filter(|w| {
            if q.sport.is_some_and(|sport| w.sport != sport) {
                return false;
            }
            if q.tag
                .is_some_and(|tag| resolve_tag(w, None, tag_ctx.as_ref()) != tag)
            {
                return false;
            }
            if workout_type.is_some_and(|wt| w.workout_type.as_deref() != Some(wt)) {
                return false;
            }
            let day = w.day_key();
            if date_from.is_some_and(|from| day.as_str() < from) {
                return false;
            }
            if date_to.is_some_and(|to| day.as_str() > to) {
                return false;
            }
            if q.distance_m
                .is_some_and(|nominal| !matches_standard_distance(w.distance, nominal))
            {
                return false;
            }
            if band_key.is_some_and(|key| distance_band(w.distance).key != key) {
                return false;
            }
            if q.has_stroke == Some(true) && !w.has_stroke_data {
                return false;
            }
            if q.has_stroke == Some(false) && w.has_stroke_data {
                return false;
            }
            if let Some(text) = &text {
                let hay = w.comments.as_deref().unwrap_or("").to_lowercase();
                if !hay.contains(text.as_str()) {
                    return false;
                }
            }
            if q.pbs_only && pbs.is_some_and(|ids| !ids.contains(&w.id)) {
                return false;
            }
            if q.duration_min.is_some_and(|min| w.time < min) {
                return false;
            }
            if q.duration_max.is_some_and(|max| w.time > max) {
                return false;
            }
            true
        })
        .collect();

    let dir: f64 = if q.dir == SortDir::Asc { 1.0 } else { -1.0 };
    out.sort_by(|a, b| {
        let cmp = match q.sort {
            WorkoutSortField::Date => match a.date.cmp(&b.date) {
                std::cmp::Ordering::Less => -1.0,
                std::cmp::Ordering::Equal => 0.0,
                std::cmp::Ordering::Greater => 1.0,
            },
            WorkoutSortField::Distance => a.distance - b.distance,
            WorkoutSortField::Time => a.time - b.time,
            WorkoutSortField::Pace => {
                let sentinel = if dir > 0.0 { f64::INFINITY } else { -1.0 };
                let pa = if a.pace > 0.0 { a.pace } else { sentinel };
                let pb = if b.pace > 0.0 { b.pace } else { sentinel };
                pa - pb
            }
            WorkoutSortField::Power => {
                avg_power_watts(a).unwrap_or(-1.0) - avg_power_watts(b).unwrap_or(-1.0)
            }
        };
        (cmp * dir)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workout(id: i64) -> Workout {
        Workout::new(
            id,
            "2026-05-01 06:00:00",
            Sport::Rower,
            2000.0,
            480.0,
            120.0,
        )
    }

    fn base() -> WorkoutListQuery {
        WorkoutListQuery::default()
    }

    fn ids(list: &[&Workout]) -> Vec<i64> {
        list.iter().map(|w| w.id).collect()
    }

    fn sample() -> Vec<Workout> {
        let w2k = Workout {
            comments: None,
            ..Workout::new(1, "2026-05-01 06:00:00", Sport::Rower, 2000.0, 480.0, 120.0)
        };
        let w5k = Workout::new(
            2,
            "2026-04-01 06:00:00",
            Sport::Rower,
            5000.0,
            1200.0,
            120.0,
        );
        let bike = Workout::new(3, "2026-03-01 06:00:00", Sport::Bike, 2000.0, 500.0, 125.0);
        vec![w2k, w5k, bike]
    }

    #[test]
    fn filter_and_sort_cases() {
        let all = sample();
        assert_eq!(filter_and_sort_workouts(&all, &base(), None).len(), 3);
        assert!(filter_and_sort_workouts(&[], &base(), None).is_empty());

        let rower = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                sport: Some(Sport::Rower),
                ..base()
            },
            None,
        );
        assert_eq!(rower.len(), 2);
        assert!(rower.iter().all(|w| w.sport == Sport::Rower));

        assert_eq!(
            filter_and_sort_workouts(
                &all,
                &WorkoutListQuery {
                    distance_m: Some(2000.0),
                    ..base()
                },
                None
            )
            .len(),
            2
        );

        let dated = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                date_from: Some("2026-04-01".into()),
                date_to: Some("2026-04-30".into()),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&dated), vec![2]);

        let with_no_stroke = [
            all[0].clone(),
            Workout {
                has_stroke_data: false,
                ..workout(4)
            },
        ];
        let stroked = filter_and_sort_workouts(
            &with_no_stroke,
            &WorkoutListQuery {
                has_stroke: Some(true),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&stroked), vec![1]);

        let with_comment = [
            all[0].clone(),
            Workout {
                comments: Some("morning row session".into()),
                ..workout(5)
            },
        ];
        let found = filter_and_sort_workouts(
            &with_comment,
            &WorkoutListQuery {
                q: Some("Morning".into()),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&found), vec![5]);

        let sorted = filter_and_sort_workouts(&all, &base(), None);
        assert!(sorted[0].date > sorted[1].date);
        let asc = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                dir: SortDir::Asc,
                ..base()
            },
            None,
        );
        assert!(asc[0].date < asc[1].date);

        let by_distance = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                sort: WorkoutSortField::Distance,
                dir: SortDir::Asc,
                sport: Some(Sport::Rower),
                ..base()
            },
            None,
        );
        assert!(by_distance[0].distance <= by_distance[1].distance);
        let by_time = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                sort: WorkoutSortField::Time,
                dir: SortDir::Asc,
                sport: Some(Sport::Rower),
                ..base()
            },
            None,
        );
        assert!(by_time[0].time <= by_time[1].time);

        let duration = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                duration_min: Some(1000.0),
                duration_max: Some(1400.0),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&duration), vec![2]);

        let with_type = [
            all[0].clone(),
            Workout {
                workout_type: Some("JustRow".into()),
                ..workout(6)
            },
        ];
        let by_type = filter_and_sort_workouts(
            &with_type,
            &WorkoutListQuery {
                workout_type: Some("JustRow".into()),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&by_type), vec![6]);

        let taggable = [
            Workout::new(6, "2026-05-01 06:00:00", Sport::Rower, 500.0, 100.0, 100.0),
            Workout::new(
                7,
                "2026-05-01 06:00:00",
                Sport::Rower,
                30_000.0,
                2400.0,
                120.0,
            ),
        ];
        let race = filter_and_sort_workouts(
            &taggable,
            &WorkoutListQuery {
                tag: Some(WorkoutTag::RacePiece),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&race), vec![6]);

        let provided = BTreeSet::from([1]);
        let pbs = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                pbs_only: true,
                ..base()
            },
            Some(&provided),
        );
        assert_eq!(ids(&pbs), vec![1]);
        let none = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                pbs_only: true,
                ..base()
            },
            Some(&BTreeSet::new()),
        );
        assert!(none.is_empty());

        let banded = filter_and_sort_workouts(
            &all,
            &WorkoutListQuery {
                distance_band_key: Some("5000".into()),
                ..base()
            },
            None,
        );
        assert_eq!(ids(&banded), vec![2]);
    }

    #[test]
    fn pb_workout_ids_cases() {
        let faster = workout(1);
        let slower = Workout {
            time: 500.0,
            ..workout(2)
        };
        let ids = pb_workout_ids(&[faster, slower], None);
        assert!(ids.contains(&1) && !ids.contains(&2));

        let w5k = Workout {
            distance: 5000.0,
            time: 1200.0,
            ..workout(2)
        };
        let two_distances = pb_workout_ids(&[workout(1), w5k], None);
        assert!(two_distances.contains(&1) && two_distances.contains(&2));

        assert!(
            pb_workout_ids(
                &[Workout {
                    distance: 2020.0,
                    ..workout(1)
                }],
                None
            )
            .contains(&1)
        );
        assert!(
            !pb_workout_ids(
                &[Workout {
                    distance: 2100.0,
                    ..workout(1)
                }],
                None
            )
            .contains(&1)
        );

        let rower = workout(1);
        let bike = Workout {
            sport: Sport::Bike,
            time: 460.0,
            ..workout(2)
        };
        let rowers_only = pb_workout_ids(&[rower.clone(), bike.clone()], Some(Sport::Rower));
        assert!(rowers_only.contains(&1) && !rowers_only.contains(&2));
        assert_eq!(pb_workout_ids(&[rower, bike], None), BTreeSet::from([2]));
        assert!(pb_workout_ids(&[], None).is_empty());
    }

    #[test]
    fn avg_power_watts_cases() {
        let w = Workout {
            watt_minutes: Some(80.0),
            ..workout(1)
        };
        assert!((avg_power_watts(&w).unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(avg_power_watts(&workout(1)), None);
        let zero = Workout {
            watt_minutes: Some(80.0),
            time: 0.0,
            ..workout(1)
        };
        assert_eq!(avg_power_watts(&zero), None);
        let powered = Workout {
            watt_minutes: Some(200.0),
            time: 400.0,
            ..workout(1)
        };
        assert!((avg_power_watts(&powered).unwrap() - 30.0).abs() < 0.01);
    }

    #[test]
    fn sorts_by_pace_and_power() {
        let a = Workout {
            pace: 130.0,
            ..workout(1)
        };
        let b = Workout {
            pace: 110.0,
            ..workout(2)
        };
        let list = vec![a, b];
        let asc = filter_and_sort_workouts(
            &list,
            &WorkoutListQuery {
                sort: WorkoutSortField::Pace,
                dir: SortDir::Asc,
                ..base()
            },
            None,
        );
        assert_eq!(ids(&asc), vec![2, 1]);
        let desc = filter_and_sort_workouts(
            &list,
            &WorkoutListQuery {
                sort: WorkoutSortField::Pace,
                dir: SortDir::Desc,
                ..base()
            },
            None,
        );
        assert_eq!(ids(&desc), vec![1, 2]);

        let low = Workout {
            time: 400.0,
            watt_minutes: Some(100.0),
            ..workout(1)
        };
        let high = Workout {
            time: 400.0,
            watt_minutes: Some(200.0),
            ..workout(2)
        };
        let low_high = vec![low, high];
        let descending = filter_and_sort_workouts(
            &low_high,
            &WorkoutListQuery {
                sort: WorkoutSortField::Power,
                dir: SortDir::Desc,
                ..base()
            },
            None,
        );
        assert_eq!(ids(&descending), vec![2, 1]);
        let ascending = filter_and_sort_workouts(
            &low_high,
            &WorkoutListQuery {
                sort: WorkoutSortField::Power,
                dir: SortDir::Asc,
                ..base()
            },
            None,
        );
        assert_eq!(ids(&ascending), vec![1, 2]);
    }

    #[test]
    fn pbs_only_respects_sport_filter_and_whitespace_search_does_not_bypass_filters() {
        let list = vec![
            Workout {
                time: 400.0,
                ..workout(1)
            },
            Workout {
                sport: Sport::Skierg,
                time: 430.0,
                ..workout(2)
            },
            Workout {
                sport: Sport::Skierg,
                time: 460.0,
                ..workout(3)
            },
        ];
        let result = filter_and_sort_workouts(
            &list,
            &WorkoutListQuery {
                sport: Some(Sport::Skierg),
                pbs_only: true,
                ..base()
            },
            None,
        );
        assert_eq!(ids(&result), vec![2]);

        let timed = vec![
            Workout {
                time: 400.0,
                ..workout(1)
            },
            Workout {
                time: 600.0,
                ..workout(2)
            },
        ];
        let q = WorkoutListQuery {
            q: Some(" \n\t ".into()),
            pbs_only: true,
            duration_min: Some(500.0),
            ..base()
        };
        assert!(filter_and_sort_workouts(&timed, &q, None).is_empty());
    }
}
