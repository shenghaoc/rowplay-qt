// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored motion graph.
//!
//! `sample_motion_graph` is a pure function of a [`StrokePose`]. Each transition
//! has a C2-continuous envelope.

use crate::models::Sport;
use crate::replay::row_equipment::rower_rest_blade_water;
use crate::replay::stroke_model::{StrokePose, drive_fraction};

const TAU: f64 = std::f64::consts::TAU;
/// The tolerance at a curve landmark, for phase round-off.
const CURVE_BOUNDARY_EPSILON: f64 = 1e-12;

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
    /// In rad/s². It is 0 for a pose with no clock
    /// ([`StrokePose::clock`]).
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

/// The time window of a body segment, as parts of the drive or the recovery.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Segment {
    start: f64,
    end: f64,
    speed: Speed,
}

/// The shape of the speed of a segment.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Speed {
    /// A [`late_ramp`] with the exponent that puts the peak at the published
    /// time.
    Late(f64),
    /// An [`edged_ramp`] with its `rise` and `fall`, fitted to a published
    /// speed curve.
    Edged(f64, f64),
}

impl Segment {
    const fn new(start: f64, end: f64, speed: Speed) -> Self {
        Segment { start, end, speed }
    }

    /// The ramp in the phase of the stroke that starts at `from` and has the
    /// length `span`, in cycles.
    fn ramp(&self, cycle: f64, from: f64, span: f64) -> Curve {
        let (start, end) = (from + span * self.start, from + span * self.end);
        match self.speed {
            Speed::Edged(rise, fall) => edged_ramp(cycle, start, end, rise, fall),
            Speed::Late(p) => late_ramp(cycle, start, end, p),
        }
    }
}

// The sequence of a single sculler, from Kleshnev, *Rowing Biomechanics
// Newsletter* (RBN), in parts of the drive time and the recovery time. No
// table of these times is published.
//
// - Legs and trunk: RBN 2012/05 (No 134), p. 5, Figure 2, two men's singles
//   at 32.5 spm. The speed curves are vector lines in the file, thus they
//   are measured, not read by eye. Each curve is divided by its travel, and
//   the segment fits the mean of the two. The trunk drive has its peak at
//   0.615 and its end at 0.93.
// - Arms: RBN 2007/09 (No 78), p. 11, one single at 35 spm, read off a graph
//   in parts of the handle travel (0.08, 0.84 and 1; recovery peak 0.24).
//   The time `t` of a travel part `x` is that of a half sine,
//   `x = (1 − cos πt) / 2`.
// - The legs move at the catch: 0.37 of their mean drive speed in the
//   figure. The drive of the legs thus starts before the catch, at the end
//   of the recovery, and the two legs segments are fitted together, through
//   the catch: before it the speed of the legs is that of the return less
//   that of the next drive. The fit is of the mean of the two scullers only
//   (root mean square 0.079 of the 22 tenths, against 0.134 for two
//   segments that both stop at the catch). The handle then turns 0.02 of
//   the drive before the catch, 0.019 s at 34.7 spm, with the legs at 0.04 %
//   of their travel.
// - No source: the end of the arms in the recovery.
// - The hands go away at the published speed, thus they are still near the
//   body when the trunk starts to swing. The blade stays low until they are
//   clear of it ([`BLADE_EXIT`]).
const LEGS_DRIVE: Segment = Segment::new(-0.0479, 0.7956, Speed::Edged(0.2503, 0.5998));

/// The part of their drive travel that the legs have made at the part
/// `part` of the drive, negative before the catch: 0 before
/// their start, 1 at the finish.
pub(crate) fn legs_drive(part: f64) -> f64 {
    LEGS_DRIVE.ramp(part, 0.0, 1.0).value
}
const TRUNK_DRIVE: Segment = Segment::new(0.0, 0.93, Speed::Late(1.4974));
const ARMS_DRIVE: Segment = Segment::new(0.18, 1.0, Speed::Late(1.6016));
const LEGS_RETURN: Segment = Segment::new(0.1957, 1.0, Speed::Edged(0.6368, 0.2332));
const TRUNK_RETURN: Segment = Segment::new(0.0, 1.0, Speed::Edged(0.25, 0.65));
const ARMS_RETURN: Segment = Segment::new(0.0, 0.60, Speed::Late(1.1172));

/// The parts of the handle travel from the legs, the trunk and the arms:
/// 34.1, 27.4 and 39.0 % (RBN 2010/08, No 113, p. 12, Table 2, men's
/// sculling), divided by their sum.
const HANDLE_SHARES: [f64; 3] = [0.341 / 1.005, 0.274 / 1.005, 0.390 / 1.005];

/// The part of the drive time in which the centre of the blade is below the
/// water in real sculling. Kleshnev 2007 (ISBS, "Temporal analysis of stroke
/// cycle in rowing", Tables 1 and 2): the entry takes 10.4 ± 1.9 % of the
/// drive and the exit 15.5 ± 3.4 %, and neither follows the stroke rate.
///
/// The drawn blade has the entry ([`BLADE_ENTRY`]). It does not have the
/// exit ([`BLADE_EXIT`]).
pub const BLADE_CENTRE_WET: (f64, f64) = (0.104, 0.845);

/// The ramp of the blade into the water, in parts of the drive time.
///
/// The centre of the blade crosses the water at the first time of
/// [`BLADE_CENTRE_WET`]. The blade is at its full depth at
/// `0.104·√(10.0 / 4.1) = 0.162`. The ratio is that of the oar angles to
/// the full depth and to the surface (RBN 2009/10, No 103, p. 14, 6,600
/// samples of sculling). The root is there because the oar starts from rest
/// at its reversal.
///
/// The start of the ramp follows from these two times and
/// [`BLADE_SURFACE`]: `(0.104 − 0.4577 · 0.162) / (1 − 0.4577) = 0.055`.
/// Thus the blade is at its recovery height at the catch, and the hands are
/// 8.5 cm lower there than in the middle of the drive.
const BLADE_ENTRY: (f64, f64) = (
    (BLADE_CENTRE_WET.0 - BLADE_SURFACE * BLADE_DEEP) / (1.0 - BLADE_SURFACE),
    BLADE_DEEP,
);
/// See [`BLADE_ENTRY`].
const BLADE_DEEP: f64 = 0.162;

/// The ramp of the blade out of the water, in parts of the recovery time.
/// No source: it is fitted to this athlete in this boat with
/// `cargo xtask hero-fit`.
///
/// The published exit cannot be drawn. In real sculling the blade starts to
/// come up at `1 − 0.155·√(18.5 / 6.5) = 0.739` of the drive and its centre
/// leaves the water at 0.845 ([`BLADE_CENTRE_WET`]), while the oar has 6.5°
/// more to go. A blade at its recovery height holds the hands 8.5 cm lower.
/// At that height the abdomen of this athlete is where the hands are at the
/// finish: with the published exit they go as far as 7.7 cm into the trunk
/// (hero-fit: 216 triangles at step 1025). A draw that stops short of the
/// trunk at that height has a finish angle of 36° to 38°, against 43.5 ±
/// 2.3° (Holt et al. 2020), and the arc from the catch is then 93.5°, 1.6
/// standard deviations short at each end. The pose keeps the published
/// finish angle and loses the published exit.
///
/// Thus the blade stays down until the hands are away from the body, at the
/// published speed of the hands. It starts up at 0.10 of the recovery and is
/// clear at 0.33, when that speed has its peak. A ramp from 0.08 to 0.30
/// puts the hands into the trunk (30 triangles).
const BLADE_EXIT: (f64, f64) = (0.10, 0.33);
/// The part of a quintic ramp at which the centre of the blade is at the
/// water: the ramp is then at `0.08 / (0.08 + 0.11) = 0.421` of the way from
/// the clearance to the depth of [`super::row_equipment::rower_blade_height`],
/// which a quintic ramp reaches at 0.4577 of its time (0.5423 on its way
/// down).
const BLADE_SURFACE: f64 = 0.4577;

/// The time to turn the blade square before the catch, and flat after it
/// leaves the water (s). RBN 2012/10 (No 139), p. 10, one men's single. The
/// times do not follow the stroke rate.
const SQUARING_SECONDS: f64 = 0.35;
const FEATHERING_SECONDS: f64 = 0.25;

/// A C2-flat ramp with its peak speed after the middle: the smootherstep of
/// `u^p`.
fn late_ramp(cycle: f64, start: f64, end: f64, p: f64) -> Curve {
    if let Some(flat) = ramp_end(cycle, start, end) {
        return flat;
    }
    let span = (end - start).max(1e-6);
    let u = (cycle - start) / span;
    let rate = p * u.powf(p - 1.0);
    let rate2 = p * (p - 1.0) * u.powf(p - 2.0);
    let outer = quintic_ramp(u.powf(p), 0.0, 1.0);
    Curve {
        value: outer.value,
        d_cycle: outer.d_cycle * rate / span,
        dd_cycle: (outer.dd_cycle * rate * rate + outer.d_cycle * rate2) / (span * span),
    }
}

/// A C2-flat ramp with a constant rate between two eased ends. `rise` and
/// `fall` are the parts of the ramp that the ends take.
fn edged_ramp(cycle: f64, start: f64, end: f64, rise: f64, fall: f64) -> Curve {
    if let Some(flat) = ramp_end(cycle, start, end) {
        return flat;
    }
    let span = (end - start).max(1e-6);
    let (rise_span, fall_span) = (span * rise, span * fall);
    let cruise_velocity = 1.0 / (span - 0.5 * (rise_span + fall_span));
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
    if elapsed < rise_span {
        let (velocity, acceleration, distance) = sample_edge(elapsed / rise_span);
        Curve {
            value: cruise_velocity * rise_span * distance,
            d_cycle: cruise_velocity * velocity,
            dd_cycle: (cruise_velocity * acceleration) / rise_span,
        }
    } else if elapsed > span - fall_span {
        let (velocity, acceleration, distance) = sample_edge((span - elapsed) / fall_span);
        Curve {
            value: 1.0 - cruise_velocity * fall_span * distance,
            d_cycle: cruise_velocity * velocity,
            dd_cycle: (-cruise_velocity * acceleration) / fall_span,
        }
    } else {
        Curve {
            value: cruise_velocity * (elapsed - rise_span * 0.5),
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

/// The chain rule: the curve is a function of the cycle, and the cycle is
/// a function of the time with the speed and the acceleration of `timing`.
fn to_channel(sample: &Curve, timing: &MotionTiming) -> MotionChannel {
    let cycles_per_second = timing.phase_velocity / TAU;
    MotionChannel {
        value: sample.value,
        velocity: sample.d_cycle * cycles_per_second,
        acceleration: sample.dd_cycle * cycles_per_second * cycles_per_second
            + sample.d_cycle * timing.phase_acceleration / TAU,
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
        (0.2, 0.7)
    };
    let drive_share = clamp(
        finite(pose.drive_frac, drive_fraction(sport, f64::NAN)),
        drive_lo,
        drive_hi,
    );
    let in_drive = cycle < drive_share;
    let cycle_speed = pose
        .glide
        .map(|glide| (glide.cycles_per_second, glide.cycles_per_second_rate))
        .or_else(|| {
            pose.clock
                .map(|clock| (clock.cycles_per_second, clock.cycles_per_second_rate))
        });
    MotionTiming {
        cycle_index: raw_cycle.floor() as i64,
        cycle,
        phase: cycle * TAU,
        seconds_per_cycle,
        // The phase of a logged stroke has the speed of the replay clock,
        // and after the last row that of the glide. With neither it has the
        // one speed of the stroke duration.
        phase_velocity: TAU
            * cycle_speed.map_or(1.0 / seconds_per_cycle, |(speed, _)| finite(speed, 0.0)),
        phase_acceleration: TAU * cycle_speed.map_or(0.0, |(_, rate)| finite(rate, 0.0)),
        drive_fraction: drive_share,
        drive_progress: if in_drive { cycle / drive_share } else { 1.0 },
        recovery_progress: if in_drive {
            0.0
        } else {
            (cycle - drive_share) / (1.0 - drive_share)
        },
    }
}

fn centered(sample: &Curve) -> Curve {
    add2(&scale(sample, 2.0), &constant(-1.0))
}

fn intensity_scale(pose: &StrokePose) -> f64 {
    0.88 + clamp(finite(pose.intensity, 0.5), 0.0, 1.0) * 0.12
}

/// Returns the cycle at which the centre of the drawn blade goes into the
/// water and the cycle, in the same stroke, at which it leaves it.
fn blade_in_the_water(drive: f64) -> (f64, f64) {
    let recovery = 1.0 - drive;
    (
        drive * BLADE_CENTRE_WET.0,
        drive + recovery * (BLADE_EXIT.0 + (BLADE_EXIT.1 - BLADE_EXIT.0) * (1.0 - BLADE_SURFACE)),
    )
}

/// Returns the part of the cycle at which the blade of `sport` is out of
/// the water: the start of the feather on the RowErg, and the end of the
/// drive for the other sports.
pub(crate) fn blade_release(sport: Sport, drive: f64) -> f64 {
    if sport == Sport::Rower {
        blade_in_the_water(drive).1
    } else {
        drive
    }
}

fn sample_rower(timing: &MotionTiming, pose: &StrokePose) -> RowerMotionGraph {
    let cycle = timing.cycle;
    let drive = timing.drive_fraction;
    let recovery = 1.0 - drive;

    // The ranges overlap. In the recovery, the hands go first, then the
    // body, then the seat. A drive that starts before the catch starts in
    // the recovery before, one cycle earlier.
    let segment = |out: Segment, back: Segment| {
        add3(
            &out.ramp(cycle, 0.0, drive),
            &scale(&back.ramp(cycle, drive, recovery), -1.0),
            &out.ramp(cycle - 1.0, 0.0, drive),
        )
    };
    let legs = segment(LEGS_DRIVE, LEGS_RETURN);
    let torso = segment(TRUNK_DRIVE, TRUNK_RETURN);
    // The draw window is the one rate profile of the arm pull. Do not add
    // easing to it.
    let arms = segment(ARMS_DRIVE, ARMS_RETURN);
    let handle = add3(
        &scale(&legs, HANDLE_SHARES[0]),
        &scale(&torso, HANDLE_SHARES[1]),
        &scale(&arms, HANDLE_SHARES[2]),
    );
    let shoulders = add2(&scale(&torso, 0.45), &scale(&arms, 0.55));
    // The blade goes down after the catch, and comes up in the recovery,
    // when the hands are away from the body. In the first stroke after a
    // standing start it is down from the start line: the athlete sits at
    // the catch with the blades squared and buried, and the water holds
    // them (`travel::motion`). That stroke has no entry.
    let entry = if pose.from_rest {
        constant(1.0)
    } else {
        quintic_ramp(cycle, drive * BLADE_ENTRY.0, drive * BLADE_ENTRY.1)
    };
    let blade_water = add2(
        &entry,
        &scale(
            &quintic_ramp(
                cycle,
                drive + recovery * BLADE_EXIT.0,
                drive + recovery * BLADE_EXIT.1,
            ),
            -1.0,
        ),
    );
    // The feather takes a time and not a part of the stroke: it starts when
    // the centre of the blade leaves the water, and the blade is square at
    // the catch. At a very high rate it keeps one half of the time out of
    // the water.
    // On the replay clock the two times are elapsed seconds, and the
    // derivatives of the ramps are derivatives by the time.
    let blade_feather = if let Some(clock) = pose.clock {
        let in_the_air = clock.since_release + clock.to_catch;
        let longest = in_the_air.max(0.0) * 0.5;
        let turn = pulse(
            clock.since_release,
            0.0,
            FEATHERING_SECONDS.min(longest),
            in_the_air - SQUARING_SECONDS.min(longest),
            in_the_air,
        );
        MotionChannel {
            value: turn.value,
            velocity: turn.d_cycle,
            acceleration: turn.dd_cycle,
        }
    } else {
        let (_, out_of_water) = blade_in_the_water(drive);
        let longest = (1.0 - out_of_water) * 0.5;
        let turn = pulse(
            cycle,
            out_of_water,
            out_of_water + (FEATHERING_SECONDS / timing.seconds_per_cycle).min(longest),
            1.0 - (SQUARING_SECONDS / timing.seconds_per_cycle).min(longest),
            1.0,
        );
        to_channel(&turn, timing)
    };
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
    let arm_draw = to_channel(&arms, timing);
    let (blade_water, blade_feather) =
        rest_blades(pose, to_channel(&blade_water, timing), blade_feather);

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
            arm_draw,
            shoulder_set: to_channel(&shoulders, timing),
            handle_travel: to_channel(&handle, timing),
            head_bob: to_channel(&head_bob, timing),
        },
        contacts: RowerContactChannels {
            foot_pressure: to_channel(&foot_pressure, timing),
            handle_grip: to_channel(&constant(1.0), timing),
            blade_water,
            blade_feather,
            oarlock_load: to_channel(&oarlock_load, timing),
        },
        accents: RowerAccents {
            vertical: to_channel(&scale(&vertical, effort), timing),
        },
    }
}

/// Returns the blade channels with the rest of the pose.
///
/// - In the first stroke after a standing start the blades are squared and
///   buried from the start line ([`sample_rower`]): the channels of that
///   stroke come here with no entry.
/// - At rest ([`StrokePose::rest`]) the blades are feathered flat on the
///   water: the leaf is at the surface (`row_equipment::
///   rower_rest_blade_water`). The channels go there with the weight of the
///   rest. With the weight `w`, the channel `c` and the target `T`, the
///   value is `(1 − w)·c + w·T`, its rate `(1 − w)·c′ + w′·(T − c)` and the
///   rate of that `(1 − w)·c″ − 2·w′·c′ + w″·(T − c)`.
fn rest_blades(
    pose: &StrokePose,
    water: MotionChannel,
    feather: MotionChannel,
) -> (MotionChannel, MotionChannel) {
    let (weight, rate, rate_change) = (
        clamp(finite(pose.rest, 0.0), 0.0, 1.0),
        finite(pose.rest_rate, 0.0),
        finite(pose.rest_rate_change, 0.0),
    );
    if weight <= 0.0 && rate == 0.0 && rate_change == 0.0 {
        return (water, feather);
    }
    let towards = |channel: MotionChannel, target: f64| MotionChannel {
        value: channel.value + weight * (target - channel.value),
        velocity: (1.0 - weight) * channel.velocity + rate * (target - channel.value),
        acceleration: (1.0 - weight) * channel.acceleration - 2.0 * rate * channel.velocity
            + rate_change * (target - channel.value),
    };
    (
        towards(water, rower_rest_blade_water()),
        towards(feather, 1.0),
    )
}

fn sample_skier(timing: &MotionTiming) -> SkierMotionGraph {
    let cycle = timing.cycle;
    let rebound = bump(cycle, 0.32, 0.9);
    SkierMotionGraph {
        timing: *timing,
        accents: SkierAccents {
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
        Sport::Skierg => ReplayMotionGraph::Skierg(sample_skier(&timing)),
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
    sample_skier(&timing_for(Sport::Skierg, pose))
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
            clock: None,
            glide: None,
            index: 0,
            phase: cycle * TAU,
            warped_phase: cycle * TAU,
            cycle_frac: cycle,
            drive_frac: drive_fraction(sport, 30.0),
            drive: cycle < drive_fraction(sport, 30.0),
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
            rest: 0.0,
            rest_rate: 0.0,
            rest_rate_change: 0.0,
            from_rest: false,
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
        assert!((t.drive_fraction - 0.484_92).abs() < 1e-12);

        // The drive fraction clamps to a range with each published value.
        let mut p = pose(Sport::Rower, 0.0, 0.5);
        p.drive_frac = 0.9;
        p.stroke_seconds = 99.0; // clamps to 12 s
        let clamped = timing_for(Sport::Rower, &p);
        assert!((clamped.drive_fraction - 0.7).abs() < 1e-12);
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

    /// The centre of the blade goes into the water at the published time, at
    /// each stroke rate: 10.4 % of the drive. It leaves the water in the
    /// recovery, where `blade_in_the_water` says.
    #[test]
    fn the_blade_centre_goes_into_the_water_at_the_published_time() {
        use crate::replay::row_equipment::rower_blade_height;
        for rate in [18.0, 24.0, 30.0, 40.0] {
            let drive = drive_fraction(Sport::Rower, rate);
            let height = |cycle: f64| {
                let mut at = pose(Sport::Rower, cycle, 0.5);
                at.drive_frac = drive;
                at.stroke_seconds = 60.0 / rate;
                rower_blade_height(sample_rower_motion_graph(&at).contacts.blade_water.value)
            };
            let (into, out) = blade_in_the_water(drive);
            assert!((into / drive - 0.104).abs() < 1e-12);
            assert!(out > drive, "{rate} spm: {out}");
            for (cycle, sign) in [
                (0.0, 1.0),
                (into - 0.002, 1.0),
                (into + 0.002, -1.0),
                (drive * 0.5, -1.0),
                (drive, -1.0),
                (out - 0.002, -1.0),
                (out + 0.002, 1.0),
                (0.999, 1.0),
            ] {
                assert!(
                    height(cycle) * sign > 0.0,
                    "{rate} spm, {cycle}: {}",
                    height(cycle)
                );
            }
            assert!(height(into).abs() < 1e-3 && height(out).abs() < 1e-3);
            // The blade is at its recovery height at the catch and at its
            // full depth at 16.2 % of the drive.
            assert!((height(0.0) - 0.08).abs() < 1e-12);
            assert!((height(drive * 0.162) + 0.11).abs() < 1e-12);
        }
    }

    /// The speed of each segment is largest at the published time.
    #[test]
    fn each_segment_has_its_peak_speed_at_the_published_time() {
        for (segment, peak) in [
            (TRUNK_DRIVE, 0.615),
            (ARMS_DRIVE, 0.74),
            (ARMS_RETURN, 0.33),
        ] {
            let at = segment.ramp(peak, 0.0, 1.0);
            assert!(at.dd_cycle.abs() < 2e-2, "{segment:?}: {at:?}");
            for step in 0..=1000 {
                let here = f64::from(step) / 1000.0;
                let rate = segment.ramp(here, 0.0, 1.0).d_cycle;
                assert!((0.0..=at.d_cycle + 1e-6).contains(&rate));
            }
        }
    }

    /// The speed of the legs and the trunk agrees with RBN 2012/05, Figure 2:
    /// the mean of the two scullers at each tenth of the phase, with a travel
    /// of 1, through the catch. The legs are within 0.1 root mean square
    /// (0.075 in the drive and 0.083 in the return).
    #[test]
    fn the_legs_and_the_trunk_have_the_published_speed() {
        let published: [(Segment, [f64; 11], f64); 4] = [
            (
                LEGS_DRIVE,
                [
                    0.37, 1.70, 2.06, 2.02, 1.85, 1.34, 0.59, 0.04, 0.04, 0.07, 0.05,
                ],
                0.1,
            ),
            (
                TRUNK_DRIVE,
                [
                    0.17, 0.51, 0.54, 0.67, 1.14, 1.85, 2.35, 1.82, 0.72, 0.26, 0.04,
                ],
                0.35,
            ),
            (
                LEGS_RETURN,
                [
                    0.00, 0.00, 0.00, 0.13, 0.69, 1.46, 2.06, 2.29, 2.09, 1.23, 0.07,
                ],
                0.1,
            ),
            (
                TRUNK_RETURN,
                [
                    0.25, 0.71, 1.38, 1.82, 1.84, 1.46, 1.02, 0.72, 0.54, 0.29, 0.09,
                ],
                0.25,
            ),
        ];
        // The speed in the recovery is that of the return less that of a
        // drive that starts before the catch, in parts of the recovery: the
        // drive at the published 32.5 spm.
        let drive = drive_fraction(Sport::Rower, 32.5);
        let ratio = (1.0 - drive) / drive;
        let speed = |segment: Segment, at: f64| {
            let own = segment.ramp(at, 0.0, 1.0).d_cycle;
            match segment {
                LEGS_RETURN => own - LEGS_DRIVE.ramp((at - 1.0) * ratio, 0.0, 1.0).d_cycle * ratio,
                TRUNK_RETURN => {
                    own - TRUNK_DRIVE.ramp((at - 1.0) * ratio, 0.0, 1.0).d_cycle * ratio
                }
                _ => own,
            }
        };
        for (segment, speeds, limit) in published {
            let squares: f64 = (0..=10)
                .map(|at| speed(segment, f64::from(at) / 10.0))
                .zip(speeds)
                .map(|(here, there)| (here - there).powi(2))
                .sum();
            let error = (squares / 11.0).sqrt();
            assert!(error < limit, "{segment:?}: {error}");
            let peak = (0..=1000)
                .map(|at| speed(segment, f64::from(at) / 1000.0))
                .fold(0.0, f64::max);
            let highest = speeds.into_iter().fold(0.0, f64::max);
            assert!((peak - highest).abs() < 0.1, "{segment:?}: {peak}");
        }
    }

    /// The analytic derivatives agree with the values.
    #[test]
    fn the_rower_channels_have_the_correct_derivatives() {
        let step = 1e-5;
        for at in 1..400 {
            let cycle = f64::from(at) / 400.0;
            let sample = |here: f64| {
                let graph = sample_rower_motion_graph(&pose(Sport::Rower, here, 0.5));
                [
                    graph.body.leg_extension,
                    graph.body.torso_swing,
                    graph.body.arm_draw,
                    graph.contacts.blade_water,
                    graph.contacts.blade_feather,
                ]
            };
            let (before, here, after) = (sample(cycle - step), sample(cycle), sample(cycle + step));
            for channel in 0..here.len() {
                let seconds = 2.0 * step * 2.0;
                let velocity = (after[channel].value - before[channel].value) / seconds;
                let acceleration = (after[channel].velocity - before[channel].velocity) / seconds;
                assert!(
                    (velocity - here[channel].velocity).abs() < 1e-3,
                    "{cycle} {channel}"
                );
                assert!(
                    (acceleration - here[channel].acceleration).abs() < 0.2,
                    "{cycle} {channel}: {acceleration} {:?}",
                    here[channel]
                );
            }
        }
    }

    /// The feather takes 0.25 s and the squaring 0.35 s at each stroke rate
    /// up to 30 spm. At a higher rate the squaring takes at most one half of
    /// the time the blade is out of the water (0.31 s at 36 spm, 0.27 s at
    /// 40 spm), and the feather also.
    #[test]
    fn the_feather_times_do_not_follow_the_rate() {
        for rate in [20.0, 30.0, 36.0, 40.0] {
            let seconds = 60.0 / rate;
            let drive = drive_fraction(Sport::Rower, rate);
            let feather = |t: f64| {
                let mut at = pose(Sport::Rower, t / seconds, 0.5);
                at.drive_frac = drive;
                at.stroke_seconds = seconds;
                sample_rower_motion_graph(&at).contacts.blade_feather.value
            };
            let out = blade_in_the_water(drive).1 * seconds;
            let half = (seconds - out) * 0.5;
            let (feathering, squaring) = (0.25_f64.min(half), 0.35_f64.min(half));
            if rate <= 30.0 {
                assert_eq!((feathering, squaring), (0.25, 0.35), "{rate}");
            } else {
                assert!(squaring < 0.35 && squaring == half, "{rate}");
            }
            assert_eq!(feather(out), 0.0);
            assert!((feather(out + feathering * 0.5) - 0.5).abs() < 1e-9);
            assert!((feather(out + feathering) - 1.0).abs() < 1e-9);
            assert!((feather(seconds - squaring) - 1.0).abs() < 1e-9);
            assert!((feather(seconds - squaring * 0.5) - 0.5).abs() < 1e-9);
        }
    }

    /// The rebound starts at 0.32 of the cycle, thus it is 0 in the push.
    #[test]
    fn skier_rebounds_in_the_recovery() {
        let push = sample_skier_motion_graph(&pose(Sport::Skierg, 0.2, 0.5));
        let recovery = sample_skier_motion_graph(&pose(Sport::Skierg, 0.7, 0.5));
        assert!(push.accents.rebound.value.abs() < 1e-12);
        assert!(recovery.accents.rebound.value > 0.0);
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
        assert!(high.accents.vertical.value.abs() > low.accents.vertical.value.abs());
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
                    (b.accents.rebound, a.accents.rebound)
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
}
