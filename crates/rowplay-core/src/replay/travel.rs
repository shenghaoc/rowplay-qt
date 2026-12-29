// SPDX-License-Identifier: GPL-3.0-or-later
//! The distance of an athlete in the scene over the workout clock: a
//! standing start, the strokes and the finish glide.
//!
//! The figures of the HUD stay on the logged line
//! ([`super::engine::sample_at`]). The scene has three parts:
//!
//! 1. **The standing start**, from 0 s to the end of the first stroke. At 0 s
//!    the athlete is on the start line, at rest, at the catch. The equation
//!    of motion of [`rowplay_geometry::surge`] is solved from rest. The size of the force
//!    is the one that puts the athlete at the logged distance of the first
//!    row at its end. Where the first row is more than one stroke (a split),
//!    the force is the one of a steady stroke at the speed of the row.
//! 2. **The strokes**: the mean distance curve through the end of the start
//!    and each later logged sample, and the surge about it
//!    ([`rowplay_geometry::surge::Surge`]). At the end of the start the slope of the
//!    curve makes the speed continuous: it is the speed of the start less
//!    the speed of the surge there.
//! 3. **The finish glide**, after the last row. No force acts. The distance
//!    has a closed form ([`Resistance::glide`]) from the speed at the last
//!    row. The athlete goes to the rest pose with the existing channels.
//!    On the RowErg the closed form is that of a still body: the movement
//!    of the body to the rest pose does not move the hull. At the end of a
//!    row the body has no speed in the boat (it turns at the catch and at
//!    the finish), thus the speed has no jump. With the coupling of the
//!    surge, a slow last row (a part of a stroke to the target distance)
//!    would move the hull back by up to 0.5 m while the blades are still
//!    in the water.
//!
//! Each value is a pure function of the time: a seek and playback give the
//! same scene.
//!
//! The mean distance ([`Travel::mean`]) is for the course, the camera and
//! the wake, and for reduced motion. The accent ([`Travel::accent`]) is the
//! part that moves in a stroke. Their sum is the position of the athlete
//! ([`Travel::at`]).

use crate::models::{Sport, Stroke};
use rowplay_geometry::monotone_curve::{CurvePoint, MonotoneCurve};
use rowplay_geometry::stroke_model::{
    CycleSpeed, SKIERG_POLING_SHARE, StrokePose, StrokeTimeline, drive_fraction, pose_after_finish,
    stroke_moment, stroke_pose_at,
};
use rowplay_geometry::surge::{
    ATHLETE_MASS, BLADE_FORCE, BOAT_MASS, COLD_AIR, GLIDE_FRICTION, GRAVITY, POLE_FORCE,
    ROWING_DRAG, SKIER_DRAG_AREA, SKIER_MASS, Surge, pulse_at, rower_centre_at,
};

/// The mass of a track bike (kg): the UCI minimum (UCI Regulations, Part 1,
/// Art. 1.3.019). No measured mass of a track bike was found.
const TRACK_BIKE_MASS: f64 = 6.8;
/// The mass equivalent of the turning wheels (kg): `m_w` for two spoked
/// wheels of 0.8 kg each as thin hoops (Danek, Slawinski and Stanoev 2021,
/// arXiv:2103.09806, §5.6).
const WHEEL_INERTIA_MASS: f64 = 1.6;
/// The rolling friction on a velodrome, the bearings included: 0.0025
/// (Martin, Gardner, Barras and Martin 2006, *Med Sci Sports Exerc*
/// 38(3):592–597, as Underwood 2012 reports it).
const ROLLING_FRICTION: f64 = 0.0025;
/// The drag area of a rider in the drops (m²): 0.258 ± 0.006 measured on the
/// track (Martin et al. 2006, the same paper). No measure of an endurance
/// rider on a track bike in the drops was found.
const RIDER_DRAG_AREA: f64 = 0.258;
/// The air of an indoor velodrome (kg/m³): 1.179 at 26.3 °C (Kordi et al.
/// 2024, *Eur J Sport Sci* 24(12):1779–1787).
const VELODROME_AIR: f64 = 1.179;

/// The part of a SkiErg cycle at which the athlete stands upright after the
/// pole-off: the recovery key of the hip at 170° (0.626 of the recovery),
/// from Stöggl and Holmberg 2016 (`tools/blender/skierg_stroke.py`, `HIP`).
const SKIERG_UPRIGHT: f64 = SKIERG_POLING_SHARE + (1.0 - SKIERG_POLING_SHARE) * 0.626;

/// The steps of the solution of the standing start.
const START_STEPS: usize = 1024;

/// The forces that slow an athlete: a constant friction while it moves and
/// a quadratic drag.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Resistance {
    /// The mass that the forces move (kg).
    mass: f64,
    /// The friction while the athlete moves (N).
    friction: f64,
    /// `F = quadratic · v²` (N·s²/m²).
    quadratic: f64,
}

impl Resistance {
    fn of(sport: Sport) -> Self {
        match sport {
            // Kleshnev's drag factor holds the air as well.
            Sport::Rower => Resistance {
                mass: ATHLETE_MASS + BOAT_MASS,
                friction: 0.0,
                quadratic: ROWING_DRAG,
            },
            Sport::Skierg => Resistance {
                mass: SKIER_MASS,
                friction: GLIDE_FRICTION * SKIER_MASS * GRAVITY,
                quadratic: 0.5 * COLD_AIR * SKIER_DRAG_AREA,
            },
            // The wheels add to the mass that turns, not to the weight.
            Sport::Bike => Resistance {
                mass: ATHLETE_MASS + TRACK_BIKE_MASS + WHEEL_INERTIA_MASS,
                friction: ROLLING_FRICTION * (ATHLETE_MASS + TRACK_BIKE_MASS) * GRAVITY,
                quadratic: 0.5 * VELODROME_AIR * RIDER_DRAG_AREA,
            },
        }
    }

    /// The resistance (N) at the speed `v` (m/s). At rest, the friction holds
    /// a push (N) up to its size.
    fn force(&self, v: f64, push: f64) -> f64 {
        let air = self.quadratic * v * v.abs();
        if v > 1e-9 {
            self.friction + air
        } else {
            self.friction.min(push.max(0.0)) + air
        }
    }

    /// The distance (m) and the speed (m/s) `tau` seconds after a glide
    /// starts at `v0` with no push. With `a` the friction and `b` the drag
    /// for each kilogram:
    ///
    /// - `a = 0`: `x = ln(1 + b·v0·τ) / b`, `v = v0 / (1 + b·v0·τ)`.
    /// - `a > 0`: with `V = √(a/b)`, `ω = √(ab)` and `θ0 = atan(v0/V)`,
    ///   `v = V · tan(θ0 − ωτ)` and `x = ln(cos(θ0 − ωτ) / cos θ0) / b`. The
    ///   athlete stops at `τ = θ0/ω`.
    fn glide(&self, v0: f64, tau: f64) -> CurvePoint {
        if v0.is_nan() || tau.is_nan() || v0 <= 0.0 || tau <= 0.0 {
            return CurvePoint {
                value: 0.0,
                slope: v0.max(0.0),
            };
        }
        let (a, b) = (self.friction / self.mass, self.quadratic / self.mass);
        if a <= 0.0 {
            let grow = 1.0 + b * v0 * tau;
            return CurvePoint {
                value: grow.ln() / b,
                slope: v0 / grow,
            };
        }
        let (limit, rate) = ((a / b).sqrt(), (a * b).sqrt());
        let start = (v0 / limit).atan();
        let angle = (start - rate * tau).max(0.0);
        CurvePoint {
            value: (angle.cos() / start.cos()).ln() / b,
            slope: limit * angle.tan(),
        }
    }
}

impl Resistance {
    /// The time (s) and the distance (m) to a stop from `v0` with the friction
    /// `a` for each kilogram ([`Self::glide`]): infinite with no friction.
    fn stop(&self, a: f64, v0: f64) -> (f64, f64) {
        let b = self.quadratic / self.mass;
        if a <= 0.0 {
            return (f64::INFINITY, f64::INFINITY);
        }
        let start = (v0 / (a / b).sqrt()).atan();
        (
            start / (a * b).sqrt(),
            (1.0 + b * v0 * v0 / a).ln() / (2.0 * b),
        )
    }

    /// The resistance with the friction that stops the athlete from `v0`
    /// within `seconds` and `distance`, and that keeps the glide within
    /// each of `limits` (the times of a rest in the glide (s) and the most
    /// distance in it (m)): the friction of the sport, or more. A larger
    /// friction gives a lower speed at each time, thus less distance in
    /// each rest.
    ///
    /// The more is the hold of the athlete: the RowErg blades squared in the
    /// water ("holding water"), the edges of the skis, the legs against the
    /// fixed gear of the BikeErg. It is a constant force; no source gives
    /// its size, thus it is the least that stops the athlete in the time and
    /// the distance.
    fn held(&self, v0: f64, seconds: f64, distance: f64, limits: &[(f64, f64, f64)]) -> Self {
        let base = self.friction / self.mass;
        let fits = |a: f64| {
            let (time, length) = self.stop(a, v0);
            let held = Resistance {
                friction: a * self.mass,
                ..*self
            };
            time <= seconds
                && length <= distance
                && limits.iter().all(|(from, to, most)| {
                    held.glide(v0, *to).value - held.glide(v0, *from).value <= *most
                })
        };
        if v0 <= 0.0 || fits(base) {
            return *self;
        }
        let (mut low, mut high) = (base, base.max(1.0));
        while !fits(high) && high < 1e9 {
            high *= 2.0;
        }
        for _ in 0..100 {
            let middle = f64::midpoint(low, high);
            if fits(middle) {
                high = middle;
            } else {
                low = middle;
            }
        }
        Resistance {
            friction: high * self.mass,
            ..*self
        }
    }

    /// The resistance with the friction that stops the athlete from `v0` at
    /// `distance` (m), if that is no farther than its own stop.
    fn stopping_at(&self, v0: f64, distance: f64) -> Self {
        let b = self.quadratic / self.mass;
        let a = b * v0 * v0 / ((2.0 * b * distance).exp() - 1.0);
        if a.is_finite() && a * self.mass >= self.friction {
            Resistance {
                friction: a * self.mass,
                ..*self
            }
        } else {
            *self
        }
    }
}

/// The end of a part of the scene before a rest or a pause
/// ([`super::scene`]): the glide lasts `seconds`, the athlete stops within
/// it, no farther than `cap` (m), and comes forward to the catch at its end.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gap {
    /// The time to the next part (s).
    pub seconds: f64,
    /// The most distance of the glide (m).
    pub cap: f64,
    /// The times of a rest in the glide (s) and the most distance in it
    /// (m): the rest distance of each rest, where the glide is that of
    /// more than one rest.
    pub limits: Vec<(f64, f64, f64)>,
}

/// The cubic Hermite curve from `(0, from)` to `(span, to)` at `at`.
fn hermite(from: CurvePoint, to: CurvePoint, span: f64, at: f64) -> CurvePoint {
    let u = (at / span).clamp(0.0, 1.0);
    let (u2, u3) = (u * u, u * u * u);
    let value = (2.0 * u3 - 3.0 * u2 + 1.0) * from.value
        + (u3 - 2.0 * u2 + u) * span * from.slope
        + (3.0 * u2 - 2.0 * u3) * to.value
        + (u3 - u2) * span * to.slope;
    let slope = (6.0 * u2 - 6.0 * u) / span * from.value
        + (3.0 * u2 - 4.0 * u + 1.0) * from.slope
        + (6.0 * u - 6.0 * u2) / span * to.value
        + (3.0 * u2 - 2.0 * u) * to.slope;
    CurvePoint { value, slope }
}

fn add(a: CurvePoint, b: CurvePoint) -> CurvePoint {
    CurvePoint {
        value: a.value + b.value,
        slope: a.slope + b.slope,
    }
}

fn subtract(a: CurvePoint, b: CurvePoint) -> CurvePoint {
    CurvePoint {
        value: a.value - b.value,
        slope: a.slope - b.slope,
    }
}

/// The share of the mass of the system that moves with the rower.
fn rower_share() -> f64 {
    ATHLETE_MASS / (ATHLETE_MASS + BOAT_MASS)
}

/// The hull displacement from the movement of the body (m), and its speed
/// (m/s), at the part `cycle` of a stroke at `rate` (spm) that goes on at
/// `cycles` for each second. It is 0 at the catch.
fn rower_body(cycle: f64, rate: f64, cycles: f64) -> CurvePoint {
    const STEP: f64 = 1e-5;
    let at = cycle.rem_euclid(1.0);
    let centre = |c: f64| rower_centre_at(c.rem_euclid(1.0), rate);
    let share = rower_share();
    CurvePoint {
        value: -share * (centre(at) - centre(0.0)),
        slope: -share * (centre(at + STEP) - centre(at - STEP)) / (2.0 * STEP) * cycles,
    }
}

/// Returns the part of a cycle, 0 or less, at which the body of the rower
/// turns from the recovery to the drive: where its centre of mass is
/// nearest to the stern, in the last 0.1 of the cycle or at the catch.
fn rower_turn(rate: f64) -> f64 {
    let centre = |c: f64| rower_centre_at(c.rem_euclid(1.0), rate);
    let slope = |c: f64| (centre(c + 1e-6) - centre(c - 1e-6)) / 2e-6;
    // The centre moves to the stern in the recovery and to the bow in the
    // drive; the slope has a sign change at the turn.
    let (mut low, mut high) = (-0.1, 0.0);
    if slope(low).signum() == slope(high).signum() {
        return 0.0;
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if slope(middle).signum() == slope(low).signum() {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// The push of the stroke for each newton of its size, at the part `cycle`
/// of a stroke at `rate`.
fn push(sport: Sport, cycle: f64, rate: f64) -> f64 {
    match sport {
        Sport::Rower => pulse_at(BLADE_FORCE, drive_fraction(sport, rate), cycle),
        Sport::Skierg => pulse_at(POLE_FORCE, drive_fraction(sport, rate), cycle),
        // The two legs push in turn: the ripple of a crank turn is less than
        // 1 % of the speed ([`rowplay_geometry::surge`]).
        Sport::Bike => 1.0,
    }
}

/// The mean of [`push`] over a stroke.
fn mean_push(sport: Sport, rate: f64) -> f64 {
    const COUNT: usize = 4_096;
    (0..COUNT)
        .map(|i| push(sport, (i as f64 + 0.5) / COUNT as f64, rate))
        .sum::<f64>()
        / COUNT as f64
}

/// The samples of `line` after the start line. Of the rows at one time the
/// last one is the sample, as in the distance curve
/// ([`MonotoneCurve::new`]).
fn samples_of(line: &[Stroke]) -> impl Iterator<Item = &Stroke> {
    line.iter().enumerate().filter_map(|(row, sample)| {
        let last_at_its_time = line.get(row + 1).is_none_or(|next| next.t != sample.t);
        (sample.t > 0.0 && last_at_its_time).then_some(sample)
    })
}

/// The size of the force of the first stroke.
#[derive(Debug, Clone, Copy)]
enum Size {
    /// The size that puts the hull at `distance` (m) at `at` (s).
    Distance { at: f64, distance: f64 },
    /// The size of a steady stroke at this speed (m/s).
    Steady(f64),
}

/// Solves the equation of motion with the classical Runge–Kutta method:
/// `m·dv/dt = F − R(h) + H`, with `v` the speed of the centre of mass, `h =
/// v + body` the speed of the hull and `F = force · pushes`. `pushes` and
/// `bodies` (the hull displacement of the body and its speed) are at each
/// half step. `v0` is the speed of the centre of mass at 0.
///
/// `H ≥ 0` is the force of the water on the squared, buried blades of the
/// RowErg, a one-sided constraint: a blade in still water takes the force
/// that stops the pin going back. While the hull moves forward, `H = 0`.
/// When the hull is at rest, `H = m·(−body'' − a)`, with `a = (F − R)/m` at
/// rest, keeps it there as long as it is not negative: then `h = 0` and `v =
/// −body`. When it is negative, the hull moves off. On the SkiErg and the
/// BikeErg the body term is 0 and the static friction of `R` holds the
/// athlete at rest ([`Resistance::force`]): `H` is 0. A hull that comes to
/// rest in a step stops where its speed is 0, with the speed falling in a
/// straight line in the step, and it can move off again in the same step.
/// The water lets the blades go where `H` is 0 on the parabola through its
/// three values in the step ([`first_negative`]); the rest of the step is
/// one step of the method from there, with the push and the body on the
/// parabolas through their three values. Thus the distance at the end is a
/// continuous function of `force`. Returns the hull and `H` at each full
/// step.
fn motion(
    resistance: &Resistance,
    step: f64,
    pushes: &[f64],
    bodies: &[CurvePoint],
    force: f64,
    v0: f64,
) -> (Vec<CurvePoint>, Vec<f64>) {
    let last = bodies.len() - 1;
    // The acceleration of the hull from the body at each half step.
    let body_rate = |half: usize| {
        let (before, after) = (half.saturating_sub(1), (half + 1).min(last));
        (bodies[after].slope - bodies[before].slope) / ((after - before) as f64 * step / 2.0)
    };
    // The acceleration of the centre of mass at the speed `v`, with the push
    // and the speed of the body of one instant.
    let rate = |push: f64, body: f64, v: f64| {
        let push = force * push;
        (push - resistance.force(v + body, push)) / resistance.mass
    };
    let free = |half: usize, v: f64| rate(pushes[half], bodies[half].slope, v);
    // The force that holds a hull at rest at a half step. A negative force
    // is none: the hull moves off.
    let hold = |half: usize| resistance.mass * (-free(half, -bodies[half].slope) - body_rate(half));
    let steps = last / 2;
    // A hull that would go back at 0 is at rest there.
    let start = (v0 + bodies[0].slope).max(0.0);
    let mut held = start <= 0.0 && hold(0) >= 0.0;
    let mut hull: Vec<CurvePoint> = Vec::with_capacity(steps + 1);
    let mut holds = Vec::with_capacity(steps + 1);
    // The hull is on the start line at 0. The body is not at its catch
    // there (`rower_turn`), thus the table of the body does not start at 0:
    // only its differences move the hull.
    hull.push(CurvePoint {
        value: 0.0,
        slope: start,
    });
    holds.push(if held { hold(0).max(0.0) } else { 0.0 });
    for i in 0..steps {
        let next = 2 * i + 2;
        // The values of the tables at a part of the step, on the parabola
        // through its three points. At the parts 0, one half and 1 they are
        // the points.
        let table = |part: f64, of: &dyn Fn(usize) -> f64| {
            parabola([of(2 * i), of(2 * i + 1), of(next)], part)
        };
        let push = |part: f64| table(part, &|half| pushes[half]);
        let body = |part: f64| table(part, &|half| bodies[half].slope);
        let place = |part: f64| table(part, &|half| bodies[half].value);
        let holds_of_step = [hold(2 * i), hold(2 * i + 1), hold(next)];
        // The hull in the step: its place and its speed at `part`. The hull
        // can come to rest and move off again inside the step.
        let before = hull[i];
        let (mut part, mut at, mut speed) = (0.0_f64, before.value, before.slope);
        for _ in 0..EVENTS_IN_A_STEP {
            if held {
                // The hull stays where it is until the water lets the
                // blades go.
                speed = 0.0;
                match first_negative(holds_of_step, part) {
                    Some(release) => part = release,
                    None => break,
                }
            }
            // One step of the method from `part` to the end of the step. From
            // the part 0 this is the whole step on the points of the tables.
            let (middle, time) = (f64::midpoint(part, 1.0), (1.0 - part) * step);
            let from = speed - body(part);
            let k1 = rate(push(part), body(part), from);
            let k2 = rate(push(middle), body(middle), from + time / 2.0 * k1);
            let k3 = rate(push(middle), body(middle), from + time / 2.0 * k2);
            let k4 = free(next, from + time * k3);
            let centre = time / 6.0
                * (from
                    + 2.0 * (from + time / 2.0 * k1)
                    + 2.0 * (from + time / 2.0 * k2)
                    + from
                    + time * k3);
            let after = from + time / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4) + bodies[next].slope;
            held = after <= 0.0;
            if !held {
                at += centre + bodies[next].value - place(part);
                speed = after;
                break;
            }
            // The hull comes to rest before the end of the step: where its
            // speed is 0, with the speed falling in a straight line. A hull
            // already at rest stops where it is.
            let fall = speed - after;
            let stop = if fall > 0.0 { speed / fall } else { 0.0 };
            at += speed * stop * time / 2.0;
            part += stop * (1.0 - part);
        }
        if held {
            // The constraint is on the speed: the hull does not go back.
            speed = 0.0;
        }
        // At rest at the end of the step, the hull stays there while the
        // hold is not negative.
        held = held && hold(next) >= 0.0;
        // The speed of the hull is 0 or more over the step, thus the hull is
        // not behind its place before the step: without this, the error of
        // the method (some 10 nm in a step from rest) puts the hull behind.
        at = at.max(before.value);
        hull.push(CurvePoint {
            value: at,
            slope: speed,
        });
        holds.push(if held { hold(next).max(0.0) } else { 0.0 });
    }
    (hull, holds)
}

/// The most times that a hull moves off in one step of [`motion`]. After
/// that the hull stays at rest to the end of the step.
const EVENTS_IN_A_STEP: usize = 4;

/// The value at `part` (0 to 1) of the parabola through three values at 0,
/// one half and 1.
fn parabola([from, middle, to]: [f64; 3], part: f64) -> f64 {
    from * 2.0 * (part - 0.5) * (part - 1.0) - middle * 4.0 * part * (part - 1.0)
        + to * 2.0 * part * (part - 0.5)
}

/// The first part from `start` to 1 at which the parabola through three
/// values at 0, one half and 1 is negative.
fn first_negative(values: [f64; 3], start: f64) -> Option<f64> {
    let [from, middle, to] = values;
    let linear = -3.0 * from + 4.0 * middle - to;
    let square = 2.0 * from - 4.0 * middle + 2.0 * to;
    let slope = |part: f64| linear + 2.0 * square * part;
    let first = parabola(values, start);
    if first < 0.0 || (first == 0.0 && slope(start) < 0.0) {
        return Some(start);
    }
    // The parabola is `from + linear·s + square·s²`. The roots that keep
    // their digits: with `q = −(linear + sign(linear)·√disc)/2`, they are
    // `q/square` and `from/q`.
    let disc = linear * linear - 4.0 * square * from;
    if disc < 0.0 {
        return None;
    }
    let q = -0.5 * (linear + linear.signum() * disc.sqrt());
    let roots = [
        if square == 0.0 { f64::NAN } else { q / square },
        if q == 0.0 { f64::NAN } else { from / q },
    ];
    // The parabola goes down through a root where its slope is negative.
    roots
        .into_iter()
        .filter(|root| *root > start && *root < 1.0 && slope(*root) < 0.0)
        .reduce(f64::min)
}

/// The standing start: the distance and the speed of the hull at
/// [`START_STEPS`] + 1 points, from rest to the end of the first stroke.
#[derive(Debug, Clone, PartialEq)]
struct Start {
    end: f64,
    hull: Vec<CurvePoint>,
    /// The force (N) that holds the hull at each point of [`Self::hull`]:
    /// the water on the buried blades of the RowErg, the static friction of
    /// the SkiErg and the BikeErg.
    hold: Vec<f64>,
    /// True if the force of the first stroke is the largest that the second
    /// row allows, less than the force that meets the first row.
    capped: bool,
    /// The slope of the mean distance at the end.
    mean_slope: f64,
}

impl Start {
    /// Solves the first stroke, which ends at `end` s.
    ///
    /// On the RowErg the hull speed is that of the centre of mass less the
    /// part of the body. Early in the drive the legs move the body to the
    /// bow faster than the force of a stroke in motion moves the system:
    /// from rest the hull would go back. The blades are squared and buried
    /// at the start, and a buried blade does not slip in still water: the
    /// water gives the force that holds the pin ([`motion`]).
    fn solve(
        sport: Sport,
        timeline: &StrokeTimeline,
        rate: f64,
        (second, end): (f64, f64),
        sizes: [Size; 2],
    ) -> Self {
        let resistance = Resistance::of(sport);
        let step = end / START_STEPS as f64;
        // The push, the hull speed and the hull displacement of the body at
        // each half step.
        // The athlete sits still at the catch. In a stroke in motion the
        // legs start their drive before the catch (`LEGS_DRIVE`), and the
        // body turns there, `turn` of a cycle before it. The first stroke
        // from rest thus starts at the turn: its cycle runs from `turn` to 1
        // in the time of the stroke, and the body starts from rest.
        let turn = if sport == Sport::Rower {
            rower_turn(rate)
        } else {
            0.0
        };
        let (pushes, bodies): (Vec<f64>, Vec<CurvePoint>) = (0..=2 * START_STEPS)
            .map(|half| {
                let phase = timeline.phase.at(half as f64 * step / 2.0);
                // The part of its stroke: the start runs into the drive of
                // the second stroke. The first one runs from the turn.
                let (cycle, cycles) = if phase.value < 1.0 {
                    (turn + phase.value.max(0.0) * (1.0 - turn), 1.0 - turn)
                } else {
                    (phase.value, 1.0)
                };
                let body = if sport == Sport::Rower {
                    rower_body(cycle, rate, phase.slope * cycles)
                } else {
                    CurvePoint::default()
                };
                (push(sport, cycle.max(0.0).rem_euclid(1.0), rate), body)
            })
            .unzip();
        // The first stroke has its force, and the second one to the end of
        // the start has its own.
        let run = |forces: [f64; 2]| {
            let scaled: Vec<f64> = pushes
                .iter()
                .enumerate()
                .map(|(half, push)| {
                    let t = half as f64 * step / 2.0;
                    push * if t < second { forces[0] } else { forces[1] }
                })
                .collect();
            motion(&resistance, step, &scaled, &bodies, 1.0, 0.0)
        };
        let reach = |forces: [f64; 2], at: f64| {
            Start {
                end,
                hull: run(forces).0,
                hold: Vec::new(),
                mean_slope: 0.0,
                capped: false,
            }
            .at(at)
            .value
        };
        let size_of = |size: Size, forces: &dyn Fn(f64) -> [f64; 2]| match size {
            Size::Steady(speed) => {
                resistance.force(speed.max(0.0), f64::INFINITY) / mean_push(sport, rate)
            }
            Size::Distance { at, distance } => {
                let mut high = resistance.mass;
                for _ in 0..64 {
                    if reach(forces(high), at) >= distance {
                        break;
                    }
                    high *= 2.0;
                }
                let mut low = 0.0;
                for _ in 0..64 {
                    let middle = f64::midpoint(low, high);
                    if reach(forces(middle), at) < distance {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                f64::midpoint(low, high)
            }
        };
        let mut first = size_of(sizes[0], &|force| [force, force]);
        let mut capped = false;
        // The first stroke goes no farther than the second sample with no
        // push in the second stroke: a hull from rest that meets a short
        // first row and then glides on would pass it.
        if let Size::Distance { at, distance } = sizes[1] {
            let largest = size_of(Size::Distance { at, distance }, &|force| [force, 0.0]);
            capped = largest < first;
            first = first.min(largest);
        }
        let force = [first, size_of(sizes[1], &|force| [first, force])];
        let (hull, hold) = run(force);
        Start {
            end,
            mean_slope: hull.last().map_or(0.0, |last| last.slope),
            hull,
            hold,
            capped,
        }
    }

    /// The position of the hull at `t` in the start.
    ///
    /// The Hermite curve between two points of the solution has their
    /// slopes, clamped to 0..3 times the chord: in that square the curve
    /// never goes back (Fritsch and Carlson 1980). The clamp acts only where
    /// the athlete stops, as the SkiErg in a long first row.
    fn at(&self, t: f64) -> CurvePoint {
        let step = self.end / START_STEPS as f64;
        let place = (t / step).clamp(0.0, START_STEPS as f64);
        let i = (place.floor() as usize).min(START_STEPS - 1);
        let (from, to) = (self.hull[i], self.hull[i + 1]);
        let chord = ((to.value - from.value) / step).max(0.0);
        let bound = |point: CurvePoint| CurvePoint {
            value: point.value,
            slope: point.slope.clamp(0.0, 3.0 * chord),
        };
        hermite(bound(from), bound(to), step, (place - i as f64) * step)
    }

    /// The mean distance at `t` in the start: from rest at 0 to the end
    /// with the slope of the mean distance there.
    fn mean(&self, t: f64) -> CurvePoint {
        let end = self.hull.last().copied().unwrap_or_default();
        hermite(
            CurvePoint::default(),
            CurvePoint {
                value: end.value,
                slope: self.mean_slope,
            },
            self.end,
            t,
        )
    }

    fn distance(&self) -> f64 {
        self.hull.last().map_or(0.0, |end| end.value)
    }
}

/// The glide after the last row: `distance + x(τ)` with the closed form of
/// [`Resistance::glide`] from `speed`.
#[derive(Debug, Clone, PartialEq)]
struct Glide {
    sport: Sport,
    /// The time of the last row (s): the logbook time.
    from: f64,
    /// The position at `from` (m).
    distance: f64,
    /// The speed at `from` (m/s).
    speed: f64,
    resistance: Resistance,
    /// The accent at `from`, which fades out over [`Self::fade`] seconds.
    accent: CurvePoint,
    fade: f64,
    /// The cycle at `from`, in strokes, and its rate (1/s).
    cycle: CurvePoint,
    /// The cycles from `from` to the rest pose.
    to_rest: f64,
    /// The time to the full rest pose (s).
    rest_time: f64,
    /// The distance of one crank turn of the last row (m).
    development: f64,
    /// The time from the rest pose to the catch at the end of a gap (s), and
    /// the cycles of it. The finish glide has none.
    forward: f64,
    to_catch: f64,
    /// The end of a gap (s), or infinite.
    until: f64,
}

/// The smooth step `3u² − 2u³`, its slope and the slope of that. Before
/// and after the step the two slopes are 0.
fn smooth_step(u: f64) -> [f64; 3] {
    if u >= 1.0 {
        return [1.0, 0.0, 0.0];
    }
    if u < 0.0 {
        return [0.0; 3];
    }
    [u * u * (3.0 - 2.0 * u), 6.0 * u * (1.0 - u), 6.0 - 12.0 * u]
}

impl Glide {
    /// The part of the way back to the catch at the end of a gap, from 0 to
    /// 1, its rate (1/s) and the rate of that rate (1/s²).
    fn forward(&self, tau: f64) -> [f64; 3] {
        if self.forward <= 0.0 || !self.until.is_finite() {
            return [0.0; 3];
        }
        let [weight, rate, curve] = smooth_step((tau - (self.until - self.forward)) / self.forward);
        [
            weight,
            rate / self.forward,
            curve / (self.forward * self.forward),
        ]
    }

    /// The cycle (strokes) and its rate (1/s) `tau` seconds after the
    /// finish. The RowErg and the SkiErg go to the rest pose with a rate
    /// that falls in a straight line to 0. The cranks of the BikeErg turn
    /// with the wheel.
    fn cycle(&self, tau: f64) -> CurvePoint {
        let tau = tau.max(0.0);
        if self.sport == Sport::Bike {
            let moved = self.resistance.glide(self.speed, tau);
            return CurvePoint {
                value: self.cycle.value + moved.value / self.development,
                slope: moved.slope / self.development,
            };
        }
        let [forward, forward_rate, _] = self.forward(tau);
        let back = CurvePoint {
            value: self.to_catch * forward,
            slope: self.to_catch * forward_rate,
        };
        let rate = self.cycle.slope;
        if !(self.to_rest > 0.0 && rate > 0.0) {
            return add(
                CurvePoint {
                    value: self.cycle.value,
                    slope: 0.0,
                },
                back,
            );
        }
        let ease = 2.0 * self.to_rest / rate;
        let room = self.until - self.forward;
        if ease > room {
            // A short gap: a Hermite curve to the rest pose in the time
            // there is, with the rate at its start. It never goes back,
            // because the rate is less than 3 times its chord.
            let to = CurvePoint {
                value: self.cycle.value + self.to_rest,
                slope: 0.0,
            };
            return add(hermite(self.cycle, to, room, tau.min(room)), back);
        }
        let time = ease.min(tau);
        add(
            CurvePoint {
                value: self.cycle.value + rate * time
                    - rate * rate * time * time / (4.0 * self.to_rest),
                slope: (rate - rate * rate * time / (2.0 * self.to_rest)).max(0.0),
            },
            back,
        )
    }

    /// The rate at which the rate of [`Self::cycle`] changes (1/s²).
    fn cycle_rate_change(&self, tau: f64) -> f64 {
        let tau = tau.max(0.0);
        if self.sport == Sport::Bike {
            // The cranks slow down with the wheel.
            let speed = self.resistance.glide(self.speed, tau).slope;
            return if speed > 1e-9 {
                -self.resistance.force(speed, 0.0) / self.resistance.mass / self.development
            } else {
                0.0
            };
        }
        let back = self.to_catch * self.forward(tau)[2];
        let rate = self.cycle.slope;
        if !(self.to_rest > 0.0 && rate > 0.0) {
            return back;
        }
        let ease = 2.0 * self.to_rest / rate;
        let room = self.until - self.forward;
        if ease > room {
            // The Hermite curve of a short gap ([`Self::cycle`]).
            if tau >= room {
                return back;
            }
            let u = tau / room;
            return (6.0 * u - 4.0) / room * rate
                + (6.0 - 12.0 * u) / (room * room) * self.to_rest
                + back;
        }
        if tau < ease {
            back - rate * rate / (2.0 * self.to_rest)
        } else {
            back
        }
    }

    /// The weight of the rest pose, its rate (1/s) and the rate of that
    /// rate (1/s²).
    fn rest(&self, tau: f64) -> [f64; 3] {
        if self.sport == Sport::Bike {
            return [0.0; 3];
        }
        let time = self.rest_time;
        let [rest, rest_rate, rest_curve] = smooth_step(tau / time);
        let [forward, forward_rate, forward_curve] = self.forward(tau);
        [
            rest * (1.0 - forward),
            rest_rate / time * (1.0 - forward) - rest * forward_rate,
            rest_curve / (time * time) * (1.0 - forward)
                - 2.0 * rest_rate / time * forward_rate
                - rest * forward_curve,
        ]
    }

    fn at(&self, tau: f64) -> CurvePoint {
        let moved = self.resistance.glide(self.speed, tau);
        CurvePoint {
            value: self.distance + moved.value,
            slope: moved.slope,
        }
    }

    fn accent(&self, tau: f64) -> CurvePoint {
        if tau >= self.fade {
            return CurvePoint::default();
        }
        hermite(self.accent, CurvePoint::default(), self.fade, tau)
    }
}

/// The distance of one athlete in the scene over the workout clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Travel {
    sport: Sport,
    start: Option<Start>,
    /// The mean distance from the end of the start to the finish.
    mean: MonotoneCurve,
    surge: Option<Surge>,
    glide: Option<Glide>,
    /// True if a guard changed the physics: the surge was made smaller to
    /// keep the athlete going forward, the slope at the end of the start was
    /// clamped, or the first rows are too short for strokes from rest.
    guarded: bool,
    /// True if [`Surge::keep_forward`] made the surge smaller.
    kept_forward: bool,
    /// True if a guard of the start acted: [`Self::guarded`] less
    /// [`Self::kept_forward`].
    start_guarded: bool,
    /// The distance (m) by which the hull is behind the first sample: the
    /// PM counts the spin-up of the flywheel in the first drive, and a hull
    /// from rest that meets it glides past the second sample.
    start_miss: f64,
}

impl Travel {
    /// Prepares the scene of `timeline`, whose logged line on the workout
    /// clock is `line` ([`rowplay_geometry::logged_line`]).
    #[must_use]
    pub fn new(timeline: &StrokeTimeline, line: &[Stroke]) -> Self {
        Self::ending(timeline, line, None)
    }

    /// [`Self::new`], with the glide of `gap` after the last row in place of
    /// the finish glide.
    pub(crate) fn ending(timeline: &StrokeTimeline, line: &[Stroke], gap: Option<Gap>) -> Self {
        let sport = timeline.sport;
        let finish = line
            .last()
            .map(|last| last.t)
            .filter(|t| t.is_finite() && *t > 0.0);
        let start = timeline.entries.first().and_then(|first| {
            let rate = if first.spm.is_finite() && first.spm > 0.0 {
                first.spm
            } else {
                60.0 * timeline.phase.at(first.end_t).value / first.end_t
            };
            let last = timeline.entries.last()?.end_t;
            // The start ends at the moment of the second stroke (the end of
            // its drive, or of its crank turn): a row ends there in a log of
            // strokes, and the surge is 0 there. A workout that ends before
            // that moment is all start: it ends at the last row, and the
            // glide follows with no stroke between them.
            let goal = stroke_moment(timeline, 1.0);
            let strokes = timeline.phase.at(last).value;
            if strokes.is_nan() || last <= 0.0 {
                return None;
            }
            let short = strokes < goal;
            let time_of = |cycle: f64| {
                if let Some(entry) = timeline
                    .entries
                    .iter()
                    .find(|entry| entry.end_cycle >= cycle && entry.end_t > 0.0)
                    .filter(|entry| entry.end_cycle == cycle)
                {
                    return entry.end_t;
                }
                let (mut low, mut high) = (0.0, last);
                while high - low > 1e-12 * last.max(1.0) {
                    let middle = f64::midpoint(low, high);
                    if timeline.phase.at(middle).value < cycle {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                high
            };
            let end = if short { last } else { time_of(goal) };
            let second = if short && strokes <= 1.0 {
                end
            } else {
                time_of(1.0)
            };
            // The force of each stroke puts the hull at a logged sample at the
            // moment of the stroke. A first row of more strokes is a split,
            // and its force is that of a steady stroke.
            // The speed of the logged line about `t`.
            let row_speed = |t: f64| {
                let next = line
                    .partition_point(|sample| sample.t < t)
                    .min(line.len() - 1);
                let (from, to) = (&line[next.saturating_sub(1)], &line[next]);
                if to.t > from.t {
                    (to.d - from.d) / (to.t - from.t)
                } else {
                    0.0
                }
            };
            let samples: Vec<&Stroke> = samples_of(line).collect();
            // A start of one stroke has one force: it puts the hull on the
            // last row, the finish.
            let first_sample = if second >= end {
                samples.last()
            } else {
                samples.first()
            };
            let first_size = match first_sample {
                Some(sample) if sample.t <= second + 1e-9 => Size::Distance {
                    at: sample.t,
                    distance: sample.d,
                },
                _ => Size::Steady(row_speed(second)),
            };
            let second_size = match samples.iter().find(|sample| sample.t > second + 1e-9) {
                Some(sample) if (sample.t - end).abs() <= 1e-9 * end.max(1.0) => Size::Distance {
                    at: end,
                    distance: sample.d,
                },
                // A start with no second stroke has no force for it.
                _ if second >= end => Size::Steady(0.0),
                _ => Size::Steady(row_speed(end)),
            };
            (end > 0.0 && rate.is_finite()).then(|| {
                Start::solve(
                    sport,
                    timeline,
                    rate,
                    (second, end),
                    [first_size, second_size],
                )
            })
        });
        let knots = match &start {
            Some(start) => std::iter::once((start.end, start.distance()))
                .chain(
                    line.iter()
                        // A sample at the end of the start is its end: the
                        // times of a part of the scene are off by a rounding.
                        .filter(|sample| sample.t > start.end + 1e-9 * start.end.max(1.0))
                        .map(|sample| (sample.t, sample.d)),
                )
                .collect::<Vec<_>>(),
            None => line.iter().map(|sample| (sample.t, sample.d)).collect(),
        };
        let mut mean = MonotoneCurve::new(knots);
        let mut travel = Travel {
            sport,
            surge: start
                .as_ref()
                .and_then(|start| Surge::new(timeline, &mean, start.end)),
            start,
            mean: MonotoneCurve::default(),
            glide: None,
            guarded: false,
            kept_forward: false,
            start_guarded: false,
            start_miss: 0.0,
        };
        if let Some(solved) = &mut travel.start {
            // The first sample: the hull is behind it where the first stroke
            // has the largest force that the second row allows.
            let mut samples = samples_of(line).filter(|sample| sample.t <= solved.end + 1e-9);
            if let Some(sample) = samples.next() {
                let off = sample.d - solved.at(sample.t).value;
                if off > 1e-6 && solved.capped {
                    travel.start_miss = off;
                } else {
                    travel.guarded |= off.abs() > 1e-6;
                }
            }
            // A row shorter than a stroke from rest with no push, as a first
            // row of 0.1 m in 50 s: the start goes farther.
            for sample in samples {
                travel.guarded |= (solved.at(sample.t).value - sample.d).abs() > 1e-6;
            }
            // A first row at 0 s with a distance: the timeline gives it the
            // time of a stroke (`normalize_entry`), thus the later rows are
            // not at their logged times (roadmap).
            travel.guarded |= line.iter().any(|sample| sample.t <= 0.0 && sample.d > 0.0);
            // A later row that the start passes, or that ends level with it
            // (a row of no distance): the mean cannot go through it.
            travel.guarded |= line
                .iter()
                .any(|sample| sample.t > solved.end + 1e-9 && sample.d < solved.distance() + 1e-6);
            let surge = travel
                .surge
                .as_ref()
                .map_or(0.0, |surge| surge.at(solved.end).slope);
            let wanted = solved.mean_slope - surge;
            let mut slope = mean.set_first_slope(wanted);
            if mean.samples().len() < 2 {
                slope = wanted;
            }
            // The mean of the start is a Hermite curve from rest: with a
            // slope of 0 at its start it never goes back for an end slope
            // of up to 3 times its chord (Fritsch and Carlson 1980).
            let chord = solved.distance() / solved.end;
            slope = slope.clamp(0.0, 3.0 * chord);
            mean.set_first_slope(slope);
            travel.guarded |= (slope - wanted).abs() > 1e-9;
            solved.mean_slope = slope;
        }
        travel.start_guarded = travel.guarded;
        if let Some(surge) = &mut travel.surge {
            travel.kept_forward = surge.keep_forward(&mean);
            travel.guarded |= travel.kept_forward;
        }
        travel.mean = mean;
        travel.glide = finish.and_then(|from| travel.prepare_glide(timeline, from, gap));
        travel
    }

    fn prepare_glide(
        &self,
        timeline: &StrokeTimeline,
        from: f64,
        gap: Option<Gap>,
    ) -> Option<Glide> {
        let last = timeline.entries.last()?;
        let ending = self.before_glide(from);
        let accent = self.accent_before_glide(from);
        let cycle = timeline.phase.at(from);
        let rate = if last.spm.is_finite() && last.spm > 0.0 {
            last.spm
        } else {
            60.0 * cycle.slope
        };
        let target = match self.sport {
            Sport::Rower => drive_fraction(Sport::Rower, rate),
            Sport::Skierg => SKIERG_UPRIGHT,
            Sport::Bike => 0.0,
        };
        let to_rest = {
            let left = (target - cycle.value).rem_euclid(1.0);
            if left > 1.0 - 1e-9 { 0.0 } else { left }
        };
        let seconds = if cycle.slope > 0.0 {
            1.0 / cycle.slope
        } else {
            60.0 / rate
        };
        let ease = if cycle.slope > 0.0 {
            2.0 * to_rest / cycle.slope
        } else {
            0.0
        };
        let development = (last.end_d - last.start_d) / last.strokes;
        let development = if development > 0.0 && development.is_finite() {
            development
        } else {
            f64::INFINITY
        };
        let speed = ending.slope.max(0.0);
        let mut resistance = Resistance::of(self.sport);
        let mut rest_time = ease.max(0.5 * seconds);
        let (mut forward, mut to_catch, mut until) = (0.0, 0.0, f64::INFINITY);
        if let Some(gap) = gap {
            until = gap.seconds.max(0.0);
            if self.sport != Sport::Bike {
                // From the rest pose back to the catch: the rest of the
                // recovery, at the rate of the last row, in half of the gap
                // at most.
                to_catch = 1.0 - target;
                forward = (to_catch * seconds).min(0.5 * until);
            }
            let room = until - forward;
            rest_time = rest_time.min(room);
            resistance = resistance.held(speed, room, gap.cap.max(0.0), &gap.limits);
            if self.sport == Sport::Bike && development.is_finite() {
                // The cranks of a fixed gear stop at their start position,
                // where the next part starts: the stop is at a whole turn.
                let (_, length) = resistance.stop(resistance.friction / resistance.mass, speed);
                let turns = cycle.value + length / development;
                let whole = (turns.floor() - cycle.value) * development;
                if whole > 1e-9 {
                    resistance = resistance.stopping_at(speed, whole);
                }
            }
        }
        Some(Glide {
            sport: self.sport,
            from,
            distance: ending.value,
            speed,
            resistance,
            accent,
            fade: seconds.min(until),
            cycle,
            to_rest,
            rest_time,
            development,
            forward,
            to_catch,
            until,
        })
    }

    /// The position (m) and the cycle (strokes) at the end of the gap, where
    /// the athlete is at rest at the catch.
    pub(crate) fn end_of_gap(&self) -> Option<(f64, f64)> {
        let glide = self
            .glide
            .as_ref()
            .filter(|glide| glide.until.is_finite())?;
        Some((glide.at(glide.until).value, glide.cycle(glide.until).value))
    }

    /// The position just before `t`, from the start or the strokes.
    fn before_glide(&self, t: f64) -> CurvePoint {
        add(self.mean_before_glide(t), self.accent_before_glide(t))
    }

    fn mean_before_glide(&self, t: f64) -> CurvePoint {
        if t <= 0.0 {
            return CurvePoint::default();
        }
        match &self.start {
            Some(start) if t <= start.end => start.mean(t),
            _ => self.mean.at(t),
        }
    }

    fn accent_before_glide(&self, t: f64) -> CurvePoint {
        if t <= 0.0 {
            return CurvePoint::default();
        }
        match &self.start {
            Some(start) if t <= start.end => subtract(start.at(t), start.mean(t)),
            _ => self
                .surge
                .as_ref()
                .map_or_else(CurvePoint::default, |surge| surge.at(t)),
        }
    }

    /// Returns the mean distance (m) and its speed (m/s) at the time `t` of
    /// the workout clock.
    #[must_use]
    pub fn mean(&self, t: f64) -> CurvePoint {
        match &self.glide {
            Some(glide) if t > glide.from => {
                let tau = t - glide.from;
                subtract(glide.at(tau), glide.accent(tau))
            }
            _ => self.mean_before_glide(t),
        }
    }

    /// Returns the displacement from the mean distance (m) and its speed
    /// (m/s) at `t`: the surge, and the parts of the start and the glide
    /// that go with it.
    #[must_use]
    pub fn accent(&self, t: f64) -> CurvePoint {
        match &self.glide {
            Some(glide) if t > glide.from => glide.accent(t - glide.from),
            _ => self.accent_before_glide(t),
        }
    }

    /// Returns the position of the athlete (m) and its speed (m/s) at `t`.
    #[must_use]
    pub fn at(&self, t: f64) -> CurvePoint {
        match &self.glide {
            Some(glide) if t > glide.from => glide.at(t - glide.from),
            _ => self.before_glide(t),
        }
    }

    /// Returns the pose at `t`. Up to the finish it is the pose of the
    /// timeline. After it the athlete goes to the rest pose.
    #[must_use]
    pub fn pose(&self, timeline: &StrokeTimeline, t: f64) -> StrokePose {
        match &self.glide {
            Some(glide) if t > glide.from => {
                let tau = t - glide.from;
                let cycle = glide.cycle(tau);
                let speed = CycleSpeed {
                    cycles_per_second: cycle.slope,
                    cycles_per_second_rate: glide.cycle_rate_change(tau),
                };
                pose_after_finish(timeline, cycle.value, speed, glide.rest(tau))
            }
            _ => stroke_pose_at(timeline, t),
        }
    }

    /// Returns the strokes from the start at `t`, and their rate (1/s): the
    /// phase of the timeline, and after the last row the cycle that goes to
    /// the rest pose.
    #[must_use]
    pub fn cycle(&self, timeline: &StrokeTimeline, t: f64) -> CurvePoint {
        match &self.glide {
            Some(glide) if t > glide.from => glide.cycle(t - glide.from),
            _ => timeline.phase.at(t),
        }
    }

    /// Returns the end of the standing start (s): the end of the first
    /// stroke.
    #[must_use]
    pub fn start_end(&self) -> Option<f64> {
        self.start.as_ref().map(|start| start.end)
    }

    /// Returns true if a guard changed the physics. No real log needs one.
    #[must_use]
    pub fn guarded(&self) -> bool {
        self.guarded
    }

    /// Returns the distance (m) by which the hull passes behind the first
    /// logged sample, 0 where it meets it.
    #[must_use]
    pub fn start_miss(&self) -> f64 {
        self.start_miss
    }

    /// Returns true if a guard of the start acted: [`Self::guarded`] less
    /// [`Self::kept_forward`].
    #[must_use]
    pub fn start_guarded(&self) -> bool {
        self.start_guarded
    }

    /// Returns true if [`Surge::keep_forward`] made the surge smaller. No
    /// demo, fixture or real log needs it (`the_guard_never_acts_on_a_log`,
    /// `a_real_log_needs_no_guard`). The one guard that the tests permit is
    /// that of the start of the fixture `rower-interval`
    /// ([`Self::start_guarded`]).
    #[must_use]
    pub fn kept_forward(&self) -> bool {
        self.kept_forward
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_details;
    use crate::replay::engine::{FINISH_GLIDE_SECONDS, sample_at};
    use crate::replay::test_logs::{self, fixture_rows};
    use proptest::prelude::*;
    use rowplay_geometry::logged_line;
    use rowplay_geometry::motion_graph::{sample_bike_motion_graph, sample_rower_motion_graph};
    use rowplay_geometry::row_equipment::rower_rest_blade_water;
    use rowplay_geometry::stroke_model::build_stroke_timeline;

    fn prepared(strokes: &[Stroke], sport: Sport, real: bool) -> (Vec<Stroke>, Travel) {
        let line = logged_line(strokes);
        let timeline = build_stroke_timeline(&line, sport, real);
        let travel = Travel::new(&timeline, &line);
        (line, travel)
    }

    /// The largest jump of the speed across `t`.
    fn jump(travel: &Travel, t: f64) -> f64 {
        (travel.at(t + 1e-7).slope - travel.at(t - 1e-7).slope).abs()
    }

    /// Checks a workout from 0 s to the end of the glide: the distance never
    /// decreases and the athlete starts at rest on the start line. Where no
    /// guard acted, each logged sample is on the curve and the speed has no
    /// jump.
    fn check(name: &str, strokes: &[Stroke], sport: Sport, real: bool) -> Travel {
        let (line, travel) = prepared(strokes, sport, real);
        let finish = line.last().expect("a row").t;
        assert_eq!(travel.at(0.0), CurvePoint::default(), "{name}");
        assert_eq!(travel.mean(0.0), CurvePoint::default(), "{name}");
        let end = finish + FINISH_GLIDE_SECONDS;
        let steps = (end * 40.0) as usize;
        let mut last = travel.at(0.0).value;
        for step in 1..=steps {
            let t = end * step as f64 / steps as f64;
            let here = travel.at(t);
            assert!(here.value >= last - 1e-9, "{name} {t}: {last} to {here:?}");
            last = here.value;
        }
        // A curve through each sample: the position on a log of strokes,
        // the mean on a log of splits.
        // The curve keeps the last of the samples at one time, and a log
        // that does not start on the start line has no origin.
        let kept = line
            .windows(2)
            .map(|pair| pair[0])
            .filter(|sample| line.iter().filter(|other| other.t == sample.t).count() == 1);
        let kept = kept
            .chain(line.last().copied())
            .filter(|sample| sample.t > 0.0);
        // The timeline gives a row of no time the time of a stroke
        // (`normalize_entry`), thus the later rows end later there, and the
        // surge is not 0 at their samples: the mean is on them.
        let timeline = build_stroke_timeline(&line, sport, real);
        let ends = |t: f64| timeline.entries.iter().any(|entry| entry.end_t == t);
        let first_t = line
            .iter()
            .find(|sample| sample.t > 0.0)
            .map(|sample| sample.t);
        if travel.start_miss() > 0.0 {
            println!(
                "{name}: the hull is {:.3} m behind the first row",
                travel.start_miss()
            );
            // Of the rows at the first time the last one is the sample.
            // The hull is not behind the start line: where the water holds
            // the blades at the first sample, it is on the line.
            let first = samples_of(&line).next().expect("a row");
            assert!(travel.start_miss() <= first.d, "{name}");
            assert!(travel.at(first.t).value >= 0.0, "{name}");
        }
        let kept = kept.filter(|sample| travel.start_miss() == 0.0 || Some(sample.t) != first_t);
        for sample in kept.filter(|_| !travel.guarded()) {
            // The start meets its samples with the hull.
            let in_start = travel
                .start_end()
                .is_some_and(|start| sample.t <= start + 1e-9);
            let on = if (real && ends(sample.t)) || in_start {
                travel.at(sample.t)
            } else {
                travel.mean(sample.t)
            };
            assert!(
                (on.value - sample.d).abs() < 1e-6,
                "{name} {}: {on:?} and {}",
                sample.t,
                sample.d
            );
        }
        let seams = travel
            .surge
            .iter()
            .flat_map(Surge::node_times)
            .chain(travel.start_end())
            .chain([finish]);
        if !travel.guarded() {
            for at in seams.filter(|at| *at > 1e-6) {
                assert!(
                    jump(&travel, at) < 1e-3,
                    "{name} {at}: {}",
                    jump(&travel, at)
                );
            }
        }
        travel
    }

    /// The demo workouts with strokes, each with all of its rows.
    fn demo_rows() -> Vec<(String, Sport, bool, Vec<Stroke>)> {
        demo_details()
            .into_iter()
            .filter(|detail| !detail.strokes.is_empty())
            .map(|detail| {
                let real = detail.workout.has_stroke_data;
                let name = format!("demo {}", detail.id());
                (name, detail.workout.sport, real, detail.strokes)
            })
            .collect()
    }

    /// The real logs as `(name, sport, strokes)`.
    fn real_logs() -> Vec<(String, Sport, Vec<Stroke>)> {
        test_logs::real_logs()
            .into_iter()
            .map(|log| (log.name.to_owned(), log.sport, log.strokes))
            .collect()
    }

    /// Strokes per row = round(Δt · rate / 60): one stroke for each row of a
    /// log of strokes. The ergarcade log has 0.1 s times; the jank logs have
    /// whole seconds, thus some rows have no time (they join the row before
    /// them) and some have 2 s.
    #[test]
    fn a_log_of_strokes_has_one_stroke_for_each_row() {
        for (name, sport, strokes) in real_logs() {
            let line = logged_line(&strokes);
            let timeline = build_stroke_timeline(&line, sport, true);
            let rows = timeline.entries.len();
            let ones = timeline
                .entries
                .iter()
                .filter(|entry| entry.strokes == 1.0)
                .count();
            let total: f64 = timeline.entries.iter().map(|entry| entry.strokes).sum();
            let logged = strokes.len();
            println!(
                "{name}: {logged} logged rows, {rows} rows with time, {ones} of one stroke, \
                 {total} strokes ({:.3} for each logged row)",
                total / logged as f64
            );
            if name == "rowerg-ergarcade-pm5-base" {
                assert_eq!(ones, rows, "{name}");
            }
            // Each logged row is one stroke, or one crank turn.
            assert!((total / logged as f64 - 1.0).abs() < 0.05, "{name}");
        }
    }

    /// The scene of the application ends at the logbook time and distance
    /// ([`super::engine::workout_line`]): a log of strokes ends with the
    /// last stroke before the finish, and the logbook with the finish. The
    /// row to the finish is a part of a stroke, and the scene meets it with
    /// no guard on the two logs that give their logbook figures.
    #[test]
    fn the_scene_meets_the_logbook_finish() {
        for log in test_logs::real_logs() {
            let Some((time, distance)) = log.logbook else {
                continue;
            };
            let line = crate::replay::engine::workout_line(&log.strokes, time, distance);
            let last = line.last().expect("a row");
            assert_eq!((last.t, last.d), (time, distance), "{}", log.name);
            let timeline = build_stroke_timeline(&line, log.sport, true);
            let row = timeline.entries.last().expect("a row");
            let part = row.end_cycle - row.start_cycle;
            println!(
                "{}: the row to the finish is {:.2} s, {:.1} m, {part:.2} of a stroke",
                log.name,
                row.end_t - row.start_t,
                row.end_d - row.start_d
            );
            let travel = check(log.name, &line, log.sport, true);
            assert!(!travel.guarded(), "{}", log.name);
        }
    }

    /// The real logs need no guard: each sample is on the curve, the speed
    /// has no jump and the athlete never goes back. The jank RowErg log has
    /// a row of 8 s at 76 spm between rows at 20 to 23 spm: that rate is
    /// unknown (`stroke_model::rate_is_unknown`), and the row has 3 strokes.
    #[test]
    fn a_real_log_needs_no_guard() {
        for (name, sport, strokes) in real_logs() {
            let travel = check(&name, &strokes, sport, true);
            assert!(!travel.guarded(), "{name}");
        }
    }

    /// No fixture or demo log needs a guard. With rows at the end of the
    /// drive, the demo BikeErg's fast first turn and the last row of each
    /// demo (0.5 s or longer, to the finish line) are met without one. Each
    /// first sample is missed by the hull from rest (`start_miss`), as on
    /// the real logs.
    ///
    /// The fixture `rower-interval` is written by hand, with a row for each
    /// 0.8 s at 34 spm: one stroke for each row is 75 spm, above the rates
    /// of the sport, thus each second row is a sample in a stroke
    /// (`build_stroke_timeline`). The two strokes of the start go through
    /// the rows at 0.8 s and at 2.4 s, and the hull is 0.24 m from the
    /// sample at 1.6 s: the start is marked as guarded on this fixture.
    #[test]
    fn the_guard_never_acts_on_a_log() {
        for (name, sport, real, strokes) in fixture_rows().into_iter().chain(demo_rows()) {
            let travel = check(&name, &strokes, sport, real);
            println!("{name} {sport:?}: start miss {:.3} m", travel.start_miss());
            assert_eq!(travel.guarded(), name == "rower-interval", "{name}");
            assert!(!travel.kept_forward(), "{name}");
        }
    }

    /// The distance between the drawn athlete and the HUD, which stays on the
    /// logged line, from the end of the standing start (the end of the
    /// second drive) to the finish, on the fixtures, the demos and the real
    /// logs. In the start the line is straight from the start line and the
    /// athlete starts from rest: the distance there is less than the first
    /// row. The RowErg and the BikeErg are at one metre on the screen for
    /// each logged metre (ADR 0030), thus this is also the distance on the
    /// screen. Measured in `docs/rows-and-strokes.md`: RowErg 0.21 m to
    /// 0.66 m (the surge is most of it), and up to 1.43 m on a log at whole
    /// seconds.
    #[test]
    fn the_scene_stays_near_the_figures() {
        let logs = real_logs()
            .into_iter()
            .map(|(name, sport, strokes)| (name, sport, true, strokes));
        for (name, sport, real, strokes) in
            fixture_rows().into_iter().chain(demo_rows()).chain(logs)
        {
            let (line, travel) = prepared(&strokes, sport, real);
            let from = travel.start_end().unwrap_or(0.0);
            let finish = line.last().expect("a row").t;
            let mut rows = line.iter().filter(|sample| sample.t > 0.0);
            let first = rows.next().expect("a row");
            let from = rows.next().map_or(first.t, |second| second.t).max(from);
            let off = |t: f64| (travel.at(t).value - sample_at(&line, t).d).abs();
            let start = (0..=400)
                .map(|step| off(from * f64::from(step) / 400.0))
                .fold(0.0, f64::max);
            assert!(start <= first.d, "{name}: {start} in the start");
            let (mut largest, mut place) = (0.0_f64, 0.0);
            for step in 0..=20_000 {
                let t = from + (finish - from) * f64::from(step) / 20_000.0;
                if off(t) > largest {
                    (largest, place) = (off(t), t);
                }
            }
            println!("{name} {sport:?}: {largest:.3} m at {place:.1} s, {start:.3} m before");
            // A log of whole seconds puts a row up to 1 s from its moment,
            // and the HUD is straight between such rows: the distance can be
            // the speed over half of that step.
            let whole = line.iter().all(|sample| sample.t.fract() == 0.0);
            let mean_speed = line.last().map_or(0.0, |last| last.d / last.t);
            let step = if whole { 0.5 * mean_speed * 0.9 } else { 0.0 };
            let limit = step
                + match sport {
                    Sport::Rower => 0.8,
                    Sport::Skierg => 0.4,
                    Sport::Bike => 0.6,
                };
            assert!(largest < limit, "{name}: {largest} at {place}");
        }
    }

    /// The athlete starts from rest: no speed at 0 s, and the speed grows in
    /// the first stroke. The RowErg hull does not go back before the blade
    /// holds.
    #[test]
    fn each_athlete_starts_from_rest() {
        for (sport, seconds, metres) in [
            (Sport::Rower, 2.0, 9.4),
            (Sport::Skierg, 1.4, 5.6),
            (Sport::Bike, 0.75, 6.8),
        ] {
            let strokes: Vec<Stroke> = (1..=40)
                .map(|i| {
                    let i = f64::from(i);
                    Stroke::new(
                        seconds * i,
                        metres * i,
                        500.0 * seconds / metres,
                        60.0 / seconds,
                        200.0,
                    )
                })
                .collect();
            let travel = check(&format!("{sport:?}"), &strokes, sport, true);
            let start = travel.start.as_ref().expect("a start");
            // The start ends at the second row, the moment of the second
            // stroke, and meets it.
            assert!(
                (start.end - 2.0 * seconds).abs() < 1e-6,
                "{sport:?}: {}",
                start.end
            );
            assert!((start.distance() - 2.0 * metres).abs() < 1e-6);
            let lowest = start
                .hull
                .iter()
                .map(|p| p.slope)
                .fold(f64::INFINITY, f64::min);
            assert!(lowest > -1e-9, "{sport:?}: {lowest}");
            assert!(travel.at(seconds / 8.0).slope > 0.0);
            // The hull is on the start line at 0 s, and the position has no
            // step there.
            assert_eq!(start.hull[0].value, 0.0, "{sport:?}");
            assert_eq!(travel.at(0.0).value, 0.0, "{sport:?}");
            let just_after = travel.at(1e-9).value;
            assert!(just_after.abs() < 1e-9, "{sport:?}: {just_after}");
        }
    }

    /// The first row of a log of splits is several strokes: the first stroke
    /// has the force of a steady stroke at the speed of the row.
    #[test]
    fn a_first_split_starts_with_a_steady_stroke() {
        let strokes: Vec<Stroke> = (1..=8)
            .map(|i| {
                Stroke::new(
                    f64::from(i) * 60.0,
                    f64::from(i) * 250.0,
                    120.0,
                    24.0,
                    200.0,
                )
            })
            .collect();
        let travel = check("splits", &strokes, Sport::Rower, false);
        let start = travel.start.as_ref().expect("a start");
        // The end of the drive of the second stroke, in the first split.
        let timeline = build_stroke_timeline(&logged_line(&strokes), Sport::Rower, false);
        let goal = 1.0 + rowplay_geometry::stroke_model::rower_drive_share(24.0);
        assert!(
            (timeline.phase.at(start.end).value - goal).abs() < 1e-9,
            "{}",
            start.end
        );
        assert!((start.end - 2.5 * goal).abs() < 0.2, "{}", start.end);
        assert!(!travel.guarded());
    }

    /// The glide obeys the equation of motion with no push, from the speed of
    /// the last row.
    #[test]
    fn the_glide_is_the_motion_with_no_push() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let resistance = Resistance::of(sport);
            for v0 in [0.5, 3.0, 6.0, 15.0] {
                assert_eq!(
                    resistance.glide(v0, 0.0),
                    CurvePoint {
                        value: 0.0,
                        slope: v0
                    }
                );
                let step = 1e-4;
                for tau in [0.2, 1.0, 3.0, 6.0] {
                    let (before, here, after) = (
                        resistance.glide(v0, tau - step),
                        resistance.glide(v0, tau),
                        resistance.glide(v0, tau + step),
                    );
                    let speed = (after.value - before.value) / (2.0 * step);
                    assert!((speed - here.slope).abs() < 1e-6, "{sport:?} {v0} {tau}");
                    if here.slope > 1e-3 {
                        let slowing = (after.slope - before.slope) / (2.0 * step);
                        let expected = -resistance.force(here.slope, 0.0) / resistance.mass;
                        assert!(
                            (slowing - expected).abs() < 1e-5,
                            "{sport:?} {v0} {tau}: {slowing} {expected}"
                        );
                    }
                }
            }
        }
        // The skier stops: the friction holds at rest.
        let ski = Resistance::of(Sport::Skierg);
        let stop = ski.glide(3.0, 60.0);
        assert_eq!(stop.slope, 0.0);
        assert_eq!(stop.value, ski.glide(3.0, 120.0).value);
    }

    /// After the finish the RowErg athlete sits at the finish with the
    /// blades feathered flat on the water.
    #[test]
    fn the_athlete_goes_to_the_rest_pose() {
        let strokes: Vec<Stroke> = (1..=20)
            .map(|i| Stroke::new(f64::from(i) * 2.0, f64::from(i) * 9.4, 106.0, 30.0, 250.0))
            .collect();
        let timeline = build_stroke_timeline(&strokes, Sport::Rower, true);
        let travel = Travel::new(&timeline, &logged_line(&strokes));
        let pose = travel.pose(&timeline, 40.0 + FINISH_GLIDE_SECONDS);
        assert_eq!(pose.rest, 1.0);
        assert_eq!(pose.index, 19);
        assert!((pose.cycle_frac - drive_fraction(Sport::Rower, 30.0)).abs() < 1e-6);
        let graph = sample_rower_motion_graph(&pose);
        let water = graph.contacts.blade_water.value;
        assert!((water - rower_rest_blade_water()).abs() < 1e-9);
        assert!((graph.contacts.blade_feather.value - 1.0).abs() < 1e-9);
        // The pose goes there without a jump: the part of the cycle goes on
        // at most at the rate of the stroke, and the blade no faster than
        // in a stroke.
        let at = |t: f64| {
            let posed = travel.pose(&timeline, t);
            let blades = sample_rower_motion_graph(&posed).contacts;
            (posed.cycle_frac, blades.blade_water.value)
        };
        let fastest = (1..=200)
            .map(|step| {
                let t = 30.0 + f64::from(step) * 0.01;
                (at(t).1 - at(t - 0.01).1).abs()
            })
            .fold(0.0, f64::max);
        for step in 1..=400 {
            let t = 40.0 + f64::from(step) * 0.01;
            let (before, after) = (at(t - 0.01), at(t));
            let turned = (after.0 - before.0).rem_euclid(1.0);
            assert!(
                turned < 0.01 * 30.0 / 60.0 + 1e-6,
                "{t}: {before:?} {after:?}"
            );
            assert!(
                (after.1 - before.1).abs() <= fastest + 1e-9,
                "{t}: {before:?} {after:?}"
            );
        }
    }

    /// The BikeErg is a fixed-gear track bike: after the finish the cranks
    /// turn with the wheel at the development of the last row.
    #[test]
    fn the_cranks_turn_with_the_wheel_after_the_finish() {
        let strokes: Vec<Stroke> = (1..=60)
            .map(|i| Stroke::new(f64::from(i) * 0.75, f64::from(i) * 6.8, 110.0, 80.0, 250.0))
            .collect();
        let timeline = build_stroke_timeline(&strokes, Sport::Bike, true);
        let travel = Travel::new(&timeline, &logged_line(&strokes));
        let turned = |t: f64| {
            let pose = travel.pose(&timeline, t);
            pose.index as f64 + pose.cycle_frac
        };
        for tau in [0.5, 2.0, 5.0] {
            let rode = (travel.at(45.0 + tau).value - travel.at(45.0).value) / 6.8;
            let cranks = turned(45.0 + tau) - turned(45.0);
            let off = (cranks - rode).rem_euclid(1.0);
            assert!(off.min(1.0 - off) < 1e-3, "{tau}: {cranks} {rode}");
        }
    }

    /// After the last row the speed of the cycle is that of the glide, not
    /// that of the last stroke: the rates of the pose are the derivatives of
    /// its values. The cranks of the BikeErg slow down with the wheel, and
    /// the RowErg blades go to the rest pose with the rates of the blend.
    #[test]
    fn the_rates_of_the_pose_after_the_finish_are_its_derivatives() {
        const H: f64 = 1e-4;
        // The BikeErg: the angle of the crank.
        let strokes: Vec<Stroke> = (1..=60)
            .map(|i| Stroke::new(f64::from(i) * 0.75, f64::from(i) * 6.8, 110.0, 80.0, 250.0))
            .collect();
        let timeline = build_stroke_timeline(&strokes, Sport::Bike, true);
        let travel = Travel::new(&timeline, &logged_line(&strokes));
        let crank = |t: f64| {
            let pose = travel.pose(&timeline, t);
            let graph = sample_bike_motion_graph(&pose);
            (
                (pose.index as f64 + pose.cycle_frac) * std::f64::consts::TAU,
                graph.crank.angular_velocity,
                graph.crank.angular_acceleration,
            )
        };
        let last_stroke = std::f64::consts::TAU / 0.75;
        for tau in [0.5, 2.0, 5.0] {
            let t = 45.0 + tau;
            let (before, here, after) = (crank(t - H), crank(t), crank(t + H));
            let speed = (after.0 - before.0) / (2.0 * H);
            let rate = (after.1 - before.1) / (2.0 * H);
            assert!((here.1 - speed).abs() < 1e-5, "{tau}: {} {speed}", here.1);
            assert!((here.2 - rate).abs() < 1e-5, "{tau}: {} {rate}", here.2);
            assert!(here.1 < last_stroke && here.2 < 0.0, "{tau}: {here:?}");
        }

        // The RowErg: the two blade channels, and the cycle at rest.
        let rows: Vec<Stroke> = (1..=40)
            .map(|i| {
                let i = f64::from(i);
                Stroke::new(2.0 * i, 9.4 * i, 106.4, 30.0, 200.0)
            })
            .collect();
        let (line, rower) = prepared(&rows, Sport::Rower, true);
        let phases = build_stroke_timeline(&line, Sport::Rower, true);
        let blades = |t: f64| {
            let graph = sample_rower_motion_graph(&rower.pose(&phases, t));
            [graph.contacts.blade_water, graph.contacts.blade_feather]
        };
        let glide = rower.glide.as_ref().expect("a glide");
        let mut moved = 0.0_f64;
        for step in 1..200 {
            let tau = glide.rest_time * f64::from(step) / 200.0;
            let t = 80.0 + tau;
            let (before, here, after) = (blades(t - H), blades(t), blades(t + H));
            for channel in 0..2 {
                let speed = (after[channel].value - before[channel].value) / (2.0 * H);
                let rate = (after[channel].velocity - before[channel].velocity) / (2.0 * H);
                // The difference has an error of the order of `H²` times
                // the next derivatives, which are large where the weight
                // starts.
                assert!(
                    (here[channel].velocity - speed).abs() < 1e-4 * (1.0 + speed.abs()),
                    "{channel} at {tau}: {} {speed}",
                    here[channel].velocity
                );
                assert!(
                    (here[channel].acceleration - rate).abs() < 1e-4 * (1.0 + rate.abs()),
                    "{channel} at {tau}: {} {rate}",
                    here[channel].acceleration
                );
                moved = moved.max(here[channel].acceleration.abs());
            }
        }
        assert!(moved > 0.1, "{moved}");
        let rest = rower.pose(&phases, 80.0 + FINISH_GLIDE_SECONDS);
        let speed = rest.glide.expect("the speed of the glide");
        assert_eq!(speed.cycles_per_second, 0.0);
        assert_eq!(speed.cycles_per_second_rate, 0.0);
        assert!((rest.rest - 1.0).abs() < 1e-12);
    }

    /// The first stroke from rest has no blade entry: the blades are buried
    /// and squared from the start line, where the water holds them. The
    /// second stroke has the entry: its blades are up at the catch.
    #[test]
    fn the_blades_are_buried_from_the_start_line() {
        let strokes: Vec<Stroke> = (1..=40)
            .map(|i| {
                let i = f64::from(i);
                Stroke::new(2.0 * i, 9.4 * i, 106.4, 30.0, 200.0)
            })
            .collect();
        let (line, travel) = prepared(&strokes, Sport::Rower, true);
        let timeline = build_stroke_timeline(&line, Sport::Rower, true);
        let blades = |t: f64| {
            let pose = travel.pose(&timeline, t);
            (pose, sample_rower_motion_graph(&pose).contacts)
        };
        let start = travel.start.as_ref().expect("a start");
        for t in [0.0, 0.01, 0.05, 0.2] {
            let (pose, contacts) = blades(t);
            assert!(pose.from_rest, "{t}");
            assert_eq!(contacts.blade_water.value, 1.0, "{t}");
            assert_eq!(contacts.blade_water.velocity, 0.0, "{t}");
            assert_eq!(contacts.blade_feather.value, 0.0, "{t}");
        }
        // The water holds the blades in the first drive.
        assert!(start.hold.iter().any(|hold| *hold > 0.0));
        // The catch of the second stroke.
        let second = timeline.phase.position_of(1.0).expect("a second stroke");
        let (pose, contacts) = blades(second + 1e-6);
        assert!(!pose.from_rest);
        assert!(
            contacts.blade_water.value < 1e-6,
            "{:?}",
            contacts.blade_water
        );
    }

    /// A workout that ends before the end of the second drive is all
    /// start: the athlete goes from rest to the last row, and the glide
    /// follows. The speed has no step at 0 s or at the last row. The cases
    /// are one row of one drive, one row of one crank turn, and two rows of
    /// which the second ends in the recovery of the first stroke.
    #[test]
    fn a_workout_shorter_than_two_drives_starts_from_rest() {
        let row = |t: f64, d: f64, rate: f64| Stroke::new(t, d, 106.4, rate, 200.0);
        for (name, sport, rows) in [
            ("one drive", Sport::Rower, vec![row(2.0, 9.4, 30.0)]),
            ("one pole push", Sport::Skierg, vec![row(1.4, 5.6, 43.0)]),
            ("one turn", Sport::Bike, vec![row(0.75, 6.8, 80.0)]),
            (
                "a drive and a part",
                Sport::Rower,
                vec![row(1.0, 2.4, 30.0), row(1.9, 6.0, 30.0)],
            ),
        ] {
            let (line, travel) = prepared(&rows, sport, true);
            let finish = line.last().expect("a row");
            let start = travel
                .start
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: no start"));
            assert!((start.end - finish.t).abs() < 1e-9, "{name}: {}", start.end);
            assert!(travel.surge.is_none(), "{name}");
            assert_eq!(travel.at(0.0), CurvePoint::default(), "{name}");
            let moving = travel.at(1e-6).slope;
            assert!(
                (0.0..1e-3).contains(&moving),
                "{name}: {moving} m/s at 1 µs"
            );
            let end = travel.at(finish.t);
            assert!((end.value - finish.d).abs() < 1e-6, "{name}: {end:?}");
            assert!(end.slope > 0.0, "{name}: {end:?}");
            // One force cannot meet two rows: the scene is marked.
            assert_eq!(travel.guarded(), rows.len() > 1, "{name}");
            assert!(
                jump(&travel, finish.t) < 1e-5,
                "{name}: {}",
                jump(&travel, finish.t)
            );
            let mut last = 0.0;
            for step in 1..=400 {
                let here = travel.at((finish.t + FINISH_GLIDE_SECONDS) * f64::from(step) / 400.0);
                assert!(
                    here.value >= last - 1e-9 && here.slope >= -1e-9,
                    "{name}: {here:?}"
                );
                last = here.value;
            }
        }
    }

    fn sports() -> impl Strategy<Value = Sport> {
        prop_oneof![Just(Sport::Rower), Just(Sport::Skierg), Just(Sport::Bike)]
    }

    proptest! {
        #![proptest_config(crate::replay::property::cases(60))]

        /// Logs of strokes at logbook resolution: each row is a stroke within
        /// a quarter of the speed and the rate of the others (±10 % of a
        /// base). The speed of a RowErg row is that of its rate on the line
        /// of `the_blades_hold_the_hull_only_at_the_start` (2:40/500 m at
        /// 18 spm to 1:30/500 m at 40 spm), times `base.2`: a paddle at a
        /// race rate is not a log of strokes, and there the surge would
        /// take the hull back
        /// (`Surge::keep_forward`). The athlete starts from rest, thus the
        /// first row is slower than the second: from rest under a steady push
        /// the mean speed is half the speed at the end. No guard acts, and
        /// the speed has no jump. A row at half the speed of the one before
        /// it is no steady stroke: the mean slows more in one stroke than the
        /// curve allows, and the guard acts.
        #[test]
        fn a_log_of_strokes_needs_no_guard(
            base in (18.0..40.0_f64, 2.0..6.0_f64, 0.85..1.15_f64),
            mut rows in proptest::collection::vec((0.9..1.1_f64, 0.9..1.1_f64), 2..80),
            sport in sports(),
        ) {
            rows[0].1 = 0.75 * rows[0].1.min(rows[1].1);
            let (mut t, mut d) = (0.0_f64, 0.0_f64);
            let strokes: Vec<Stroke> = rows
                .iter()
                .map(|(rate_share, speed_share)| {
                    let stroke_rate = base.0 * rate_share;
                    let pace = 160.0 - (stroke_rate.clamp(18.0, 40.0) - 18.0) / 22.0 * 70.0;
                    let speed = speed_share * if sport == Sport::Rower {
                        500.0 / pace * base.2
                    } else {
                        base.1
                    };
                    let rate = stroke_rate * if sport == Sport::Bike { 2.5 } else { 1.0 };
                    let seconds = 60.0 / rate;
                    t = ((t + seconds) * 10.0).round() / 10.0;
                    d = ((d + speed * seconds) * 10.0).round() / 10.0;
                    Stroke::new(t, d, 120.0, rate, 180.0)
                })
                .collect();
            let travel = check("strokes", &strokes, sport, true);
            prop_assert!(!travel.guarded());
        }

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
            sport in sports(),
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
            check("proptest", &strokes, sport, true);
        }
    }

    /// The steady strokes of [`motion`] at `rate` (spm) for `strokes`
    /// strokes, from a hull at `speed` (m/s) at the catch, with the force
    /// of a steady stroke at that speed: the hull and the hold.
    fn steady_strokes(rate: f64, speed: f64, strokes: usize) -> (Vec<CurvePoint>, Vec<f64>) {
        let resistance = Resistance::of(Sport::Rower);
        let period = 60.0 / rate;
        let halves = 2 * 256 * strokes;
        let step = period * strokes as f64 / (halves / 2) as f64;
        let (pushes, bodies): (Vec<f64>, Vec<CurvePoint>) = (0..=halves)
            .map(|half| {
                let cycle = half as f64 * step / 2.0 / period;
                (
                    push(Sport::Rower, cycle.rem_euclid(1.0), rate),
                    rower_body(cycle, rate, 1.0 / period),
                )
            })
            .unzip();
        let force = resistance.force(speed, f64::INFINITY) / mean_push(Sport::Rower, rate);
        motion(&resistance, step, &pushes, &bodies, force, speed)
    }

    /// The distance of a first stroke from rest is a continuous function of
    /// its force: over 80,000 forces 0.05 N apart, from 200 to 4,200 N, no
    /// step of the distance is twice the middle one (measured: 12.5 µm at
    /// the most, 9.3 µm in the middle). Below some 2,100 N the legs, which
    /// start the drive before the catch, hold the hull back at the same
    /// step whatever the force; in the range the step in which the water
    /// first lets the blades go changes three times. With a release at a
    /// whole step only, the largest step of the distance was 1.3 mm.
    #[test]
    fn the_start_distance_is_continuous_in_its_force() {
        let resistance = Resistance::of(Sport::Rower);
        let (rate, steps) = (42.0, 256_usize);
        let period = 60.0 / rate;
        let step = period / steps as f64;
        // From rest, the stroke starts where the body turns ([`Start::solve`]).
        let turn = rower_turn(rate);
        let (pushes, bodies): (Vec<f64>, Vec<CurvePoint>) = (0..=2 * steps)
            .map(|half| {
                let cycle = turn + half as f64 * step / 2.0 / period * (1.0 - turn);
                (
                    push(Sport::Rower, cycle.clamp(0.0, 1.0 - 1e-12), rate),
                    rower_body(cycle, rate, (1.0 - turn) / period),
                )
            })
            .unzip();
        let reach = |force: f64| {
            let (hull, hold) = motion(&resistance, step, &pushes, &bodies, force, 0.0);
            // The step in which the water first lets the blades go.
            let held = hold.iter().position(|h| *h > 0.0).unwrap_or(0);
            let released = held + hold[held..].iter().position(|h| *h <= 0.0).unwrap_or(0);
            (hull[steps].value, released)
        };
        let runs: Vec<(f64, usize)> = (0..=80_000)
            .map(|i| reach(200.0 + 0.05 * f64::from(i)))
            .collect();
        let mut changes: Vec<f64> = runs.windows(2).map(|w| (w[1].0 - w[0].0).abs()).collect();
        let largest = changes.iter().copied().fold(0.0, f64::max);
        changes.sort_by(f64::total_cmp);
        let middle = changes[changes.len() / 2];
        let releases = runs.windows(2).filter(|w| w[1].1 != w[0].1).count();
        eprintln!(
            "largest step {largest:e} m, middle {middle:e} m, {releases} changes of the release"
        );
        assert!(releases >= 3, "{releases}");
        assert!(largest < 2.0 * middle, "{largest:e} {middle:e}");
    }

    /// The blades hold the hull in the first drive from rest: the hold
    /// acts. In a stroke in motion the hull never stops, thus the hold
    /// never acts: at the rates of a log from 18 to 40 spm, from 2:40/500 m
    /// at 18 spm to 1:30/500 m at 40 spm, over six strokes.
    #[test]
    fn the_blades_hold_the_hull_only_at_the_start() {
        let strokes: Vec<Stroke> = (1..=40)
            .map(|i| {
                let i = f64::from(i);
                Stroke::new(2.0 * i, 9.4 * i, 106.4, 30.0, 200.0)
            })
            .collect();
        let (_, travel) = prepared(&strokes, Sport::Rower, true);
        let start = travel.start.as_ref().expect("a start");
        let held = start.hold.iter().filter(|hold| **hold > 0.0).count();
        assert!(held > 0, "the hold never acts from rest");
        let largest = start.hold.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "held {held} of {} points, largest {largest} N",
            start.hold.len()
        );
        for rate in [18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0] {
            // The pace falls in a straight line with the rate.
            let pace = 160.0 - (rate - 18.0) / 22.0 * 70.0;
            let speed = 500.0 / pace;
            let (hull, hold) = steady_strokes(rate, speed, 6);
            let slowest = hull
                .iter()
                .map(|point| point.slope)
                .fold(f64::INFINITY, f64::min);
            eprintln!("{rate} spm at {speed:.3} m/s: slowest hull {slowest:.3} m/s");
            assert!(
                hold.iter().all(|hold| *hold == 0.0),
                "{rate} spm: the hold acts"
            );
            assert!(slowest > 0.0, "{rate} spm: {slowest}");
        }
    }

    /// A case that the property test found, from its values `base = (35.557,
    /// 2.0)`, `rows = [(1.1556, 0.75), (0.8, 0.75)]` on the RowErg: a first
    /// row of 1.5 s at 41 spm for 1.6 m, then a row at 28 spm, which is
    /// 1.1 m/s and 1.5 m/s. A paddle at a race rate is not a log of strokes
    /// (`a_log_of_strokes_needs_no_guard` now takes the speed of a RowErg
    /// row from its rate): the athlete never goes back. With the rows at
    /// the end of the drive, no guard acts.
    #[test]
    fn a_paddle_at_a_race_rate_does_not_go_back() {
        let strokes = [
            Stroke::new(
                1.5,
                1.6,
                120.0,
                35.557_354_351_640_26 * 1.155_594_700_222_427_4,
                180.0,
            ),
            Stroke::new(3.6, 4.8, 120.0, 35.557_354_351_640_26 * 0.8, 180.0),
        ];
        let travel = check("a paddle at a race rate", &strokes, Sport::Rower, true);
        assert!(!travel.guarded);
    }

    /// Three cases that the property tests found, each with its seed in
    /// `proptest-regressions/replay/travel.txt`.
    ///
    /// A first row of 30 s with no distance, then a stroke: the athlete
    /// stays on the start line and never goes back.
    #[test]
    fn a_first_row_of_no_distance_does_not_go_back() {
        let strokes =
            [(30.0, 0.0), (31.4, 4.0)].map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        check("a first row of no distance", &strokes, Sport::Rower, true);
    }

    /// Two rows at 1.4 s, at 4.0 m and at 4.1 m: the last one is the sample,
    /// as in the distance curve, and the hull of the start is on it.
    #[test]
    fn the_last_of_two_first_rows_is_the_sample() {
        let strokes = [(1.4, 4.0), (1.4, 4.1)].map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        let travel = check("two first rows", &strokes, Sport::Rower, true);
        assert!((travel.at(1.4).value - 4.1).abs() < 1e-6);
    }

    /// A row at 0 s at 0.1 m, a row at 0.1 s with no distance and a row at
    /// 4.0 s at 4.1 m (the CI run of 1,000 cases found it; its seed is in
    /// the file). At 0.1 s the water holds the blades, thus the hull is on
    /// the start line and is behind the first sample by all of its 0.1 m.
    /// [`check`] had this miss as less than the distance of the sample; it
    /// was, by the 0.7 mm at which the hull started before it started at
    /// 0 m. The hull is at rest on the line, it moves off after the sample,
    /// and it is on the last row.
    #[test]
    fn a_hull_that_the_water_holds_at_the_first_row_is_on_the_start_line() {
        let strokes = [(0.0, 0.1), (0.1, 0.1), (4.0, 4.1)]
            .map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        let travel = check("rows at the start", &strokes, Sport::Rower, true);
        assert_eq!(travel.at(0.1), CurvePoint::default());
        assert!((travel.start_miss() - 0.1).abs() < 1e-12);
        assert!(travel.at(0.5).slope > 0.0);
        assert!((travel.at(4.0).value - 4.1).abs() < 1e-6);
    }

    /// A first stroke of 1.4 s for 5.0 m at 42 spm, then one at 48 spm (the
    /// CI run of 1,000 cases found it; its seed is in the file). The water
    /// let the blades go at a whole step of the solution only, thus the
    /// distance of the start had a step of 0.6 mm as a function of its
    /// force, and no force put the hull on the row (0.53 mm off). The hull
    /// moves off inside the step, the start is on the row, and no guard
    /// acts.
    #[test]
    fn the_hull_moves_off_inside_a_step() {
        let strokes = [
            Stroke::new(1.4, 5.0, 120.0, 41.992_708_360_087_93, 180.0),
            Stroke::new(2.6, 10.8, 120.0, 48.202_327_750_503_35, 180.0),
        ];
        let travel = check("a hull that moves off", &strokes, Sport::Rower, true);
        assert!(!travel.guarded());
        // The first row is the end of the first drive: the hull is behind
        // it, and on the row at the end of the start.
        assert!(travel.start_miss() > 0.0);
        assert!((travel.at(2.6).value - 10.8).abs() < 1e-6);
    }

    /// A first stroke of 1.7 s for 5.0 m at 36 spm, then one at 45.5 spm.
    /// With a centre of mass whose acceleration had a jump at each point of
    /// its table, the water held and released the blades from one step to
    /// the next one, the distance of the start was not a continuous
    /// function of its force, and no force put the hull on the row (0.46 mm
    /// off). The start is on the row, and no guard acts.
    #[test]
    fn the_first_stroke_meets_its_row() {
        let strokes = [
            Stroke::new(1.7, 5.0, 120.0, 35.975_137_960_950_846, 180.0),
            Stroke::new(3.0, 12.3, 120.0, 45.530_842_805_592_4, 180.0),
        ];
        let travel = check("a first stroke", &strokes, Sport::Rower, true);
        assert!(!travel.guarded());
        let hold = &travel.start.as_ref().expect("a start").hold;
        // The water holds the blades once, with no release in between
        // (measured: from the turn of the body, with a peak of 176 N).
        let first = hold.iter().position(|h| *h > 0.0).expect("a hold");
        let last = hold.iter().rposition(|h| *h > 0.0).expect("a hold");
        assert!(hold[first..=last].iter().all(|h| *h > 0.0), "{hold:?}");
    }

    /// A case that the property test found (the fourth seed of
    /// `proptest-regressions/replay/travel.txt`), on the SkiErg: two rows at
    /// 0.1 s, at 0 m and at 0.1 m, then a row of 2 s with no distance. The
    /// sample at 0.1 s is the last of its rows, and the athlete from rest is
    /// behind it by less than its distance.
    #[test]
    fn two_first_rows_and_a_row_of_no_distance_do_not_go_back() {
        let strokes = [(0.1, 0.0), (0.1, 0.1), (2.1, 0.1)]
            .map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        let travel = check("two first rows", &strokes, Sport::Skierg, true);
        assert!(travel.start_miss() < 0.1);
    }

    /// Two slow rows between two fast ones. A check at 24 points for each
    /// stroke did not find the place where this athlete goes back.
    #[test]
    fn two_slow_rows_do_not_go_back() {
        let strokes = [(1.4, 4.0), (4.0, 4.3), (8.0, 4.7), (9.7, 11.9)]
            .map(|(t, d)| Stroke::new(t, d, 120.0, 30.0, 180.0));
        check("two slow rows", &strokes, Sport::Rower, true);
    }

    /// After the finish the cycle slows to a stop with the glide
    /// (`Travel::pose`): the float has the speed of that cycle, not the
    /// rate of the last stroke. A rower at rest has the float of the
    /// weights only.
    #[test]
    fn the_float_of_a_rower_at_rest_after_the_finish_is_that_of_the_weights() {
        use crate::{Sport, Stroke};
        use rowplay_geometry::hull_float::{hull_float, rower_hull_float};
        use rowplay_geometry::motion_graph::sample_rower_motion_graph;

        use rowplay_geometry::stroke_model::build_stroke_timeline;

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
                (graph.timing.phase_velocity / std::f64::consts::TAU - turn).abs() < 1e-9,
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
