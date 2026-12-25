// SPDX-License-Identifier: GPL-3.0-or-later
//! The movement of the hull or the skis about the mean distance in a stroke.
//!
//! The position is `d(t) = d̄(t) + A(t) · g(φ(t))`:
//!
//! - `d̄` is the mean distance curve ([`super::travel::Travel::mean`]).
//! - `φ` is the smooth phase of the timeline, in strokes.
//! - `g` is the periodic solution of the equation of motion for the stroke
//!   rate and the mean speed (m), less its value at the moment the monitor
//!   logs a row: the end of the drive (`docs/rows-and-strokes.md`). Thus the
//!   curve goes through each logged sample. Its drive fraction is that of
//!   the rate.
//! - `A` goes from 0 to 1. It is 0 where the mean speed is 0. It is 1 at the
//!   end of the standing start, where [`super::travel`] gives way to it.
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

use super::monotone_curve::{CurvePoint, MonotoneCurve};
use super::motion_graph::RowerMotionGraph;
use super::rower_centre::rower_centre;
use super::stroke_model::{StrokeTimeline, drive_fraction};
use crate::models::Sport;
use std::sync::OnceLock;

/// The mass of the athlete (kg), one reference body for the three sports:
/// 91 kg at 1.899 m, the heavyweight men of Busta et al. 2023 (*Front.
/// Sports Act. Living* 5:1115336), scaled to the stature of the athlete
/// ([`super::ski_equipment::ATHLETE_STATURE`]) at their body-mass index: 91 × (1.876 / 1.899)² = 88.8.
/// It is an estimate. The hull floats with this load (`docs/hero-fit.md`).
pub(crate) const ATHLETE_MASS: f64 = 88.8;
/// The mass of the boat and the two sculls (kg). Boat: the minimum of 14 kg
/// (World Rowing, Rule Book 2026, Appendix R3). Scull: 1.4 kg each
/// (Kleshnev, *Rowing Biomechanics Newsletter* (RBN) 2002/04).
pub(crate) const BOAT_MASS: f64 = 14.0 + 2.0 * 1.4;
/// The drag factor of a men's single (N·s²/m²), air included: 3.19 ± 0.27
/// (Kleshnev, "Propulsive efficiency of rowing", ISBS, Table 2). RBN 2003/12
/// gives 3.22.
pub(crate) const ROWING_DRAG: f64 = 3.19;

/// The exponents of the blade force `x^a · (1 − x)^b` over the drive.
///
/// No force equation is published. The form has two parameters, which give
/// the two numbers of Holt et al. 2020 (doi:10.3389/fspor.2020.589013, Table
/// 1, men's singles, 34.7 spm): the peak is 1.90 times the mean, and it is
/// 0.43 s after the catch, which is 0.48 of the drive.
pub(crate) const BLADE_FORCE: (f64, f64) = (1.94, 2.06);

/// The mass of the skier (kg): the athlete with skis, boots and poles of
/// 2.44 kg (Lundin and Stoner, ISBS, Table 1).
pub(crate) const SKIER_MASS: f64 = ATHLETE_MASS + 2.44;
/// Glide friction at −4 °C (Tjørstad et al. 2022, arXiv:2212.08524, Table 2).
pub(crate) const GLIDE_FRICTION: f64 = 0.0241;
/// Drag area in double poling at 7 m/s (m²): 0.44 ± 0.21 (Ainegren and
/// Jonsson 2018, *Proceedings* 2(6):313).
pub(crate) const SKIER_DRAG_AREA: f64 = 0.44;
/// Dry air at −4 °C and 101,325 Pa (kg/m³): `p / (287.05 · T)`.
pub(crate) const COLD_AIR: f64 = 101_325.0 / (287.05 * 269.15);
/// Standard gravity (m/s²).
pub(crate) const GRAVITY: f64 = 9.806_65;
/// The exponents of the pole force over the poling time, as
/// [`BLADE_FORCE`]. The peak is at 0.37 of the poling time, and 0.40 of the
/// impulse is before it (Horvath et al. 2026, *Sports Eng.* 29:27).
pub(crate) const POLE_FORCE: (f64, f64) = (0.37, 0.63);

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

/// `x^a · (1 − x)^b` at the part `cycle` of a cycle, with `x = cycle /
/// share` over the first `share` of the cycle and 0 after it.
pub(crate) fn pulse_at((a, b): (f64, f64), share: f64, cycle: f64) -> f64 {
    let x = cycle / share;
    if (0.0..1.0).contains(&x) {
        x.powf(a) * (1.0 - x).powf(b)
    } else {
        0.0
    }
}

/// The centre of mass of the rower toward the bow (m, [`rower_centre`]) at
/// the part `cycle` of a stroke at `rate` (spm).
pub(crate) fn rower_centre_at(cycle: f64, rate: f64) -> f64 {
    rower_centre(cycle, drive_fraction(Sport::Rower, rate))[0]
}

/// `x^a · (1 − x)^b` over the first `share` of the cycle.
fn pulse_shape(force: (f64, f64), share: f64) -> Vec<f64> {
    (0..POINTS)
        .map(|i| pulse_at(force, share, i as f64 / POINTS as f64))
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
    let mass = ATHLETE_MASS + BOAT_MASS;
    let relative: Vec<f64> = (0..POINTS)
        .map(|i| {
            let ahead = centre[(i + 1) % POINTS] - centre[(i + POINTS - 1) % POINTS];
            -ATHLETE_MASS / mass * ahead / (2.0 * period / POINTS as f64)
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
    /// The part of the stroke at `at`: the moment of a row
    /// ([`super::stroke_model::row_moment`]). The surge is 0 there.
    moment: f64,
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
    /// Prepares the surge from `from` (s) to the end of the timeline, about
    /// the mean distance `mean`. Returns `None` for the BikeErg and for a
    /// workout with no strokes: the speed ripple of a crank turn is less than
    /// 1 %.
    ///
    /// `from` is the end of the standing start ([`super::travel`]). The
    /// nodes are there and at the start of each later row. `A` is 1 at
    /// each node: `from` is at a speed, and a part of the scene has no rest. [`Self::keep_forward`] is
    /// not applied.
    #[must_use]
    pub(crate) fn new(timeline: &StrokeTimeline, mean: &MonotoneCurve, from: f64) -> Option<Self> {
        let last = timeline.entries.last()?;
        if timeline.sport == Sport::Bike || from.is_nan() || from >= last.end_t {
            return None;
        }
        let edges: Vec<f64> = std::iter::once(from)
            .chain(
                timeline
                    .entries
                    .iter()
                    .map(|entry| entry.start_t)
                    .filter(|at| *at > from),
            )
            .chain(std::iter::once(last.end_t))
            .fold(Vec::new(), |mut edges, at| {
                // A row of no time, from a log at 0.1 s resolution, is no
                // edge.
                if edges.last().is_none_or(|edge: &f64| at > *edge + 1e-9) {
                    edges.push(at);
                }
                edges
            });
        // The stroke rate (spm) and the mean speed (m/s) between two edges.
        let rows: Vec<(f64, f64)> = edges
            .windows(2)
            .map(|pair| {
                let seconds = pair[1] - pair[0];
                (
                    60.0 * (timeline.phase.at(pair[1]).value - timeline.phase.at(pair[0]).value)
                        / seconds,
                    (mean.at(pair[1]).value - mean.at(pair[0]).value) / seconds,
                )
            })
            .collect();
        let nodes = edges
            .iter()
            .enumerate()
            .map(|(i, at)| {
                let after = rows[i.min(rows.len() - 1)];
                let before = rows[i.saturating_sub(1)];
                // The scene cuts a log at its rests and its pauses
                // (`super::scene`): a part is strokes from rest to its last
                // row, thus `A` is 1 at each node.
                let cycle = timeline.phase.at(*at).value;
                Node {
                    at: *at,
                    moment: cycle - cycle.floor(),
                    rate: f64::midpoint(before.0, after.0),
                    speed: f64::midpoint(before.1, after.1),
                    amplitude: 1.0,
                }
            })
            .collect();
        Some(Surge {
            table: Table::of(timeline.sport),
            nodes,
            phase: timeline.phase.clone(),
        })
    }

    /// Returns the time of each node (s).
    #[cfg(test)]
    pub(crate) fn node_times(&self) -> Vec<f64> {
        self.nodes.iter().map(|node| node.at).collect()
    }

    /// Returns the amplitude `A` at each node.
    #[cfg(test)]
    pub(crate) fn amplitudes(&self) -> Vec<f64> {
        self.nodes.iter().map(|node| node.amplitude).collect()
    }

    /// Makes `A` smaller where the surge is faster than the mean speed, thus
    /// the athlete never goes back. The check is at each point of a solution.
    ///
    /// This is a guard: no demo, fixture or real log needs it
    /// (`the_guard_never_acts_on_a_log`). Returns true if it made `A`
    /// smaller.
    pub(crate) fn keep_forward(&mut self, distance: &MonotoneCurve) -> bool {
        let mut acted = false;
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
                    acted = true;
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
        acted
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
    /// (m/s) at the time `t` of the workout clock. It is a pure function of
    /// `t`. Before the first node and after the last one it is 0; at the
    /// last node it is the limit from the left.
    #[must_use]
    pub fn at(&self, t: f64) -> CurvePoint {
        let rows = self.nodes.len() - 1;
        let next = self.nodes.partition_point(|node| node.at <= t);
        if next == 0 || t > self.nodes[rows].at || t.is_nan() {
            return CurvePoint::default();
        }
        self.in_row((next - 1).min(rows - 1), t)
    }

    fn in_row(&self, row: usize, t: f64) -> CurvePoint {
        let (from, to) = (&self.nodes[row], &self.nodes[row + 1]);
        let seconds = to.at - from.at;
        let (weight, rate) = smooth(((t - from.at) / seconds).clamp(0.0, 1.0));
        let blend = |a: f64, b: f64| (a + (b - a) * weight, (b - a) * rate / seconds);
        let (amplitude, amplitude_rate) = blend(from.amplitude, to.amplitude);
        let (stroke_rate, stroke_rate_rate) = blend(from.rate, to.rate);
        let (speed, speed_rate) = blend(from.speed, to.speed);
        let (moment, moment_rate) = blend(from.moment, to.moment);
        let phase = self.phase.at(t);
        let shape = self
            .table
            .at(phase.value - phase.value.floor(), stroke_rate, speed);
        // The surge is 0 at the moment of a row, thus the athlete is on each
        // logged sample: `g(φ) − g(moment)`.
        let zero = self.table.at(moment, stroke_rate, speed);
        let value = shape.value - zero.value;
        CurvePoint {
            value: amplitude * value,
            slope: amplitude_rate * value
                + amplitude
                    * (shape.by_cycle * phase.slope - zero.by_cycle * moment_rate
                        + (shape.by_rate - zero.by_rate) * stroke_rate_rate
                        + (shape.by_speed - zero.by_speed) * speed_rate),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Stroke;
    use crate::replay::engine::logged_line;
    use crate::replay::motion_graph::sample_rower_motion_graph;
    use crate::replay::stroke_model::build_stroke_timeline;
    use crate::replay::stroke_model::fallback_stroke_pose;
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

    /// The same two numbers through the replay: a log of rows at the end of
    /// each drive, at 34.7 spm and 4.61 m/s, its timeline, its mean curve
    /// and its surge. The catch is where the phase is a whole number.
    #[test]
    fn a_log_of_rows_has_the_measured_hull_speed() {
        let (rate, speed) = (34.7, 4.61);
        let period = 60.0 / rate;
        let strokes: Vec<Stroke> = (1..=60)
            .map(|i| {
                let t = f64::from(i) * period;
                Stroke::new(t, t * speed, 111.0, rate, 400.0)
            })
            .collect();
        let timeline = build_stroke_timeline(&strokes, Sport::Rower, true);
        let line = logged_line(&strokes);
        let mean = MonotoneCurve::new(line.iter().map(|sample| (sample.t, sample.d)));
        let surge = Surge::new(&timeline, &mean, timeline.entries[0].end_t).expect("a surge");
        // One stroke from a catch in the middle of the log.
        let catch = (20.0 - drive_fraction(Sport::Rower, rate)) * period + period;
        assert!(
            (timeline.phase.at(catch).value.fract())
                .min(1.0 - timeline.phase.at(catch).value.fract())
                < 1e-6
        );
        let hull: Vec<f64> = (0..POINTS)
            .map(|i| {
                let t = catch + i as f64 / POINTS as f64 * period;
                mean.at(t).slope + surge.at(t).slope
            })
            .collect();
        let (low, high) = range(hull.iter().copied());
        let slowest = hull.iter().position(|v| *v == low).expect("a minimum");
        // The time of the minimum is that of the parabola through the
        // lowest point and the two points next to it, as in
        // `the_hull_speed_is_near_the_measured_one`.
        let (before, behind) = (hull[slowest - 1], hull[slowest + 1]);
        let vertex = 0.5 * (before - behind) / (before - 2.0 * low + behind);
        let after = (slowest as f64 + vertex) / POINTS as f64 * period;
        println!(
            "replay: range {:.2} m/s, minimum {after:.2} s after the catch",
            high - low
        );
        // Each is held to one standard deviation.
        assert!(vertex.abs() <= 0.5, "{vertex}");
        assert!((high - low - 2.27).abs() < 0.20, "{low} {high}");
        assert!((after - 0.14).abs() < 0.03, "{after}");
        // Each row is on the curve, at the end of its drive.
        for stroke in &strokes[2..58] {
            let d = mean.at(stroke.t).value + surge.at(stroke.t).value;
            assert!((d - stroke.d).abs() < 1e-9, "{} {d}", stroke.t);
        }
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

    /// The surge of a log from the end of its first row, about the curve
    /// through its samples.
    fn prepared(strokes: &[Stroke], sport: Sport) -> Option<Surge> {
        Some(prepared_as(strokes, sport, true)?.1)
    }

    /// The curve through the samples of a log, its surge and its duration.
    fn prepared_as(
        strokes: &[Stroke],
        sport: Sport,
        real: bool,
    ) -> Option<(MonotoneCurve, Surge, f64)> {
        let timeline = build_stroke_timeline(strokes, sport, real);
        let line = logged_line(strokes);
        let mean = MonotoneCurve::new(line.iter().map(|sample| (sample.t, sample.d)));
        let surge = Surge::new(&timeline, &mean, timeline.entries.first()?.end_t)?;
        Some((mean, surge, timeline.duration))
    }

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
            let (mean, surge, _) = prepared_as(&strokes, Sport::Skierg, real).expect("a surge");
            let kept: Vec<(f64, f64)> = mean.samples().collect();
            // The start line and five rows.
            assert_eq!(kept.len(), 6);
            for (t, d) in kept {
                assert!(
                    surge.at(t).value.abs() < 1e-12,
                    "{real} {t}: {:?}",
                    surge.at(t)
                );
                assert!((mean.at(t).value - d).abs() < 1e-12);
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
        let (_, surge, duration) = prepared_as(&strokes, Sport::Skierg, true).expect("a surge");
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

    /// A log with a stop in it is two parts in the scene
    /// (`super::super::scene`). The surge of one part over the stop would go
    /// back: the guard acts there, and only there.
    #[test]
    fn a_stop_in_one_part_needs_the_guard() {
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
        let mut surge = prepared(&strokes, Sport::Rower).expect("a surge");
        assert!(surge.amplitudes().iter().all(|amplitude| *amplitude == 1.0));
        let line = logged_line(&strokes);
        let mean = MonotoneCurve::new(line.iter().map(|sample| (sample.t, sample.d)));
        assert!(surge.keep_forward(&mean), "the guard acts over the stop");
        let full = |from: f64| range((0..200).map(|i| surge.at(from + f64::from(i) * 0.01).value));
        // The hull leads the mean most just after the end of the drive, where
        // a row is logged and the surge is 0. Away from the stop the guard
        // leaves the surge as it is.
        for from in [20.0, 120.0] {
            let (low, high) = full(from);
            assert!(high - low > 0.5 && high > 0.4 && low > -0.2, "{low} {high}");
        }
    }

    #[test]
    fn the_bike_has_no_surge() {
        let strokes = [1.0, 2.0, 3.0].map(|t| Stroke::new(t, t * 9.0, 60.0, 80.0, 200.0));
        assert!(prepared(&strokes, Sport::Bike).is_none());
        assert!(prepared(&strokes, Sport::Rower).is_some());
    }

    /// The surge starts at the end of the standing start with `A` = 1 and is
    /// 0 there, at the end of a drive, where the row is logged.
    #[test]
    fn the_surge_starts_after_the_first_stroke() {
        let strokes: Vec<Stroke> = (1..=10)
            .map(|i| Stroke::new(f64::from(i) * 2.0, f64::from(i) * 9.0, 111.0, 30.0, 250.0))
            .collect();
        let surge = prepared(&strokes, Sport::Rower).expect("a surge");
        assert_eq!(surge.nodes[0].at, 2.0);
        assert_eq!(surge.amplitudes()[0], 1.0);
        assert_eq!(surge.at(1.0), CurvePoint::default());
        assert!(surge.at(2.0).value.abs() < 1e-12);
        assert!(
            surge.at(2.0).slope > 0.0,
            "the hull is fast at the end of the drive"
        );
        // The limit from the left at the last node.
        assert!(surge.at(20.0).slope > 0.0);
        assert_eq!(surge.at(20.1), CurvePoint::default());
    }
}
