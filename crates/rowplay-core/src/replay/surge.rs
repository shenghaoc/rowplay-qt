// SPDX-License-Identifier: GPL-3.0-or-later
//! The movement of the hull or the skis about the mean distance in a stroke.
//!
//! The position is `d(t) = d̄(t) + A(t) · g(φ(t))`:
//!
//! - `d̄` is the distance curve ([`super::engine::ReplayState::position`]).
//! - `φ` is the smooth phase of the timeline, in strokes.
//! - `g` is the periodic solution of the equation of motion for the stroke
//!   rate and the mean speed (m). It is 0 at the catch, thus the curve goes
//!   through each logged sample. Its drive fraction is that of the rate.
//! - `A` goes from 0 to 1. It is 0 where the mean speed is 0.
//!
//! RowErg, with the hull speed `v` and the mean of the system `v_cm`:
//!
//! ```text
//! m · dv_cm/dt = F(t) − k · v²,   v = v_cm − (m_rower / m) · v_rel
//! ```
//!
//! SkiErg: `m · dv/dt = F(t) − μ · m · g − ½ · ρ · CdA · v²`.
//!
//! The size of `F` is not an input. A periodic stroke at the mean speed
//! gives it: the mean of `F` is the mean of the drag.
//!
//! The solver is in the project because the problem is a periodic one and
//! not an initial-value one, which the ODE crates solve (`ode_solvers`). A
//! fixed-point iteration on one cycle is shorter than a shooting method on
//! top of such a crate.

use super::engine::ReplayState;
use super::monotone_curve::{CurvePoint, MonotoneCurve};
use super::motion_graph::RowerMotionGraph;
use super::rower_centre::rower_centre;
use super::stroke_model::{StrokeTimeline, drive_fraction};
use crate::models::Sport;
use std::sync::OnceLock;

/// The mass of the rower (kg): Busta et al. 2023, heavyweight men, scaled to
/// the stature of the athlete (`row_equipment::SEAT_TOP`).
const ROWER_MASS: f64 = 88.8;
/// The mass of the boat and the two sculls (kg). Boat: the minimum of 14 kg
/// (World Rowing, Rule Book 2026, Appendix R3). Scull: 1.4 kg each
/// (Kleshnev, *Rowing Biomechanics Newsletter* (RBN) 2002/04).
const BOAT_MASS: f64 = 14.0 + 2.0 * 1.4;
/// The drag factor of a men's single (N·s²/m²), air included: 3.19 ± 0.27
/// (Kleshnev, "Propulsive efficiency of rowing", ISBS, Table 2). RBN 2003/12
/// gives 3.22.
const ROWING_DRAG: f64 = 3.19;

/// The exponents of the blade force `x^a · (1 − x)^b` over the drive.
///
/// No force equation is published. The form has two parameters, which give
/// the two numbers of Holt et al. 2020 (doi:10.3389/fspor.2020.589013, Table
/// 1, men's singles, 34.7 spm): the peak is 1.90 times the mean, and it is
/// 0.43 s after the catch, which is 0.48 of the drive.
const BLADE_FORCE: (f64, f64) = (1.94, 2.06);

/// The mass of the skier (kg), Stöggl and Holmberg 2016, with skis, boots and
/// poles of 2.44 kg (Lundin and Stoner, ISBS, Table 1).
const SKIER_MASS: f64 = 75.3 + 2.44;
/// Glide friction at −4 °C (Tjørstad et al. 2022, arXiv:2212.08524, Table 2).
const GLIDE_FRICTION: f64 = 0.0241;
/// Drag area in double poling at 7 m/s (m²): 0.44 ± 0.21 (Ainegren and
/// Jonsson 2018, *Proceedings* 2(6):313).
const SKIER_DRAG_AREA: f64 = 0.44;
/// Dry air at −4 °C and 101,325 Pa (kg/m³): `p / (287.05 · T)`.
const COLD_AIR: f64 = 101_325.0 / (287.05 * 269.15);
/// Standard gravity (m/s²).
const GRAVITY: f64 = 9.806_65;
/// The exponents of the pole force over the poling time, as
/// [`BLADE_FORCE`]. The peak is at 0.37 of the poling time, and 0.40 of the
/// impulse is before it (Horvath et al. 2026, *Sports Eng.* 29:27).
const POLE_FORCE: (f64, f64) = (0.37, 0.63);

/// The mean pitch range of a single in a stroke (rad): 0.4°, the middle of
/// the 0.3–0.5° of Loschner et al. (ISBS, "The effect of boat orientation on
/// boat drag"). The bow is lowest at about the finish.
const PITCH_RANGE: f64 = 0.4 * std::f64::consts::PI / 180.0;

/// The points of one cycle of a solution.
const POINTS: usize = 128;
/// The speeds of the table are 0 to 8 m/s, with a step of 1 m/s.
const SPEEDS: usize = 9;

/// Returns the pitch of the hull (rad), positive with the bow up.
///
/// The boat is level at the catch. No source gives the mean trim, and with
/// this one the two ends stay above the water with the bob.
///
/// It follows the fore-aft shift of the mass of the rower. The published
/// range sets its size, because no pitch stiffness is published.
#[must_use]
pub fn rower_hull_pitch(graph: &RowerMotionGraph) -> f64 {
    let share = graph.timing.drive_fraction;
    let [here, _] = rower_centre(graph.timing.cycle, share);
    let ([catch, _], [finish, _]) = (rower_centre(0.0, share), rower_centre(share, share));
    -PITCH_RANGE * (here - catch) / (finish - catch)
}

/// The displacement from the mean (m) and its slope for each cycle (m), at
/// [`POINTS`] + 1 points of one cycle.
type Cycle = Vec<CurvePoint>;

/// Solves one periodic stroke.
///
/// `push` is the shape of the force and `relative` is the speed of the hull
/// from the movement of the body alone (m/s). The two have [`POINTS`] values.
fn periodic(
    push: &[f64],
    relative: &[f64],
    drag: impl Fn(f64) -> f64,
    mass: f64,
    speed: f64,
    period: f64,
) -> Cycle {
    let count = POINTS as f64;
    let step = period / count;
    let mean = |values: &[f64]| values.iter().sum::<f64>() / count;
    let push_mean = mean(push);
    let mut hull: Vec<f64> = relative.iter().map(|v| speed + v).collect();
    // Each pass makes the error at least two times smaller at the rates and
    // speeds of the table (`the_solution_is_the_periodic_motion`).
    for _ in 0..40 {
        let force: Vec<f64> = {
            let resistance: Vec<f64> = hull.iter().map(|v| drag(*v)).collect();
            let size = mean(&resistance) / push_mean;
            push.iter()
                .zip(&resistance)
                .map(|(push, resistance)| push * size - resistance)
                .collect()
        };
        let mut centre = vec![0.0; POINTS];
        for i in 1..POINTS {
            centre[i] = centre[i - 1] + f64::midpoint(force[i - 1], force[i]) * step / mass;
        }
        let middle = mean(&centre);
        for i in 0..POINTS {
            hull[i] = speed + centre[i] - middle + relative[i];
        }
    }
    let mut value = 0.0;
    (0..=POINTS)
        .map(|i| {
            let here = hull[i % POINTS] - speed;
            if i > 0 {
                value += f64::midpoint(hull[i - 1] - speed, here) * step;
            }
            CurvePoint {
                value: if i == POINTS { 0.0 } else { value },
                slope: here * period,
            }
        })
        .collect()
}

/// `x^a · (1 − x)^b` over the first `share` of the cycle.
fn pulse_shape((a, b): (f64, f64), share: f64) -> Vec<f64> {
    (0..POINTS)
        .map(|i| {
            let x = i as f64 / POINTS as f64 / share;
            if x < 1.0 {
                x.powf(a) * (1.0 - x).powf(b)
            } else {
                0.0
            }
        })
        .collect()
}

/// The stroke rate (spm) of each row of the table.
fn table_rate(row: usize) -> f64 {
    16.0 + 4.0 * row as f64
}
/// The rates of the table are 16 to 60 spm.
const RATES: usize = 12;

fn solve(sport: Sport, rate: f64, speed: f64) -> Cycle {
    let period = 60.0 / rate;
    let share = drive_fraction(sport, rate);
    if sport == Sport::Skierg {
        let weight = SKIER_MASS * GRAVITY;
        let air = 0.5 * COLD_AIR * SKIER_DRAG_AREA;
        return periodic(
            &pulse_shape(POLE_FORCE, share),
            &[0.0; POINTS],
            |v| GLIDE_FRICTION * weight + air * v * v.abs(),
            SKIER_MASS,
            speed,
            period,
        );
    }
    // The centre of mass of the posed body, toward the bow.
    let centre: Vec<f64> = (0..POINTS)
        .map(|i| rower_centre(i as f64 / POINTS as f64, share)[0])
        .collect();
    let mass = ROWER_MASS + BOAT_MASS;
    let relative: Vec<f64> = (0..POINTS)
        .map(|i| {
            let ahead = centre[(i + 1) % POINTS] - centre[(i + POINTS - 1) % POINTS];
            -ROWER_MASS / mass * ahead / (2.0 * period / POINTS as f64)
        })
        .collect();
    periodic(
        &pulse_shape(BLADE_FORCE, share),
        &relative,
        |v| ROWING_DRAG * v * v.abs(),
        mass,
        speed,
        period,
    )
}

/// `3u² − 2u³` and its derivative.
fn smooth(u: f64) -> (f64, f64) {
    (u * u * (3.0 - 2.0 * u), 6.0 * u * (1.0 - u))
}

/// The cell of a table axis with `count` nodes: the first node, the weight
/// of the next one and the derivative of the weight. The weight is smooth at
/// each node, thus the speed has no jump there.
fn cell(at: f64, count: usize) -> (usize, f64, f64) {
    let last = (count - 1) as f64;
    if at <= 0.0 || at.is_nan() {
        return (0, 0.0, 0.0);
    }
    if at >= last {
        return (count - 2, 1.0, 0.0);
    }
    let low = at.floor();
    let (weight, rate) = smooth(at - low);
    (low as usize, weight, rate)
}

/// The solutions for each rate and speed of the table.
#[derive(Debug, Clone, PartialEq)]
struct Table(Vec<Cycle>);

/// A displacement and its derivatives by the cycle, the rate and the speed.
#[derive(Debug, Clone, Copy, Default)]
struct Shape {
    value: f64,
    by_cycle: f64,
    by_rate: f64,
    by_speed: f64,
}

impl Table {
    /// Returns the table of `sport`. It is made one time for the process:
    /// the solutions do not depend on the workout.
    fn of(sport: Sport) -> &'static Table {
        static ROWER: OnceLock<Table> = OnceLock::new();
        static SKIER: OnceLock<Table> = OnceLock::new();
        let table = if sport == Sport::Skierg {
            &SKIER
        } else {
            &ROWER
        };
        table.get_or_init(|| Table::new(sport))
    }

    fn new(sport: Sport) -> Self {
        Table(
            (0..RATES)
                .flat_map(|row| {
                    (0..SPEEDS).map(move |speed| solve(sport, table_rate(row), speed as f64))
                })
                .collect(),
        )
    }

    fn at(&self, cycle: f64, rate: f64, speed: f64) -> Shape {
        let (row, rate_weight, rate_slope) = cell((rate - table_rate(0)) / 4.0, RATES);
        let (column, speed_weight, speed_slope) = cell(speed, SPEEDS);
        let place = cycle.clamp(0.0, 1.0) * POINTS as f64;
        let point = (place.floor() as usize).min(POINTS - 1);
        let u = place - point as f64;
        let mut out = Shape::default();
        for (r, weight_r, slope_r) in [
            (row, 1.0 - rate_weight, -rate_slope),
            (row + 1, rate_weight, rate_slope),
        ] {
            for (c, weight_c, slope_c) in [
                (column, 1.0 - speed_weight, -speed_slope),
                (column + 1, speed_weight, speed_slope),
            ] {
                let solution = &self.0[r * SPEEDS + c];
                let here = hermite(&solution[point], &solution[point + 1], u);
                out.value += weight_r * weight_c * here.value;
                out.by_cycle += weight_r * weight_c * here.slope;
                out.by_rate += slope_r / 4.0 * weight_c * here.value;
                out.by_speed += weight_r * slope_c * here.value;
            }
        }
        out
    }
}

/// The cubic Hermite curve between two points of a [`Cycle`].
fn hermite(from: &CurvePoint, to: &CurvePoint, u: f64) -> CurvePoint {
    let span = 1.0 / POINTS as f64;
    let chord = (to.value - from.value) / span;
    let v = 1.0 - u;
    let (first, second) = (from.slope - chord, to.slope - chord);
    CurvePoint {
        value: from.value + (to.value - from.value) * u + span * u * v * (first * v - second * u),
        slope: chord + first * v * (1.0 - 3.0 * u) + second * u * (3.0 * u - 2.0),
    }
}

/// The state of the model at the start of a row of the timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Node {
    at: f64,
    rate: f64,
    speed: f64,
    /// `A`, from 0 to 1.
    amplitude: f64,
}

/// The surge of one participant, prepared for the full workout.
#[derive(Debug, Clone, PartialEq)]
pub struct Surge {
    table: &'static Table,
    nodes: Vec<Node>,
    phase: MonotoneCurve,
}

/// The part of the mean speed that stays below the surge at each time. The
/// check is at points, thus some distance is necessary.
const FORWARD_MARGIN: f64 = 0.9;
impl Surge {
    /// Prepares the surge. Returns `None` for the BikeErg and for a workout
    /// with no strokes: the speed ripple of a crank turn is less than 1 %.
    #[must_use]
    pub fn new(timeline: &StrokeTimeline, state: &ReplayState) -> Option<Self> {
        if timeline.sport == Sport::Bike || timeline.entries.is_empty() {
            return None;
        }
        let distance = state.curve();
        let rows: Vec<(f64, f64)> = timeline
            .entries
            .iter()
            .map(|entry| {
                let seconds = entry.end_t - entry.start_t;
                (
                    60.0 * (entry.end_cycle - entry.start_cycle) / seconds,
                    (distance.at(entry.end_t).value - distance.at(entry.start_t).value) / seconds,
                )
            })
            .collect();
        let edges = timeline
            .entries
            .iter()
            .map(|entry| entry.start_t)
            .chain(timeline.entries.last().map(|entry| entry.end_t));
        let nodes = edges
            .enumerate()
            .map(|(i, at)| {
                let after = rows[i.min(rows.len() - 1)];
                let before = rows[i.saturating_sub(1)];
                // `A` is 0 at the edge of a rest, where the speed is 0.
                let fastest = before.1.max(after.1);
                let amplitude = if fastest > 0.0 {
                    (2.0 * distance.at(at).slope / fastest).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                Node {
                    at,
                    rate: f64::midpoint(before.0, after.0),
                    speed: f64::midpoint(before.1, after.1),
                    amplitude,
                }
            })
            .collect();
        let mut surge = Surge {
            table: Table::of(timeline.sport),
            nodes,
            phase: timeline.phase.clone(),
        };
        surge.keep_forward(distance);
        Some(surge)
    }

    /// Makes `A` smaller where the surge is faster than the mean speed, thus
    /// the athlete never goes back. The check is at each point of a solution.
    fn keep_forward(&mut self, distance: &MonotoneCurve) {
        // A smaller `A` at one edge changes the two rows there, thus these rows
        // get a new check. After some passes the check sets `A` to 0, which is
        // sure to end.
        let rows = self.nodes.len() - 1;
        let mut open = vec![true; rows];
        for pass in 0..rows + 12 {
            let mut next = vec![false; rows];
            for row in (0..rows).filter(|row| open[*row]) {
                let share = self.forward_share(row, distance);
                if share < 1.0 {
                    let share = if pass < 12 { share } else { 0.0 };
                    self.nodes[row].amplitude *= share;
                    self.nodes[row + 1].amplitude *= share;
                    next[row.saturating_sub(1)..(row + 2).min(rows)].fill(true);
                }
            }
            if !next.contains(&true) {
                break;
            }
            open = next;
        }
    }

    /// Returns the part of `A` that keeps a row forward, from 0 to 1.
    fn forward_share(&self, row: usize, distance: &MonotoneCurve) -> f64 {
        let (from, to) = (&self.nodes[row], &self.nodes[row + 1]);
        if from.amplitude == 0.0 && to.amplitude == 0.0 {
            return 1.0;
        }
        let cycles = self.phase.at(to.at).value - self.phase.at(from.at).value;
        let checks = (cycles.max(1.0) * POINTS as f64).ceil();
        (0..=checks as usize)
            .map(|check| {
                let t = from.at + (to.at - from.at) * check as f64 / checks;
                let back = -self.in_row(row, t).slope;
                let room = FORWARD_MARGIN * distance.at(t).slope;
                if back > room + 1e-9 { room / back } else { 1.0 }
            })
            .fold(1.0, f64::min)
    }

    /// Returns the displacement from the mean distance (m) and its speed
    /// (m/s) at the time `t` of the workout clock. It is a pure function of `t`.
    #[must_use]
    pub fn at(&self, t: f64) -> CurvePoint {
        let next = self.nodes.partition_point(|node| node.at <= t);
        let last = self.nodes.len() - 1;
        // At the end of the workout the speed is that of the last row, as
        // the speed of the distance curve is.
        let at_the_end = next > last && self.nodes[last].at == t;
        if next == 0 || (next > last && !at_the_end) || last == 0 {
            return CurvePoint::default();
        }
        self.in_row((next - 1).min(last - 1), t)
    }

    fn in_row(&self, row: usize, t: f64) -> CurvePoint {
        let (from, to) = (&self.nodes[row], &self.nodes[row + 1]);
        let seconds = to.at - from.at;
        let (weight, rate) = smooth(((t - from.at) / seconds).clamp(0.0, 1.0));
        let blend = |a: f64, b: f64| (a + (b - a) * weight, (b - a) * rate / seconds);
        let (amplitude, amplitude_rate) = blend(from.amplitude, to.amplitude);
        let (stroke_rate, stroke_rate_rate) = blend(from.rate, to.rate);
        let (speed, speed_rate) = blend(from.speed, to.speed);
        let phase = self.phase.at(t);
        let shape = self
            .table
            .at(phase.value - phase.value.floor(), stroke_rate, speed);
        CurvePoint {
            value: amplitude * shape.value,
            slope: amplitude_rate * shape.value
                + amplitude
                    * (shape.by_cycle * phase.slope
                        + shape.by_rate * stroke_rate_rate
                        + shape.by_speed * speed_rate),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept2::{RawStroke, map_strokes};
    use crate::demo::demo_details;
    use crate::models::Stroke;
    use crate::replay::motion_graph::sample_rower_motion_graph;
    use crate::replay::stroke_model::{build_stroke_timeline, fallback_stroke_pose};
    use proptest::prelude::*;
    use std::f64::consts::TAU;

    fn speeds(sport: Sport, rate: f64, speed: f64) -> Vec<f64> {
        solve(sport, rate, speed)
            .iter()
            .map(|point| speed + point.slope * rate / 60.0)
            .collect()
    }

    fn range(values: impl IntoIterator<Item = f64>) -> (f64, f64) {
        values
            .into_iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            })
    }

    /// Holt et al. 2020, Table 1, men's singles: 34.7 spm and 4.61 m/s give a
    /// speed range of 2.27 ± 0.20 m/s and a minimum 0.14 ± 0.03 s after the
    /// catch. The model has no input from these two numbers, and each is
    /// held to one standard deviation.
    ///
    /// The model gives 2.44 m/s and 0.145 s. The points of a solution are
    /// 0.0135 s apart, thus the time of the minimum is that of the parabola
    /// through the lowest point and the two points next to it. The lowest
    /// point alone is at 0.149 s.
    #[test]
    fn the_hull_speed_is_near_the_measured_one() {
        let hull = speeds(Sport::Rower, 34.7, 4.61);
        let (low, high) = range(hull.iter().copied());
        let slowest = hull.iter().position(|v| *v == low).expect("a minimum");
        let step = 60.0 / 34.7 / POINTS as f64;
        let (before, after) = (hull[slowest - 1], hull[slowest + 1]);
        let vertex = 0.5 * (before - after) / (before - 2.0 * low + after);
        let time = (slowest as f64 + vertex) * step;
        println!(
            "range {:.3} m/s, minimum {time:.3} s after the catch (the lowest point at {:.3} s)",
            high - low,
            slowest as f64 * step
        );
        assert!(vertex.abs() <= 0.5, "{vertex}");
        assert!((high - low - 2.27).abs() < 0.20, "{low} {high}");
        assert!((time - 0.14).abs() < 0.03, "{time}");
    }

    /// The acceleration of the hull against Holt et al. 2021 (PMC8378734,
    /// Table 1), men's singles at 35.1 ± 1.8 spm: a largest deceleration in
    /// the drive of 11.8 ± 1.4 m/s², a first peak of 2.35 ± 0.98 m/s² and a
    /// largest acceleration of 5.20 ± 0.78 m/s². The model has no input from
    /// these numbers. At 35.1 spm and 4.61 m/s (the speed of Holt et al.
    /// 2020) the model gives, in the drive from the catch to the finish:
    ///
    /// - a largest deceleration of 9.38 m/s², 0.053 s after the catch, 1.7
    ///   standard deviations short. The deepest of the cycle is 13.51 m/s²,
    ///   0.093 s before the catch, in the recovery: the body is still coming
    ///   forward when the legs start their drive (`LEGS_DRIVE`).
    /// - no first peak of its own. The local peak of 1.94 m/s² at 0.29 s is
    ///   a kink of the posed centre of mass at 0.28 of the drive, which the
    ///   tables of `rower_centre` had before the legs were fitted through
    ///   the catch.
    /// - a largest acceleration of 4.76 m/s², 0.52 s after the catch, 0.6
    ///   standard deviations short.
    ///
    /// The test holds the model to these figures, not to the published ones.
    #[test]
    fn the_hull_acceleration_against_the_published_one() {
        let (rate, speed) = (35.1, 4.61);
        let hull = speeds(Sport::Rower, rate, speed);
        let count = hull.len();
        let step = 60.0 / rate / count as f64;
        let acceleration: Vec<f64> = (0..count)
            .map(|at| (hull[(at + 1) % count] - hull[(at + count - 1) % count]) / (2.0 * step))
            .collect();
        let drive = drive_fraction(Sport::Rower, rate);
        // The points of the drive, and the time of a point in it.
        let in_drive = (drive * count as f64) as usize;
        let (low, high) = range(acceleration[..in_drive].iter().copied());
        let (deepest, _) = range(acceleration.iter().copied());
        let when = |value: f64| {
            let at = acceleration
                .iter()
                .position(|a| *a == value)
                .expect("a point");
            if at > count / 2 {
                (at as f64 - count as f64) * step
            } else {
                at as f64 * step
            }
        };
        println!(
            "drive: least {low:.2} m/s² at {:.3} s, most {high:.2} m/s² at {:.3} s; cycle: least {deepest:.2} m/s² at {:.3} s",
            when(low),
            when(high),
            when(deepest)
        );
        assert!(
            (low + 9.38).abs() < 0.05 && (when(low) - 0.053).abs() < 0.01,
            "{low}"
        );
        assert!(
            (high - 4.76).abs() < 0.05 && (when(high) - 0.52).abs() < 0.01,
            "{high}"
        );
        assert!(
            (deepest + 13.51).abs() < 0.05 && (when(deepest) + 0.093).abs() < 0.01,
            "{deepest}"
        );
    }

    /// Danielsen et al. 2021: approximately 0.23 m/s, from the kinetic energy.
    #[test]
    fn the_ski_speed_changes_by_a_small_part() {
        let (low, high) = range(speeds(Sport::Skierg, 50.0, 21.0 / 3.6));
        println!("ski range {:.3} m/s", high - low);
        assert!((0.1..0.4).contains(&(high - low)), "{low} {high}");
    }

    /// The speed has the mean of the stroke, and the solution obeys the
    /// equation of motion: the momentum of the system changes by the force
    /// less the drag.
    #[test]
    fn the_solution_is_the_periodic_motion() {
        for sport in [Sport::Rower, Sport::Skierg] {
            for (rate, speed) in [
                (16.0, 3.0),
                (20.0, 8.0),
                (28.0, 4.5),
                (40.0, 5.5),
                (60.0, 1.0),
            ] {
                let solution = solve(sport, rate, speed);
                assert_eq!((solution[0].value, solution[POINTS].value), (0.0, 0.0));
                let mean: f64 =
                    solution[..POINTS].iter().map(|p| p.slope).sum::<f64>() / POINTS as f64;
                assert!(mean.abs() < 1e-9, "{sport:?} {rate} {speed}: {mean}");
                let near = solution[POINTS - 1].value + solution[POINTS - 1].slope / POINTS as f64;
                assert!(near.abs() < 2e-3, "{sport:?} {rate} {speed}: {near}");
            }
        }
        // SkiErg out of contact: the drag alone changes the speed.
        let (rate, speed) = (40.0, 6.0);
        let v = speeds(Sport::Skierg, rate, speed);
        let step = 60.0 / rate / POINTS as f64;
        let at = POINTS * 3 / 4;
        let measured = (v[at + 1] - v[at - 1]) / (2.0 * step);
        let expected = -GLIDE_FRICTION * GRAVITY
            - 0.5 * COLD_AIR * SKIER_DRAG_AREA * v[at] * v[at] / SKIER_MASS;
        assert!((measured - expected).abs() < 1e-4, "{measured} {expected}");
    }

    /// The force of each pulse has the published peak and impulse.
    #[test]
    fn the_pulses_have_the_published_shape() {
        let blade = pulse_shape(BLADE_FORCE, 1.0);
        let (_, peak) = range(blade.iter().copied());
        let mean = blade.iter().sum::<f64>() / POINTS as f64;
        assert!((peak / mean - 1.90).abs() < 0.03, "{}", peak / mean);
        let share = drive_fraction(Sport::Rower, 34.7) * 60.0 / 34.7;
        assert!((BLADE_FORCE.0 / 4.0 * share - 0.43).abs() < 0.01);
    }

    /// Horvath et al. 2026: the peak is at 0.37 ± 0.04 of the poling time, and
    /// 40 % of the impulse is before it. This is the pulse that the solver
    /// uses, at its own points.
    #[test]
    fn the_pole_pulse_has_the_published_peak_and_impulse() {
        for rate in [30.0, 45.0, 60.0] {
            let share = drive_fraction(Sport::Skierg, rate);
            let pulse = pulse_shape(POLE_FORCE, share);
            let part = |i: usize| i as f64 / POINTS as f64 / share;
            let (_, highest) = range(pulse.iter().copied());
            let peak = pulse.iter().position(|v| *v == highest).expect("a peak");
            assert!((part(peak) - 0.37).abs() < 0.04, "{rate}: {}", part(peak));
            // The impulse to 0.37, with the trapezium rule of the solver.
            let (mut before, mut total) = (0.0, 0.0);
            for i in 1..POINTS {
                let area = f64::midpoint(pulse[i - 1], pulse[i]);
                let inside = (0.37 - part(i - 1)) / (part(i) - part(i - 1));
                before += area * inside.clamp(0.0, 1.0);
                total += area;
            }
            println!(
                "{rate} spm: peak {:.3}, impulse {:.3}",
                part(peak),
                before / total
            );
            assert!((before / total - 0.40).abs() < 0.02, "{}", before / total);
        }
    }

    /// The boat is level at the catch and the bow is lowest at the finish, with
    /// the published range.
    #[test]
    fn the_bow_goes_down_to_the_finish() {
        let pitch = |cycle: f64| {
            rower_hull_pitch(&sample_rower_motion_graph(&fallback_stroke_pose(
                Sport::Rower,
                cycle * TAU,
                30.0,
            )))
            .to_degrees()
        };
        assert!(pitch(0.0).abs() < 1e-9);
        assert!((pitch(drive_fraction(Sport::Rower, 30.0)) + 0.4).abs() < 0.01);
        let (low, high) = range((0..200).map(|i| pitch(f64::from(i) / 200.0)));
        assert!((high - low - 0.4).abs() < 0.03, "{low} {high}");
    }

    fn prepared(strokes: &[Stroke], sport: Sport, real: bool) -> (ReplayState, Surge, f64) {
        let state = ReplayState::new(strokes.to_vec());
        let timeline = build_stroke_timeline(strokes, sport, real);
        let surge = Surge::new(&timeline, &state).expect("a surge");
        (state, surge, timeline.duration)
    }

    /// Checks a workout: the distance never decreases, the speed is the
    /// derivative and has no jump, and each logged sample is on the curve.
    fn check(strokes: &[Stroke], sport: Sport, real: bool) -> (f64, f64) {
        let (state, surge, duration) = prepared(strokes, sport, real);
        let position = |t: f64| state.curve().at(t).value + surge.at(t).value;
        let steps = (duration * 40.0) as usize;
        let mut last = position(0.0);
        let mut found = (0.0_f64, 0.0_f64);
        for step in 1..=steps {
            let t = duration * step as f64 / steps as f64;
            let here = position(t);
            assert!(here >= last - 1e-9, "{sport:?} {t}: {last} to {here}");
            last = here;
            let at = surge.at(t).value;
            found = (found.0.min(at), found.1.max(at));
        }
        for node in &surge.nodes {
            if real {
                assert!(surge.at(node.at).value.abs() < 1e-9, "{}", node.at);
            }
            if node.at > 1e-6 && node.at < duration - 1e-6 {
                let (before, after) = (surge.at(node.at - 1e-7), surge.at(node.at + 1e-7));
                assert!((before.slope - after.slope).abs() < 1e-3, "{}", node.at);
            }
        }
        found
    }

    /// The demo workouts with strokes, without their last row. That row is
    /// not a full stroke.
    fn demo_rows() -> Vec<(String, Sport, bool, Vec<Stroke>)> {
        demo_details()
            .into_iter()
            .filter(|detail| detail.workout.sport != Sport::Bike && !detail.strokes.is_empty())
            .map(|mut detail| {
                detail.strokes.pop();
                let real = detail.workout.has_stroke_data;
                let name = format!("demo {}", detail.id());
                (name, detail.workout.sport, real, detail.strokes)
            })
            .collect()
    }

    #[test]
    fn the_demo_workouts_never_go_back() {
        for (name, sport, real, strokes) in demo_rows() {
            let found = check(&strokes, sport, real);
            println!("{name} {sport:?}: {:.3} to {:.3} m", found.0, found.1);
            assert!(found.0 > -1.0 && found.1 < 0.5);
        }
    }

    /// The distance between the drawn athlete and the HUD, which stays on the
    /// logged line. It is the distance of the curve from the line, plus the
    /// surge. The RowErg and the BikeErg are at one metre on the screen for
    /// each logged metre (ADR 0030), thus this is also the distance on the
    /// screen. Measured: RowErg 0.66 m to 0.76 m (the surge of the 0.535 m
    /// seat travel is most of it), SkiErg 0.08 m to 0.09 m in logged metres.
    #[test]
    fn the_scene_stays_near_the_figures() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Fixture {
            raw_strokes: Vec<RawStroke>,
        }
        let logs = [
            ("rower-steady", Sport::Rower),
            ("rower-interval", Sport::Rower),
            ("ski-steady", Sport::Skierg),
        ]
        .map(|(name, sport)| {
            let file = format!("Concept2/{name}.fixture.json");
            let fixture: Fixture = rowplay_fixtures::load_json(&file).expect("a fixture");
            let strokes = map_strokes(&fixture.raw_strokes, sport);
            (name.to_owned(), sport, true, strokes)
        });
        for (name, sport, real, strokes) in logs.into_iter().chain(demo_rows()) {
            check(&strokes, sport, real);
            let (mut state, surge, _) = prepared(&strokes, sport, real);
            let (mut largest, mut place) = (0.0_f64, String::new());
            for step in 0..=20_000 {
                state.seek(state.duration() * f64::from(step) / 20_000.0);
                let curve = state.position().value - state.current_frame().d;
                let shift = surge.at(state.time()).value;
                if (curve + shift).abs() > largest {
                    largest = (curve + shift).abs();
                    place = format!("{:.1} s: {curve:.3} and {shift:.3}", state.time());
                }
            }
            println!("{name} {sport:?}: {largest:.3} m at {place}");
            let limit = if sport == Sport::Rower { 0.8 } else { 0.3 };
            assert!(largest < limit, "{name}: {largest} at {place}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(60))]

        /// Logbook resolution, repeated times and distances, paddling and
        /// rests of up to five minutes.
        #[test]
        fn the_athlete_never_goes_back(
            rows in proptest::collection::vec(
                prop_oneof![
                    8 => (14..40_u32, 40..130_u32),
                    2 => (20..60_u32, 0..30_u32),
                    1 => (300..3_000_u32, 0..20_u32),
                    1 => (0..2_u32, 0..2_u32),
                ],
                2..40,
            ),
            ski in any::<bool>(),
        ) {
            let (mut t, mut d) = (0, 0);
            let strokes: Vec<Stroke> = rows
                .iter()
                .map(|(dt, dd)| {
                    t += dt;
                    d += dd;
                    Stroke::new(f64::from(t) / 10.0, f64::from(d) / 10.0, 120.0, 30.0, 180.0)
                })
                .collect();
            let sport = if ski { Sport::Skierg } else { Sport::Rower };
            check(&strokes, sport, true);
        }
    }

    /// Two slow rows between two fast ones. A check at 24 points for each
    /// stroke did not find the place where this athlete goes back.
    #[test]
    fn two_slow_rows_do_not_go_back() {
        let strokes = [(1.4, 4.0), (4.0, 4.3), (8.0, 4.7), (9.7, 11.9)]
            .map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        check(&strokes, Sport::Rower, true);
    }

    /// A rest has no surge, and the surge comes back after it.
    /// The surge is 0 at each row that the distance curve keeps: the
    /// athlete is on the logged distance there. Two rows are at 2 s, and
    /// the timeline keeps the last one, as the curve does.
    #[test]
    fn the_surge_is_zero_at_each_kept_row() {
        let rows = [
            (2.0, 7.9, 30.0),
            (2.0, 8.0, 20.0),
            (4.0, 16.0, 30.0),
            (6.0, 24.0, 30.0),
            (8.0, 32.0, 30.0),
            (12.0, 48.0, 30.0),
        ];
        let strokes: Vec<Stroke> = rows
            .iter()
            .map(|(t, d, spm)| Stroke::new(*t, *d, 125.0, *spm, 150.0))
            .collect();
        for real in [true, false] {
            let (state, surge, _) = prepared(&strokes, Sport::Skierg, real);
            let kept: Vec<(f64, f64)> = state.curve().samples().collect();
            // The start line and five rows.
            assert_eq!(kept.len(), 6);
            for (t, d) in kept {
                assert!(
                    surge.at(t).value.abs() < 1e-12,
                    "{real} {t}: {:?}",
                    surge.at(t)
                );
                assert!((state.curve().at(t).value - d).abs() < 1e-12);
            }
            let moved = range((0..1200).map(|i| surge.at(f64::from(i) * 0.01).value));
            assert!(moved.1 - moved.0 > 0.02, "{moved:?}");
        }
    }

    /// At the end of the workout the surge has the speed of the last row
    /// from the left, as the distance curve has.
    #[test]
    fn the_last_row_has_its_speed_at_the_end() {
        let strokes = [
            Stroke::new(2.0, 8.0, 125.0, 30.0, 150.0),
            Stroke::new(4.0, 16.0, 125.0, 30.0, 150.0),
        ];
        let (_, surge, duration) = prepared(&strokes, Sport::Skierg, true);
        let (end, before) = (surge.at(duration), surge.at(duration - 1e-7));
        assert_eq!(end.value, 0.0);
        assert!(end.slope.abs() > 0.01, "{end:?}");
        assert!(
            (end.slope - before.slope).abs() < 1e-4,
            "{end:?} {before:?}"
        );
        assert_eq!(surge.at(duration + 1e-9), CurvePoint::default());
        assert_eq!(surge.at(-1.0), CurvePoint::default());
    }

    #[test]
    fn a_rest_has_no_surge() {
        let mut strokes: Vec<Stroke> = (1..=20)
            .map(|i| Stroke::new(f64::from(i) * 2.0, f64::from(i) * 9.0, 111.0, 30.0, 250.0))
            .collect();
        strokes.push(Stroke::new(100.0, 180.0, 111.0, 30.0, 0.0));
        strokes.extend((1..=20).map(|i| {
            Stroke::new(
                100.0 + f64::from(i) * 2.0,
                180.0 + f64::from(i) * 9.0,
                111.0,
                30.0,
                250.0,
            )
        }));
        let (_, surge, _) = prepared(&strokes, Sport::Rower, true);
        for t in [40.0, 41.0, 70.0, 99.9, 100.0] {
            assert_eq!(surge.at(t).value, 0.0, "{t}");
        }
        let full = |from: f64| range((0..200).map(|i| surge.at(from + f64::from(i) * 0.01).value));
        assert!(full(20.0).0 < -0.4 && full(120.0).0 < -0.4);
    }

    #[test]
    fn the_bike_has_no_surge() {
        let strokes = [Stroke::new(1.0, 9.0, 60.0, 80.0, 200.0)];
        let timeline = build_stroke_timeline(&strokes, Sport::Bike, true);
        assert!(Surge::new(&timeline, &ReplayState::new(strokes.to_vec())).is_none());
    }
}
