// SPDX-License-Identifier: GPL-3.0-or-later
//! The deformation block of the frame (ADR 0025): the weights of the
//! corrective shapes and the rotations of the shoulder helpers. Each is a
//! function of the posed bones only.
//!
//! A shoulder helper has the rotation halfway, on the shorter arc, between
//! the rest rotation and the posed rotation of its upper arm.
//!
//! A corrective shape has the weight 1 at its key and 0 at rest:
//!
//! - Elbow and knee: linear in the included angle between the two bones,
//!   from 0 at the angle of the rest pose to 1 at the key.
//! - Wrist and shoulder: linear in the angle between the direction of the
//!   bone and its direction at the key. The included angle is the same for
//!   all directions from the rest pose, thus it cannot drive a ball joint.
//!
//! A turn of the bone about its length does not change a weight.

use rowplay_core::replay::two_bone::{dot, length, scale};

use super::super::athlete::{Athlete, BoneRole, Limb, Side};
use super::super::equipment::rotate_vec;
use super::super::frame;
use super::{BONES, BodyError, BodySolver, Deformation, JointPose};
use rowplay_core::replay::vector::quat_slerp;

/// The input that gives the weight of one corrective shape.
#[derive(Debug, Clone, Copy)]
enum Driver {
    /// An elbow or a knee.
    Hinge {
        bone: BoneRole,
        /// Unit vector from the joint to its parent, in the parent's space.
        upper: [f64; 3],
        /// Unit vector from the joint to its child, in the joint's space.
        lower: [f64; 3],
        /// The included angle at rest and at the key in radians.
        rest: f64,
        key: f64,
    },
    /// A wrist or a shoulder.
    Ball {
        bone: BoneRole,
        /// Unit vector along the bone, in the joint's space.
        along: [f64; 3],
        /// Unit direction of the bone at the key, in the parent's space.
        key: [f64; 3],
        /// Angle of the rest pose from the key in radians.
        rest: f64,
    },
}

/// Returns the included angle of a hinge in radians for the joint rotation
/// `rotation`. π is straight.
fn included(upper: [f64; 3], lower: [f64; 3], rotation: [f64; 4]) -> f64 {
    between(upper, rotate_vec(rotation, lower))
}

fn between(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(a, b).clamp(-1.0, 1.0).acos()
}

impl Driver {
    fn weight(&self, locals: &[JointPose; BONES]) -> f64 {
        match *self {
            Driver::Hinge {
                bone,
                upper,
                lower,
                rest,
                key,
            } => {
                let angle = included(upper, lower, locals[bone.index()].rotation);
                ((rest - angle) / (rest - key)).clamp(0.0, 1.0)
            }
            Driver::Ball {
                bone,
                along,
                key,
                rest,
            } => {
                let angle = between(rotate_vec(locals[bone.index()].rotation, along), key);
                (1.0 - angle / rest).clamp(0.0, 1.0)
            }
        }
    }
}

/// The minimum angle between a key and the rest pose in radians. A nearer
/// key gives the shape its full weight in a few degrees.
const LEAST_KEY_TURN: f64 = 0.1;

/// The drivers of the corrective shapes in frame order, if the athlete has
/// shapes.
#[derive(Debug, Clone)]
pub(super) struct Drivers(Option<[Driver; frame::CORRECTIVE_COUNT]>);

impl Drivers {
    /// # Errors
    /// Returns an error for a key nearer than [`LEAST_KEY_TURN`] to the rest
    /// pose, or for a hinge key that is straighter than the rest pose.
    pub(super) fn new(athlete: &Athlete, rest: &[JointPose; BONES]) -> Result<Self, BodyError> {
        let Some(keys) = athlete.corrective_keys else {
            return Ok(Self(None));
        };
        let unit = |v: [f64; 3]| scale(v, 1.0 / length(v));
        let mut drivers = Vec::with_capacity(frame::CORRECTIVE_COUNT);
        // Frame order: elbows, knees, wrists, shoulders, left first.
        let shapes = [
            (Limb::Forearm, Some(Limb::Hand)),
            (Limb::LowerLeg, Some(Limb::Foot)),
            (Limb::Hand, None),
            (Limb::UpperArm, None),
        ];
        for (pair, (limb, child)) in shapes.into_iter().enumerate() {
            for (s, side) in Side::BOTH.into_iter().enumerate() {
                let at = pair * 2 + s;
                let key = keys[at];
                let bone = BoneRole::sided(side, limb);
                let refuse = |reason: &str| {
                    BodyError::CorrectiveKey(format!("{}: {reason}", frame::CORRECTIVE_NAMES[at]))
                };
                let driver = if let Some(child) = child {
                    let upper = unit(scale(rest[bone.index()].translation, -1.0));
                    let lower = unit(rest[BoneRole::sided(side, child).index()].translation);
                    let angle = |rotation| included(upper, lower, rotation);
                    let (rest, key) = (angle(rest[bone.index()].rotation), angle(key));
                    if rest - key < LEAST_KEY_TURN {
                        return Err(refuse("the key does not bend the joint past its rest pose"));
                    }
                    Driver::Hinge {
                        bone,
                        upper,
                        lower,
                        rest,
                        key,
                    }
                } else {
                    // The hand has its own long axis. The upper arm points
                    // to its elbow.
                    let along = if limb == Limb::Hand {
                        unit(athlete.hands.get(side).long_axis)
                    } else {
                        unit(rest[BoneRole::sided(side, Limb::Forearm).index()].translation)
                    };
                    let key = rotate_vec(key, along);
                    let rest = between(rotate_vec(rest[bone.index()].rotation, along), key);
                    if rest < LEAST_KEY_TURN {
                        return Err(refuse("the key points where the rest pose does"));
                    }
                    Driver::Ball {
                        bone,
                        along,
                        key,
                        rest,
                    }
                };
                drivers.push(driver);
            }
        }
        Ok(Self(drivers.try_into().ok()))
    }
}

impl BodySolver {
    pub(super) fn deformation(&self, locals: &[JointPose; BONES]) -> Deformation {
        let mut correctives = [0.0; frame::CORRECTIVE_COUNT];
        if let Some(drivers) = &self.drivers.0 {
            for (weight, driver) in correctives.iter_mut().zip(drivers) {
                *weight = driver.weight(locals);
            }
        }
        Deformation {
            correctives,
            shoulder_halves: [BoneRole::LeftUpperArm, BoneRole::RightUpperArm].map(|arm| {
                quat_slerp(
                    self.rest[arm.index()].rotation,
                    locals[arm.index()].rotation,
                    0.5,
                )
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::equipment::axis_angle;
    use super::*;

    const EXACT: f64 = 1e-12;

    fn turned(bone: BoneRole, rotation: [f64; 4]) -> [JointPose; BONES] {
        let mut locals = [JointPose::REST; BONES];
        locals[bone.index()].rotation = rotation;
        locals
    }

    #[test]
    fn a_hinge_weighs_by_its_included_angle() {
        // A turn of θ about X gives the included angle π − θ. The rest bend
        // is 0.2 and the key is 1.2.
        let bone = BoneRole::LeftForearm;
        let driver = Driver::Hinge {
            bone,
            upper: [0.0, -1.0, 0.0],
            lower: [0.0, 1.0, 0.0],
            rest: std::f64::consts::PI - 0.2,
            key: std::f64::consts::PI - 1.2,
        };
        let weight = |bend| driver.weight(&turned(bone, axis_angle([1.0, 0.0, 0.0], bend)));
        // (0.7 − 0.2) / (1.2 − 0.2) = 0.5.
        assert!((weight(0.7) - 0.5).abs() < EXACT);
        assert!(weight(0.2).abs() < EXACT);
        assert!((weight(1.2) - 1.0).abs() < EXACT);
        assert!(weight(0.0).abs() < EXACT);
        assert!((weight(2.0) - 1.0).abs() < EXACT);
        // A turn about the length of the bone does not change the angle.
        let twisted = super::super::quat_mul(
            axis_angle([1.0, 0.0, 0.0], 0.7),
            axis_angle([0.0, 1.0, 0.0], 1.0),
        );
        assert!((driver.weight(&turned(bone, twisted)) - 0.5).abs() < EXACT);
    }

    #[test]
    fn a_ball_weighs_by_where_its_bone_points() {
        // At the key the bone has a turn of 1.0 about Z. At rest it has no
        // turn.
        let bone = BoneRole::LeftHand;
        let driver = Driver::Ball {
            bone,
            along: [0.0, 1.0, 0.0],
            key: [-1.0_f64.sin(), 1.0_f64.cos(), 0.0],
            rest: 1.0,
        };
        let weight = |axis, angle| driver.weight(&turned(bone, axis_angle(axis, angle)));
        assert!((weight([0.0, 0.0, 1.0], 0.25) - 0.25).abs() < EXACT);
        assert!(weight([0.0, 0.0, 1.0], 0.0).abs() < EXACT);
        assert!((weight([0.0, 0.0, 1.0], 1.0) - 1.0).abs() < EXACT);
        // The same distance after the key gives the same weight.
        assert!((weight([0.0, 0.0, 1.0], 1.75) - 0.25).abs() < EXACT);
        // The opposite direction, or a different axis (1.27 from the key),
        // is farther from the key than the rest pose.
        assert!(weight([0.0, 0.0, 1.0], -0.5).abs() < EXACT);
        assert!(weight([1.0, 0.0, 0.0], 1.0).abs() < EXACT);
        // A turn about the length of the bone changes nothing.
        let twisted = super::super::quat_mul(
            axis_angle([0.0, 0.0, 1.0], 0.25),
            axis_angle([0.0, 1.0, 0.0], 2.0),
        );
        assert!((driver.weight(&turned(bone, twisted)) - 0.25).abs() < EXACT);
    }
}
