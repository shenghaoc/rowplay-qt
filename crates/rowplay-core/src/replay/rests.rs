// SPDX-License-Identifier: GPL-3.0-or-later
//! The rests of an interval workout on the workout clock.
//!
//! The logbook gives the work of an interval workout: its strokes and its
//! time have no rest in them (`concept2::map_strokes` joins the reps). The
//! rest of each interval is in its split: `rest_time` and `rest_distance`,
//! or a split of its own with `is_rest`. The playback puts each rest on the
//! clock after its rep. In a rest the work clock, the distance, the gap and
//! the verdict hold, and the HUD counts the rest down.
//!
//! The PM gives the rest distance of an interval with a resolution of 1 m
//! (PM5 Bluetooth Smart interface definition, "Interval Rest Distance",
//! and CSAFE `CSAFE_PM_GET_RESTDISTANCE`). The definitions do not say what
//! it counts. It is not part of the work distance. The scene takes it as
//! the most that the athlete moves in the rest, where it is more than 0
//! (`docs/rests-and-pauses.md`).

use crate::models::{Stroke, WorkoutDetail};

/// One rest: after the work time `work` (s), for `seconds` on the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// The work time at the start of the rest (s): the end of a rep.
    pub work: f64,
    /// The time of the rest (s).
    pub seconds: f64,
    /// The rest distance of the logbook (m), if it is more than 0.
    pub distance: Option<f64>,
}

/// The rests of a workout and the clock that holds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestClock {
    rests: Vec<Rest>,
}

/// A time on the clock in a rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resting {
    /// The index of the rest, from 0.
    pub index: usize,
    /// The seconds of the rest that are left.
    pub left: f64,
}

impl RestClock {
    /// The clock of `rests`, which are in order of their work time. A rest
    /// with no time, and a rest at or after `finish` (the work time of the
    /// workout), is left out: the workout ends with the last rep.
    #[must_use]
    pub fn new(rests: impl IntoIterator<Item = Rest>, finish: f64) -> Self {
        let mut kept: Vec<Rest> = Vec::new();
        for rest in rests {
            if !(rest.work.is_finite() && rest.seconds.is_finite())
                || rest.seconds <= 0.0
                || rest.work <= 0.0
                || rest.work >= finish - 1e-6
            {
                continue;
            }
            match kept.last_mut() {
                Some(last) if rest.work < last.work => {}
                // Two rests at one time are one.
                Some(last) if rest.work - last.work < 1e-6 => {
                    last.seconds += rest.seconds;
                    last.distance = match (last.distance, rest.distance) {
                        (Some(a), Some(b)) => Some(a + b),
                        (a, b) => a.or(b),
                    };
                }
                _ => kept.push(rest),
            }
        }
        RestClock { rests: kept }
    }

    /// The rests of `detail` on the work time of `strokes`, its stroke rows
    /// on the workout clock (`concept2::map_strokes`).
    ///
    /// The rest of a work split is after it; a rest split is a rest of its
    /// own. The end of a rep is the sum of the times of the work splits.
    /// Where the monitor starts each rep at 0 s (`raw_t`), the end of a rep
    /// is the last row before that, thus the rest is at a row.
    #[must_use]
    pub fn of(detail: &WorkoutDetail, strokes: &[Stroke]) -> Self {
        let finish = strokes.last().map_or(detail.workout.time, |last| last.t);
        let mut rests = Vec::new();
        let mut work = 0.0;
        for split in &detail.splits {
            if split.is_rest == Some(true) {
                rests.push(Rest {
                    work,
                    seconds: split.time,
                    distance: Some(split.distance).filter(|d| *d > 0.0),
                });
                continue;
            }
            work += split.time;
            if let Some(seconds) = split.rest_time.filter(|seconds| *seconds > 0.0) {
                rests.push(Rest {
                    work,
                    seconds,
                    distance: split.rest_distance.filter(|d| *d > 0.0),
                });
            }
        }
        // The ends of the reps in the rows: the row before each new start of
        // `raw_t`.
        let ends: Vec<f64> = strokes
            .windows(2)
            .filter_map(|pair| match (pair[0].raw_t, pair[1].raw_t) {
                (Some(before), Some(after)) if after < before => Some(pair[0].t),
                _ => None,
            })
            .collect();
        if !ends.is_empty() {
            let mut ends = ends.into_iter();
            for rest in &mut rests {
                if let Some(end) = ends.next() {
                    rest.work = end;
                }
            }
        }
        RestClock::new(rests, finish)
    }

    /// Returns the rests.
    #[must_use]
    pub fn rests(&self) -> &[Rest] {
        &self.rests
    }

    /// Returns true if the workout has no rest.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rests.is_empty()
    }

    /// Returns the time of all the rests (s).
    #[must_use]
    pub fn total(&self) -> f64 {
        self.rests.iter().map(|rest| rest.seconds).sum()
    }

    /// Returns the clock (s) at the work time `work`, before a rest that
    /// starts there.
    #[must_use]
    pub fn clock(&self, work: f64) -> f64 {
        work + self
            .rests
            .iter()
            .take_while(|rest| rest.work < work)
            .map(|rest| rest.seconds)
            .sum::<f64>()
    }

    /// Returns the clock (s) at the work time `work`, after a rest that
    /// starts there.
    #[must_use]
    pub fn clock_after(&self, work: f64) -> f64 {
        work + self
            .rests
            .iter()
            .take_while(|rest| rest.work <= work)
            .map(|rest| rest.seconds)
            .sum::<f64>()
    }

    /// Returns the work time (s) at the clock `clock`. In a rest it holds at
    /// the end of the rep.
    #[must_use]
    pub fn work(&self, clock: f64) -> f64 {
        let mut before = 0.0;
        for rest in &self.rests {
            let start = rest.work + before;
            if clock <= start {
                break;
            }
            if clock < start + rest.seconds {
                return rest.work;
            }
            before += rest.seconds;
        }
        clock - before
    }

    /// Returns the rest at the clock `clock`, if it is in one.
    #[must_use]
    pub fn resting(&self, clock: f64) -> Option<Resting> {
        let mut before = 0.0;
        for (index, rest) in self.rests.iter().enumerate() {
            let start = rest.work + before;
            if clock < start {
                return None;
            }
            if clock < start + rest.seconds {
                return Some(Resting {
                    index,
                    left: start + rest.seconds - clock,
                });
            }
            before += rest.seconds;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Split, Sport, Workout};

    fn clock() -> RestClock {
        RestClock::new(
            [
                Rest {
                    work: 100.0,
                    seconds: 60.0,
                    distance: None,
                },
                Rest {
                    work: 200.0,
                    seconds: 30.0,
                    distance: Some(12.0),
                },
                // After the last rep: left out.
                Rest {
                    work: 300.0,
                    seconds: 90.0,
                    distance: None,
                },
            ],
            300.0,
        )
    }

    #[test]
    fn the_clock_holds_the_work_time_in_a_rest() {
        let clock = clock();
        assert_eq!(clock.rests().len(), 2);
        assert_eq!(clock.total(), 90.0);
        for (at, work) in [
            (0.0, 0.0),
            (100.0, 100.0),
            (130.0, 100.0),
            (160.0, 100.0),
            (170.0, 110.0),
            (260.0, 200.0),
            (280.0, 200.0),
            (290.0, 200.0),
            (390.0, 300.0),
        ] {
            assert!(
                (clock.work(at) - work).abs() < 1e-12,
                "{at}: {}",
                clock.work(at)
            );
        }
        assert_eq!(clock.clock(100.0), 100.0);
        assert_eq!(clock.clock_after(100.0), 160.0);
        assert_eq!(clock.clock(300.0), 390.0);
        assert_eq!(
            clock.resting(130.0),
            Some(Resting {
                index: 0,
                left: 30.0
            })
        );
        assert_eq!(clock.resting(160.0), None);
        assert_eq!(clock.resting(99.0), None);
        assert_eq!(clock.resting(265.0).map(|r| r.index), Some(1));
        // The clock and the work time agree out of the rests.
        for work in [0.0, 50.0, 150.0, 250.0, 300.0] {
            assert!((clock.work(clock.clock_after(work)) - work).abs() < 1e-12);
        }
    }

    #[test]
    fn the_rests_come_from_the_splits() {
        let mut detail = WorkoutDetail {
            workout: Workout::new(1, "2026-01-01", Sport::Rower, 1500.0, 300.0, 100.0),
            strokes: Vec::new(),
            splits: Vec::new(),
        };
        // Intervals with their rest, as the API gives them.
        for index in 0..3 {
            detail.splits.push(Split {
                rest_time: Some(60.0),
                rest_distance: Some(if index == 0 { 14.0 } else { 0.0 }),
                ..Split::new(index, 500.0, 100.0, 100.0)
            });
        }
        let rows = [Stroke::new(300.0, 1500.0, 100.0, 30.0, 200.0)];
        let clock = RestClock::of(&detail, &rows);
        assert_eq!(
            clock.rests(),
            &[
                Rest {
                    work: 100.0,
                    seconds: 60.0,
                    distance: Some(14.0)
                },
                Rest {
                    work: 200.0,
                    seconds: 60.0,
                    distance: None
                }
            ]
        );
        // Rest splits of their own, as the demo has them.
        detail.splits = vec![
            Split::new(0, 500.0, 100.0, 100.0),
            Split {
                is_rest: Some(true),
                ..Split::new(1, 0.0, 90.0, 0.0)
            },
            Split::new(2, 500.0, 100.0, 100.0),
        ];
        let joined = [Stroke::new(200.0, 1000.0, 100.0, 30.0, 200.0)];
        assert_eq!(
            RestClock::of(&detail, &joined).rests(),
            &[Rest {
                work: 100.0,
                seconds: 90.0,
                distance: None
            }]
        );
    }

    /// Where the monitor starts each rep at 0 s, the rest is at the last row
    /// of the rep.
    #[test]
    fn a_rest_is_at_the_end_of_its_rep_in_the_rows() {
        let mut detail = WorkoutDetail {
            workout: Workout::new(1, "2026-01-01", Sport::Rower, 1000.0, 200.0, 100.0),
            strokes: Vec::new(),
            splits: vec![
                Split {
                    rest_time: Some(60.0),
                    ..Split::new(0, 500.0, 100.0, 100.0)
                },
                Split::new(1, 500.0, 100.0, 100.0),
            ],
        };
        let row = |t: f64, raw: f64| Stroke {
            raw_t: Some(raw),
            ..Stroke::new(t, t * 5.0, 100.0, 30.0, 200.0)
        };
        detail.strokes = vec![
            row(50.0, 50.0),
            row(99.6, 99.6),
            row(101.6, 2.0),
            row(199.6, 100.0),
        ];
        let clock = RestClock::of(&detail, &detail.strokes);
        assert_eq!(clock.rests()[0].work, 99.6);
    }
}
