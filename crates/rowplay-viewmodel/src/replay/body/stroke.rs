// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg posed from its reference strokes ([`StrokeClips`]) and the
//! stateless IK layer that closes its contacts
//! (`docs/blender-phase5-reference-motion.md`, "The IK layer").
//!
//! Each step blends the two clips either side of the stroke's blend key
//! (`SkiErgRigPose::blend_meters`: the stroke's own distance while poling,
//! easing toward the next stroke's through the recovery) at its cycle
//! position ([`StrokeClips::blend`]) and poses the trunk and legs by forward
//! kinematics. Then:
//!
//! - **The legs** close on their sole targets with the two-bone solve, each
//!   foot at the clip's attitude.
//! - **The pole's tip.** In contact (the poling phase) the tip is planted
//!   where the blend plants it (the clips' planted tips, interpolated by the
//!   same weight) and moves back by the blend's glide: the stroke's travel
//!   inside the clips' range. Outside it the glide is the nearest clip's,
//!   and the tip slips on the snow by the difference
//!   ([`StrokePosed::slip`]). Out of contact the tip and the grip are
//!   blended by position, not by joint rotation: each clip's own pole at
//!   each sample is measured once when the solver is built, and a step takes
//!   the weighted mean of the four samples around it (two samples of each
//!   clip). A mean of tips that are all clear of the snow is clear of it,
//!   which a blend of joint rotations is not: the tip is at the end of a
//!   1.56 m lever.
//! - **The arm on the pole**, in both phases. The grip is moved to the
//!   nearest point of the pole's sphere about the tip (the radial
//!   projection). The pole then pivots first: the hand turns by the least
//!   angle that lays the new pole in its palm's plane, the pole takes the
//!   pivot that lies along it, and only a pivot beyond the hand's range
//!   ([`PolePivot`]) turns the hand further, about the palm's normal.
//!   [`ArmIk`] solves the arm at the feasible swivel nearest the blended
//!   clip arm's. The digits stay closed and the hand does not slide on the
//!   grip. If no swivel is feasible, the arm is [`Infeasible`]: it keeps the
//!   blended clip arm, and the outcome says why.
//! - **The hands stay closed.** The closed hand's pivot range is a hard
//!   limit: the pole as posed ([`StrokePosed::pivots`]) never pivots past
//!   it. Where the pole asks more ([`StrokePosed::turns`]: under 1° on the
//!   right hand, between the clips' samples), the wrist takes it inside its
//!   own range (`docs/blender-phase5-reference-motion.md`, "The strap
//!   hold: the hand stays closed").
//!
//! The backend poses the athlete and the ghost from here; the feet stand on
//! [`geometry::SKI_FOOT`], and the poles' grip leaves roll with
//! [`StrokePosed::torso_lean`].
//!
//! When the solver is built, each clip's own arms are checked at every
//! sample, in contact and out of it: each must be inside every range at
//! its own swivel, as [`ArmIk`] measures it, or the solver is refused
//! (`BodyError::StrokeRange`). Below the elevation the shoulder is read
//! from, no rotation can be ranged, and the upper arm's own elbow hinge
//! must be the arm's instead, within the sideways bend the solver allows. The blend between clips is not checked
//! there: the tests sweep it.
//!
//! Nothing carries over from one step to the next.

use rowplay_core::replay::arm_ik::{
    ArmGoal, ArmIk, ArmLengths, ArmPose, Infeasible, Limit, Metres, SwivelChoice,
};
use rowplay_core::replay::joint_angles::{
    ELBOW_CARRYING_ANGLE, SHOULDER_AXIAL_ROTATION, SHOULDER_LEAST_ELEVATION, SegmentFrame, hinge,
    humerothoracic, swing_twist,
};
use rowplay_core::replay::rig_pose::SkiErgRigPose;
use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;

use super::super::athlete::{BoneRole, Limb, Side};
use super::super::equipment::{axis_angle, quat_mul, rotate_vec};
#[cfg(doc)]
use super::super::grip::PolePivot;
use super::super::pose::{PolePlacement, Residuals, geometry};
#[cfg(doc)]
use super::super::stroke_clip::StrokeClips;
use super::super::stroke_clip::{Blend, ClipSample, StrokeClip};
use super::{
    BONES, BodyPosed, BodySolver, Flexion, IDENTITY, Work, add, conjugate, cross, dot, length,
    normalise, scale, slot, solve_limb, sub, unit_or,
};
use rowplay_core::replay::joint_angles::Radians;
use rowplay_core::replay::rig_pose::SportRigPose;

/// The pole, grip centre to tip, metres.
const POLE: f64 = geometry::SKI_POLE_LENGTH;
/// The snow's height in the rig's frame.
const SNOW: f64 = geometry::SKI_CONTACT_Y;
/// How far up the shaft the basket sits from the tip, metres.
const BASKET_RISE: f64 = rowplay_core::replay::ski_equipment::POLE_BASKET_RISE;

/// `a` toward `b` by `f`.
fn lerp(a: [f64; 3], b: [f64; 3], f: f64) -> [f64; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
}

/// One arm as the clip holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipArm {
    /// The shoulder centre, rig frame.
    pub shoulder: [f64; 3],
    /// The elbow centre.
    pub elbow: [f64; 3],
    /// The wrist centre.
    pub wrist: [f64; 3],
    /// The hand's world rotation.
    pub hand: [f64; 4],
    /// The pole's grip point: its length from the tip.
    pub grip: [f64; 3],
    /// The pole's direction from the grip toward its tip.
    pub direction: [f64; 3],
    /// The pole's pivot in the hand, radians.
    pub pivot: f64,
}

/// A pole as a clip's own arm holds it at one sample, rig frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ClipPole {
    /// The grip point.
    grip: [f64; 3],
    /// The snow-contact tip.
    tip: [f64; 3],
}

/// What the IK layer did with one arm at one step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArmOutcome {
    /// Out of contact and solved on the blended pole, the grip moved by
    /// `moved` (metres) from the blended clip arm's.
    Free {
        /// How far the grip moved from the blended clip arm's.
        moved: f64,
    },
    /// In contact and solved, the grip moved by `moved` (metres) from the
    /// clip's.
    Planted {
        /// How far the grip moved from the clip's.
        moved: f64,
    },
    /// No swivel is feasible: the blended clip arm, and why.
    Infeasible {
        /// Why.
        reason: Infeasible,
        /// How far the grip would have moved.
        moved: f64,
        /// Whether the pole was in contact.
        planted: bool,
    },
}

impl ArmOutcome {
    /// Whether the arm was in contact.
    #[must_use]
    pub fn planted(self) -> bool {
        match self {
            Self::Free { .. } => false,
            Self::Planted { .. } => true,
            Self::Infeasible { planted, .. } => planted,
        }
    }
}

/// The pose and what the IK layer did.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokePosed {
    /// The posed body.
    pub posed: BodyPosed,
    /// Each arm's outcome (left, right).
    pub arms: [ArmOutcome; 2],
    /// The pole's pivot in each hand (left, right), radians.
    pub pivots: [f64; 2],
    /// The pole's turn across each hand (left, right), radians: the pivot
    /// the pole asks of the hand, before the closed hand's range holds it.
    /// Where it lies inside the range it is [`Self::pivots`]; the rest
    /// turns the hand.
    pub turns: [f64; 2],
    /// The cycle position the clips were sampled at.
    pub position: f64,
    /// The blend key the clips were blended at, metres, clamped to the
    /// clips' range: the stroke's own distance in contact, so the distance
    /// the blend glides the tip by.
    pub meters: f64,
    /// How far the planted tip has slipped on the snow since the plant,
    /// metres, positive forward, the way of travel: the stroke's travel less
    /// the blend's glide. 0 inside the clips' range and out of contact.
    pub slip: f64,
    /// The trunk's forward lean from the vertical, radians, positive
    /// forward: the hips-to-neck line in the sagittal plane, as posed.
    pub torso_lean: f64,
}

/// An arm the IK layer solved.
struct Held {
    pose: ArmPose,
    wrist: [f64; 3],
    hand: [f64; 4],
    pivot: f64,
    turn: f64,
}

/// `v` in ISB right-arm coordinates for the arm on `side`: X forward, Y
/// up, Z to that arm's side.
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
    /// The planted tips (left, right): where the clip's poles meet the
    /// snow at the plant, under its grips.
    pub(super) fn stroke_plant_tips(&self, clip: &StrokeClip) -> [[f64; 3]; 2] {
        let sample = clip.sample(0.0);
        let work = self.stroke_work(&sample);
        Side::BOTH.map(|side| {
            let arm = self.clip_arm(&work, side, sample.pivots[slot(side)]);
            let tip = add(arm.grip, scale(arm.direction, POLE));
            [tip[0], SNOW, tip[2]]
        })
    }

    /// Each pole (left, right) as `clip`'s own arms hold it at each of its
    /// samples.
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

    /// Where `clip`'s own arms leave a joint's range, as [`ArmIk`] measures
    /// the arm it would solve: at every sample, both arms, in contact and
    /// out of it. One line per arm and run of samples, naming the limit
    /// at the run's first sample; empty when the clip stays inside.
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

    /// The limit `arm` exceeds at its own swivel, or why it has none; then
    /// the shoulder's axial rotation as the clip's upper arm is itself
    /// turned, which the solver's swivel, read from the joint centres, does
    /// not see.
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

    /// How far the shoulder's axial rotation is past its range with the
    /// humerus frame carried by the upper arm's own world rotation, as the
    /// athlete checks read a posed arm. Where the shoulder is not read, how
    /// far the hinge that rotation carries is off the one the joint centres
    /// make.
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
            // A straight arm has no hinge to compare with.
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

    /// `side`'s pole out of contact: each clip's grip and tip at
    /// `position`, interpolated between its samples, then between the two
    /// clips by the blend's weight. Every step of that is a weighted mean,
    /// so the tip is no lower than the lowest of the four samples it is
    /// taken from.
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

    /// The clip's pose by forward kinematics.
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

    /// `side`'s arm as `work` holds it, the pole at `pivot` in the hand.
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

    /// The thorax for `side`'s arm, ISB.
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

    /// The hand holding the pole along `direction` from `grip`, the arm
    /// solved at the feasible swivel nearest the clip's. The pole pivots
    /// first: the hand turns by the least angle that lays the pole in its
    /// palm's plane, the pivot takes the pole's angle across the hand, and
    /// only what lies beyond the pivot's range turns the hand about its
    /// palm's normal.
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
        // The palm's normal, signed so that a turn about it takes the
        // thumb-ward axis toward the fingers: a positive pivot.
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

    /// Place a solved arm: the upper arm and forearm to the solved elbow,
    /// the forearm carrying the hand's twist about its own axis from its
    /// rest relation to the hand, and the hand at its rotation.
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
            quat_mul(conjugate(limb.lower), held.hand),
            conjugate(self.rest[chain.terminal.index()].rotation),
        ));
        let twist = axis_angle(
            chain.lower_axis,
            swing_twist(relative, chain.lower_axis).twist,
        );
        self.place_arm(work, chain, &limb, twist, held.hand);
        limb.flexion
    }

    /// Pose the SkiErg from its reference stroke at the rig's cycle
    /// position, the planted tips moving back with the rig's travel.
    ///
    /// # Panics
    /// If `rig` is not the SkiErg's.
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
            // The tip, and the point the grip is projected from onto the
            // pole's sphere about it.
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
            // No pelvis target: the clip alone places the hips.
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

    /// Close one leg on its sole target with the foot held at `held`, its
    /// world rotation. Returns the knee's flexion.
    fn place_leg_held(&self, work: &mut Work, side: Side, held: [f64; 4], target: [f64; 3]) -> f64 {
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
