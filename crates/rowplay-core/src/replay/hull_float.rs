// SPDX-License-Identifier: GPL-3.0-or-later
//! The heave and the pitch of the single scull on the water.
//!
//! The hull floats on its waterplane. For small movements about the level
//! float, the water gives a force `ρ · g · A` for each metre that the hull
//! goes down, and a moment `ρ · g · I` for each radian of pitch: `A` is the
//! area of the waterplane and `I` its second moment about the transverse
//! axis through its centroid, the centre of flotation (Newman 1977, *Marine
//! Hydrodynamics*, chapter 6, the hydrostatic restoring force and moment). About
//! that axis the heave and the pitch are not coupled.
//!
//! The loads are the weights, the buoyancy of the level float and the
//! inertial forces of the masses:
//!
//! ```text
//! force up        = ρ·g·V − m·g − m_r · ÿ_r
//! moment, bow up  = ρ·g·V · σ_B − g · Σ m_i · σ_i
//!                 + μ · a_rel · (h_r − h_b) − m_r · ÿ_r · σ_r
//!                 + a_cm · Σ m_i · h_i − F · h_blade + D · h_B
//! ```
//!
//! - `σ` is a distance toward the bow from the centre of flotation and `h`
//!   a height above the water. `r` is the rower and `b` the boat with its
//!   sculls. `B` is the centre of buoyancy.
//! - `a_rel` and `ÿ_r` are the accelerations of the centre of mass of the
//!   rower in the frame of the shell ([`rower_centre_motion`]).
//! - `a_cm = (F − D) / m` is the acceleration of the centre of mass of the
//!   system, with the blade force `F` and the drag `D` of [`super::surge`].
//!   The hull has the acceleration `a_cm − (m_r / m) · a_rel`, thus `μ = m_r ·
//!   m_b / m`.
//!
//! The hull answers as a mass on a spring with a damper, in the heave and
//! in the pitch:
//!
//! ```text
//! (m + ρ · a) · ÿ + c · ẏ + ρ·g·A · y = force up
//! ```
//!
//! - `ρ · a` is the mass of the water that moves with the hull. Each
//!   section has `ρ · (π / 2) · b²` for each metre, with the half-beam `b`
//!   at the water: one half of the added mass of an ellipse that moves
//!   along its vertical axis (Newman 1977, chapter 4, the added mass of an ellipse), which is the
//!   limit for a section at the surface at a high frequency (chapter 6). The
//!   sum over the sections is the strip theory (chapter 7). At the frequency of
//!   the strokes the added mass of a section is larger, and the limit is the
//!   one value with a closed form.
//! - No damping of a rowing shell is published. The damper is the critical
//!   one ([`DAMPING`]): the hull does not ring after a load. The test
//!   `the_damping_moves_the_pitch_range` gives the effect of this value.
//!
//! The answer to the weights is the equilibrium of each moment and a lag.
//! The lag and the answers to the other loads are those of the periodic
//! stroke at the stroke rate, in a table.
//!
//! The mean of the pitch over a stroke is the trim, and the mean of the
//! heave the float: the two are the equilibrium at the mean centre of mass.
//!
//! Limits of the model:
//!
//! - `D` is the drag at the mean speed. The speed of the hull changes by
//!   about ±12 % in a stroke and the drag by two times that, which is
//!   16 N at 4.5 m/s: with `Σ m_i · h_i / m = 0.33 m`, 5 N·m of 590.
//! - The blade force has no vertical part, and the blades carry none of the
//!   weight of the sculls.
//! - In a standing start and while the stroke rate changes, the answer is
//!   that of the periodic stroke at the rate of the moment.
//! - The moment of inertia in the pitch has the rower at the mean place.

use super::monotone_curve::CurvePoint;
use super::motion_graph::RowerMotionGraph;
use super::row_equipment::{DRIVE_BLADE_DEPTH, OARLOCK};
use super::rower_centre::rower_centre_motion;
use super::stroke_model::drive_fraction;
use super::surge::{
    ATHLETE_MASS, BLADE_FORCE, GRAVITY, POINTS, RATES, ROWING_DRAG, cell, hermite, pulse_at,
    table_rate,
};
use crate::models::Sport;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Fresh water (kg/m³), as the float of the hull (`docs/hero-fit.md`). At
/// 20 °C it is 998.2.
pub const WATER: f64 = 1000.0;

/// The level float of the hull mesh, with the water at the height 0. The
/// values are a record: `rowplay-core` does not read the mesh. The test
/// `the_float_constants_are_the_hull_mesh` of `rowplay-viewmodel` compares
/// them with the mesh of `rowing-shell.glb`, and prints them.
///
/// The volume under the water (m³).
pub const DISPLACED: f64 = 0.102_535;
/// The centre of buoyancy: metres toward the bow and metres up.
pub const BUOYANCY: [f64; 2] = [-0.075_85, -0.033_88];
/// The area of the waterplane (m²).
pub const WATERPLANE: f64 = 1.700_50;
/// The centre of flotation: metres toward the bow.
pub const FLOTATION: f64 = -0.047_88;
/// The second moment of the waterplane about the transverse axis through
/// the centre of flotation (m⁴).
pub const WATERPLANE_MOMENT: f64 = 6.253_16;
/// The centroid of the surface of the hull mesh: metres toward the bow and
/// metres up. No mass distribution of a shell is published. The 14 kg of
/// the boat are here as a skin of one thickness: the riggers, the seat and
/// the stretcher are not apart.
pub const HULL_CENTRE: [f64; 2] = [-0.025_57, -0.020_95];
/// The square of the radius of gyration of that surface about the
/// transverse axis through the centre of flotation (m²).
pub const HULL_GYRATION: f64 = 3.918_6;
/// The sum of `(π / 2) · b²` over the length of the waterline, with the
/// half-beam `b` (m³): the added mass of the heave for each kg/m³ of water.
pub const HEAVE_ADDED: f64 = 0.160_81;
/// The second moment of that sum about the transverse axis through the
/// centre of flotation (m⁵): the added moment of inertia of the pitch.
pub const PITCH_ADDED: f64 = 0.489_63;

/// The mass of the boat without the sculls (kg): the minimum of World
/// Rowing ([`super::surge::BOAT_MASS`]).
const HULL_MASS: f64 = 14.0;
/// The mass of the two sculls (kg, [`super::surge::BOAT_MASS`]). Their
/// weight is on the pins.
const SCULLS_MASS: f64 = 2.8;
/// The damping of the heave and of the pitch, as a part of the critical
/// damping. No value is published for a rowing shell: 1 is the smallest
/// damping with which the hull does not ring after a load.
const DAMPING: f64 = 1.0;

const HEAVE_STIFFNESS: f64 = WATER * GRAVITY * WATERPLANE;
const PITCH_STIFFNESS: f64 = WATER * GRAVITY * WATERPLANE_MOMENT;

/// The position of the hull on the water.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HullFloat {
    /// The height of the origin of the shell above its level float (m).
    pub heave: f64,
    /// The pitch about the transverse axis through the origin (rad),
    /// positive with the bow up.
    pub pitch: f64,
}

/// The loads on the hull at one moment: forces up (N) and moments about
/// the centre of flotation (N·m, positive with the bow up).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Loads {
    /// The weights and the buoyancy of the level float: the force.
    weight_force: f64,
    /// The moment of the weights and of the buoyancy of the level float.
    weight: f64,
    /// The inertial force of the vertical movement of the rower.
    inertial_force: f64,
    /// The moment of the inertial forces of the movement of the rower in
    /// the shell.
    inertial: f64,
    /// The moment of the blade force, of the drag and of the inertial force
    /// of the system, for a mean speed of 1 m/s. It goes with the square of
    /// the speed.
    blade: f64,
    /// The square of the distance of the rower from the centre of flotation
    /// (m²).
    rower_arm: f64,
}

/// The mean of `x^a · (1 − x)^b` over the drive ([`BLADE_FORCE`]), with
/// Simpson's rule on 2,000 steps.
fn pulse_mean() -> f64 {
    static MEAN: OnceLock<f64> = OnceLock::new();
    *MEAN.get_or_init(|| {
        const STEPS: usize = 2000;
        let at = |i: usize| pulse_at(BLADE_FORCE, 1.0, i as f64 / STEPS as f64);
        let sum: f64 = (1..STEPS)
            .map(|i| at(i) * if i % 2 == 1 { 4.0 } else { 2.0 })
            .sum();
        (at(0) + sum) / (3.0 * STEPS as f64)
    })
}

/// Returns the loads at the part `cycle` of a stroke with the drive part
/// `share`, for the speed of the phase `turn` (cycles/s).
fn loads(cycle: f64, share: f64, turn: f64) -> Loads {
    let [[bow, _, bow_bend], [up, _, up_bend]] = rower_centre_motion(cycle, share);
    let (along, rise) = (bow_bend * turn * turn, up_bend * turn * turn);

    let boat = HULL_MASS + SCULLS_MASS;
    let mass = ATHLETE_MASS + boat;
    // Toward the bow from the centre of flotation. The stern is at +z.
    let from_flotation = |toward_bow: f64| toward_bow - FLOTATION;
    let rower_at = from_flotation(bow);
    let weights = ATHLETE_MASS * rower_at
        + HULL_MASS * from_flotation(HULL_CENTRE[0])
        + SCULLS_MASS * from_flotation(-OARLOCK.z);
    let heights = ATHLETE_MASS * up + HULL_MASS * HULL_CENTRE[1] + SCULLS_MASS * OARLOCK.y;
    let boat_height = (HULL_MASS * HULL_CENTRE[1] + SCULLS_MASS * OARLOCK.y) / boat;

    // The blade force of the periodic stroke at 1 m/s: its mean is the
    // drag.
    let cycle = if cycle.is_finite() {
        cycle.rem_euclid(1.0)
    } else {
        0.0
    };
    let blade = ROWING_DRAG * pulse_at(BLADE_FORCE, share, cycle) / (share * pulse_mean());

    let buoyancy = WATER * GRAVITY * DISPLACED;
    Loads {
        weight_force: buoyancy - mass * GRAVITY,
        weight: buoyancy * from_flotation(BUOYANCY[0]) - GRAVITY * weights,
        inertial_force: -ATHLETE_MASS * rise,
        inertial: ATHLETE_MASS * boat / mass * along * (up - boat_height)
            - ATHLETE_MASS * rise * rower_at,
        blade: (blade - ROWING_DRAG) / mass * heights
            + blade * DRIVE_BLADE_DEPTH
            + ROWING_DRAG * BUOYANCY[1],
        rower_arm: rower_at * rower_at,
    }
}

/// Returns the answer of a mass on a spring with a damper to the periodic
/// load `load` (one value for each of [`POINTS`] equal steps of a period of
/// `period` seconds), as a part of the load: the displacement is the answer
/// over the stiffness. `natural` is the natural frequency without the
/// damper (rad/s). With `lag`, the answer is less the load itself.
///
/// Each harmonic `ω` of the load has the answer `1 / (1 − r² + 2·ζ·r·i)`,
/// with `r = ω / natural`. The slope is for one cycle.
fn answer(load: &[f64], period: f64, natural: f64, damping: f64, lag: bool) -> Vec<CurvePoint> {
    let count = POINTS as f64;
    let half = POINTS / 2;
    // The harmonics: the cosine and the sine part of each.
    let harmonics: Vec<(f64, f64)> = (0..=half)
        .map(|n| {
            let (mut cosine, mut sine) = (0.0, 0.0);
            for (i, value) in load.iter().enumerate() {
                let angle = TAU * (n * i % POINTS) as f64 / count;
                cosine += value * angle.cos();
                sine += value * angle.sin();
            }
            let scale = if n == 0 || n == half { 1.0 } else { 2.0 } / count;
            (cosine * scale, sine * scale)
        })
        .collect();
    (0..=POINTS)
        .map(|i| {
            let mut point = CurvePoint {
                value: 0.0,
                slope: 0.0,
            };
            for (n, (cosine, sine)) in harmonics.iter().enumerate() {
                let r = TAU * n as f64 / period / natural;
                // 1 / (1 − r² + 2ζr·i) = (re − im·i).
                let (real, imaginary) = (1.0 - r * r, 2.0 * damping * r);
                let size = real * real + imaginary * imaginary;
                let (re, im) = (real / size - if lag { 1.0 } else { 0.0 }, imaginary / size);
                // (cosine − sine·i) · e^{i·angle} · (re − im·i), real part.
                let (a, b) = (cosine * re - sine * im, sine * re + cosine * im);
                let angle = TAU * (n * i % POINTS) as f64 / count;
                point.value += a * angle.cos() + b * angle.sin();
                if n < half {
                    point.slope += TAU * n as f64 * (b * angle.cos() - a * angle.sin());
                }
            }
            point
        })
        .collect()
}

/// The answers of the hull in the periodic stroke at one stroke rate, at
/// [`POINTS`] + 1 points of a cycle.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    /// The drive part of the stroke.
    share: f64,
    /// The heave from the vertical movement of the rower (m).
    heave: Vec<CurvePoint>,
    /// The pitch from the weights, less the equilibrium of each moment
    /// (rad).
    lag: Vec<CurvePoint>,
    /// The pitch from the movement of the rower in the shell (rad).
    inertial: Vec<CurvePoint>,
    /// The pitch from the blade force and the drag at 1 m/s (rad).
    blade: Vec<CurvePoint>,
}

/// The natural frequencies of the heave and of the pitch without the
/// damper (rad/s), with the rower at `rower_arm` (m²) from the centre of
/// flotation.
fn natural(rower_arm: f64) -> (f64, f64) {
    let mass = ATHLETE_MASS + HULL_MASS + SCULLS_MASS;
    let sculls_arm = (-OARLOCK.z - FLOTATION) * (-OARLOCK.z - FLOTATION);
    let inertia = HULL_MASS * HULL_GYRATION
        + ATHLETE_MASS * rower_arm
        + SCULLS_MASS * sculls_arm
        + WATER * PITCH_ADDED;
    (
        (HEAVE_STIFFNESS / (mass + WATER * HEAVE_ADDED)).sqrt(),
        (PITCH_STIFFNESS / inertia).sqrt(),
    )
}

impl Row {
    fn new(rate: f64, damping: f64) -> Self {
        let share = drive_fraction(Sport::Rower, rate);
        let period = 60.0 / rate;
        let all: Vec<Loads> = (0..POINTS)
            .map(|i| loads(i as f64 / POINTS as f64, share, 1.0 / period))
            .collect();
        let of = |f: fn(&Loads) -> f64| all.iter().map(f).collect::<Vec<f64>>();
        let (heave, pitch) =
            natural(of(|loads| loads.rower_arm).iter().sum::<f64>() / POINTS as f64);
        let over = |curve: Vec<CurvePoint>, stiffness: f64| {
            curve
                .into_iter()
                .map(|point| CurvePoint {
                    value: point.value / stiffness,
                    slope: point.slope / stiffness,
                })
                .collect()
        };
        let moment = |f: fn(&Loads) -> f64, lag: bool| {
            over(answer(&of(f), period, pitch, damping, lag), PITCH_STIFFNESS)
        };
        Row {
            share,
            heave: over(
                answer(
                    &of(|loads| loads.inertial_force),
                    period,
                    heave,
                    damping,
                    false,
                ),
                HEAVE_STIFFNESS,
            ),
            lag: moment(|loads| loads.weight, true),
            inertial: moment(|loads| loads.inertial, false),
            blade: moment(|loads| loads.blade, false),
        }
    }

    /// Returns the heave and the pitch at the part `progress` of the drive
    /// or of the recovery, without the equilibrium of the weights: the
    /// parts of the heave and of the pitch that go with the square of the
    /// stroke rate, the lag and the pitch for a speed of 1 m/s.
    fn at(&self, drive: bool, progress: f64) -> [f64; 4] {
        let cycle = if drive {
            progress * self.share
        } else {
            self.share + progress * (1.0 - self.share)
        };
        let place = cycle.clamp(0.0, 1.0) * POINTS as f64;
        let point = (place.floor() as usize).min(POINTS - 1);
        let u = place - point as f64;
        [&self.heave, &self.inertial, &self.lag, &self.blade]
            .map(|curve| hermite(&curve[point], &curve[point + 1], u).value)
    }
}

/// The rows for the stroke rates of [`table_rate`].
fn table() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..RATES)
            .map(|row| Row::new(table_rate(row), DAMPING))
            .collect()
    })
}

/// Returns the float of the hull at the part `cycle` of a stroke with the
/// drive part `share`, for the speed of the phase `turn` (cycles/s) and the
/// mean speed of the boat `speed` (m/s).
///
/// At rest it is the equilibrium of the weights. Below the lowest stroke
/// rate of the table, the loads of the movement of the rower go with the
/// square of the rate and the lag with the rate.
#[must_use]
pub fn hull_float(cycle: f64, share: f64, turn: f64, speed: f64) -> HullFloat {
    let finite = |value: f64| if value.is_finite() { value } else { 0.0 };
    let (turn, speed) = (finite(turn).abs(), finite(speed));
    let cycle = if cycle.is_finite() {
        cycle.rem_euclid(1.0)
    } else {
        0.0
    };
    let share = share.clamp(1.0e-6, 1.0 - 1.0e-6);
    let weights = loads(cycle, share, 0.0);
    let (drive, progress) = if cycle < share {
        (true, cycle / share)
    } else {
        (false, (cycle - share) / (1.0 - share))
    };
    let rate = 60.0 * turn;
    let slow = (rate / table_rate(0)).min(1.0);
    let (row, weight, _) = cell((rate - table_rate(0)) / 4.0, RATES);
    let rows = table();
    let (low, high) = (
        rows[row].at(drive, progress),
        rows[row + 1].at(drive, progress),
    );
    let [heave, inertial, lag, blade] =
        std::array::from_fn(|at| low[at] + weight * (high[at] - low[at]));
    let pitch = weights.weight / PITCH_STIFFNESS
        + slow * lag
        + slow * slow * inertial
        + speed * speed * blade;
    let at_flotation = weights.weight_force / HEAVE_STIFFNESS + slow * slow * heave;
    HullFloat {
        // The origin is `−FLOTATION` toward the bow from the centre of
        // flotation.
        heave: at_flotation - pitch * FLOTATION,
        pitch,
    }
}

/// Returns the float of the hull for the motion graph of the rower and the
/// mean speed of the boat `speed` (m/s).
#[must_use]
pub fn rower_hull_float(graph: &RowerMotionGraph, speed: f64) -> HullFloat {
    let timing = &graph.timing;
    hull_float(
        timing.cycle,
        timing.drive_fraction,
        timing.phase_velocity / TAU,
        speed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(values: impl Iterator<Item = f64>) -> (f64, f64) {
        values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
            (low.min(v), high.max(v))
        })
    }

    /// The float through one stroke at `rate` (spm) and `speed` (m/s), at
    /// 2,000 points.
    fn stroke(rate: f64, speed: f64) -> Vec<HullFloat> {
        let share = drive_fraction(Sport::Rower, rate);
        (0..2000)
            .map(|i| hull_float(f64::from(i) / 2000.0, share, rate / 60.0, speed))
            .collect()
    }

    /// A constant load has the answer 1. A load `cos(3 · 2π · c)` has the
    /// answer of the mass on the spring: the size `1 / √((1 − r²)² +
    /// (2·ζ·r)²)` and the delay `atan2(2·ζ·r, 1 − r²)`.
    #[test]
    fn the_answer_is_that_of_a_mass_on_a_spring_with_a_damper() {
        let (period, natural, damping) = (2.0, 9.0, 0.6);
        let at = |i: usize| TAU * 3.0 * i as f64 / POINTS as f64;
        let load: Vec<f64> = (0..POINTS).map(|i| 0.4 + at(i).cos()).collect();
        let r = TAU * 3.0 / period / natural;
        let size = 1.0 / ((1.0 - r * r).powi(2) + (2.0 * damping * r).powi(2)).sqrt();
        let delay = (2.0 * damping * r).atan2(1.0 - r * r);
        let answer = answer(&load, period, natural, damping, false);
        let less = super::answer(&load, period, natural, damping, true);
        for (i, point) in answer.iter().enumerate() {
            let value = 0.4 + size * (at(i) - delay).cos();
            let slope = -size * TAU * 3.0 * (at(i) - delay).sin();
            assert!((point.value - value).abs() < 1e-12, "{i}: {point:?}");
            assert!((point.slope - slope).abs() < 1e-10, "{i}: {point:?}");
            let lag = point.value - load[i % POINTS];
            assert!((less[i].value - lag).abs() < 1e-12, "{i}");
        }
    }

    /// Without the water that moves with the hull, the heave has 2.0 Hz.
    /// With it, the heave has 1.26 Hz and the pitch 1.68 Hz. The stroke
    /// rates are 0.27 to 1 Hz.
    #[test]
    fn the_natural_frequencies_are_above_the_stroke_rates() {
        let mass = ATHLETE_MASS + HULL_MASS + SCULLS_MASS;
        let dry = (HEAVE_STIFFNESS / mass).sqrt() / TAU;
        let (heave, pitch) = natural(0.06);
        let (heave, pitch) = (heave / TAU, pitch / TAU);
        println!("heave {dry:.2} Hz without the water, {heave:.2} Hz; pitch {pitch:.2} Hz");
        assert!((dry - 2.00).abs() < 0.01);
        assert!((heave - 1.26).abs() < 0.01);
        assert!((pitch - 1.68).abs() < 0.01);
    }

    /// At rest the hull is at the equilibrium of the weights: the trim is
    /// 0.07° with the bow down in the mean of a stroke, and the hull is
    /// 1.8 mm below the level float of the mesh, which has no sculls.
    #[test]
    fn the_hull_at_rest_is_at_the_equilibrium_of_the_weights() {
        let share = drive_fraction(Sport::Rower, 30.0);
        let at_rest: Vec<HullFloat> = (0..2000)
            .map(|i| hull_float(f64::from(i) / 2000.0, share, 0.0, 0.0))
            .collect();
        for (i, float) in at_rest.iter().enumerate() {
            let weights = loads(i as f64 / 2000.0, share, 0.0);
            let pitch = weights.weight / PITCH_STIFFNESS;
            assert!((float.pitch - pitch).abs() < 1e-15);
            let heave = weights.weight_force / HEAVE_STIFFNESS - pitch * FLOTATION;
            assert!((float.heave - heave).abs() < 1e-15);
        }
        let mean = |f: fn(&HullFloat) -> f64| at_rest.iter().map(f).sum::<f64>() / 2000.0;
        let (trim, float) = (mean(|f| f.pitch).to_degrees(), mean(|f| f.heave));
        println!("trim {trim:.3}°, float {:.2} mm", float * 1000.0);
        assert!((trim + 0.067).abs() < 0.005, "{trim}");
        assert!((float + 0.0019).abs() < 0.0002, "{float}");
        // The moving stroke has the same means.
        let moving = stroke(30.0, 4.3);
        let moving_trim = moving.iter().map(|f| f.pitch).sum::<f64>() / 2000.0;
        assert!((moving_trim.to_degrees() - trim).abs() < 0.005);
    }

    /// The pitch range in a stroke is 0.51° to 0.55°, and the bow is lowest
    /// after the finish.
    ///
    /// The published range is 0.3° to 0.5° for 13 scullers (Loschner, Smith
    /// and Galloway, ISBS, "Intra-stroke boat orientation during single
    /// sculling"): the model is above it by 0.05° at most. The
    /// equilibrium of the weights alone has 0.546°: 88.8 kg, a centre of
    /// mass that goes 0.671 m along the hull, and the waterplane of the
    /// 7.8 m hull. The paper has the masses of its scullers and this
    /// project has not read them.
    ///
    /// At 32 spm the bow goes up and down by 3.6 cm. Sinclair, Greene and
    /// Smith (ISBS, "The effects of horizontal and vertical forces on single
    /// scull boat orientation while rowing") measured up to 3.5 cm
    /// at the bow for eleven men at 32 spm.
    ///
    /// The speeds are typical of the rates. The speed changes the range by
    /// less than 0.01°.
    #[test]
    fn the_pitch_range_is_at_the_top_of_the_published_range() {
        for (rate, speed) in [
            (20.0, 3.6),
            (24.0, 3.9),
            (30.0, 4.3),
            (34.7, 4.7),
            (40.0, 5.0),
        ] {
            let pitch: Vec<f64> = stroke(rate, speed)
                .iter()
                .map(|float| float.pitch.to_degrees())
                .collect();
            let (low, high) = range(pitch.iter().copied());
            let lowest = pitch.iter().position(|v| *v == low).expect("a minimum") as f64 / 2000.0;
            let share = drive_fraction(Sport::Rower, rate);
            let (still_low, still_high) =
                range(stroke(rate, 0.0).iter().map(|f| f.pitch.to_degrees()));
            println!(
                "{rate} spm: {low:.3}° to {high:.3}°, range {:.3}°, lowest at {lowest:.3} \
                 (finish {share:.3}); range without the blade force {:.3}°",
                high - low,
                still_high - still_low
            );
            assert!(
                (0.505..0.56).contains(&(high - low)),
                "{rate}: {}",
                high - low
            );
            assert!((share..share + 0.15).contains(&lowest), "{rate}: {lowest}");
            assert!(((high - low) - (still_high - still_low)).abs() < 0.01);
        }
        let (low, high) = range(stroke(32.0, 4.5).iter().map(|float| float.pitch));
        // The bow is 3.9 m from the origin of the 7.8 m hull.
        let bow = (high - low) * (3.9 + FLOTATION);
        println!("32 spm: the bow moves {:.1} cm", bow * 100.0);
        assert!((bow - 0.036).abs() < 0.001, "{bow}");
        // The equilibrium of the weights alone.
        let share = drive_fraction(Sport::Rower, 30.0);
        let (still_low, still_high) =
            range((0..2000).map(|i| hull_float(f64::from(i) / 2000.0, share, 0.0, 0.0).pitch));
        assert!(((still_high - still_low).to_degrees() - 0.546).abs() < 0.002);
    }

    /// The heave in a stroke is 2 to 3 mm.
    #[test]
    fn the_heave_is_a_few_millimetres() {
        for (rate, speed) in [(20.0, 3.6), (30.0, 4.3), (40.0, 5.0)] {
            let (low, high) = range(stroke(rate, speed).iter().map(|float| float.heave));
            println!(
                "{rate} spm: {:.1} mm to {:.1} mm",
                low * 1000.0,
                high * 1000.0
            );
            assert!(
                (0.0015..0.0035).contains(&(high - low)),
                "{rate}: {}",
                high - low
            );
        }
    }

    /// No source gives the damping. At 30 spm the pitch range is 0.67° with
    /// 0.3 of the critical damping, 0.53° with the critical damping and
    /// 0.44° with 1.5 times that.
    #[test]
    fn the_damping_moves_the_pitch_range() {
        let pitch_range = |damping: f64| {
            let row = Row::new(30.0, damping);
            let (low, high) = range((0..2000).map(|i| {
                let cycle = f64::from(i) / 2000.0;
                let (drive, progress) = if cycle < row.share {
                    (true, cycle / row.share)
                } else {
                    (false, (cycle - row.share) / (1.0 - row.share))
                };
                let [_, inertial, lag, blade] = row.at(drive, progress);
                loads(cycle, row.share, 0.0).weight / PITCH_STIFFNESS
                    + lag
                    + inertial
                    + 4.3 * 4.3 * blade
            }));
            (high - low).to_degrees()
        };
        for (damping, recorded) in [(0.3, 0.674), (1.0, 0.533), (1.5, 0.443)] {
            let here = pitch_range(damping);
            println!("damping {damping}: {here:.3}°");
            assert!((here - recorded).abs() < 0.003, "{damping}: {here}");
        }
    }

    /// The float has no jump: at the catch, at the finish, and where the
    /// stroke rate goes below the table.
    #[test]
    fn the_float_has_no_jump() {
        for rate in [0.0_f64, 8.0, 15.999, 16.001, 22.0, 30.0, 47.0, 70.0] {
            let share = drive_fraction(Sport::Rower, rate.max(16.0));
            let at = |cycle: f64| hull_float(cycle, share, rate / 60.0, 4.0);
            for seam in [0.0, share] {
                let (before, after) = (at(seam - 1e-9), at(seam + 1e-9));
                assert!((before.pitch - after.pitch).abs() < 1e-9, "{rate} {seam}");
                assert!((before.heave - after.heave).abs() < 1e-9, "{rate} {seam}");
            }
            let all: Vec<HullFloat> = (0..=4000).map(|i| at(f64::from(i) / 4000.0)).collect();
            for pair in all.windows(2) {
                assert!((pair[1].pitch - pair[0].pitch).to_degrees().abs() < 0.002);
                assert!((pair[1].heave - pair[0].heave).abs() < 5e-5);
            }
        }
        let share = drive_fraction(Sport::Rower, 16.0);
        for cycle in [0.1, 0.4, 0.8] {
            let (below, above) = (
                hull_float(cycle, share, 15.9999 / 60.0, 4.0),
                hull_float(cycle, share, 16.0001 / 60.0, 4.0),
            );
            assert!((below.pitch - above.pitch).abs() < 1e-7);
            assert!((below.heave - above.heave).abs() < 1e-7);
        }
        assert_eq!(
            hull_float(f64::NAN, 0.4, f64::NAN, f64::NAN),
            hull_float(0.0, 0.4, 0.0, 0.0)
        );
    }
    /// After the finish the cycle slows to a stop with the glide
    /// (`Travel::pose`): the float has the speed of that cycle, not the
    /// rate of the last stroke. A rower at rest has the float of the
    /// weights only.
    #[test]
    fn the_float_of_a_rower_at_rest_after_the_finish_is_that_of_the_weights() {
        use crate::models::{Sport, Stroke};
        use crate::replay::engine::logged_line;
        use crate::replay::motion_graph::sample_rower_motion_graph;
        use crate::replay::stroke_model::build_stroke_timeline;
        use crate::replay::travel::Travel;

        let rows: Vec<Stroke> = (1..=40)
            .map(|i| Stroke::new(2.0 * f64::from(i), 9.4 * f64::from(i), 106.4, 30.0, 200.0))
            .collect();
        let line = logged_line(&rows);
        let timeline = build_stroke_timeline(&line, Sport::Rower, true);
        let travel = Travel::new(&timeline, &line);
        let finish = 80.0;
        // In the glide the cycle has the speed of the glide.
        let mut stopped = None;
        for step in 1..=600 {
            let t = finish + 0.05 * f64::from(step);
            let turn = travel.cycle(&timeline, t).slope;
            let graph = sample_rower_motion_graph(&travel.pose(&timeline, t));
            assert!(
                (graph.timing.phase_velocity / TAU - turn).abs() < 1e-9,
                "{t}"
            );
            if turn == 0.0 && stopped.is_none() {
                stopped = Some(t);
            }
        }
        let t = stopped.expect("the cycle stops in the glide");
        let graph = sample_rower_motion_graph(&travel.pose(&timeline, t));
        let speed = travel.at(t).slope;
        let (float, still) = (
            rower_hull_float(&graph, speed),
            hull_float(graph.timing.cycle, graph.timing.drive_fraction, 0.0, speed),
        );
        assert_eq!(float, still);
        // The rate of the last stroke gives another float there.
        let rowing = hull_float(graph.timing.cycle, graph.timing.drive_fraction, 0.5, speed);
        assert!(
            (rowing.pitch - still.pitch).abs() > 1e-5,
            "{rowing:?} {still:?}"
        );
    }
}
