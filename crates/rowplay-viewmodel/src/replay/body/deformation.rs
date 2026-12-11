// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame's deformation block (ADR 0025): the corrective shapes'
//! weights and the shoulder helpers' rotations. Each is a function of the
//! posed bones alone.
//!
//! **A shoulder helper** turns half of the way with its upper arm: its
//! rotation relative to the clavicle is midway, on the shorter arc, between
//! the upper arm's rest rotation and its posed one. The skin between the
//! clavicle and the arm is weighted to it, so that skin turns in two steps
//! and keeps its width.
//!
//! **A corrective shape** is whole at its key, the rotation of the joint it
//! corrects at the pose the shape was derived at, and absent at rest.
//!
//! - An elbow's or a knee's weight follows the included angle between its
//!   two bones: 0 at the rest pose's angle, 1 at the key's, and linear
//!   between.
//! - A wrist's or a shoulder's weight follows the angle between the bone's
//!   direction and its direction at the key: 1 at the key and falling
//!   linearly to 0 at the rest pose's angle from the key. The included
//!   angle cannot drive a ball joint: it is the same for every direction
//!   the bone leaves the rest pose in.
//!
//! Both read only where the bone points. A shape puts back the width the
//! bend took, and the bend is the same whatever the bone's turn about its
//! own length, which the SkiErg puts on the forearm joint.
//!
//! The hinge law is the exploration's (`explore/athlete`, D4), with the rest
//! pose's own angle where it used 175°. Its ball law measured the whole
//! rotation's distance from the key, the turn about the bone's length
//! included.

use rowplay_core::replay::two_bone::{dot, length, scale};

use super::super::athlete::{Athlete, BoneRole, Limb, Side};
use super::super::equipment::rotate_vec;
use super::super::frame;
use super::{BONES, BodyError, BodySolver, Deformation, JointPose};
use rowplay_core::replay::vector::quat_slerp;

/// What turns a posed bone into one corrective shape's weight.
#[derive(Debug, Clone, Copy)]
enum Driver {
    /// An elbow or a knee: the included angle between its bones.
    Hinge {
        /// The joint whose rotation bends the hinge.
        bone: BoneRole,
        /// From the joint to its parent, in the parent's space, unit.
        upper: [f64; 3],
        /// From the joint to its child, in the joint's space, unit.
        lower: [f64; 3],
        /// The included angle at rest and at the key, radians.
        rest: f64,
        key: f64,
    },
    /// A wrist or a shoulder: where its bone points, against the key.
    Ball {
        bone: BoneRole,
        /// The bone's length, in the joint's space, unit.
        along: [f64; 3],
        /// The bone's direction at the key, in the parent's space, unit.
        key: [f64; 3],
        /// The rest pose's angle from the key, radians.
        rest: f64,
    },
}

/// The included angle between a hinge's bones when the joint's rotation
/// relative to its parent is `rotation`, radians: π is straight.
fn included(upper: [f64; 3], lower: [f64; 3], rotation: [f64; 4]) -> f64 {
    between(upper, rotate_vec(rotation, lower))
}

/// The angle between two unit vectors, radians.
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

/// The least a key must differ from the rest pose, radians (about 6°): a
/// nearer key would switch its shape on over a few degrees.
const LEAST_KEY_TURN: f64 = 0.1;

/// The drivers of the athlete's corrective shapes, in the frame's order;
/// none for an athlete without shapes.
#[derive(Debug, Clone)]
pub(super) struct Drivers(Option<[Driver; frame::CORRECTIVE_COUNT]>);

impl Drivers {
    /// # Errors
    /// A key within [`LEAST_KEY_TURN`] of the rest pose, or a hinge whose
    /// key is straighter than its rest pose.
    pub(super) fn new(athlete: &Athlete, rest: &[JointPose; BONES]) -> Result<Self, BodyError> {
        let Some(keys) = athlete.corrective_keys else {
            return Ok(Self(None));
        };
        let unit = |v: [f64; 3]| scale(v, 1.0 / length(v));
        let mut drivers = Vec::with_capacity(frame::CORRECTIVE_COUNT);
        // The frame's order: elbows, knees, wrists, shoulders, left first.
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
                    // A hand's length is measured on it; an upper arm's
                    // runs to its elbow.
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
    /// The deformation block that goes with the posed bones `locals`.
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

    /// Rounding only.
    const EXACT: f64 = 1e-12;

    fn turned(bone: BoneRole, rotation: [f64; 4]) -> [JointPose; BONES] {
        let mut locals = [JointPose::REST; BONES];
        locals[bone.index()].rotation = rotation;
        locals
    }

    #[test]
    fn a_hinge_weighs_by_its_included_angle() {
        // A bone along +Y under a parent along +Y: turned by θ about X,
        // the included angle is π − θ. Rest is bent 0.2, the key 1.2.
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
        // Straighter than rest and deeper than the key: clamped.
        assert!(weight(0.0).abs() < EXACT);
        assert!((weight(2.0) - 1.0).abs() < EXACT);
        // A turn about the bone's own length leaves the angle alone.
        let twisted = super::super::quat_mul(
            axis_angle([1.0, 0.0, 0.0], 0.7),
            axis_angle([0.0, 1.0, 0.0], 1.0),
        );
        assert!((driver.weight(&turned(bone, twisted)) - 0.5).abs() < EXACT);
    }

    #[test]
    fn a_ball_weighs_by_where_its_bone_points() {
        // A bone along +Y; at the key it is turned 1.0 about Z, to
        // (−sin 1, cos 1, 0), and it rests unturned.
        let bone = BoneRole::LeftHand;
        let driver = Driver::Ball {
            bone,
            along: [0.0, 1.0, 0.0],
            key: [-1.0_f64.sin(), 1.0_f64.cos(), 0.0],
            rest: 1.0,
        };
        let weight = |axis, angle| driver.weight(&turned(bone, axis_angle(axis, angle)));
        // 0.25 of the way: 0.75 from the key, 1 − 0.75 / 1.0.
        assert!((weight([0.0, 0.0, 1.0], 0.25) - 0.25).abs() < EXACT);
        assert!(weight([0.0, 0.0, 1.0], 0.0).abs() < EXACT);
        assert!((weight([0.0, 0.0, 1.0], 1.0) - 1.0).abs() < EXACT);
        // As far past the key as short of it weighs the same.
        assert!((weight([0.0, 0.0, 1.0], 1.75) - 0.25).abs() < EXACT);
        // Turned the other way, or as far about another axis (to
        // (0, cos 1, sin 1), acos(cos² 1) = 1.27 from the key): further
        // from the key than rest is.
        assert!(weight([0.0, 0.0, 1.0], -0.5).abs() < EXACT);
        assert!(weight([1.0, 0.0, 0.0], 1.0).abs() < EXACT);
        // A turn about the bone's own length changes nothing.
        let twisted = super::super::quat_mul(
            axis_angle([0.0, 0.0, 1.0], 0.25),
            axis_angle([0.0, 1.0, 0.0], 2.0),
        );
        assert!((driver.weight(&turned(bone, twisted)) - 0.25).abs() < EXACT);
    }
}
