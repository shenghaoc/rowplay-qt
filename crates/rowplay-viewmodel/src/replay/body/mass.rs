// SPDX-License-Identifier: GPL-3.0-or-later
//! The centre of mass of the posed athlete.
//!
//! Each segment has a part of the body mass, and its centre of mass is at a
//! part of the line between two joints of the posed skeleton. The parts are
//! those of Winter, *Biomechanics and Motor Control of Human Movement*
//! (4th ed., 2009), Table 4.1, read in a secondary source (the notebooks of
//! Duarte and Watanabe, BMC). The mass parts have the sum 1.

use glam::{DQuat, DVec3};
use rowplay_core::models::Sport;
use strum::VariantArray as _;

use super::super::athlete::{BoneRole, Limb, Side};
use super::super::equipment::quat_mul;
use super::{BONES, BodyPosed, BodySolver, JointPose};

/// Trunk, head and neck as one segment, from the hips (greater trochanter)
/// to the shoulders (glenohumeral joint): the part of the body mass and the
/// place of its centre from the hips.
///
/// The shoulders are those of the rest pose, carried by the chest. The
/// shoulder girdle moves the two joints on the chest (one forward and one
/// back where the hands of a sculler cross), and that does not move the
/// mass of the trunk.
pub const TRUNK: (f64, f64) = (0.578, 0.66);
/// One thigh, from the hip to the knee.
pub const THIGH: (f64, f64) = (0.100, 0.433);
/// One shank, from the knee to the ankle.
pub const SHANK: (f64, f64) = (0.0465, 0.433);
/// One foot. Winter gives its centre at one half of the line from the ankle
/// to the second toe. The skeleton has no toe joint, and the foot is in its
/// shoe: the mass is at the ankle. The error is at most one half of a foot
/// (0.13 m) for 2.9 % of the mass, and the feet do not move on the RowErg.
pub const FOOT: f64 = 0.0145;
/// One upper arm, from the shoulder to the elbow.
pub const UPPER_ARM: (f64, f64) = (0.028, 0.436);
/// One forearm, from the elbow to the wrist.
pub const FOREARM: (f64, f64) = (0.016, 0.430);
/// One hand. Winter gives its centre at 0.506 of the line from the wrist to
/// the knuckle of the middle finger. The centre of the grip is at that
/// place, to a centimetre.
pub const HAND: f64 = 0.006;

/// Returns the position and the rotation of each joint of `posed` in the
/// frame of the equipment.
#[must_use]
pub fn joint_positions(posed: &BodyPosed) -> ([DVec3; BONES], [DQuat; BONES]) {
    placed(&posed.locals)
}

fn placed(locals: &[JointPose; BONES]) -> ([DVec3; BONES], [DQuat; BONES]) {
    let mut position = [DVec3::ZERO; BONES];
    let mut rotation = [DQuat::IDENTITY; BONES];
    for &role in BoneRole::VARIANTS {
        let local = locals[role.index()];
        let (at, turn) = match role.parent() {
            None => (local.translation, local.rotation),
            Some(parent) => (
                position[parent.index()] + rotation[parent.index()] * local.translation,
                quat_mul(rotation[parent.index()], local.rotation),
            ),
        };
        position[role.index()] = at;
        rotation[role.index()] = turn;
    }
    (position, rotation)
}

/// Returns the centre of mass of the posed athlete (m), in the frame of the
/// equipment.
#[must_use]
pub fn centre_of_mass(solver: &BodySolver, sport: Sport, posed: &BodyPosed) -> DVec3 {
    let (position, rotation) = joint_positions(posed);
    let joint = |side: Side, limb: Limb| position[BoneRole::sided(side, limb).index()];
    let part = |from: DVec3, to: DVec3, (mass, place): (f64, f64)| mass * from.lerp(to, place);
    let [left, right] = Side::BOTH;
    let hips = joint(left, Limb::UpperLeg).midpoint(joint(right, Limb::UpperLeg));
    let chest = BoneRole::Chest.index();
    let shoulders = position[chest] + rotation[chest] * rest_shoulders(solver);
    let mut centre = part(hips, shoulders, TRUNK);
    for side in Side::BOTH {
        let [hip, knee, ankle] =
            [Limb::UpperLeg, Limb::LowerLeg, Limb::Foot].map(|limb| joint(side, limb));
        let [shoulder, elbow, wrist] =
            [Limb::UpperArm, Limb::Forearm, Limb::Hand].map(|limb| joint(side, limb));
        let hand = BoneRole::sided(side, Limb::Hand).index();
        centre += part(hip, knee, THIGH)
            + part(knee, ankle, SHANK)
            + FOOT * ankle
            + part(shoulder, elbow, UPPER_ARM)
            + part(elbow, wrist, FOREARM)
            + HAND * (wrist + rotation[hand] * solver.channel(sport, side));
    }
    centre
}

/// The middle of the two shoulder joints of the rest pose, in the frame of
/// the chest.
fn rest_shoulders(solver: &BodySolver) -> DVec3 {
    let (position, rotation) = placed(&solver.rest);
    let chest = BoneRole::Chest.index();
    let [left, right] =
        Side::BOTH.map(|side| position[BoneRole::sided(side, Limb::UpperArm).index()]);
    rotation[chest].conjugate() * (left.midpoint(right) - position[chest])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_are_the_whole_body() {
        let sum = TRUNK.0 + 2.0 * (THIGH.0 + SHANK.0 + FOOT + UPPER_ARM.0 + FOREARM.0 + HAND);
        assert!((sum - 1.0).abs() < 1e-12, "{sum}");
    }
}
