// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored motion graph.
//!
//! `sample_motion_graph` is a pure function of a [`StrokePose`]. Each transition
//! has a C2-continuous envelope.

use crate::models::Sport;
use crate::replay::stroke_model::StrokePose;

const TAU: f64 = std::f64::consts::TAU;
/// The tolerance at a curve landmark, for phase round-off.
const CURVE_BOUNDARY_EPSILON: f64 = 1e-12;

/// The pole-off of the SkiErg, as a cycle fraction. The surge accent changes
/// direction there.
pub(crate) const SKI_POLE_OFF_CYCLE: f64 = 0.29;

/// One scalar channel at one time in a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MotionChannel {
    /// The value. Most channels use 0..1.
    pub value: f64,
    /// The first derivative, per second.
    pub velocity: f64,
    /// The second derivative, per second squared.
    pub acceleration: f64,
}

/// A rotation that is continuous through 0 / 2π.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularMotion {
    /// The angle in `[0, 2π)`.
    pub angle: f64,
    /// The sine of the angle.
    pub sin: f64,
    /// The cosine of the angle.
    pub cos: f64,
    /// In radians per second.
    pub angular_velocity: f64,
    /// In radians per second squared.
    pub angular_acceleration: f64,
}

/// The cycle timing of a `StrokePose`. The rate is constant in a cycle,
/// because a recorded stroke has no force curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionTiming {
    /// The integer cycle of this pose.
    pub cycle_index: i64,
    /// The phase in `[0, 1)`, with the catch at 0.
    pub cycle: f64,
    /// The phase in `[0, 2π)`.
    pub phase: f64,
    /// The cycle duration in seconds, positive and finite.
    pub seconds_per_cycle: f64,
    /// In rad/s.
    pub phase_velocity: f64,
    /// In rad/s². Always 0.
    pub phase_acceleration: f64,
    /// The clamped drive fraction of a row or ski cycle.
    pub drive_fraction: f64,
    /// 0..1 in the drive, then 1.
    pub drive_progress: f64,
    /// 0 in the drive, then 0..1.
    pub recovery_progress: f64,
}

/// The body channels of the rower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerBodyChannels {
    /// 0 at the catch, 1 at the end of the leg drive.
    pub seat_travel: MotionChannel,
    /// Equal to the seat travel.
    pub pelvis_travel: MotionChannel,
    /// Equal to the seat travel.
    pub leg_extension: MotionChannel,
    /// 0 at the catch (body forward), 1 at the finish (body open).
    pub torso_swing: MotionChannel,
    /// Equal to the torso swing.
    pub spine_hinge: MotionChannel,
    /// 1 minus the torso swing.
    pub torso_reach: MotionChannel,
    /// 0 with straight arms, 1 with the handle at the body.
    pub arm_draw: MotionChannel,
    /// 0..1. Follows the legs and leads the arm draw.
    pub shoulder_set: MotionChannel,
    /// The handle path from the catch to the finish.
    pub handle_travel: MotionChannel,
    /// A signed vertical cue, approximately −0.14..0.14.
    pub head_bob: MotionChannel,
}

/// The contact envelopes of the rower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerContactChannels {
    /// 0..1. The drive pressure on the footplate.
    pub foot_pressure: MotionChannel,
    /// Constant 1.
    pub handle_grip: MotionChannel,
    /// 0..1. The immersion of the blade.
    pub blade_water: MotionChannel,
    /// 0..1. The feather in the recovery, 0 (square) at the catch.
    pub blade_feather: MotionChannel,
    /// 0..1. The load on the oarlock.
    pub oarlock_load: MotionChannel,
}

/// The accents of the rower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerAccents {
    /// A signed propulsion cue, approximately −1..1.
    pub surge: MotionChannel,
    /// A signed rise cue, approximately −0.18..0.18.
    pub vertical: MotionChannel,
}

/// The RowErg motion graph for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerMotionGraph {
    /// The cycle timing.
    pub timing: MotionTiming,
    /// The body channels.
    pub body: RowerBodyChannels,
    /// The contact envelopes.
    pub contacts: RowerContactChannels,
    /// The accents.
    pub accents: RowerAccents,
}

/// The accents of the SkiErg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkierAccents {
    /// 0..1. Forward from the plant to the pole-off, then back.
    pub surge: MotionChannel,
    /// 0..1. The rebound in the recovery.
    pub rebound: MotionChannel,
}

/// The SkiErg motion graph for one sample. It has accents only: the
/// reference strokes give the SkiErg pose (ADR 0022).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkierMotionGraph {
    /// The cycle timing.
    pub timing: MotionTiming,
    /// The accents.
    pub accents: SkierAccents,
}

/// The state of one pedal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalMotion {
    /// The pedal angle. Left and right are π apart.
    pub rotation: CircularMotion,
    /// 0 with a bent knee, 1 with a straight leg.
    pub leg_extension: MotionChannel,
    /// 1 minus the leg extension.
    pub knee_lift: MotionChannel,
    /// A signed ankle cue, approximately −0.55..0.55.
    pub ankle_flex: MotionChannel,
    /// 0..1. The smooth load of the downstroke.
    pub drive: MotionChannel,
    /// Constant 1.
    pub pedal_lock: MotionChannel,
}

/// The body channels of the BikeErg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeBodyChannels {
    /// A signed lateral cue, approximately −0.22..0.22.
    pub torso_sway: MotionChannel,
    /// A signed pelvis rotation cue, approximately −0.14..0.14.
    pub hip_rock: MotionChannel,
    /// Equal to the hip rock.
    pub pelvis_rock: MotionChannel,
    /// A signed spine cue, approximately −0.065..0.065.
    pub spine_lean: MotionChannel,
    /// The counter-rotation of the shoulders.
    pub shoulder_counter_rotation: MotionChannel,
    /// A signed cue that opposes the pelvis and the torso.
    pub head_stabilization: MotionChannel,
}

/// The contact envelopes of the BikeErg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeContactChannels {
    /// Constant 1.
    pub handlebar_grip: MotionChannel,
    /// Constant 1.
    pub saddle_contact: MotionChannel,
}

/// The BikeErg motion graph for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeMotionGraph {
    /// The cycle timing.
    pub timing: MotionTiming,
    /// The crank state.
    pub crank: CircularMotion,
    /// The body channels.
    pub body: BikeBodyChannels,
    /// The left pedal.
    pub left_pedal: PedalMotion,
    /// The right pedal, π from the left.
    pub right_pedal: PedalMotion,
    /// The contact envelopes.
    pub contacts: BikeContactChannels,
}

/// The motion graph of one sport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReplayMotionGraph {
    /// The RowErg graph.
    Rower(RowerMotionGraph),
    /// The SkiErg graph.
    Skierg(SkierMotionGraph),
    /// The BikeErg graph.
    Bike(BikeMotionGraph),
}

impl ReplayMotionGraph {
    /// Returns the timing of this graph.
    #[must_use]
    pub fn timing(&self) -> MotionTiming {
        match self {
            ReplayMotionGraph::Rower(g) => g.timing,
            ReplayMotionGraph::Skierg(g) => g.timing,
            ReplayMotionGraph::Bike(g) => g.timing,
        }
    }
}

// ── curve algebra ─────────────────────────────────────────────────────────────

/// A curve sample and its first two derivatives by the cycle fraction.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Curve {
    value: f64,
    d_cycle: f64,
    dd_cycle: f64,
}

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    value.max(minimum).min(maximum)
}

fn finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

fn default_seconds(sport: Sport) -> f64 {
    match sport {
        Sport::Bike => 60.0 / 80.0,
        Sport::Skierg => 60.0 / 32.0,
        Sport::Rower => 60.0 / 28.0,
    }
}

fn default_drive_fraction(sport: Sport) -> f64 {
    match sport {
        Sport::Bike => 0.5,
        Sport::Skierg => crate::replay::stroke_model::SKIERG_POLING_SHARE,
        Sport::Rower => 0.38,
    }
}

/// Returns the flat value of a ramp at or out of the ends of `start..end`: 0
/// before, 1 after. Returns `None` in the ramp.
fn ramp_end(cycle: f64, start: f64, end: f64) -> Option<Curve> {
    let value = if cycle <= start + CURVE_BOUNDARY_EPSILON {
        0.0
    } else if cycle >= end - CURVE_BOUNDARY_EPSILON {
        1.0
    } else {
        return None;
    };
    Some(Curve {
        value,
        d_cycle: 0.0,
        dd_cycle: 0.0,
    })
}

/// A quintic smootherstep with its derivatives. It is C2-flat at the two ends.
fn quintic_ramp(cycle: f64, start: f64, end: f64) -> Curve {
    if let Some(flat) = ramp_end(cycle, start, end) {
        return flat;
    }
    let span = (end - start).max(1e-6);
    let u = (cycle - start) / span;
    let u2 = u * u;
    let u3 = u2 * u;
    let u4 = u3 * u;
    let u5 = u4 * u;
    let derivative = 30.0 * u2 * (u - 1.0) * (u - 1.0);
    let second_derivative = 120.0 * u3 - 180.0 * u2 + 60.0 * u;
    Curve {
        value: 6.0 * u5 - 15.0 * u4 + 10.0 * u3,
        d_cycle: derivative / span,
        dd_cycle: second_derivative / (span * span),
    }
}

/// A C2-flat ramp with an almost constant rate in the middle. A smootherstep
/// has a larger peak there.
fn cruise_ramp(cycle: f64, start: f64, end: f64) -> Curve {
    if let Some(flat) = ramp_end(cycle, start, end) {
        return flat;
    }
    let span = (end - start).max(1e-6);
    let ease_span = span * 0.15;
    let cruise_velocity = 1.0 / (span - ease_span);
    let elapsed = cycle - start;
    // The rate, acceleration and distance of the eased end.
    let sample_edge = |u: f64| {
        let u2 = u * u;
        let u3 = u2 * u;
        let u4 = u3 * u;
        let u5 = u4 * u;
        let u6 = u5 * u;
        (
            6.0 * u5 - 15.0 * u4 + 10.0 * u3,
            30.0 * u2 * (u - 1.0) * (u - 1.0),
            u6 - 3.0 * u5 + 2.5 * u4,
        )
    };
    if elapsed < ease_span {
        let (velocity, acceleration, distance) = sample_edge(elapsed / ease_span);
        Curve {
            value: cruise_velocity * ease_span * distance,
            d_cycle: cruise_velocity * velocity,
            dd_cycle: (cruise_velocity * acceleration) / ease_span,
        }
    } else if elapsed > span - ease_span {
        let (velocity, acceleration, distance) = sample_edge((span - elapsed) / ease_span);
        Curve {
            value: 1.0 - cruise_velocity * ease_span * distance,
            d_cycle: cruise_velocity * velocity,
            dd_cycle: (-cruise_velocity * acceleration) / ease_span,
        }
    } else {
        Curve {
            value: cruise_velocity * (elapsed - ease_span * 0.5),
            d_cycle: cruise_velocity,
            dd_cycle: 0.0,
        }
    }
}

fn constant(value: f64) -> Curve {
    Curve {
        value,
        d_cycle: 0.0,
        dd_cycle: 0.0,
    }
}

fn add2(a: &Curve, b: &Curve) -> Curve {
    Curve {
        value: a.value + b.value,
        d_cycle: a.d_cycle + b.d_cycle,
        dd_cycle: a.dd_cycle + b.dd_cycle,
    }
}

fn add3(a: &Curve, b: &Curve, c: &Curve) -> Curve {
    Curve {
        value: a.value + b.value + c.value,
        d_cycle: a.d_cycle + b.d_cycle + c.d_cycle,
        dd_cycle: a.dd_cycle + b.dd_cycle + c.dd_cycle,
    }
}

fn scale(sample: &Curve, amount: f64) -> Curve {
    Curve {
        value: sample.value * amount,
        d_cycle: sample.d_cycle * amount,
        dd_cycle: sample.dd_cycle * amount,
    }
}

fn invert(sample: &Curve) -> Curve {
    Curve {
        value: 1.0 - sample.value,
        d_cycle: -sample.d_cycle,
        dd_cycle: -sample.dd_cycle,
    }
}

fn multiply(first: &Curve, second: &Curve) -> Curve {
    Curve {
        value: first.value * second.value,
        d_cycle: first.d_cycle * second.value + first.value * second.d_cycle,
        dd_cycle: first.dd_cycle * second.value
            + 2.0 * first.d_cycle * second.d_cycle
            + first.value * second.dd_cycle,
    }
}

/// A C2 rise, plateau and fall in one cycle.
fn pulse(cycle: f64, rise_start: f64, rise_end: f64, fall_start: f64, fall_end: f64) -> Curve {
    let up = quintic_ramp(cycle, rise_start, rise_end);
    let down = quintic_ramp(cycle, fall_start, fall_end);
    add2(&up, &scale(&down, -1.0))
}

/// A C2 bell that is flat at the two ends.
fn bump(cycle: f64, start: f64, end: f64) -> Curve {
    let ramp = quintic_ramp(cycle, start, end);
    Curve {
        value: 4.0 * ramp.value * (1.0 - ramp.value),
        d_cycle: 4.0 * ramp.d_cycle * (1.0 - 2.0 * ramp.value),
        dd_cycle: 4.0
            * (ramp.dd_cycle * (1.0 - 2.0 * ramp.value) - 2.0 * ramp.d_cycle * ramp.d_cycle),
    }
}

fn sine(cycle: f64, phase_offset: f64) -> Curve {
    let angle = cycle * TAU + phase_offset;
    let sin = angle.sin();
    let cos = angle.cos();
    Curve {
        value: sin,
        d_cycle: cos * TAU,
        dd_cycle: -sin * TAU * TAU,
    }
}

fn cosine(cycle: f64, phase_offset: f64) -> Curve {
    sine(cycle, phase_offset + std::f64::consts::FRAC_PI_2)
}

fn to_channel(sample: &Curve, timing: &MotionTiming) -> MotionChannel {
    let cycles_per_second = 1.0 / timing.seconds_per_cycle;
    MotionChannel {
        value: sample.value,
        velocity: sample.d_cycle * cycles_per_second,
        acceleration: sample.dd_cycle * cycles_per_second * cycles_per_second,
    }
}

fn timing_for(sport: Sport, pose: &StrokePose) -> MotionTiming {
    let fallback_cycle = clamp(finite(pose.cycle_frac, 0.0), 0.0, 0.999_999);
    let source_phase = finite(pose.phase, fallback_cycle * TAU);
    let raw_cycle = source_phase / TAU;
    let cycle = ((raw_cycle % 1.0) + 1.0) % 1.0;
    let seconds_per_cycle = clamp(
        finite(pose.stroke_seconds, default_seconds(sport)),
        0.2,
        12.0,
    );
    let (drive_lo, drive_hi) = if sport == Sport::Bike {
        (0.5, 0.5)
    } else {
        (0.26, 0.48)
    };
    let drive_fraction = clamp(
        finite(pose.drive_frac, default_drive_fraction(sport)),
        drive_lo,
        drive_hi,
    );
    let in_drive = cycle < drive_fraction;
    MotionTiming {
        cycle_index: raw_cycle.floor() as i64,
        cycle,
        phase: cycle * TAU,
        seconds_per_cycle,
        phase_velocity: TAU / seconds_per_cycle,
        phase_acceleration: 0.0,
        drive_fraction,
        drive_progress: if in_drive {
            cycle / drive_fraction
        } else {
            1.0
        },
        recovery_progress: if in_drive {
            0.0
        } else {
            (cycle - drive_fraction) / (1.0 - drive_fraction)
        },
    }
}

fn centered(sample: &Curve) -> Curve {
    add2(&scale(sample, 2.0), &constant(-1.0))
}

fn intensity_scale(pose: &StrokePose) -> f64 {
    0.88 + clamp(finite(pose.intensity, 0.5), 0.0, 1.0) * 0.12
}

fn sample_rower(timing: &MotionTiming, pose: &StrokePose) -> RowerMotionGraph {
    let cycle = timing.cycle;
    let drive = timing.drive_fraction;
    let recovery = 1.0 - drive;

    // The ranges overlap. In the recovery, the hands go first, then the
    // body, then the seat.
    let legs = pulse(cycle, 0.0, drive * 0.56, drive + recovery * 0.34, 1.0);
    let torso = pulse(
        cycle,
        drive * 0.3,
        drive * 0.8,
        drive + recovery * 0.18,
        drive + recovery * 0.58,
    );
    // The draw window is the one rate profile of the arm pull. Do not add
    // easing to it. In the recovery, the hands go away in 16 % of it, thus
    // they leave the body before the tap-down lowers them (hero-fit).
    let arms = add2(
        &cruise_ramp(cycle, drive * 0.68, drive * 0.995),
        &scale(&quintic_ramp(cycle, drive, drive + recovery * 0.16), -1.0),
    );
    let handle = add3(
        &scale(&legs, 0.42),
        &scale(&torso, 0.32),
        &scale(&arms, 0.26),
    );
    let shoulders = add2(&scale(&torso, 0.45), &scale(&arms, 0.55));
    // The blade stays in the water through the full drive and goes in again
    // late in the recovery. Thus the contact stays C2.
    let drive_blade_water = pulse(cycle, -drive * 0.1, 0.0, drive, drive + recovery * 0.14);
    let pre_catch_blade_water = quintic_ramp(cycle, drive + recovery * 0.90, 1.0);
    let blade_water = add2(&drive_blade_water, &pre_catch_blade_water);
    let blade_feather = pulse(
        cycle,
        drive + recovery * 0.07,
        drive + recovery * 0.19,
        drive + recovery * 0.75,
        1.0,
    );
    let foot_pressure = pulse(
        cycle,
        drive * 0.02,
        drive * 0.17,
        drive * 0.63,
        drive * 0.86,
    );
    let oarlock_load = multiply(&blade_water, &foot_pressure);
    let vertical = add2(
        &scale(&centered(&legs), 0.1),
        &scale(&centered(&torso), 0.055),
    );
    let head_bob = add2(&scale(&centered(&handle), 0.09), &scale(&vertical, 0.22));
    let effort = intensity_scale(pose);

    let seat_travel = to_channel(&legs, timing);
    RowerMotionGraph {
        timing: *timing,
        body: RowerBodyChannels {
            pelvis_travel: seat_travel,
            leg_extension: seat_travel,
            seat_travel,
            torso_swing: to_channel(&torso, timing),
            spine_hinge: to_channel(&torso, timing),
            torso_reach: to_channel(&invert(&torso), timing),
            arm_draw: to_channel(&arms, timing),
            shoulder_set: to_channel(&shoulders, timing),
            handle_travel: to_channel(&handle, timing),
            head_bob: to_channel(&head_bob, timing),
        },
        contacts: RowerContactChannels {
            foot_pressure: to_channel(&foot_pressure, timing),
            handle_grip: to_channel(&constant(1.0), timing),
            blade_water: to_channel(&blade_water, timing),
            blade_feather: to_channel(&blade_feather, timing),
            oarlock_load: to_channel(&oarlock_load, timing),
        },
        accents: RowerAccents {
            surge: to_channel(&scale(&centered(&handle), effort), timing),
            vertical: to_channel(&scale(&vertical, effort), timing),
        },
    }
}

fn sample_skier(timing: &MotionTiming, pose: &StrokePose) -> SkierMotionGraph {
    let cycle = timing.cycle;
    // Forward to the pole-off, then back.
    let pole_sweep = add2(
        &cruise_ramp(cycle, 0.0, SKI_POLE_OFF_CYCLE),
        &scale(&quintic_ramp(cycle, SKI_POLE_OFF_CYCLE, 1.0), -1.0),
    );
    let rebound = bump(cycle, 0.32, 0.9);
    let effort = intensity_scale(pose);
    SkierMotionGraph {
        timing: *timing,
        accents: SkierAccents {
            surge: to_channel(&scale(&pole_sweep, effort), timing),
            rebound: to_channel(&rebound, timing),
        },
    }
}

fn circular_at(timing: &MotionTiming, phase_offset: f64) -> CircularMotion {
    let unwrapped = timing.phase + phase_offset;
    CircularMotion {
        angle: ((unwrapped % TAU) + TAU) % TAU,
        sin: unwrapped.sin(),
        cos: unwrapped.cos(),
        angular_velocity: timing.phase_velocity,
        angular_acceleration: timing.phase_acceleration,
    }
}

fn pedal_at(timing: &MotionTiming, phase_offset: f64) -> PedalMotion {
    let rotation = circular_at(timing, phase_offset);
    let sine_wave = sine(timing.cycle, phase_offset);
    let cosine_wave = cosine(timing.cycle, phase_offset);
    let extension = add2(&constant(0.5), &scale(&cosine_wave, 0.5));
    let downstroke = add2(&constant(0.5), &scale(&sine_wave, 0.5));
    // The square is smooth at zero load. `max(0, sin)` has a kink.
    let drive = multiply(&downstroke, &downstroke);
    let ankle = add2(&scale(&sine_wave, 0.44), &scale(&cosine_wave, -0.11));
    let leg_extension = to_channel(&extension, timing);
    PedalMotion {
        rotation,
        leg_extension,
        knee_lift: to_channel(&invert(&extension), timing),
        ankle_flex: to_channel(&ankle, timing),
        drive: to_channel(&drive, timing),
        pedal_lock: to_channel(&constant(1.0), timing),
    }
}

fn sample_bike(timing: &MotionTiming) -> BikeMotionGraph {
    let sine_wave = sine(timing.cycle, 0.0);
    // The analytic double angle keeps the derivatives continuous at the
    // cycle boundary.
    let double_angle = timing.cycle * TAU * 2.0;
    let hip_rock = Curve {
        value: double_angle.sin() * 0.14,
        d_cycle: double_angle.cos() * TAU * 2.0 * 0.14,
        dd_cycle: -double_angle.sin() * TAU * TAU * 4.0 * 0.14,
    };
    let torso_sway = scale(&sine_wave, 0.22);
    let spine_lean = scale(&cosine(timing.cycle, 0.0), 0.065);
    let shoulders = scale(&torso_sway, -0.62);
    let head_stabilization = scale(
        &add2(&scale(&torso_sway, -1.0), &scale(&hip_rock, -0.25)),
        0.32,
    );

    let hip_rock_channel = to_channel(&hip_rock, timing);
    BikeMotionGraph {
        timing: *timing,
        crank: circular_at(timing, 0.0),
        body: BikeBodyChannels {
            torso_sway: to_channel(&torso_sway, timing),
            hip_rock: hip_rock_channel,
            pelvis_rock: hip_rock_channel,
            spine_lean: to_channel(&spine_lean, timing),
            shoulder_counter_rotation: to_channel(&shoulders, timing),
            head_stabilization: to_channel(&head_stabilization, timing),
        },
        left_pedal: pedal_at(timing, 0.0),
        right_pedal: pedal_at(timing, std::f64::consts::PI),
        contacts: BikeContactChannels {
            handlebar_grip: to_channel(&constant(1.0), timing),
            saddle_contact: to_channel(&constant(1.0), timing),
        },
    }
}

/// Samples the motion graph for a pose.
#[must_use]
pub fn sample_motion_graph(sport: Sport, pose: &StrokePose) -> ReplayMotionGraph {
    let timing = timing_for(sport, pose);
    match sport {
        Sport::Skierg => ReplayMotionGraph::Skierg(sample_skier(&timing, pose)),
        Sport::Bike => ReplayMotionGraph::Bike(sample_bike(&timing)),
        Sport::Rower => ReplayMotionGraph::Rower(sample_rower(&timing, pose)),
    }
}

#[must_use]
pub(crate) fn sample_rower_motion_graph(pose: &StrokePose) -> RowerMotionGraph {
    sample_rower(&timing_for(Sport::Rower, pose), pose)
}

/// Samples the SkiErg graph.
#[cfg(test)]
fn sample_skier_motion_graph(pose: &StrokePose) -> SkierMotionGraph {
    sample_skier(&timing_for(Sport::Skierg, pose), pose)
}

#[must_use]
pub(crate) fn sample_bike_motion_graph(pose: &StrokePose) -> BikeMotionGraph {
    sample_bike(&timing_for(Sport::Bike, pose))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(sport: Sport, cycle: f64, intensity: f64) -> StrokePose {
        StrokePose {
            index: 0,
            phase: cycle * TAU,
            warped_phase: cycle * TAU,
            cycle_frac: cycle,
            drive_frac: default_drive_fraction(sport),
            drive: cycle < default_drive_fraction(sport),
            drive_progress: 0.0,
            recovery_progress: 0.0,
            stroke_seconds: 2.0,
            stroke_meters: 10.0,
            blend_meters: 10.0,
            rate: 30.0,
            watts: 200.0,
            intensity,
            amplitude: 1.0,
            fatigue: 0.0,
            real: true,
        }
    }

    #[test]
    fn timing_sanitises_the_pose() {
        let t = timing_for(Sport::Rower, &pose(Sport::Rower, 0.25, 0.5));
        assert_eq!(t.cycle_index, 0);
        assert!((t.cycle - 0.25).abs() < 1e-12);
        assert!((t.phase - 0.25 * TAU).abs() < 1e-12);
        assert!((t.seconds_per_cycle - 2.0).abs() < 1e-12);
        assert!((t.phase_velocity - TAU / 2.0).abs() < 1e-12);
        assert_eq!(t.phase_acceleration, 0.0);
        assert!((t.drive_fraction - 0.38).abs() < 1e-12);

        // The drive fraction clamps to the authored range.
        let mut p = pose(Sport::Rower, 0.0, 0.5);
        p.drive_frac = 0.9;
        p.stroke_seconds = 99.0; // clamps to 12 s
        let clamped = timing_for(Sport::Rower, &p);
        assert!((clamped.drive_fraction - 0.48).abs() < 1e-12);
        assert!((clamped.seconds_per_cycle - 12.0).abs() < 1e-12);

        let mut bike = pose(Sport::Bike, 0.0, 0.5);
        bike.drive_frac = 0.3;
        let bike_timing = timing_for(Sport::Bike, &bike);
        assert_eq!(bike_timing.drive_fraction, 0.5);
    }

    #[test]
    fn rower_sequences_legs_body_arms() {
        // In the middle of the drive: legs, then torso, then arms.
        let graph = sample_rower_motion_graph(&pose(Sport::Rower, 0.2, 0.5));
        assert!(graph.body.leg_extension.value > graph.body.torso_swing.value);
        assert!(graph.body.torso_swing.value >= graph.body.arm_draw.value);
        assert_eq!(graph.body.seat_travel, graph.body.pelvis_travel);
        assert_eq!(graph.body.seat_travel, graph.body.leg_extension);
        assert_eq!(graph.body.torso_swing, graph.body.spine_hinge);
        assert_eq!(
            graph.body.torso_reach.value,
            1.0 - graph.body.spine_hinge.value
        );
        assert_eq!(graph.contacts.handle_grip.value, 1.0);
        assert_eq!(graph.contacts.handle_grip.velocity, 0.0);
    }

    #[test]
    fn rower_blade_is_wet_through_the_drive() {
        let catch = sample_rower_motion_graph(&pose(Sport::Rower, 0.0, 0.5));
        assert!((catch.contacts.blade_water.value - 1.0).abs() < 1e-9);
        let mid_drive = sample_rower_motion_graph(&pose(Sport::Rower, 0.25, 0.5));
        assert!((mid_drive.contacts.blade_water.value - 1.0).abs() < 1e-9);
        let mid_recovery = sample_rower_motion_graph(&pose(Sport::Rower, 0.75, 0.5));
        assert!(mid_recovery.contacts.blade_water.value < 0.5);
    }

    /// The rebound starts at 0.32 of the cycle, thus it is 0 in the push.
    #[test]
    fn skier_surges_through_the_push_and_rebounds_in_the_recovery() {
        let push = sample_skier_motion_graph(&pose(Sport::Skierg, 0.2, 0.5));
        let recovery = sample_skier_motion_graph(&pose(Sport::Skierg, 0.7, 0.5));
        assert!(push.accents.surge.value > recovery.accents.surge.value);
        assert!(push.accents.rebound.value.abs() < 1e-12);
        assert!(recovery.accents.rebound.value > 0.0);
        let hard = sample_skier_motion_graph(&pose(Sport::Skierg, 0.2, 1.0));
        assert!(hard.accents.surge.value > push.accents.surge.value);
    }

    #[test]
    fn bike_pedals_are_phase_opposed() {
        let graph = sample_bike_motion_graph(&pose(Sport::Bike, 0.1, 0.5));
        assert!(
            ((graph.left_pedal.rotation.angle - graph.right_pedal.rotation.angle).abs()
                - std::f64::consts::PI)
                .abs()
                < 1e-9
        );
        assert!((graph.left_pedal.rotation.sin + graph.right_pedal.rotation.sin).abs() < 1e-9);
        assert_eq!(graph.crank.angle, graph.left_pedal.rotation.angle);
        // The hip rock has two times the cycle frequency.
        let a = sample_bike_motion_graph(&pose(Sport::Bike, 0.0, 0.5));
        let half = sample_bike_motion_graph(&pose(Sport::Bike, 0.5, 0.5));
        assert!((a.body.hip_rock.value - half.body.hip_rock.value).abs() < 1e-9);
        assert!((a.body.torso_sway.value + half.body.torso_sway.value).abs() < 1e-9);
    }

    #[test]
    fn intensity_only_scales_accents() {
        let low = sample_rower_motion_graph(&pose(Sport::Rower, 0.3, 0.0));
        let high = sample_rower_motion_graph(&pose(Sport::Rower, 0.3, 1.0));
        assert!(high.accents.surge.value > low.accents.surge.value);
        assert_eq!(low.body.seat_travel, high.body.seat_travel);
        assert_eq!(low.contacts.blade_water, high.contacts.blade_water);
    }

    #[test]
    fn channels_are_c2_across_the_cycle_seam() {
        // Near the catch (cycle 1⁻ and 0⁺).
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let before = sample_motion_graph(sport, &pose(sport, 0.9999, 0.5));
            let after = sample_motion_graph(sport, &pose(sport, 0.0001, 0.5));
            let (b, a) = match (before, after) {
                (ReplayMotionGraph::Rower(b), ReplayMotionGraph::Rower(a)) => {
                    (b.body.handle_travel, a.body.handle_travel)
                }
                (ReplayMotionGraph::Skierg(b), ReplayMotionGraph::Skierg(a)) => {
                    (b.accents.surge, a.accents.surge)
                }
                (ReplayMotionGraph::Bike(b), ReplayMotionGraph::Bike(a)) => {
                    (b.body.torso_sway, a.body.torso_sway)
                }
                _ => unreachable!("matching variants"),
            };
            assert!(
                (b.value - a.value).abs() < 0.05,
                "{sport:?}: value seam {b:?} {a:?}"
            );
            assert!(
                (b.velocity - a.velocity).abs() < 2.0,
                "{sport:?}: velocity seam {b:?} {a:?}"
            );
        }
    }

    #[test]
    fn the_ski_accent_landmark_is_stable() {
        assert_eq!(SKI_POLE_OFF_CYCLE, 0.29);
    }
}
