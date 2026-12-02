// SPDX-License-Identifier: GPL-3.0-or-later
//! Hand orientation and wrist budgets (Phase 7): the port of the web's
//! grip-frame orientation (`orientHandToGripChannel`,
//! `refineGripSpinForWrist`, `refineGripTiltForWrist` in `handGrip.ts`) and
//! the V4 controller's swing–twist wrist budget (`constrainWristFrame` plus
//! the SkiErg twist-keep and pronation-share rules in
//! `renderer3dV4Motion.ts`).
//!
//! Everything here is pure quaternion maths over the grip channel the
//! [`crate::replay::hand_grip`] module owns: orienting reads the channel,
//! the refinements spend its free spin on wrist flatness, and the budget
//! pass redistributes excess axial rotation into the forearm instead of
//! corkscrewing the wrist. The rest-frame axes a solve needs come from the
//! V4 contract at runtime (T6 wires them); the fixture corpus pins the
//! budgets through the equipment half of `equipment_contact_parity`, and the
//! unit tests below re-express the web `handGrip.test.ts` orientation suite.
//! Evaluation order mirrors the web modules.

use crate::models::Sport;
use crate::replay::hand_grip::{
    HandFrame, Quat, Vec3, add_scaled, axis_angle, dot, hand_channel_centre,
    hand_curl_axis_thumbward, hand_long_axis, length, normalize, quat_inverse, quat_mul,
    quat_rotate, scale,
};

/// Wrist twist budget: pronation/supination share the wrist itself may carry
/// (rad, 75°). Beyond it rotation is redistributed into the forearm.
pub const WRIST_TWIST_BUDGET: f64 = 75.0 * std::f64::consts::PI / 180.0;
/// Wrist flexion/extension budget about the curl axis (rad, 150°).
pub const WRIST_FLEXION_BUDGET: f64 = 150.0 * std::f64::consts::PI / 180.0;
/// Wrist radial/ulnar deviation budget (rad, 150°).
pub const WRIST_DEVIATION_BUDGET: f64 = 150.0 * std::f64::consts::PI / 180.0;
/// SkiErg wrist twist keep-cap (rad, 30°): the ski clip's hands are authored
/// on the pole-grip branch, so the wrist keeps only this much and the
/// elbow-seam excess moves into shoulder internal rotation.
pub const SKI_WRIST_TWIST_KEEP: f64 = 30.0 * std::f64::consts::PI / 180.0;
/// Share of the residual SkiErg pronation carried as shoulder internal
/// rotation rather than forearm roll.
pub const SKI_PRONATION_SHOULDER_SHARE: f64 = 0.5;

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn quat_dot(left: Quat, right: Quat) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2] + left[3] * right[3]
}

/// Shortest-arc rotation taking one unit vector onto another (three.js
/// `setFromUnitVectors`, including the exactly-opposite fallback axis).
fn quat_from_unit_vectors(from: Vec3, to: Vec3) -> Quat {
    let r = dot(from, to) + 1.0;
    let axis = cross(from, to);
    // Opposite vectors take the half turn below. The web tests only
    // `r < EPSILON`, but `r` carries the inputs' rounding: two exactly
    // opposite vectors can give `r` = one ULP of 1 with a cross product of
    // zero, and that pair normalises to the identity, not a half turn. So
    // a cross product at rounding level with `r` near zero is opposite too.
    // A real angle that small has `r < EPSILON` already, so no other input
    // changes (measured 2026-12-02: the athlete's right hand flipped for one
    // RowErg frame, step 1561 of 2000, on arm64 only).
    if r < f64::EPSILON || (r < 1e-6 && dot(axis, axis) < 1e-24) {
        let fallback = if from[0].abs() > from[2].abs() {
            normalize([-from[1], from[0], 0.0])
        } else {
            normalize([0.0, -from[2], from[1]])
        };
        return [fallback[0], fallback[1], fallback[2], 0.0];
    }
    normalize4([axis[0], axis[1], axis[2], r])
}

fn normalize4(quaternion: Quat) -> Quat {
    let len = (quat_dot(quaternion, quaternion)).sqrt();
    if len == 0.0 {
        return quaternion;
    }
    [
        quaternion[0] / len,
        quaternion[1] / len,
        quaternion[2] / len,
        quaternion[3] / len,
    ]
}

/// Orient a hand so its authored grip channel encloses the equipment: the
/// curl axis lands exactly on the thumb-ward signed shaft direction and the
/// remaining spin about the shaft resolves the channel onto the requested
/// side of the wrist (web `orientHandToGripChannel`).
///
/// `shaft_thumbward` is the equipment channel axis already signed from the
/// pinky side toward the thumb/index side; `roll_reference` is the desired
/// direction of (channel centre − wrist); `base` is the starting orientation
/// (the clip sample at runtime). Equipment roll about its own axis cancels
/// out — the handle feathers inside the fingers. Pass `roll_vector_local`
/// to resolve roll against the palm's true facing instead of the default
/// channel-centre construction ray.
#[must_use]
pub fn orient_hand_to_grip_channel(
    base: Quat,
    side: f64,
    radius: f64,
    shaft_thumbward: Vec3,
    roll_reference: Vec3,
    roll_vector_local: Option<Vec3>,
) -> Quat {
    orient_to_channel(
        base,
        hand_curl_axis_thumbward(side),
        hand_channel_centre(radius, side),
        shaft_thumbward,
        roll_reference,
        roll_vector_local,
    )
}

/// Orient using an athlete's measured local hand frame.
#[must_use]
pub fn orient_hand_with_frame(
    base: Quat,
    side: f64,
    radius: f64,
    shaft_thumbward: Vec3,
    roll_reference: Vec3,
    roll_vector_local: Option<Vec3>,
    frame: HandFrame,
) -> Quat {
    orient_to_channel(
        base,
        frame.thumbward(side),
        frame.channel_centre(radius),
        shaft_thumbward,
        roll_reference,
        roll_vector_local,
    )
}

fn orient_to_channel(
    base: Quat,
    thumbward: Vec3,
    channel: Vec3,
    shaft_thumbward: Vec3,
    roll_reference: Vec3,
    roll_vector_local: Option<Vec3>,
) -> Quat {
    let mut hand = base;
    let axis = quat_rotate(hand, thumbward);
    let target = normalize(shaft_thumbward);
    hand = quat_mul(quat_from_unit_vectors(axis, target), hand);

    let mut local = match roll_vector_local {
        Some(vector) => normalize(vector),
        None => normalize(channel),
    };
    local = quat_rotate(hand, local);
    let mut reference = normalize(roll_reference);
    local = add_scaled(local, target, -dot(local, target));
    reference = add_scaled(reference, target, -dot(reference, target));
    if dot(local, local) > 1e-8 && dot(reference, reference) > 1e-8 {
        local = normalize(local);
        reference = normalize(reference);
        let cosine = dot(local, reference).clamp(-1.0, 1.0);
        // Both vectors are perpendicular to the shaft, so their signed angle
        // is an axial roll. atan2 keeps the exact 180° case on the shaft
        // axis; the unit-vector swing has no unique cross-axis there and can
        // destroy the alignment established above.
        let sine = dot(cross(local, reference), target);
        hand = quat_mul(axis_angle(target, sine.atan2(cosine)), hand);
    }
    hand
}

/// Spend the grip frame's free spin about the shaft on wrist flatness,
/// bounded so the sport-requested palm side stays authoritative (web
/// `refineGripSpinForWrist`). The channel axis is preserved exactly.
#[must_use]
pub fn refine_grip_spin_for_wrist(
    hand: Quat,
    side: f64,
    shaft_dir: Vec3,
    forearm_dir: Vec3,
    max_palm_deviation: f64,
) -> Quat {
    refine_grip_spin_with_axis(
        hand,
        hand_long_axis(side),
        shaft_dir,
        forearm_dir,
        max_palm_deviation,
    )
}

/// Spend axial spin using the current athlete's measured hand long axis.
#[must_use]
pub fn refine_grip_spin_with_axis(
    hand: Quat,
    long_axis: Vec3,
    shaft_dir: Vec3,
    forearm_dir: Vec3,
    max_palm_deviation: f64,
) -> Quat {
    let Some(angle) = grip_spin_angle(hand, long_axis, shaft_dir, forearm_dir) else {
        return hand;
    };
    let clamped = angle.clamp(-max_palm_deviation, max_palm_deviation);
    if clamped.abs() < 1e-6 {
        return hand;
    }
    quat_mul(axis_angle(normalize(shaft_dir), clamped), hand)
}

/// The signed angle about the shaft from the hand's long axis to the
/// forearm, both projected across the shaft: the spin
/// [`refine_grip_spin_with_axis`] spends. `None` where either projection
/// vanishes. It wraps at ±π, where the hand's long axis points back along
/// the forearm.
#[must_use]
pub fn grip_spin_angle(
    hand: Quat,
    long_axis: Vec3,
    shaft_dir: Vec3,
    forearm_dir: Vec3,
) -> Option<f64> {
    let shaft = normalize(shaft_dir);
    let mut long = quat_rotate(hand, long_axis);
    long = add_scaled(long, shaft, -dot(long, shaft));
    let mut forearm = add_scaled(forearm_dir, shaft, -dot(forearm_dir, shaft));
    if dot(long, long) < 1e-8 || dot(forearm, forearm) < 1e-6 {
        return None;
    }
    long = normalize(long);
    forearm = normalize(forearm);
    Some(dot(cross(long, forearm), shaft).atan2(dot(long, forearm)))
}

/// Let a held shaft run diagonally across the palm to relieve remaining wrist
/// bend, rotating about the true palm normal so palm facing is preserved
/// (web `refineGripTiltForWrist`).
#[must_use]
pub fn refine_grip_tilt_for_wrist(
    hand: Quat,
    side: f64,
    forearm_dir: Vec3,
    comfort: f64,
    max_tilt: f64,
    strength: f64,
) -> Quat {
    refine_grip_tilt_with_frame(
        hand,
        HandFrame::legacy(side),
        forearm_dir,
        comfort,
        max_tilt,
        strength,
    )
}

/// Relieve wrist bend in the current athlete's measured palm plane.
#[must_use]
pub fn refine_grip_tilt_with_frame(
    hand: Quat,
    frame: HandFrame,
    forearm_dir: Vec3,
    comfort: f64,
    max_tilt: f64,
    strength: f64,
) -> Quat {
    let Some(angle) = grip_tilt_angle(hand, frame, forearm_dir) else {
        return hand;
    };
    let normal = normalize(quat_rotate(hand, frame.palm_normal));
    let excess = (angle.abs() - comfort).max(0.0);
    let clamped = angle.signum() * excess.min(max_tilt) * strength.clamp(0.0, 1.0);
    if clamped.abs() < 1e-6 {
        return hand;
    }
    quat_mul(axis_angle(normal, clamped), hand)
}

/// The signed angle in the palm plane from the hand's long axis to the
/// forearm: the bend [`refine_grip_tilt_with_frame`] relieves. `None` where
/// either projection vanishes. It wraps at ±π.
#[must_use]
pub fn grip_tilt_angle(hand: Quat, frame: HandFrame, forearm_dir: Vec3) -> Option<f64> {
    let normal = normalize(quat_rotate(hand, frame.palm_normal));
    let mut long = quat_rotate(hand, frame.long_axis);
    long = add_scaled(long, normal, -dot(long, normal));
    let mut forearm = add_scaled(forearm_dir, normal, -dot(forearm_dir, normal));
    if dot(long, long) < 1e-8 || dot(forearm, forearm) < 1e-6 {
        return None;
    }
    long = normalize(long);
    forearm = normalize(forearm);
    Some(dot(cross(long, forearm), normal).atan2(dot(long, forearm)))
}

/// Normal wrist flexion, radians (80 degrees). The four `WRIST_NORM_*`
/// values are the American Academy of Orthopaedic Surgeons' general
/// estimates of the normal range (*Joint Motion: Method of Measuring and
/// Recording*, 1965), as tabulated by Schoenmarklin and Marras, "Dynamic
/// capabilities of the wrist joint in industrial workers", International
/// Journal of Industrial Ergonomics 11 (1993) 207-224, Table 8.
pub const WRIST_NORM_FLEXION: f64 = 80.0 * std::f64::consts::PI / 180.0;
/// Normal wrist extension, radians (70 degrees; see [`WRIST_NORM_FLEXION`]).
pub const WRIST_NORM_EXTENSION: f64 = 70.0 * std::f64::consts::PI / 180.0;
/// Normal radial deviation, radians (20 degrees; see [`WRIST_NORM_FLEXION`]).
pub const WRIST_NORM_RADIAL: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// Normal ulnar deviation, radians (30 degrees; see [`WRIST_NORM_FLEXION`]).
pub const WRIST_NORM_ULNAR: f64 = 30.0 * std::f64::consts::PI / 180.0;

/// What a hand may do on a ski pole's grip to keep its wrist in the normal
/// range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleGripFreedom {
    /// The forearm's angle about the shaft the hand keeps, radians.
    pub kept_spin: f64,
    /// The pole's pivot in the palm, radians: positive turns the hand's long
    /// axis toward the pole's top.
    pub pivot: f64,
    /// Wrist extension left, radians (flexion is negative).
    pub extension: f64,
    /// Radial deviation left, radians (ulnar is negative).
    pub radial: f64,
}

/// The wrist a pole grip leaves, for a forearm at `spin` about the shaft
/// from the hand's long axis (extension positive) and with cosine `along`
/// to the shaft's thumbward direction, with the pole lying `oblique` across
/// the closed hand and free to pivot in the palm by up to `pivot_bound`
/// from there.
fn pole_grip_wrist(spin: f64, along: f64, oblique: f64, pivot_bound: f64) -> PoleGripFreedom {
    let across = (1.0 - along * along).max(0.0).sqrt();
    let forward = across * spin.cos();
    let out_of_palm = across * spin.sin();
    // In the palm plane the forearm sits at `in_plane` from the hand's long
    // axis, toward the pole's basket end: radial deviation.
    let in_plane = (-along).atan2(forward);
    let radius = forward.hypot(along);
    let bound = |norm: f64| {
        if radius <= norm.sin() {
            std::f64::consts::FRAC_PI_2
        } else {
            (norm.sin() / radius).asin()
        }
    };
    // The closed hand holds the pole obliquely, which turns the hand's long
    // axis toward the pole's top. The strap's pivot is counted from there,
    // and spent only on the deviation past the norm.
    let closed = in_plane + oblique;
    let kept = closed.clamp(-bound(WRIST_NORM_ULNAR), bound(WRIST_NORM_RADIAL));
    let pivot = (closed - kept).clamp(-pivot_bound, pivot_bound) - oblique;
    let left = in_plane - pivot;
    PoleGripFreedom {
        kept_spin: spin,
        pivot: -pivot,
        extension: out_of_palm.atan2(radius * left.cos()),
        radial: (radius * left.sin()).clamp(-1.0, 1.0).asin(),
    }
}

/// The furthest a pole carried by its strap pivots in the palm, a quarter turn:
/// the pole then lies along the hand.
pub const POLE_PIVOT_MAX: f64 = std::f64::consts::FRAC_PI_2;

/// How far a wrist's deviation is past the normal range, radians.
fn deviation_past_the_norm(radial: f64) -> f64 {
    (radial - WRIST_NORM_RADIAL)
        .max(-WRIST_NORM_ULNAR - radial)
        .max(0.0)
}

/// The freedom a hand has on a ski pole, spent only as far as the wrist's
/// normal range needs (the `WRIST_NORM_*` values).
///
/// - A pole's grip is round, so the hand may sit at any angle about the
///   shaft: that relieves flexion and extension, in every phase.
/// - The pole may pivot in the palm, about the palm's normal, only while
///   the strap carries it. The strap joins the hand to the top of the grip:
///   Exel's patent (US 7,014,210) has it "able to pivot along with the hand
///   with respect to the handgrip" once the hand "releases its hold of the
///   handgrip", and Salomon's (US 5,092,629) fixes it "proximate a center
///   of rotation zone" of the pole. That relieves radial and ulnar
///   deviation.
/// - A closed hand lets the pole pivot by nothing. Its fingers lie on the
///   grip's surface (the finger closure closes them there), so a pole that
///   turned in the palm would pass through them. Through the plant and the
///   pull the hand is closed and the pole carries the push, so the wrist's
///   deviation there is what the motion asks, whatever the range.
/// - A closed hand does not hold a cylinder square to its long axis. The
///   handle lies obliquely across the palm, its thumb end further toward
///   the fingertips. `oblique` is that angle, radians, measured on the
///   athlete's own hand (`Athlete::closed_grip_obliquity`, which cites
///   it). With the hand closed the pole lies at exactly that angle.
///
/// `carried` is how far the strap carries the pole, 0 to 1: 0 while the
/// basket is on the course, 1 once it is off. The pole may pivot by up to
/// that share of [`POLE_PIVOT_MAX`] from where the closed hand holds it.
/// Nothing here is fitted.
///
/// The wrist bends first. The pole pivots for the deviation past the norm,
/// as far as it may. The hand turns about the shaft for the extension or
/// flexion still past the norm, as long as that does not put the deviation
/// further past it. With `oblique` at 0, a hand whose wrist is inside the
/// norm keeps the square grip.
///
/// `spin` is the forearm's angle about the shaft from the hand's long axis,
/// extension positive, and `along` the forearm's cosine to the shaft's
/// thumbward direction.
#[must_use]
pub fn pole_grip_freedom(spin: f64, along: f64, carried: f64, oblique: f64) -> PoleGripFreedom {
    let along = along.clamp(-1.0, 1.0);
    let pivot_bound = carried.clamp(0.0, 1.0) * POLE_PIVOT_MAX;
    // With no turn kept there is no extension. The deviation left there is
    // the least the pivot can leave, so no turn may leave more.
    let none = pole_grip_wrist(0.0, along, oblique, pivot_bound);
    let allowed = deviation_past_the_norm(none.radial) + 1e-12;
    let inside = |wrist: &PoleGripFreedom| {
        (-WRIST_NORM_FLEXION..=WRIST_NORM_EXTENSION).contains(&wrist.extension)
            && deviation_past_the_norm(wrist.radial) <= allowed
    };
    let asked = pole_grip_wrist(spin, along, oblique, pivot_bound);
    if inside(&asked) {
        return asked;
    }
    let (mut kept, mut past) = (0.0, spin);
    for _ in 0..60 {
        let middle = 0.5 * (kept + past);
        if inside(&pole_grip_wrist(middle, along, oblique, pivot_bound)) {
            kept = middle;
        } else {
            past = middle;
        }
    }
    pole_grip_wrist(kept, along, oblique, pivot_bound)
}

/// Authored rest frame a wrist-budget solve is measured against: the hand's
/// rest orientation plus its anatomical axes in the forearm-local frame. T6
/// collects these from the vendored V4 contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristRest {
    /// The hand's rest orientation in the forearm-local frame.
    pub hand_rest: Quat,
    /// Forearm-local bone axis: twist about it is pronation/supination.
    pub bone_axis_local: Vec3,
    /// Forearm's own long axis (through elbow and wrist).
    pub forearm_axis_local: Vec3,
    /// Curl-axis direction: swing about it is flexion/extension.
    pub flex_axis_local: Vec3,
    /// Remaining swing axis: radial/ulnar deviation.
    pub deviation_axis_local: Vec3,
}

/// Per-hand wrist metrics after a constrained solve (radians, web
/// `ReplayV4WristMetrics`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WristMetrics {
    /// Pronation/supination the wrist itself carries relative to rest.
    pub twist: f64,
    /// Flexion/extension the wrist carries about the curl axis.
    pub flexion: f64,
    /// Radial/ulnar deviation the wrist carries.
    pub deviation: f64,
    /// Axial rotation redistributed into the forearm this frame.
    pub forearm_twist: f64,
    /// Swing the clamp removed (0 while the grip frame is anatomically fine).
    pub clamped_swing: f64,
    /// Twist the grip frame demanded *before* the budget clamp. Kept
    /// alongside the clamped value so a saturating budget can be told apart
    /// from an upstream frame asking for far more twist than it should: a
    /// request sitting just past the budget is a tight budget, while 120°
    /// or a sign flip near the catch is a frame bug the clamp is quietly
    /// rescuing.
    pub requested_twist: f64,
    /// Axial rotation redistributed into the humerus this frame (SkiErg
    /// shoulder share of the elbow-seam excess; 0 for the other sports).
    pub humerus_roll: f64,
}

/// A constrained wrist solve: the wrist's new local orientation, the forearm
/// share to post-multiply into the forearm's local orientation (with its
/// inverse pre-multiplied into the wrist already applied when the swing is
/// rebuilt, mirroring the web order), and the metrics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristSolve {
    /// The hand's constrained local orientation.
    pub effector: Quat,
    /// Axial share for the forearm's local orientation (`middle * twist`).
    pub forearm_twist: Quat,
    /// Whether a forearm share was applied.
    pub redistributed: bool,
    /// Post-solve metrics.
    pub metrics: WristMetrics,
}

/// Swing–twist wrist budget measured against the authored rest pose (web
/// `constrainWristFrame`).
///
/// The hand's local rotation decomposes about the forearm-local bone axis
/// into twist (pronation/supination) and swing (flexion/deviation). Twist
/// beyond the budget rotates the forearm about its own long axis instead —
/// neither joint moves, so every joint position and the world grip frame
/// stay exact while the visible twist is shared the way a pronating forearm
/// shares it. Swing beyond its budget is clamped outright: anatomy wins over
/// perfect channel alignment. Returns `None` if the solve goes non-finite.
#[must_use]
pub fn constrain_wrist_frame(effector: Quat, rest: &WristRest, sport: Sport) -> Option<WristSolve> {
    // Deviation from rest expressed in the forearm frame: current = D · rest.
    let delta = quat_mul(effector, quat_inverse(rest.hand_rest));
    let dot_twist = delta[0] * rest.bone_axis_local[0]
        + delta[1] * rest.bone_axis_local[1]
        + delta[2] * rest.bone_axis_local[2];
    // Signed twist about the bone axis; 2·atan2(dot, w) is exact for the
    // normalised (dot·â, w) projection. Wrap to the short representation.
    let mut twist_angle = 2.0 * dot_twist.atan2(delta[3]);
    if twist_angle > std::f64::consts::PI {
        twist_angle -= 2.0 * std::f64::consts::PI;
    } else if twist_angle < -std::f64::consts::PI {
        twist_angle += 2.0 * std::f64::consts::PI;
    }
    let twist = axis_angle(rest.bone_axis_local, twist_angle);
    let swing = quat_mul(delta, quat_inverse(twist));

    let twist_budget = match sport {
        Sport::Skierg => SKI_WRIST_TWIST_KEEP,
        Sport::Rower | Sport::Bike => WRIST_TWIST_BUDGET,
    };
    let kept_twist = twist_angle.clamp(-twist_budget, twist_budget);
    let excess = twist_angle - kept_twist;
    let redistributed = excess.abs() > 1e-5;
    let forearm_twist = axis_angle(rest.forearm_axis_local, excess);
    // The forearm's long axis passes through both the elbow and the wrist,
    // so rotating the forearm about it and counter-rotating the hand keeps
    // the world grip frame bit-exact.
    let mut constrained = effector;
    if redistributed {
        constrained = quat_mul(quat_inverse(forearm_twist), effector);
    }

    // Split the swing into flexion about the curl axis and deviation about
    // the remaining axis; each clamps on its own budget.
    let swing_half = swing[3].abs().clamp(0.0, 1.0).acos();
    let swing_full = 2.0 * swing_half;
    let swing_sin = (1.0 - swing[3] * swing[3]).max(0.0).sqrt();
    let (mut flexion, mut deviation) = (0.0, 0.0);
    if swing_sin > 1e-7 {
        let flip = if swing[3] >= 0.0 { 1.0 } else { -1.0 };
        let scale_factor = swing_full / swing_sin * flip;
        let v = [
            swing[0] * scale_factor,
            swing[1] * scale_factor,
            swing[2] * scale_factor,
        ];
        flexion = v[0] * rest.flex_axis_local[0]
            + v[1] * rest.flex_axis_local[1]
            + v[2] * rest.flex_axis_local[2];
        deviation = v[0] * rest.deviation_axis_local[0]
            + v[1] * rest.deviation_axis_local[1]
            + v[2] * rest.deviation_axis_local[2];
    }
    let kept_flexion = flexion.clamp(-WRIST_FLEXION_BUDGET, WRIST_FLEXION_BUDGET);
    let kept_deviation = deviation.clamp(-WRIST_DEVIATION_BUDGET, WRIST_DEVIATION_BUDGET);
    let clamped_swing = (flexion - kept_flexion).hypot(deviation - kept_deviation);
    if clamped_swing > 1e-5 {
        // Rebuild the in-budget swing and recompose the hand; the recompose
        // replaces the counter-rotation above, so restore the forearm share.
        let axis = add_scaled(
            scale(rest.flex_axis_local, kept_flexion),
            rest.deviation_axis_local,
            kept_deviation,
        );
        let kept_angle = length(axis);
        let kept_swing = if kept_angle > 1e-7 {
            axis_angle(scale(axis, 1.0 / kept_angle), kept_angle)
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        let kept_twist_quat = axis_angle(rest.bone_axis_local, kept_twist);
        constrained = quat_mul(quat_mul(kept_swing, kept_twist_quat), rest.hand_rest);
        if redistributed {
            constrained = quat_mul(quat_inverse(forearm_twist), constrained);
        }
    }

    if !constrained.iter().all(|c| c.is_finite()) || !forearm_twist.iter().all(|c| c.is_finite()) {
        return None;
    }
    Some(WristSolve {
        effector: constrained,
        forearm_twist,
        redistributed,
        metrics: WristMetrics {
            twist: kept_twist,
            flexion: kept_flexion,
            deviation: kept_deviation,
            forearm_twist: excess,
            clamped_swing,
            requested_twist: twist_angle,
            humerus_roll: 0.0,
        },
    })
}

/// Post-solve shoulder share of the SkiErg pronation (web
/// `distributeSkiElbowTwist`): the elbow-seam `excess_twist` rolls into the
/// humerus about its own long axis — shoulder internal rotation — while the
/// forearm's world orientation is restored. Returns the humerus roll, or 0
/// below the web's 1e-6 threshold. The bone re-targeting itself rides the
/// V4 controller (T6); this pins the portable arithmetic.
#[must_use]
pub fn ski_humerus_roll(excess_twist: f64) -> f64 {
    let roll = excess_twist * SKI_PRONATION_SHOULDER_SHARE;
    if roll.abs() < 1e-6 { 0.0 } else { roll }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::hand_grip::{
        hand_channel_centre, hand_curl_axis_thumbward, hand_palm_normal_out,
    };

    fn pole_wrist_is_inside_the_norm(wrist: &PoleGripFreedom) -> bool {
        (-WRIST_NORM_FLEXION - 1e-9..=WRIST_NORM_EXTENSION + 1e-9).contains(&wrist.extension)
            && (-WRIST_NORM_ULNAR - 1e-9..=WRIST_NORM_RADIAL + 1e-9).contains(&wrist.radial)
    }

    /// A wrist inside the normal range keeps the square grip: no pivot and
    /// no turn about the shaft.
    #[test]
    fn pole_grip_keeps_the_square_grip_inside_the_norm() {
        for (spin, along) in [(0.0, 0.0), (0.6, 0.2), (-1.0, -0.3), (1.2, 0.0)] {
            let freedom = pole_grip_freedom(spin, along, 1.0, 0.0);
            assert_eq!(freedom.kept_spin, spin, "spin {spin}, along {along}");
            assert_eq!(freedom.pivot, 0.0, "spin {spin}, along {along}");
            assert!(pole_wrist_is_inside_the_norm(&freedom));
        }
    }

    /// The pole pivots only for the deviation past the norm: the wrist is
    /// left at the norm, on either side.
    #[test]
    fn pole_grip_pivots_for_deviation_past_the_norm_only() {
        // A forearm 50 degrees toward the basket end: radial deviation.
        let radial = pole_grip_freedom(0.0, -(50.0_f64.to_radians().sin()), 1.0, 0.0);
        assert!((radial.radial - WRIST_NORM_RADIAL).abs() < 1e-12);
        assert!((radial.pivot + 30.0_f64.to_radians()).abs() < 1e-12);
        assert_eq!(radial.kept_spin, 0.0);
        // The same toward the pole's top: ulnar deviation.
        let ulnar = pole_grip_freedom(0.0, 50.0_f64.to_radians().sin(), 1.0, 0.0);
        assert!((ulnar.radial + WRIST_NORM_ULNAR).abs() < 1e-12);
        assert!((ulnar.pivot - 20.0_f64.to_radians()).abs() < 1e-12);
        assert_eq!(ulnar.kept_spin, 0.0);
    }

    /// The hand turns about the shaft only for the extension or flexion past
    /// the norm: the wrist is left at the norm.
    #[test]
    fn pole_grip_turns_for_extension_or_flexion_past_the_norm_only() {
        let extended = pole_grip_freedom(2.0, 0.0, 1.0, 0.0);
        assert!((extended.kept_spin - WRIST_NORM_EXTENSION).abs() < 1e-12);
        assert!((extended.extension - WRIST_NORM_EXTENSION).abs() < 1e-12);
        assert_eq!(extended.pivot, 0.0);
        let flexed = pole_grip_freedom(-2.0, 0.0, 1.0, 0.0);
        assert!((flexed.kept_spin + WRIST_NORM_FLEXION).abs() < 1e-12);
        assert!((flexed.extension + WRIST_NORM_FLEXION).abs() < 1e-12);
    }

    /// Whatever the forearm asks of a hand whose pole the strap carries,
    /// the wrist is left inside the norm, the pivot inside its bound, and the kept turn between none and the asked
    /// one.
    #[test]
    fn pole_grip_always_leaves_the_wrist_inside_the_norm() {
        for spin_step in -180..=180 {
            let spin = f64::from(spin_step).to_radians();
            for along_step in -100..=100 {
                let along = f64::from(along_step) / 100.0;
                let freedom = pole_grip_freedom(spin, along, 1.0, 0.0);
                assert!(
                    pole_wrist_is_inside_the_norm(&freedom),
                    "spin {spin_step}, along {along}: {freedom:?}"
                );
                assert!(freedom.pivot.abs() <= POLE_PIVOT_MAX);
                assert!(freedom.kept_spin * spin >= 0.0);
                assert!(freedom.kept_spin.abs() <= spin.abs());
            }
        }
    }

    /// A closed hand lets the pole pivot by nothing: the deviation is the
    /// motion's own, whatever the range, and the turn about the shaft still
    /// relieves extension and flexion.
    #[test]
    fn a_closed_grip_does_not_pivot_and_shows_its_deviation() {
        for spin_step in -180..=180 {
            let spin = f64::from(spin_step).to_radians();
            for along_step in -100..=100 {
                let along = f64::from(along_step) / 100.0;
                let freedom = pole_grip_freedom(spin, along, 0.0, 0.0);
                assert_eq!(freedom.pivot, 0.0);
                // With no pivot the deviation is the forearm's angle to the
                // plane across the shaft, whatever the turn.
                assert!(
                    (freedom.radial + along.asin()).abs() < 1e-9,
                    "spin {spin_step}, along {along}: {freedom:?}"
                );
                assert!(
                    (-WRIST_NORM_FLEXION - 1e-9..=WRIST_NORM_EXTENSION + 1e-9)
                        .contains(&freedom.extension)
                );
            }
        }
        let ulnar = pole_grip_freedom(0.3, 75.0_f64.to_radians().sin(), 0.0, 0.0);
        assert!((ulnar.radial + 75.0_f64.to_radians()).abs() < 1e-12);
        assert_eq!(ulnar.kept_spin, 0.3);
    }

    /// A closed hand holds the pole at its oblique angle, exactly, and the
    /// wrist's deviation is less by that angle. The strap's pivot is
    /// counted from there.
    #[test]
    fn a_closed_grip_holds_the_pole_at_its_oblique_angle() {
        let oblique = 12.0_f64.to_radians();
        // Down to where the forearm is a quarter turn from the hand.
        for along_step in -97..=100 {
            let along = f64::from(along_step) / 100.0;
            let freedom = pole_grip_freedom(0.0, along, 0.0, oblique);
            assert!((freedom.pivot - oblique).abs() < 1e-12);
            assert!(
                (freedom.radial + along.asin() - oblique).abs() < 1e-9,
                "along {along}: {freedom:?}"
            );
        }
        // Half carried: an eighth of a turn either side of the oblique angle.
        let ulnar = pole_grip_freedom(0.0, 80.0_f64.to_radians().sin(), 0.5, oblique);
        assert!((ulnar.pivot.to_degrees() - 50.0).abs() < 1e-9);
        assert!((ulnar.radial.to_degrees() + 30.0).abs() < 1e-9);
        let radial = pole_grip_freedom(0.0, -(80.0_f64.to_radians().sin()), 0.5, oblique);
        assert!((radial.pivot.to_degrees() + 33.0).abs() < 1e-9);
    }

    /// The pivot grows as the strap takes the pole, a share of a quarter
    /// turn, and what it cannot take stays in the wrist.
    #[test]
    fn the_pivot_is_bounded_by_how_far_the_strap_carries_the_pole() {
        let along = 75.0_f64.to_radians().sin();
        for (carried, pivot, ulnar) in [(0.0, 0.0, 75.0), (0.2, 18.0, 57.0), (0.5, 45.0, 30.0)] {
            let freedom = pole_grip_freedom(0.0, along, carried, 0.0);
            assert!(
                (freedom.pivot.to_degrees() - pivot).abs() < 1e-9,
                "{freedom:?}"
            );
            assert!(
                (freedom.radial.to_degrees() + ulnar).abs() < 1e-9,
                "{freedom:?}"
            );
        }
    }

    /// Shortest-arc angle between two orientations (three.js `angleTo`).
    fn quat_angle(left: Quat, right: Quat) -> f64 {
        2.0 * quat_dot(left, right).abs().clamp(-1.0, 1.0).acos()
    }

    /// Opposite vectors always get a half turn. The athlete's right scull
    /// hand asks for one on every RowErg frame, and at step 1561 of 2000
    /// its `dot + 1` was one ULP of 1 with a zero cross product (measured
    /// 2026-12-02, arm64), which the web's test alone reads as the identity.
    /// The sweep walks that construction over the oar's yaw range; without
    /// the cross-product test it fails within the first 100 yaws.
    #[test]
    fn opposite_unit_vectors_take_a_half_turn_whatever_their_rounding() {
        let opposite = |base: Quat| {
            let from = quat_rotate(base, [1.0, 0.0, 0.0]);
            let to = normalize(quat_rotate(base, [-1.0, 0.0, 0.0]));
            let turned = quat_rotate(quat_from_unit_vectors(from, to), from);
            dot(turned, to)
        };
        for step in 0..=200_000 {
            let yaw = -0.6 + 1.2 * f64::from(step) / 200_000.0;
            let aligned = opposite(axis_angle([0.0, 1.0, 0.0], yaw));
            assert!(aligned > 1.0 - 1e-12, "yaw {yaw}: {aligned}");
        }
    }

    const SCULL_RADIUS: f64 = 0.023;

    fn shaft() -> Vec3 {
        normalize([0.2, 0.05, 0.97])
    }

    fn roll() -> Vec3 {
        normalize([0.1, -1.0, 0.05])
    }

    fn orient() -> Quat {
        orient_hand_to_grip_channel(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft(),
            roll(),
            None,
        )
    }

    #[test]
    fn curl_axis_lands_on_the_shaft() {
        let applied = quat_rotate(orient(), hand_curl_axis_thumbward(1.0));
        assert!(dot(applied, shaft()) > 0.9999);
    }

    #[test]
    fn channel_sits_on_the_requested_side() {
        let mut channel = quat_rotate(orient(), hand_channel_centre(SCULL_RADIUS, 1.0));
        let shaft_dir = shaft();
        channel = normalize(add_scaled(channel, shaft_dir, -dot(channel, shaft_dir)));
        let mut reference = roll();
        reference = normalize(add_scaled(reference, shaft_dir, -dot(reference, shaft_dir)));
        assert!(dot(channel, reference) > 0.9999);
    }

    #[test]
    fn equipment_roll_cancels_about_the_shaft() {
        let squared = orient();
        let feathered = orient_hand_to_grip_channel(
            axis_angle(shaft(), 0.72),
            1.0,
            SCULL_RADIUS,
            shaft(),
            roll(),
            None,
        );
        assert!(quat_dot(squared, feathered).abs() > 1.0 - 1e-9);
    }

    #[test]
    fn orientation_is_deterministic() {
        let (first, second) = (orient(), orient());
        assert!(quat_dot(first, second).abs() > 1.0 - 1e-12);
    }

    #[test]
    fn opposite_roll_keeps_shaft_alignment() {
        let aligned = quat_from_unit_vectors(hand_curl_axis_thumbward(1.0), shaft());
        let mut channel = quat_rotate(aligned, hand_channel_centre(SCULL_RADIUS, 1.0));
        let shaft_dir = shaft();
        channel = normalize(add_scaled(channel, shaft_dir, -dot(channel, shaft_dir)));
        let opposite = scale(channel, -1.0);
        let solved = orient_hand_to_grip_channel(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            opposite,
            None,
        );
        let applied_axis = quat_rotate(solved, hand_curl_axis_thumbward(1.0));
        let mut applied_channel = quat_rotate(solved, hand_channel_centre(SCULL_RADIUS, 1.0));
        applied_channel = normalize(add_scaled(
            applied_channel,
            shaft_dir,
            -dot(applied_channel, shaft_dir),
        ));
        assert!(dot(applied_axis, shaft_dir) > 0.9999);
        assert!(dot(applied_channel, opposite) > 0.9999);
    }

    #[test]
    fn spin_relief_is_bounded_and_keeps_the_axis() {
        let shaft_dir = [0.0, 0.0, 1.0];
        let before = orient_hand_to_grip_channel(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            [0.0, -1.0, 0.0],
            None,
        );
        let after = refine_grip_spin_for_wrist(before, 1.0, shaft_dir, [0.0, 1.0, 0.0], 0.2);
        let rotation = quat_angle(before, after);
        assert!(rotation > 0.0);
        assert!(rotation <= 0.2 + 1e-9);
        let axis = quat_rotate(after, hand_curl_axis_thumbward(1.0));
        assert!(dot(axis, shaft_dir) > 0.9999);
    }

    /// The spin angle is what the relief spends: spending all of it leaves
    /// none, and with no projection across the shaft there is no angle.
    #[test]
    fn the_spin_angle_is_what_the_relief_spends() {
        let shaft_dir = [0.0, 0.0, 1.0];
        let long_axis = HandFrame::legacy(1.0).long_axis;
        let before = orient_hand_to_grip_channel(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            [0.0, -1.0, 0.0],
            None,
        );
        let forearm = normalize([0.3, 1.0, 0.2]);
        let angle = grip_spin_angle(before, long_axis, shaft_dir, forearm).expect("angle");
        assert!(angle.abs() > 0.1);
        let after = refine_grip_spin_with_axis(before, long_axis, shaft_dir, forearm, 4.0);
        let left = grip_spin_angle(after, long_axis, shaft_dir, forearm).expect("angle");
        assert!(left.abs() < 1e-9, "{left}");
        assert!(grip_spin_angle(before, long_axis, shaft_dir, shaft_dir).is_none());
    }

    #[test]
    fn tilt_relief_preserves_palm_facing() {
        let before = hand_palm_normal_out(1.0);
        let solved =
            refine_grip_tilt_for_wrist([0.0, 0.0, 0.0, 1.0], 1.0, [0.0, 1.0, 0.0], 0.0, 0.3, 1.0);
        assert!(quat_angle(solved, [0.0, 0.0, 0.0, 1.0]) > 0.0);
        let after = quat_rotate(solved, hand_palm_normal_out(1.0));
        // Bound the cosine shortfall, not the acos angle: acos amplifies
        // 1-ULP rotation noise near 1 into ~1e-8 rad of apparent turn.
        assert!(dot(before, after) > 1.0 - 1e-12);
    }

    fn rest_frame() -> WristRest {
        WristRest {
            hand_rest: [0.0, 0.0, 0.0, 1.0],
            bone_axis_local: [0.0, 1.0, 0.0],
            forearm_axis_local: [0.0, 1.0, 0.0],
            flex_axis_local: [1.0, 0.0, 0.0],
            deviation_axis_local: [0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn twist_beyond_budget_moves_into_the_forearm() {
        // 100° of twist about the bone axis: the wrist keeps 75°, the
        // forearm carries 25°.
        let rest = rest_frame();
        let effector = axis_angle([0.0, 1.0, 0.0], 100.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(effector, &rest, Sport::Rower).expect("finite");
        assert!(solved.redistributed);
        assert!((solved.metrics.twist - WRIST_TWIST_BUDGET).abs() < 1e-9);
        assert!((solved.metrics.forearm_twist - 25.0 * std::f64::consts::PI / 180.0).abs() < 1e-9);
        assert_eq!(solved.metrics.clamped_swing, 0.0);
    }

    #[test]
    fn ski_keep_is_tighter_than_the_generic_budget() {
        let rest = rest_frame();
        let effector = axis_angle([0.0, 1.0, 0.0], 100.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(effector, &rest, Sport::Skierg).expect("finite");
        assert!((solved.metrics.twist - SKI_WRIST_TWIST_KEEP).abs() < 1e-9);
        assert!((solved.metrics.forearm_twist - 70.0 * std::f64::consts::PI / 180.0).abs() < 1e-9);
    }

    #[test]
    fn in_budget_pose_passes_through_untouched() {
        let rest = rest_frame();
        let effector = axis_angle([0.0, 1.0, 0.0], 0.3);
        let solved = constrain_wrist_frame(effector, &rest, Sport::Bike).expect("finite");
        assert!(!solved.redistributed);
        for (axis, expected) in effector.iter().enumerate() {
            assert!((solved.effector[axis] - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn swing_beyond_budget_clamps_on_its_own_axis() {
        // 170° of pure flexion: kept at the 150° budget with the excess
        // reported, while a healthy 55° grip extension is never touched.
        let rest = rest_frame();
        let over = axis_angle([1.0, 0.0, 0.0], 170.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(over, &rest, Sport::Rower).expect("finite");
        assert!((solved.metrics.flexion - WRIST_FLEXION_BUDGET).abs() < 1e-9);
        assert!(solved.metrics.clamped_swing > 0.0);
        let healthy = axis_angle([1.0, 0.0, 0.0], 55.0 * std::f64::consts::PI / 180.0);
        let kept = constrain_wrist_frame(healthy, &rest, Sport::Rower).expect("finite");
        assert_eq!(kept.metrics.clamped_swing, 0.0);
    }

    #[test]
    fn ski_shoulder_share_is_half_the_seam_excess() {
        assert_eq!(ski_humerus_roll(0.0), 0.0);
        assert!((ski_humerus_roll(0.4) - 0.2).abs() < 1e-15);
        assert_eq!(ski_humerus_roll(1e-7), 0.0);
    }
}
