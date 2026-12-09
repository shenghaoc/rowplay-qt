// SPDX-License-Identifier: GPL-3.0-or-later
//! Hand-grip runtime application (Phase 7, slices 3–4): the per-sport grip
//! frames the body solver orients hands with each frame, the digit chains
//! feeding the install-time closure, and the per-sport pose table the scene
//! applies to the finger helper joints.
//!
//! The frames mirror the web sport avatar layers (`renderer3dRowAvatar.ts`,
//! `renderer3dSkiAvatar.ts`, `renderer3dBikeAvatar.ts`): each names the
//! equipment shaft signed thumb-ward, the roll reference, and the base
//! orientation the channel alignment starts from, all in rig-root space.
//! The closure surfaces mirror `gripContractFor` (`renderer3d.ts`).

use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment as bike;
use rowplay_core::replay::hand_grip::{
    ClosureOptions, DigitJoint, FingerFlesh, GripClosure, GripShape, GripSurface, HandDigitChain,
    HandFrame, StationFlesh, solve_hand_grip_closure_with_frame,
};
use rowplay_core::replay::motion_graph::SKI_POLE_OFF_CYCLE;
use rowplay_core::replay::rig_pose::SportRigPose;
use rowplay_core::replay::row_equipment as row;
use rowplay_core::replay::ski_equipment as ski;

use super::athlete::{Athlete, BoneRole, Digit, DigitFlesh, HandConstants, Limb, Segment, Side};
use super::equipment::{oar_rotations, pole_rotation, quat_mul, rotate_vec};
use super::pose::PolePlacement;

/// Rower palm-tilt relief cap (rad; web `ROWER_PALM_TILT`).
pub const ROWER_PALM_TILT: f64 = 0.75;
/// Rower tilt comfort band (rad; web `ROWER_PALM_TILT_COMFORT`).
pub const ROWER_PALM_TILT_COMFORT: f64 = 0.3;
/// SkiErg spin relief cap (rad, 48°; web `SKI_FLAT_MAX_SPIN`).
pub const SKI_FLAT_MAX_SPIN: f64 = 48.0 * std::f64::consts::PI / 180.0;
/// SkiErg tilt relief cap (rad; web `SKI_PALM_TILT`).
pub const SKI_PALM_TILT: f64 = 0.65;
/// SkiErg tilt comfort band (rad; web `SKI_PALM_TILT_COMFORT`).
pub const SKI_PALM_TILT_COMFORT: f64 = 1.15;

/// One hand's grip frame, all in rig-root space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GripFrame {
    /// Equipment channel axis, signed pinky → thumb.
    pub shaft_thumbward: [f64; 3],
    /// Desired direction of (channel centre − wrist).
    pub roll_reference: [f64; 3],
    /// Starting orientation for the channel alignment.
    pub base: [f64; 4],
    /// Resolve the remaining spin against the palm's true facing (SkiErg)
    /// rather than the default channel-centre ray.
    pub palm_roll: bool,
    /// The seat radius: the held surface's distance from the channel axis
    /// under the palm (m), which places the channel centre.
    pub radius: f64,
    /// Rower flat-wrist window weight (1 for the other sports; the forearm
    /// projection weight is applied by the solver).
    pub flat_window: f64,
    /// SkiErg per-phase arm-bend hint (web `setArmBendHint` output):
    /// `(side·lateral, up, aft)` from the technique-phase elbow arc,
    /// projected perpendicular to the shoulder→hand chord. `[0; 3]` for
    /// the other sports (their solvers keep the static binding hint).
    pub ski_bend_hint: [f64; 3],
}

/// THREE `MathUtils.smoothstep(x, min, max)`: 0 at or below `min`, 1 at or
/// above `max`, a C1 blend between. Note the argument order — `x` first.
#[must_use]
pub fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
    if x <= min {
        return 0.0;
    }
    if x >= max {
        return 1.0;
    }
    let t = (x - min) / (max - min);
    t * t * (3.0 - 2.0 * t)
}

/// Rower flat-wrist window from the stroke's warped phase (web
/// `pendingFlatWristWindow`): open through the drive, shut through the
/// feather window where the forearm crosses the handle line, dipped at the
/// deepest catch reach where a flat hand costs 4 mm more reach than the arm
/// has. `warped_cycle` is the warped phase wrapped to 0..1.
#[must_use]
pub fn row_flat_wrist_window(warped_cycle: f64) -> f64 {
    let feather_shut =
        smoothstep(warped_cycle, 0.475, 0.53) - smoothstep(warped_cycle, 0.555, 0.61);
    let catch_dip = smoothstep(warped_cycle, 0.8, 0.88) - smoothstep(warped_cycle, 0.98, 1.0);
    (1.0 - feather_shut) * (1.0 - 0.35 * catch_dip)
}

/// The stroke's warped cycle fraction in 0..1 (web `euclideanModulo` of the
/// warped phase): the flat-wrist window's clock.
#[must_use]
pub fn warped_cycle(warped_phase: f64) -> f64 {
    if !warped_phase.is_finite() {
        return 0.0;
    }
    let cycles = warped_phase / std::f64::consts::TAU;
    cycles - cycles.floor()
}

/// Both hands' grip frames for this frame's rig state. Ski pole directions
/// come from the solved placements; the rower window from the stroke's
/// warped cycle fraction. `seats` is each hand's (left, right) seat radius
/// on the equipment: the web's are its hand-set grip radii, a modelled
/// athlete's are measured on the drawn equipment
/// ([`super::grip_surface`]).
#[must_use]
pub fn grip_frames(
    sport: Sport,
    rig: &SportRigPose,
    poles: Option<[PolePlacement; 2]>,
    warped_cycle: f64,
    seats: [f64; 2],
) -> [GripFrame; 2] {
    match sport {
        Sport::Rower => {
            let (sweep, feather) = match rig {
                SportRigPose::Rower(rower) => (rower.oar_sweep, rower.oar_feather),
                _ => (0.0, 0.0),
            };
            let rotations = oar_rotations(sweep, feather);
            let window = row_flat_wrist_window(warped_cycle);
            [(rotations[0], seats[0]), (rotations[1], seats[1])].map(|(base, radius)| {
                // Thumb faces the flat handle end at the inboard tip. Both
                // oar instances share the right-authored template, so the
                // handle end is local −X on each — the left instance's π
                // mirror rides inside `base` and must not be applied twice
                // by signing the vector here.
                GripFrame {
                    shaft_thumbward: rotate_vec(base, [-1.0, 0.0, 0.0]),
                    roll_reference: [0.0, -1.0, 0.0],
                    base,
                    palm_roll: false,
                    radius,
                    flat_window: window,
                    ski_bend_hint: [0.0; 3],
                }
            })
        }
        Sport::Skierg => {
            let directions = poles.map(|pair| [pair[0].direction, pair[1].direction]);
            // Web `solveSkierElbowDirection` + `setArmBendHint` (with the
            // raised lateral floor): the bend plane follows the technique
            // phase — down-forward at the plant, swinging aft through the
            // press, retracing the arc on recovery — projected perpendicular
            // to the shoulder→hand chord, with a lateral floor high enough
            // (0.2 + load/flight/collapse terms, the web's raised 0.24-class
            // floor) to keep the two-bone plane conditioned in every phase.
            // A static hint runs near the chord through parts of the cycle
            // and flips the elbow branch (the web's measured 0.19 m jumps;
            // this port measured a 1.74 rad wrist-demand snap at cyc 0.2745
            // under the Phase 7.5 fixed plant before this ported law).
            let (elbow_hint, lateral_floor, torso_pitch, pole_flight, pole_sweep) = match rig {
                SportRigPose::SkiErg(ski) => {
                    let sweep = ski.pole_sweep;
                    let cycle = ski.cycle_frac;
                    // Elbow arc: PLANT_ANGLE 2.9 → POLE_OFF_ANGLE π+1.1,
                    // press eased over the first 45% of sweep, recovery
                    // retracing the same arc.
                    let plant_angle = 2.9;
                    let pole_off_angle = std::f64::consts::PI + 1.1;
                    let press = (sweep / 0.45).clamp(0.0, 1.0);
                    let press_ease = press * press * (3.0 - 2.0 * press);
                    let angle = if cycle <= SKI_POLE_OFF_CYCLE {
                        plant_angle + press_ease * (pole_off_angle - plant_angle)
                    } else {
                        pole_off_angle + (1.0 - sweep) * (plant_angle - pole_off_angle)
                    };
                    let vertical = angle.cos();
                    let fore_aft = angle.sin();
                    // Web lateral floor: 0.2 + elbowLoad·0.04 +
                    // poleFlight·0.015 + collapse·poleContact·0.1.
                    let collapse =
                        smoothstep(sweep, 0.45, 0.85) * (1.0 - smoothstep(sweep, 0.9, 1.0));
                    let lateral = 0.2
                        + ski.elbow_load * 0.04
                        + ski.pole_flight * 0.015
                        + collapse * ski.pole_contact * 0.1;
                    (
                        [0.0, vertical, fore_aft],
                        lateral,
                        ski.joints.torso_lean,
                        ski.pole_flight,
                        ski.pole_sweep,
                    )
                }
                _ => ([0.0, -1.0, 0.0], 0.24, 0.0, 0.0, 0.0),
            };
            // Web `setArmBendHint` composition (renderer3dSkiAvatar.ts:868):
            // the up/aft components ride the elbow arc scaled by 0.78, with
            // a flight aft-bias term; the lateral is the phase floor. The
            // hint is authored in the avatar's `upper` (torso-pitched) frame
            // — the same frame the shoulder and hand targets live in — so
            // it must be rotated into the root frame by the torso pitch
            // before the solver projects it against the root-frame chord.
            // Projecting the unrotated hint (the pre-fix port) left the
            // down-back sagittal hint near-parallel to the down-back
            // shoulder→hand chord through the loaded press; its projection
            // collapsed (measured 0.138 with wild swings frame-to-frame)
            // and the two-bone elbow flipped branches (0.064 m elbow jump
            // at cyc 0.2770; the web holds ≤0.0005 m through the same
            // window — its torso pitch de-parallels hint and chord).
            let bend_up = elbow_hint[1] * 0.78;
            let bend_aft = elbow_hint[2] * 0.78 - pole_flight * pole_sweep * 0.4;
            let upper_local_hint = [0.0, bend_up, bend_aft];
            let pitch = torso_pitch;
            let root_hint = [
                upper_local_hint[0],
                upper_local_hint[1] * pitch.cos() - upper_local_hint[2] * pitch.sin(),
                upper_local_hint[1] * pitch.sin() + upper_local_hint[2] * pitch.cos(),
            ];
            [(-1.0, 0), (1.0, 1)].map(|(side, index)| {
                let direction = directions.map_or([0.0, -1.0, 0.0], |pair| pair[index]);
                GripFrame {
                    shaft_thumbward: [-direction[0], -direction[1], -direction[2]],
                    roll_reference: if side < 0.0 {
                        [1.0, 0.0, 0.0]
                    } else {
                        [-1.0, 0.0, 0.0]
                    },
                    base: pole_rotation(direction),
                    palm_roll: true,
                    radius: seats[index],
                    flat_window: 1.0,
                    // The hint's up/aft ride the elbow arc (in the torso
                    // frame, rotated to root); the lateral is the phase
                    // floor. The chord projection happens in the solver,
                    // against the solved target (web recomputes it after
                    // the contact solve).
                    ski_bend_hint: [
                        side * lateral_floor + root_hint[0],
                        root_hint[1],
                        root_hint[2],
                    ],
                }
            })
        }
        Sport::Bike => {
            let rotation = bike::HOOD_ROTATION_X;
            let base = super::equipment::axis_angle([1.0, 0.0, 0.0], rotation);
            seats.map(|radius| GripFrame {
                shaft_thumbward: [0.0, -rotation.sin(), rotation.cos()],
                roll_reference: [0.0, -rotation.cos(), -rotation.sin()],
                base,
                palm_roll: false,
                radius,
                flat_window: 1.0,
                ski_bend_hint: [0.0; 3],
            })
        }
    }
}

/// The install-time closure options per sport (web `gripContractFor`).
#[must_use]
pub fn closure_options(sport: Sport, side: f64) -> ClosureOptions {
    let (surface, thumb_oppose, wrap_finger_stages) = match sport {
        Sport::Rower => (
            GripSurface {
                radius: row::SCULL_GRIP_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: Some(row::SCULL_GRIP_ANCHOR_FROM_END),
            },
            row::SCULL_THUMB_OPPOSE,
            false,
        ),
        Sport::Skierg => (
            GripSurface {
                radius: ski::POLE_GRIP_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: None,
            },
            ski::POLE_THUMB_OPPOSE,
            false,
        ),
        Sport::Bike => (
            GripSurface {
                radius: bike::HOOD_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: None,
            },
            bike::HOOD_THUMB_OPPOSE,
            true,
        ),
    };
    ClosureOptions {
        side,
        surface,
        thumb_oppose,
        finger_flesh: None,
        thumb_flesh: None,
        thumb_pose_surface: None,
        wrap_finger_stages,
    }
}

/// Why a modelled athlete's hand has no digit chains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HandChainError {
    /// The contract names no helper for this digit's segment.
    #[error("the {hand:?} hand has no {segment:?} helper for the {digit:?}")]
    MissingHelper {
        /// The hand.
        hand: Side,
        /// The digit.
        digit: Digit,
        /// The segment.
        segment: Segment,
    },
    /// A helper's joint does not hang from its hand's bone.
    #[error("helper joint {0} does not hang from its hand")]
    NotUnderHand(usize),
}

/// The digits in the web's closure order (`collectHandDigitChains`), with
/// the names the closure reads.
const WEB_DIGITS: [(Digit, &str); 5] = [
    (Digit::Index, "index"),
    (Digit::Middle, "middle"),
    (Digit::Ring, "ring"),
    (Digit::Pinky, "pinky"),
    (Digit::Thumb, "thumb"),
];

/// One hand's digit chains on a modelled athlete (web
/// `collectHandDigitChains`): each helper's rest transform composed down
/// from the hand bone, the finger carrier taken as the cup node of the
/// chains that hang from it, and each tip's length the one the exporter
/// measured on the mesh, where the web estimates it from the distal bone.
/// The helpers are found by their roles (`Athlete::helper`).
///
/// # Errors
///
/// [`HandChainError`] when a digit's helper is missing or does not hang
/// from the hand.
pub fn athlete_hand_chains(
    athlete: &Athlete,
    side: Side,
) -> Result<Vec<HandDigitChain>, HandChainError> {
    let hand = athlete.joint(BoneRole::sided(side, Limb::Hand));
    let carrier = athlete.helper(side, None, Segment::Carrier);
    let mut chains = Vec::with_capacity(WEB_DIGITS.len());
    for (digit, name) in WEB_DIGITS {
        let mut joints = Vec::with_capacity(3);
        let mut cup_node = None;
        for segment in [Segment::Proximal, Segment::Intermediate, Segment::Distal] {
            let joint = athlete.helper(side, Some(digit), segment).ok_or(
                HandChainError::MissingHelper {
                    hand: side,
                    digit,
                    segment,
                },
            )?;
            let mut path = Vec::new();
            let mut node = joint;
            while node != hand {
                if path.len() > athlete.joints.len() {
                    return Err(HandChainError::NotUnderHand(joint));
                }
                path.push(node);
                node = athlete.joints[node]
                    .parent
                    .ok_or(HandChainError::NotUnderHand(joint))?;
            }
            let mut position = [0.0; 3];
            let mut quaternion = [0.0, 0.0, 0.0, 1.0];
            for &step in path.iter().rev() {
                let rest = &athlete.joints[step];
                position = add_vec(position, rotate_vec(quaternion, rest.translation));
                quaternion = quat_mul(quaternion, rest.rotation);
                if cup_node.is_none() && Some(step) == carrier {
                    cup_node = Some(DigitJoint {
                        helper: rest.name.clone(),
                        position,
                        quaternion,
                    });
                }
            }
            joints.push(DigitJoint {
                helper: athlete.joints[joint].name.clone(),
                position,
                quaternion,
            });
        }
        chains.push(HandDigitChain {
            digit: name,
            joints,
            tip_length: *athlete.hands.get(side).tip_lengths.get(digit),
            cup_node,
        });
    }
    Ok(chains)
}

/// A modelled athlete's digit flesh as the closure takes it: each digit's
/// stations from its contract (Layer C step A), replacing the web's
/// allowances ([`closure_options`]). Nothing is added for skin pressed on a
/// grip: the closure seats the measured skin on the surface.
#[must_use]
pub fn athlete_closure_flesh(hand: &HandConstants) -> (FingerFlesh, StationFlesh) {
    let station = |flesh: &DigitFlesh| StationFlesh {
        intermediate: flesh.intermediate,
        distal: flesh.distal,
        pad: flesh.pad,
    };
    let digits = &hand.digit_flesh;
    (
        FingerFlesh {
            index: station(&digits.index),
            middle: station(&digits.middle),
            ring: station(&digits.ring),
            pinky: station(&digits.pinky),
        },
        station(&digits.thumb),
    )
}

/// A modelled athlete's closure options for one sport and hand: the web's
/// ([`closure_options`]) with the surface measured on the drawn equipment
/// (`surface`, [`super::grip_surface`]) in place of the web's hand-set
/// cylinder, the athlete's own digit flesh ([`athlete_closure_flesh`]) and,
/// on the SkiErg, the thumb's opposition toward the top of the grip
/// ([`ski_thumb_toward_the_grip_top`], derived with that flesh on the shaft
/// under the palm: a cylinder of the measured seat radius), and, on the
/// RowErg, the thumb's opposition that seats it on the handle's end face
/// ([`row_thumb_on_the_end_face`]), or the web's when none seats it.
#[must_use]
pub fn athlete_closure_options(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    chains: &[HandDigitChain],
    surface: &GripSurface,
) -> ClosureOptions {
    let mut options = closure_options(sport, side.sign());
    options.surface = surface.clone();
    let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
    options.finger_flesh = Some(fingers);
    options.thumb_flesh = Some(thumb);
    if sport == Sport::Rower
        && let Some(oppose) = row_thumb_on_the_end_face(chains, frame, &options)
    {
        options.thumb_oppose = oppose;
    }
    if sport == Sport::Skierg {
        // The SkiErg thumb lies along the pole toward its handle end (the
        // owner's rule), and the drawn grip ends below it: the straight
        // thumb reaches past the grip's top. So its direction is derived,
        // and its joints are posed, on the shaft under the palm: a cylinder
        // of the measured seat radius with no end, as on `main`. The contact
        // is still reported against the drawn grip, where the pad is not
        // seated. Seating it is an open Layer C item.
        let pole = GripSurface {
            radius: surface.radius,
            shape: GripShape::Cylinder,
            thumb_end_axial: None,
        };
        let mut shaft = options.clone();
        shaft.surface = pole.clone();
        if let Some(oppose) = ski_thumb_toward_the_grip_top(chains, side, frame, &shaft) {
            options.thumb_oppose = oppose;
        }
        options.thumb_pose_surface = Some(pole);
    }
    options
}

/// One sport's grip table for a modelled athlete's hand: its closure options
/// ([`athlete_closure_options`]) on [`athlete_hand_chains`], solved in the
/// hand's measured frame on the measured `surface`.
///
/// # Errors
///
/// [`HandChainError`] as [`athlete_hand_chains`].
pub fn athlete_grip_table(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    surface: &GripSurface,
) -> Result<GripTable, HandChainError> {
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, sport, side, frame, &chains, surface);
    let rest = |name: &str| {
        athlete
            .joint_index(name)
            .map(|joint| athlete.joints[joint].rotation)
    };
    Ok(solve_grip_table_with_frame(&chains, &options, &rest, frame))
}

/// SkiErg: the thumb's opposition that lays the thumb along the pole toward
/// the top of the grip.
///
/// The closure touches a continuous shaft with the thumb's pad only, so the
/// thumb meets a pole only while it lies nearly along it. That holds in two
/// ranges of the opposition: one with the thumb toward the top of the grip,
/// and one with it toward the tip, folded across the fingers. The web's
/// 1.75 rad (`gripContractFor`) is in the second range, on the web's hand and
/// on this athlete's. On a ski pole the thumb is toward the top of the grip.
///
/// No angle is fitted. The opposition turns the thumb about its root's local
/// Z (the closure applies `side · opposition`). The turn that lays the thumb
/// exactly along the pole, toward the top, leaves its pad beside the pole.
/// From there the thumb turns toward the web's value a degree at a time, and
/// the first opposition at which the closure's own solve puts the pad on the
/// surface is taken, its edge found by bisection. `None` when the pad never
/// reaches the pole inside a quarter turn; the caller then keeps the web's
/// value.
#[must_use]
pub fn ski_thumb_toward_the_grip_top(
    chains: &[HandDigitChain],
    side: Side,
    frame: HandFrame,
    options: &ClosureOptions,
) -> Option<f64> {
    let root = chains
        .iter()
        .find(|chain| chain.digit == "thumb")?
        .joints
        .first()?
        .quaternion;
    let x = rotate_vec(root, [1.0, 0.0, 0.0]);
    let y = rotate_vec(root, [0.0, 1.0, 0.0]);
    let shaft = frame.thumbward(side.sign());
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (along_x, along_y) = (dot(shaft, x), dot(shaft, y));
    if along_x.hypot(along_y) < 1e-6 {
        return None;
    }
    // The thumb points along its root's local Y.
    let parallel = side.sign() * (along_y.atan2(along_x) - std::f64::consts::FRAC_PI_2);
    let step = (options.thumb_oppose - parallel).signum().to_radians();
    first_on_the_surface(chains, frame, options, parallel, step)
}

/// RowErg: the thumb's opposition that seats it on the handle's end face,
/// with the hand held where the web holds it (the end 40 mm thumb-ward of
/// the channel centre, [`GripSurface::thumb_end_axial`]).
///
/// The web's 0.3 rad (`SCULL_THUMB_OPPOSE`) was set on the web's hand. On
/// this athlete's longer first thumb segment it carries the thumb's knuckle
/// inside that end, where no flexion brings it back, so the pad cannot rest
/// on the face. The closure presses the end with the thumb's pad, so the
/// thumb seats once its knuckle, with its flesh, no longer lies inside the
/// end. No angle is fitted. From the web's value the opposition turns a
/// degree at a time, both ways, and the first opposition at which the
/// closure's own solve seats the thumb is taken, its edge found by
/// bisection, as [`ski_thumb_toward_the_grip_top`] finds the SkiErg's. The
/// nearer of the two directions wins. `None` when the thumb never seats
/// inside a quarter turn either way; the caller then keeps the web's value.
#[must_use]
pub fn row_thumb_on_the_end_face(
    chains: &[HandDigitChain],
    frame: HandFrame,
    options: &ClosureOptions,
) -> Option<f64> {
    let web = options.thumb_oppose;
    let step = 1.0_f64.to_radians();
    let up = first_on_the_surface(chains, frame, options, web, step);
    let down = first_on_the_surface(chains, frame, options, web, -step);
    match (up, down) {
        (Some(up), Some(down)) => Some(if (up - web).abs() <= (down - web).abs() {
            up
        } else {
            down
        }),
        (up, down) => up.or(down),
    }
}

/// The first opposition from `from`, turning by `step` a time (at most a
/// quarter turn), at which the closure's own solve puts the thumb's pad on
/// the surface, its edge found by bisection. `None` when it never does.
fn first_on_the_surface(
    chains: &[HandDigitChain],
    frame: HandFrame,
    options: &ClosureOptions,
    from: f64,
    step: f64,
) -> Option<f64> {
    let mut trial = options.clone();
    let mut on_the_surface = |oppose: f64| {
        trial.thumb_oppose = oppose;
        solve_hand_grip_closure_with_frame(chains, &trial, frame)
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .is_some_and(|contact| contact.surface_distance.abs() < ON_THE_SURFACE)
    };
    let mut before = from;
    for _ in 0..90 {
        let after = before + step;
        if on_the_surface(after) {
            let (mut off, mut on) = (before, after);
            for _ in 0..24 {
                let middle = 0.5 * (off + on);
                if on_the_surface(middle) {
                    on = middle;
                } else {
                    off = middle;
                }
            }
            return Some(on);
        }
        before = after;
    }
    None
}

/// How the pole pivots in a closed SkiErg hand: about the strap's anchor,
/// in the plane of the palm, from the web between the thumb and the index
/// finger to the heel of the palm. All in the hand's own frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PolePivot {
    /// The strap's anchor: the point of the closure's channel axis level
    /// with the web, midway between the thumb's and the index finger's
    /// roots along the axis.
    pub anchor: [f64; 3],
    /// The channel axis at the closure's hold, thumb-ward (pivot 0).
    pub thumbward: [f64; 3],
    /// The hand's long axis made square to [`Self::thumbward`]: a positive
    /// pivot turns the thumb-ward end of the pole toward the fingers.
    pub distal: [f64; 3],
    /// The channel's centre at pivot 0, where the pole's grip is drawn.
    pub centre: [f64; 3],
    /// The least pivot the closed digits allow, radians (negative).
    pub least: f64,
    /// The most, radians.
    pub most: f64,
    /// The digit that bounds [`Self::least`] and the one that bounds
    /// [`Self::most`].
    pub binding: [&'static str; 2],
    /// The clearance the bound holds: the closure's own least clearance at
    /// pivot 0, or [`WRAP_MAX_PENETRATION`] inside the surface where that is
    /// less deep, metres.
    pub bound: f64,
}

impl PolePivot {
    /// The pole's thumb-ward axis at `pivot`, in the hand's frame.
    #[must_use]
    pub fn axis(&self, pivot: f64) -> [f64; 3] {
        let (sin, cos) = pivot.sin_cos();
        std::array::from_fn(|k| cos * self.thumbward[k] + sin * self.distal[k])
    }

    /// The grip's centre at `pivot`: the channel's centre turned about the
    /// anchor with the pole.
    #[must_use]
    pub fn grip(&self, pivot: f64) -> [f64; 3] {
        let along: f64 = (0..3)
            .map(|k| (self.centre[k] - self.anchor[k]) * self.thumbward[k])
            .sum();
        let axis = self.axis(pivot);
        std::array::from_fn(|k| self.anchor[k] + along * axis[k])
    }
}

/// The SkiErg's pole pivot for `side`'s hand, measured as the closure
/// measures its digits: the closure is solved once on `surface` in `frame`,
/// its digits are held at their solved poses, and the surface is turned
/// about the strap's anchor in the palm's plane until a digit's clearance
/// falls below the bound ([`PolePivot::bound`]). The turn is stepped by a
/// tenth of a degree to 60 degrees each way, and its edge bisected.
///
/// # Errors
///
/// [`HandChainError`] as [`athlete_hand_chains`].
pub fn ski_pole_pivot(
    athlete: &Athlete,
    side: Side,
    frame: HandFrame,
    surface: &GripSurface,
) -> Result<PolePivot, HandChainError> {
    use rowplay_core::replay::hand_grip::{WRAP_MAX_PENETRATION, closure_clearance};
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, Sport::Skierg, side, frame, &chains, surface);
    let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
    let unit = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / n)
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let root = |digit: &str| {
        chains
            .iter()
            .find(|chain| chain.digit == digit)
            .map(|chain| chain.joints[0].position)
    };
    let centre = frame.channel_centre(surface.radius);
    // Signed pinky to index, as the closure signs its axis.
    let mut thumbward = unit(frame.curl_axis);
    if let (Some(index), Some(pinky)) = (root("index"), root("pinky")) {
        let delta: [f64; 3] = std::array::from_fn(|k| index[k] - pinky[k]);
        if dot(delta, thumbward) < 0.0 {
            thumbward = thumbward.map(|x| -x);
        }
    }
    let long = frame.long_axis;
    let along_long = dot(long, thumbward);
    let distal = unit(std::array::from_fn(|k| long[k] - along_long * thumbward[k]));
    let web = match (root("thumb"), root("index")) {
        (Some(thumb), Some(index)) => std::array::from_fn(|k| 0.5 * (thumb[k] + index[k])),
        _ => centre,
    };
    let level = dot(std::array::from_fn(|k| web[k] - centre[k]), thumbward);
    let anchor: [f64; 3] = std::array::from_fn(|k| centre[k] + level * thumbward[k]);
    let mut pivot = PolePivot {
        anchor,
        thumbward,
        distal,
        centre,
        least: 0.0,
        most: 0.0,
        binding: ["", ""],
        bound: 0.0,
    };
    let clearance = |candidate: &PolePivot, turn: f64| {
        closure_clearance(
            &chains,
            &options,
            &closure,
            candidate.grip(turn),
            candidate.axis(turn),
        )
        .into_iter()
        .map(|contact| {
            let least = contact
                .segment_surface_distance
                .map_or(contact.surface_distance, |segment| {
                    segment.min(contact.surface_distance)
                });
            (least, contact.digit)
        })
        .fold((f64::INFINITY, String::new()), |best, next| {
            if next.0 < best.0 { next } else { best }
        })
    };
    let bound = clearance(&pivot, 0.0).0.min(-WRAP_MAX_PENETRATION);
    pivot.bound = bound;
    let digit_name = |name: &str| -> &'static str {
        ["index", "middle", "ring", "pinky", "thumb"]
            .into_iter()
            .find(|digit| *digit == name)
            .unwrap_or("none")
    };
    for (end, sign) in [(0usize, -1.0), (1usize, 1.0)] {
        let step = 0.1_f64.to_radians();
        let mut inside = 0.0;
        let mut outside = None;
        for k in 1..=600 {
            let turn = sign * step * f64::from(k);
            if clearance(&pivot, turn).0 < bound {
                outside = Some(turn);
                break;
            }
            inside = turn;
        }
        let edge = match outside {
            None => (inside, "none"),
            Some(mut out) => {
                for _ in 0..40 {
                    let middle = 0.5 * (inside + out);
                    if clearance(&pivot, middle).0 < bound {
                        out = middle;
                    } else {
                        inside = middle;
                    }
                }
                (inside, digit_name(&clearance(&pivot, out).1))
            }
        };
        if end == 0 {
            pivot.least = edge.0;
        } else {
            pivot.most = edge.0;
        }
        pivot.binding[end] = edge.1;
    }
    Ok(pivot)
}

/// A pad this near the surface is on it: the closure's own solve stops
/// within this of zero, metres.
const ON_THE_SURFACE: f64 = 1e-5;

fn add_vec(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

/// One sport's solved grip table: every helper's final local rotation plus
/// the contact count the gate asserts.
#[derive(Debug, Clone, PartialEq)]
pub struct GripTable {
    /// `(helper objectName, final local rotation xyzw)`, closure order.
    pub poses: Vec<(String, [f64; 4])>,
    /// Digits reporting contact.
    pub contacts: usize,
    /// Digits in the closure.
    pub digits: usize,
}

/// Solve the install-time closure for one sport in a hand's measured frame
/// and bake the helpers' final local rotations (web `applyGripHelpers`
/// composition over the solved poses): the cup helper holds the carrying
/// posture, every other helper composes rest × oppose × flex. Solved once
/// per sport switch, not per frame.
#[must_use]
pub fn solve_grip_table_with_frame(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    rest_rotation_of: &dyn Fn(&str) -> Option<[f64; 4]>,
    frame: HandFrame,
) -> GripTable {
    grip_table(
        chains,
        options,
        rest_rotation_of,
        &solve_hand_grip_closure_with_frame(chains, options, frame),
    )
}

fn grip_table(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    rest_rotation_of: &dyn Fn(&str) -> Option<[f64; 4]>,
    solved: &GripClosure,
) -> GripTable {
    let by_helper: std::collections::HashMap<
        &str,
        &rowplay_core::replay::hand_grip::DigitStagePose,
    > = solved
        .poses
        .iter()
        .map(|pose| (pose.helper.as_str(), pose))
        .collect();
    let mut poses = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for chain in chains {
        let mut helpers: Vec<&str> = Vec::with_capacity(4);
        if let Some(cup) = &chain.cup_node {
            helpers.push(cup.helper.as_str());
        }
        helpers.extend(chain.joints.iter().map(|joint| joint.helper.as_str()));
        for helper in helpers {
            if !seen.insert(helper) {
                continue;
            }
            let Some(rest) = rest_rotation_of(helper) else {
                continue;
            };
            let is_cup = helper.ends_with("Fingers");
            let (flex, oppose) = by_helper
                .get(helper)
                .map_or((0.0, 0.0), |pose| (pose.flex, pose.oppose));
            poses.push((
                helper.to_owned(),
                rowplay_core::replay::hand_grip::pose_digit_stage(
                    rest,
                    flex,
                    oppose,
                    options.side,
                    is_cup,
                ),
            ));
        }
    }
    GripTable {
        poses,
        contacts: solved
            .contacts
            .iter()
            .filter(|contact| contact.contact)
            .count(),
        digits: solved.contacts.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::pose::rig_targets;
    use super::*;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

    #[test]
    fn smoothstep_matches_the_three_blend() {
        assert_eq!(smoothstep(0.1, 0.2, 0.5), 0.0);
        assert_eq!(smoothstep(0.6, 0.2, 0.5), 1.0);
        assert!((smoothstep(0.35, 0.2, 0.5) - 0.5).abs() < 1e-15);
    }

    #[test]
    fn warped_cycle_wraps_like_euclidean_modulo() {
        use std::f64::consts::TAU;
        assert_eq!(warped_cycle(0.0), 0.0);
        assert!((warped_cycle(TAU) - 0.0).abs() < 1e-15);
        assert!((warped_cycle(-std::f64::consts::PI) - 0.5).abs() < 1e-15);
        assert_eq!(warped_cycle(f64::NAN), 0.0);
    }

    #[test]
    fn flat_window_opens_through_the_drive_only() {
        // Mid-drive the wrist stays flat; the feather window shuts it; the
        // deepest catch reach dips it without closing it.
        assert!((row_flat_wrist_window(0.2) - 1.0).abs() < 1e-12);
        assert_eq!(row_flat_wrist_window(0.54), 0.0);
        assert!((row_flat_wrist_window(0.9) - 0.65).abs() < 1e-12);
        assert!((row_flat_wrist_window(0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn closure_surfaces_use_the_per_sport_grip_contract_options() {
        // The per-sport closure options of the web's `gripContractFor` (`renderer3d.ts`).
        let rower = closure_options(Sport::Rower, -1.0);
        assert!((rower.surface.radius - 0.023).abs() < 1e-15);
        assert_eq!(rower.surface.thumb_end_axial, Some(0.04));
        assert!((rower.thumb_oppose - 0.3).abs() < 1e-15);
        assert!(!rower.wrap_finger_stages);
        let ski = closure_options(Sport::Skierg, 1.0);
        assert!((ski.surface.radius - 0.016).abs() < 1e-15);
        assert_eq!(ski.surface.thumb_end_axial, None);
        assert!((ski.thumb_oppose - 1.75).abs() < 1e-15);
        assert!(!ski.wrap_finger_stages);
        let bike = closure_options(Sport::Bike, -1.0);
        assert!((bike.surface.radius - 0.018).abs() < 1e-15);
        assert_eq!(bike.surface.thumb_end_axial, None);
        assert!((bike.thumb_oppose - 1.56).abs() < 1e-15);
        assert!(bike.wrap_finger_stages);
    }

    #[test]
    fn shafts_point_where_the_anatomy_needs_them() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let stroke = fallback_stroke_pose(sport, 1.0, 30.0);
            let rig = solve_rig_pose(sport, &stroke, 3.0, false);
            let targets = rig_targets(&rig);
            let frames = grip_frames(sport, &rig, targets.poles, 0.25, [0.02; 2]);
            for (side, frame) in [(-1.0, frames[0]), (1.0, frames[1])] {
                match sport {
                    // Thumb toward the inboard handle end: the shaft runs
                    // toward the midline on both sides.
                    Sport::Rower => assert!(
                        side * frame.shaft_thumbward[0] < -0.5,
                        "{side}: {:?}",
                        frame.shaft_thumbward
                    ),
                    // Thumb toward the grip top: the shaft runs from the
                    // basket back to the hand.
                    Sport::Skierg => {
                        let poles = targets.poles.expect("poles");
                        let pole = if side < 0.0 { poles[0] } else { poles[1] };
                        let back = [
                            pole.root[0] - pole.tip[0],
                            pole.root[1] - pole.tip[1],
                            pole.root[2] - pole.tip[2],
                        ];
                        let len =
                            (back[0] * back[0] + back[1] * back[1] + back[2] * back[2]).sqrt();
                        let dot = frame.shaft_thumbward[0] * back[0] / len
                            + frame.shaft_thumbward[1] * back[1] / len
                            + frame.shaft_thumbward[2] * back[2] / len;
                        assert!(dot > 0.999, "{side}: {dot}");
                        // Palm toward the midline.
                        assert_eq!(
                            frame.roll_reference,
                            if side < 0.0 {
                                [1.0, 0.0, 0.0]
                            } else {
                                [-1.0, 0.0, 0.0]
                            }
                        );
                        assert!(frame.palm_roll);
                    }
                    // The fixed hood frame, identical both sides.
                    Sport::Bike => {
                        assert!((frame.shaft_thumbward[1] - 0.237_702_626_427_134_6).abs() < 1e-12);
                        assert!((frame.shaft_thumbward[2] - 0.971_337_974_852_029_7).abs() < 1e-12);
                        assert!(!frame.palm_roll);
                    }
                }
            }
        }
    }
}
