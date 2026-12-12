// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg pose from its reference strokes ([`StrokeClips`]) and the
//! stateless IK layer that closes its contacts. `docs/athlete-motion.md`
//! gives the blend and the steps of the IK layer. Only a pivot out of the
//! range of the hand ([`PolePivot`]) turns the hand.
//!
//! At construction, the solver examines the arms of each clip at each
//! sample against the joint ranges (`BodyError::StrokeRange`).

use rowplay_core::replay::arm_ik::{
    ArmGoal, ArmIk, ArmLengths, ArmPose, Infeasible, Limit, Metres, SwivelChoice,
};
use rowplay_core::replay::joint_angles::{
    ELBOW_CARRYING_ANGLE, SHOULDER_AXIAL_ROTATION, SHOULDER_LEAST_ELEVATION, SegmentFrame, hinge,
    humerothoracic, swing_twist,
};
use rowplay_core::replay::rig_pose::SkiErgRigPose;
use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;
use rowplay_core::replay::vector::{lerp, quat_conjugate};

use super::super::athlete::{BoneRole, Limb, Side};
use super::super::equipment::{axis_angle, quat_mul, rotate_vec};
#[cfg(doc)]
use super::super::grip::PolePivot;
use super::super::pose::{PolePlacement, Residuals, geometry};
#[cfg(doc)]
use super::super::stroke_clip::StrokeClips;
use super::super::stroke_clip::{Blend, ClipSample, StrokeClip};
use super::{
    BONES, BodyPosed, BodySolver, Flexion, IDENTITY, Work, add, cross, dot, length, normalise,
    scale, slot, solve_limb, sub, unit_or,
};
use rowplay_core::replay::joint_angles::Radians;
use rowplay_core::replay::rig_pose::SportRigPose;

/// Pole length from the grip centre to the tip in metres.
const POLE: f64 = geometry::SKI_POLE_LENGTH;
/// Height of the snow in the rig frame.
const SNOW: f64 = geometry::SKI_CONTACT_Y;
/// Distance of the basket from the tip in metres.
const BASKET_RISE: f64 = rowplay_core::replay::ski_equipment::POLE_BASKET_RISE;

/// One arm as the clip holds it, in the rig frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipArm {
    /// Shoulder centre.
    pub shoulder: [f64; 3],
    /// Elbow centre.
    pub elbow: [f64; 3],
    /// Wrist centre.
    pub wrist: [f64; 3],
    /// World rotation of the hand.
    pub hand: [f64; 4],
    /// Grip point of the pole, one pole length from the tip.
    pub grip: [f64; 3],
    /// Direction of the pole from the grip to the tip.
    pub direction: [f64; 3],
    /// Pivot of the pole in the hand in radians.
    pub pivot: f64,
}

/// A pole as the arm of a clip holds it at one sample, in the rig frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ClipPole {
    grip: [f64; 3],
    tip: [f64; 3],
}

/// The result of the IK layer for one arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArmOutcome {
    /// Out of contact and solved.
    Free {
        /// Distance of the grip from the blended clip arm in metres.
        moved: f64,
    },
    /// In contact and solved.
    Planted {
        /// Distance of the grip from the clip arm in metres.
        moved: f64,
    },
    /// No swivel is feasible. The arm is the blended clip arm.
    Infeasible {
        /// The reason.
        reason: Infeasible,
        /// Distance that the solve asked of the grip in metres.
        moved: f64,
        /// `true` if the pole was in contact.
        planted: bool,
    },
}

impl ArmOutcome {
    /// Returns `true` if the arm was in contact.
    #[must_use]
    pub fn planted(self) -> bool {
        match self {
            Self::Free { .. } => false,
            Self::Planted { .. } => true,
            Self::Infeasible { planted, .. } => planted,
        }
    }
}

/// The SkiErg pose and the results of the IK layer.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokePosed {
    /// The posed body.
    pub posed: BodyPosed,
    /// Arm outcomes (left, right).
    pub arms: [ArmOutcome; 2],
    /// Pivot of the pole in each hand (left, right) in radians.
    pub pivots: [f64; 2],
    /// Pivot that the pole asks of each hand (left, right) in radians,
    /// before the range of the closed hand applies. The part out of the
    /// range turns the hand.
    pub turns: [f64; 2],
    /// Cycle position of the clip samples.
    pub position: f64,
    /// Blend key in metres, clamped to the range of the clips.
    pub meters: f64,
    /// Forward slip of the planted tip on the snow in metres: the travel of
    /// the stroke minus the glide of the blend.
    pub slip: f64,
    /// Forward lean of the hips-to-neck line from the vertical in radians.
    pub torso_lean: f64,
}

struct Held {
    pose: ArmPose,
    wrist: [f64; 3],
    hand: [f64; 4],
    pivot: f64,
    turn: f64,
}

/// Returns `v` in ISB right-arm coordinates for the arm on `side`: X
/// forward, Y up, Z to the side of that arm.
#[must_use]
pub fn isb(v: [f64; 3], side: Side) -> [f64; 3] {
    [v[2], v[1], side.sign() * v[0]]
}

/// The inverse of [`isb`].
#[must_use]
pub fn from_isb(v: [f64; 3], side: Side) -> [f64; 3] {
    [side.sign() * v[2], v[1], v[0]]
}

impl BodySolver {
    /// Returns the points (left, right) where the poles of the clip touch
    /// the snow at the plant.
    pub(super) fn stroke_plant_tips(&self, clip: &StrokeClip) -> [[f64; 3]; 2] {
        let sample = clip.sample(0.0);
        let work = self.stroke_work(&sample);
        Side::BOTH.map(|side| {
            let arm = self.clip_arm(&work, side, sample.pivots[slot(side)]);
            let tip = add(arm.grip, scale(arm.direction, POLE));
            [tip[0], SNOW, tip[2]]
        })
    }

    /// Returns the poles (left, right) of `clip` at each sample.
    pub(super) fn stroke_clip_poles(&self, clip: &StrokeClip) -> Vec<[ClipPole; 2]> {
        clip.times()
            .iter()
            .map(|&time| {
                let sample = clip.sample(time);
                let work = self.stroke_work(&sample);
                Side::BOTH.map(|side| {
                    let arm = self.clip_arm(&work, side, sample.pivots[slot(side)]);
                    ClipPole {
                        grip: arm.grip,
                        tip: add(arm.grip, scale(arm.direction, POLE)),
                    }
                })
            })
            .collect()
    }

    /// Returns one line for each arm and run of samples where `clip` is out
    /// of a joint range, as [`ArmIk`] measures it.
    pub(super) fn stroke_clip_outside(&self, clip: &StrokeClip) -> Vec<String> {
        let mut lines = Vec::new();
        for side in Side::BOTH {
            let mut run: Option<(usize, usize, String)> = None;
            let mut flush = |open: &mut Option<(usize, usize, String)>| {
                if let Some((first, last, why)) = open.take() {
                    lines.push(format!(
                        "the {} m stroke's {side:?} arm at samples {first}..={last}: {why}",
                        clip.meters()
                    ));
                }
            };
            for k in 0..clip.len() {
                let sample = clip.key(k);
                let work = self.stroke_work(&sample);
                let arm = self.clip_arm(&work, side, sample.pivots[slot(side)]);
                match self.clip_arm_outside(&work, side, &arm) {
                    Some(why) => match &mut run {
                        Some((_, last, _)) if *last + 1 == k => *last = k,
                        _ => {
                            flush(&mut run);
                            run = Some((k, k, why));
                        }
                    },
                    None => flush(&mut run),
                }
            }
            flush(&mut run);
        }
        lines
    }

    /// Returns the limit that `arm` exceeds at its own swivel. Also examines
    /// the axial rotation of the shoulder from the turn of the upper arm,
    /// which the swivel does not show.
    fn clip_arm_outside(&self, work: &Work, side: Side, arm: &ClipArm) -> Option<String> {
        let s = slot(side);
        let chain = &self.arms[s];
        let measured = self.hands[s];
        let Some(thorax) = Self::stroke_thorax(work, side) else {
            return Some("the thorax frame is undefined".to_owned());
        };
        let Some(hand) = SegmentFrame::hand(
            isb(rotate_vec(arm.hand, measured.long_axis), side),
            isb(rotate_vec(arm.hand, measured.thumbward(side.sign())), side),
        ) else {
            return Some("the hand frame is undefined".to_owned());
        };
        let ik = ArmIk::new(
            ArmLengths {
                upper: Metres(chain.upper_length),
                forearm: Metres(chain.lower_length),
            },
            ArmGoal {
                thorax,
                shoulder: isb(arm.shoulder, side),
                wrist: isb(arm.wrist, side),
                hand,
            },
        );
        match ik {
            Err(reason) => Some(format!("{reason:?}")),
            Ok(ik) => ik
                .exceeded(ik.swivel_of(isb(arm.elbow, side)))
                .map(|(limit, excess)| format!("{limit:?} by {:.3} degrees", excess.to_degrees()))
                .or_else(|| self.upper_arm_outside(work, side, &thorax, arm)),
        }
    }

    /// Returns the excess of the shoulder's axial rotation, with the humerus
    /// frame from the world rotation of the upper arm. Below the minimum
    /// elevation, returns the angle between the hinge of that rotation and
    /// the hinge of the joint centres.
    fn upper_arm_outside(
        &self,
        work: &Work,
        side: Side,
        thorax: &SegmentFrame,
        arm: &ClipArm,
    ) -> Option<String> {
        let upper = BoneRole::sided(side, Limb::UpperArm).index();
        let across = rotate_vec(work.rotation[upper], self.rest_hinges[slot(side)]);
        let Some(humerus) = SegmentFrame::humerus(
            isb(arm.shoulder, side),
            isb(arm.elbow, side),
            isb(across, side),
        ) else {
            return Some("the humerus frame is undefined".to_owned());
        };
        let Some(shoulder) = humerothoracic(thorax, &humerus, SHOULDER_LEAST_ELEVATION) else {
            // A straight arm has no hinge.
            let made = hinge(
                isb(arm.shoulder, side),
                isb(arm.elbow, side),
                isb(arm.wrist, side),
            )?;
            let off = length(cross(humerus.z, made)).atan2(dot(humerus.z, made));
            return (off > ELBOW_CARRYING_ANGLE.most.0).then(|| {
                format!(
                    "the upper arm's elbow hinge is {:.3} degrees off the arm's, where the \
                     shoulder is not read",
                    off.to_degrees()
                )
            });
        };
        let excess = SHOULDER_AXIAL_ROTATION.excess(shoulder.axial_rotation);
        (excess > 1e-9).then(|| {
            format!(
                "ShoulderAxialRotation of the upper arm by {:.3} degrees",
                excess.to_degrees()
            )
        })
    }

    /// Returns the pole of `side` out of contact: a weighted mean of four
    /// clip samples, thus the tip is not lower than the lowest sample.
    fn free_pole(&self, blend: &Blend, position: f64, side: Side) -> ClipPole {
        let s = slot(side);
        let at = |index: usize| {
            let (before, after, f) = self.stroke.clips()[index].bracket(position);
            let poles = &self.clip_poles[index];
            let (a, b) = (poles[before][s], poles[after][s]);
            ClipPole {
                grip: lerp(a.grip, b.grip, f),
                tip: lerp(a.tip, b.tip, f),
            }
        };
        let (lower, upper) = (at(blend.lower), at(blend.upper));
        ClipPole {
            grip: lerp(lower.grip, upper.grip, blend.weight),
            tip: lerp(lower.tip, upper.tip, blend.weight),
        }
    }

    /// Returns the pose of the clip sample from forward kinematics.
    fn stroke_work(&self, sample: &ClipSample) -> Work {
        let mut work = Work {
            position: [[0.0; 3]; BONES],
            rotation: [IDENTITY; BONES],
            local: [IDENTITY; BONES],
        };
        for role in BoneRole::ALL {
            let i = role.index();
            let local = normalise(sample.rotations[i]);
            work.local[i] = local;
            match role.parent() {
                None => {
                    work.position[i] = sample.hips;
                    work.rotation[i] = local;
                }
                Some(parent) => {
                    let p = parent.index();
                    work.position[i] = add(
                        work.position[p],
                        rotate_vec(work.rotation[p], self.rest[i].translation),
                    );
                    work.rotation[i] = normalise(quat_mul(work.rotation[p], local));
                }
            }
        }
        work
    }

    #[must_use]
    fn clip_arm(&self, work: &Work, side: Side, pivot: f64) -> ClipArm {
        let at = |limb: Limb| BoneRole::sided(side, limb).index();
        let hand = work.rotation[at(Limb::Hand)];
        let wrist = work.position[at(Limb::Hand)];
        let held = &self.pivots[slot(side)];
        ClipArm {
            shoulder: work.position[at(Limb::UpperArm)],
            elbow: work.position[at(Limb::Forearm)],
            wrist,
            hand,
            grip: add(wrist, rotate_vec(hand, held.grip(pivot))),
            direction: unit_or(
                scale(rotate_vec(hand, held.axis(pivot)), -1.0),
                [0.0, -1.0, 0.0],
            ),
            pivot,
        }
    }

    fn stroke_thorax(work: &Work, side: Side) -> Option<SegmentFrame> {
        let point = |role: BoneRole| isb(work.position[role.index()], side);
        let other = match side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
        SegmentFrame::thorax(
            point(BoneRole::Chest),
            point(BoneRole::Neck),
            point(BoneRole::sided(side, Limb::Clavicle)),
            point(BoneRole::sided(other, Limb::Clavicle)),
        )
    }

    /// Solves the hand that holds the pole along `direction` from `grip`.
    /// The hand turns by the minimum angle that puts the pole in the palm
    /// plane. The pivot takes the angle of the pole across the hand. Only
    /// the part out of the pivot range turns the hand about the palm normal.
    fn stroke_hold(
        &self,
        side: Side,
        thorax: &SegmentFrame,
        arm: &ClipArm,
        grip: [f64; 3],
        direction: [f64; 3],
    ) -> Result<Held, Infeasible> {
        let s = slot(side);
        let chain = &self.arms[s];
        let measured = self.hands[s];
        let held = &self.pivots[s];
        let up = scale(direction, -1.0);
        // The sign makes a positive pivot turn the thumb-ward axis to the
        // fingers.
        let normal = cross(held.thumbward, held.distal);
        let undefined = Infeasible::NoSwivel {
            binding: Limit::UndefinedFrame,
        };
        let across = cross(rotate_vec(arm.hand, normal), up);
        if length(across) < 1e-9 {
            return Err(undefined);
        }
        let tilt = dot(rotate_vec(arm.hand, normal), up)
            .clamp(-1.0, 1.0)
            .acos()
            - std::f64::consts::FRAC_PI_2;
        let hand = normalise(quat_mul(
            axis_angle(scale(across, 1.0 / length(across)), tilt),
            arm.hand,
        ));
        let wanted =
            dot(up, rotate_vec(hand, held.distal)).atan2(dot(up, rotate_vec(hand, held.thumbward)));
        let pivot = wanted.clamp(held.least, held.most);
        let hand = normalise(quat_mul(
            axis_angle(rotate_vec(hand, normal), wanted - pivot),
            hand,
        ));
        let wrist = sub(grip, rotate_vec(hand, held.grip(pivot)));
        let frame = SegmentFrame::hand(
            isb(rotate_vec(hand, measured.long_axis), side),
            isb(rotate_vec(hand, measured.thumbward(side.sign())), side),
        )
        .ok_or(Infeasible::NoSwivel {
            binding: Limit::UndefinedFrame,
        })?;
        let ik = ArmIk::new(
            ArmLengths {
                upper: Metres(chain.upper_length),
                forearm: Metres(chain.lower_length),
            },
            ArmGoal {
                thorax: *thorax,
                shoulder: isb(arm.shoulder, side),
                wrist: isb(wrist, side),
                hand: frame,
            },
        )?;
        let preferred = ik.swivel_of(isb(arm.elbow, side));
        let pose = ik.solve(SwivelChoice::Nearest(preferred))?;
        Ok(Held {
            pose,
            wrist,
            hand,
            pivot,
            turn: wanted,
        })
    }

    /// Puts a solved arm into `work` and returns the elbow flexion. The
    /// forearm takes the twist of the hand about its axis.
    fn stroke_place_arm(&self, work: &mut Work, side: Side, held: &Held) -> f64 {
        let chain = &self.arms[slot(side)];
        let clavicle = BoneRole::sided(side, Limb::Clavicle).index();
        let parent = work.rotation[clavicle];
        let shoulder = self.shoulder(work, side);
        let elbow = from_isb(held.pose.elbow, side);
        let limb = solve_limb(
            chain,
            &self.rest,
            parent,
            shoulder,
            held.wrist,
            sub(elbow, shoulder),
        );
        let relative = normalise(quat_mul(
            quat_mul(quat_conjugate(limb.lower), held.hand),
            quat_conjugate(self.rest[chain.terminal.index()].rotation),
        ));
        let twist = axis_angle(
            chain.lower_axis,
            swing_twist(relative, chain.lower_axis).twist,
        );
        self.place_arm(work, chain, &limb, twist, held.hand);
        limb.flexion
    }

    /// Poses the SkiErg from its reference strokes at the cycle position of
    /// the rig.
    ///
    /// # Panics
    /// Panics if `rig` is not the SkiErg's.
    #[must_use]
    pub fn pose_stroke(&self, rig: &SportRigPose) -> StrokePosed {
        let SportRigPose::SkiErg(ski) = rig else {
            panic!("the reference stroke is the SkiErg's");
        };
        self.pose_stroke_at(ski)
    }

    fn pose_stroke_at(&self, ski: &SkiErgRigPose) -> StrokePosed {
        let position = ski.cycle_frac.rem_euclid(1.0);
        let feet = [-1.0, 1.0].map(|side: f64| {
            [
                side * geometry::SKI_FOOT[0],
                geometry::SKI_FOOT[1],
                geometry::SKI_FOOT[2],
            ]
        });
        let blend = self.stroke.blend(ski.blend_meters);
        let sample = self.stroke.sample(position, &blend);
        let mut work = self.stroke_work(&sample);
        let mut flexion = Flexion::default();
        for side in Side::BOTH {
            let s = slot(side);
            let foot = BoneRole::sided(side, Limb::Foot).index();
            let held = work.rotation[foot];
            flexion.knees[s] = Radians(self.place_leg_held(&mut work, side, held, feet[s]));
        }
        let planted = position < SKIERG_POLING_SHARE;
        let mut arms = [ArmOutcome::Free { moved: 0.0 }; 2];
        let mut poles = [PolePlacement::default(); 2];
        let mut pivots = [0.0; 2];
        let mut turns = [0.0; 2];
        for side in Side::BOTH {
            let s = slot(side);
            let arm = self.clip_arm(&work, side, sample.pivots[s]);
            // The tip, and the point from which the grip is projected onto
            // the pole's sphere.
            let (tip, toward) = if planted {
                let (lower, upper) = (
                    self.plant_tips[blend.lower][s],
                    self.plant_tips[blend.upper][s],
                );
                let plant = lerp(lower, upper, blend.weight);
                (
                    [plant[0], SNOW, plant[2] - blend.meters * position],
                    arm.grip,
                )
            } else {
                let free = self.free_pole(&blend, position, side);
                (free.tip, free.grip)
            };
            let out = unit_or(sub(toward, tip), [0.0, 1.0, 0.0]);
            let target = add(tip, scale(out, POLE));
            let moved = length(sub(target, arm.grip));
            let outcome = Self::stroke_thorax(&work, side)
                .ok_or(Infeasible::NoSwivel {
                    binding: Limit::UndefinedFrame,
                })
                .and_then(|thorax| self.stroke_hold(side, &thorax, &arm, target, scale(out, -1.0)));
            let (grip, direction, pivot, turn) = match outcome {
                Ok(held) => {
                    flexion.elbows[s] = Radians(self.stroke_place_arm(&mut work, side, &held));
                    arms[s] = if planted {
                        ArmOutcome::Planted { moved }
                    } else {
                        ArmOutcome::Free { moved }
                    };
                    (target, scale(out, -1.0), held.pivot, held.turn)
                }
                Err(reason) => {
                    arms[s] = ArmOutcome::Infeasible {
                        reason,
                        moved,
                        planted,
                    };
                    let upper = sub(arm.elbow, arm.shoulder);
                    let lower = sub(arm.wrist, arm.elbow);
                    let cosine = dot(upper, lower) / (length(upper) * length(lower)).max(1e-12);
                    flexion.elbows[s] = Radians(cosine.clamp(-1.0, 1.0).acos());
                    (arm.grip, arm.direction, arm.pivot, arm.pivot)
                }
            };
            pivots[s] = pivot;
            turns[s] = turn;
            let end = add(grip, scale(direction, POLE));
            poles[s] = PolePlacement {
                root: grip,
                direction,
                basket: sub(end, scale(direction, BASKET_RISE)),
                tip: end,
            };
        }
        let contact = |role: BoneRole, offset: [f64; 3], target: [f64; 3]| {
            let at = add(
                work.position[role.index()],
                rotate_vec(work.rotation[role.index()], offset),
            );
            length(sub(at, target))
        };
        let residuals = Residuals {
            left_hand: contact(
                BoneRole::LeftHand,
                self.pivots[0].grip(pivots[0]),
                poles[0].root,
            ),
            right_hand: contact(
                BoneRole::RightHand,
                self.pivots[1].grip(pivots[1]),
                poles[1].root,
            ),
            left_foot: contact(BoneRole::LeftFoot, self.soles[0], feet[0]),
            right_foot: contact(BoneRole::RightFoot, self.soles[1], feet[1]),
            // The clip sets the position of the hips.
            pelvis: None,
        };
        let trunk = sub(
            work.position[BoneRole::Neck.index()],
            work.position[BoneRole::Hips.index()],
        );
        let locals = self.locals(&work);
        StrokePosed {
            posed: BodyPosed {
                deformation: self.deformation(&locals),
                locals,
                residuals,
                wrist: None,
                flexion,
                hand_passes: [0; 2],
                oar_yaw: None,
                poles: Some(poles),
                hip_hinge: None,
            },
            arms,
            pivots,
            turns,
            position,
            meters: blend.meters,
            slip: if planted {
                (ski.stroke_meters.max(0.0) - blend.meters) * position
            } else {
                0.0
            },
            torso_lean: trunk[2].atan2(trunk[1]),
        }
    }

    /// Closes one leg on its sole target with the foot at the world rotation
    /// `held`. Returns the knee flexion.
    pub(super) fn place_leg_held(
        &self,
        work: &mut Work,
        side: Side,
        held: [f64; 4],
        target: [f64; 3],
    ) -> f64 {
        let chain = &self.legs[slot(side)];
        let ankle = sub(target, rotate_vec(held, self.soles[slot(side)]));
        let parent = work.rotation[BoneRole::Hips.index()];
        let hip = self.child_position(work, chain.upper);
        let limb = solve_limb(chain, &self.rest, parent, hip, ankle, chain.pole);
        let pelvis = work.position[0];
        work.place(&self.rest, chain.upper, pelvis, limb.upper);
        work.place(&self.rest, chain.lower, pelvis, limb.lower);
        work.place(&self.rest, chain.terminal, pelvis, held);
        limb.flexion
    }
}
