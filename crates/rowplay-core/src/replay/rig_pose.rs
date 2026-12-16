// SPDX-License-Identifier: GPL-3.0-or-later
//! The rig pose of each sport: the seat, handle, oars, pedals and wheels for
//! a stroke pose, and the joint angles of the athlete.
//!
//! [`super::motion_graph`] gives all the phase sequences. The values here
//! are static ranges in the rig frame. Each output is finite. Angles are in
//! radians and lengths in metres. The rig root has the ground at `y = 0` and the
//! travel along `+z`.

use std::f64::consts::PI;

use crate::models::Sport;
use crate::replay::bike_equipment;
use crate::replay::motion_graph::{sample_bike_motion_graph, sample_rower_motion_graph};
use crate::replay::row_equipment::rower_oar_roll;
use crate::replay::stroke_model::StrokePose;

/// The joint targets for all sports. A positive rotation follows the
/// right-hand rule about the local joint axis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AthleteJointPose {
    /// Positive is forward from vertical.
    pub torso_lean: f64,
    /// Positive is to the right.
    pub torso_tilt: f64,
    /// Positive is down.
    pub head_pitch: f64,
    /// Positive is the arm forward.
    pub shoulder_flex_l: f64,
    /// As the left shoulder.
    pub shoulder_flex_r: f64,
    /// Positive is a bend.
    pub elbow_flex_l: f64,
    /// As the left elbow.
    pub elbow_flex_r: f64,
    /// Positive is the knee to the chest.
    pub hip_flex_l: f64,
    /// As the left hip.
    pub hip_flex_r: f64,
    /// Positive is a bend.
    pub knee_flex_l: f64,
    /// As the left knee.
    pub knee_flex_r: f64,
    /// Positive is the toes up.
    pub ankle_dorsi_l: f64,
    /// As the left ankle.
    pub ankle_dorsi_r: f64,
}

impl AthleteJointPose {
    /// The rest pose, with each joint at 0.
    pub(crate) const NEUTRAL: AthleteJointPose = AthleteJointPose {
        torso_lean: 0.0,
        torso_tilt: 0.0,
        head_pitch: 0.0,
        shoulder_flex_l: 0.0,
        shoulder_flex_r: 0.0,
        elbow_flex_l: 0.0,
        elbow_flex_r: 0.0,
        hip_flex_l: 0.0,
        hip_flex_r: 0.0,
        knee_flex_l: 0.0,
        knee_flex_r: 0.0,
        ankle_dorsi_l: 0.0,
        ankle_dorsi_r: 0.0,
    };
}

/// The attitude of a body segment: three angles in radians, in the three.js
/// Euler order (XYZ). A positive pitch moves +Y to +Z, which is forward for
/// the athlete in each sport.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Attitude {
    /// About X. Positive is forward.
    pub pitch: f64,
    /// About Y.
    pub yaw: f64,
    /// About Z.
    pub roll: f64,
}

impl Attitude {
    /// No rotation.
    pub(crate) const LEVEL: Attitude = Attitude {
        pitch: 0.0,
        yaw: 0.0,
        roll: 0.0,
    };

    /// Makes an attitude with a pitch only.
    #[must_use]
    pub const fn pitch(pitch: f64) -> Self {
        Attitude {
            pitch,
            yaw: 0.0,
            roll: 0.0,
        }
    }

    /// Replaces each angle that is not finite with that of `fallback`.
    #[must_use]
    fn finite_or(self, fallback: Attitude) -> Self {
        Attitude {
            pitch: finite(self.pitch, fallback.pitch),
            yaw: finite(self.yaw, fallback.yaw),
            roll: finite(self.roll, fallback.roll),
        }
    }
}

/// The trunk and feet attitudes of the athlete for one pose, as rotations
/// from an upright athlete with level feet. The view-model poses the
/// skeleton from them (ADR 0022).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BodyPose {
    /// In the rig frame.
    pub pelvis: Attitude,
    /// The chest, shoulders, neck and head, in the rig frame.
    pub torso: Attitude,
    /// Relative to the torso.
    pub girdle: Attitude,
    /// The turn of each shoulder blade forward about its joint with the
    /// breastbone, in radians. A negative angle draws the shoulders back.
    pub protraction: f64,
    /// Relative to the torso.
    pub neck: Attitude,
    /// Relative to the torso.
    pub head: Attitude,
    /// Left and right, in the rig frame: the angle of the footplate or the
    /// pedal.
    pub feet: [Attitude; 2],
}

impl BodyPose {
    /// Replaces each angle that is not finite with that of `fallback`.
    #[must_use]
    fn finite_or(self, fallback: BodyPose) -> Self {
        BodyPose {
            pelvis: self.pelvis.finite_or(fallback.pelvis),
            torso: self.torso.finite_or(fallback.torso),
            girdle: self.girdle.finite_or(fallback.girdle),
            protraction: finite(self.protraction, fallback.protraction),
            neck: self.neck.finite_or(fallback.neck),
            head: self.head.finite_or(fallback.head),
            feet: [
                self.feet[0].finite_or(fallback.feet[0]),
                self.feet[1].finite_or(fallback.feet[1]),
            ],
        }
    }
}

/// The RowErg chest pitch at the catch. The trunk, from the hips to the neck,
/// then leans 28 degrees to the stern. Kleshnev measured 24.5 ± 4.5 degrees
/// in the world's best rowers (`docs/hero-fit.md`).
pub(crate) const ROW_BODY_PITCH_CATCH: f64 = 0.98;
/// The RowErg chest pitch at the finish. The trunk then leans 30 degrees to
/// the bow. Kleshnev measured 26.3 ± 4.4 degrees.
pub(crate) const ROW_BODY_PITCH_FINISH: f64 = -0.33;
/// The turn of the shoulder blades at the catch: the shoulders reach forward.
pub(crate) const ROW_PROTRACTION_CATCH: f64 = 0.55;
/// The turn of the shoulder blades at the finish: the shoulders are back.
pub(crate) const ROW_PROTRACTION_FINISH: f64 = -0.45;
/// The seat of the RowErg at the catch (m along the boat). The shins are
/// vertical and the knees flex 134 degrees. Kleshnev measured 135 degrees in
/// race winners (a knee angle of 45 degrees).
pub const ROW_SEAT_CATCH: f64 = 0.357;
/// The travel of the RowErg seat (m). The finish is at the same place as the
/// straight legs give.
pub const ROW_SEAT_TRAVEL: f64 = 0.535;
/// The RowErg pelvis pitch at the catch.
pub(crate) const ROW_PELVIS_PITCH_CATCH: f64 = 0.07;
/// The RowErg pelvis pitch at the finish.
pub(crate) const ROW_PELVIS_PITCH_FINISH: f64 = -0.66;
/// The RowErg shoe pitch at the catch, toes up. The heels leave their cups,
/// because the ankle cannot bend 42 degrees.
pub(crate) const ROW_SHOE_PITCH_CATCH: f64 = -25.0 * std::f64::consts::PI / 180.0;
/// The RowErg shoe pitch at the finish.
pub const ROW_SHOE_PITCH_FINISH: f64 = -42.0 * std::f64::consts::PI / 180.0;
/// The oar angle at the catch (rad), from the line across the boat. Positive
/// is with the handle nearer to the stretcher, as the yaw of the right oar.
/// It selects the branch of the yaw solve, and it is the sweep if there is
/// no solver. This module owns the sweep of the oar; the height of the blade
/// is [`rower_oar_roll`].
///
/// Holt et al. 2020 (doi:10.3389/fspor.2020.589013, Table 1), men's single
/// sculls at 34.7 spm: catch −62.0 ± 5.2°, finish 43.5 ± 2.3° in the sign
/// convention of that paper.
pub const ROW_SWEEP_CATCH: f64 = 62.0 * std::f64::consts::PI / 180.0;
/// The oar angle at the finish (rad). See [`ROW_SWEEP_CATCH`].
pub const ROW_SWEEP_FINISH: f64 = -43.5 * std::f64::consts::PI / 180.0;
/// The BikeErg spine lean.
pub(crate) const BIKE_AERO_SPINE_LEAN: f64 = 0.8;
/// The BikeErg head pitch that keeps the gaze forward.
pub(crate) const BIKE_HEAD_GAZE_COMPENSATION: f64 = -0.47;

/// Returns the RowErg trunk and feet from the channels `spine_hinge`,
/// `shoulder_set`, `head_bob` and `leg_extension`.
fn rower_body(swing: f64, set: f64, bob: f64, legs: f64) -> BodyPose {
    let pitch = ROW_BODY_PITCH_CATCH + swing * (ROW_BODY_PITCH_FINISH - ROW_BODY_PITCH_CATCH);
    let lead = (set - swing) * 0.025;
    let shoe = ROW_SHOE_PITCH_CATCH + legs * (ROW_SHOE_PITCH_FINISH - ROW_SHOE_PITCH_CATCH);
    BodyPose {
        pelvis: Attitude::pitch(
            ROW_PELVIS_PITCH_CATCH
                + swing * (ROW_PELVIS_PITCH_FINISH - ROW_PELVIS_PITCH_CATCH)
                + lead,
        ),
        torso: Attitude::pitch(pitch + lead),
        girdle: Attitude::LEVEL,
        protraction: ROW_PROTRACTION_CATCH + set * (ROW_PROTRACTION_FINISH - ROW_PROTRACTION_CATCH),
        // The head stays nearly level while the trunk swings: the rower looks
        // along the boat.
        neck: Attitude::pitch(-pitch * 0.35),
        head: Attitude::pitch(-pitch * 0.75 - 0.02 + bob * 0.12),
        feet: [Attitude::pitch(shoe); 2],
    }
}

/// The BikeErg channels that [`bike_body`] reads.
#[derive(Debug, Clone, Copy, Default)]
struct BikeBodyChannels {
    pelvis_rock: f64,
    torso_sway: f64,
    spine_lean: f64,
    shoulder_counter_rotation: f64,
    head_stabilization: f64,
    /// Left pedal drive minus right.
    load_shift: f64,
    /// Left leg extension minus right.
    extension_shift: f64,
    /// The crank angle: zero with the left pedal at the bottom.
    crank_angle: f64,
}

fn bike_body(c: BikeBodyChannels) -> BodyPose {
    // The cleat locks the shoe to the pedal. The left pedal is half a turn
    // from the right pedal.
    let shoe = |from_top: f64| Attitude::pitch(bike_equipment::shoe_pitch(from_top));
    BodyPose {
        pelvis: Attitude {
            pitch: c.spine_lean * 0.3 + c.extension_shift * 0.01,
            yaw: c.load_shift * 0.024,
            roll: c.pelvis_rock * 0.7 + c.load_shift * 0.018,
        },
        torso: Attitude {
            pitch: BIKE_AERO_SPINE_LEAN + c.spine_lean * 0.9 + c.extension_shift * 0.015,
            yaw: c.load_shift * 0.018,
            roll: c.torso_sway * 0.58,
        },
        girdle: Attitude {
            pitch: -c.spine_lean * 0.28,
            yaw: c.load_shift * 0.024,
            roll: c.shoulder_counter_rotation * 0.7,
        },
        protraction: 0.0,
        neck: Attitude::LEVEL,
        head: Attitude {
            pitch: BIKE_HEAD_GAZE_COMPENSATION - c.spine_lean * 0.78,
            yaw: -c.load_shift * 0.018,
            roll: c.head_stabilization * 0.55,
        },
        feet: [shoe(c.crank_angle + PI), shoe(c.crank_angle)],
    }
}

/// The RowErg rig pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerRigPose {
    /// The joint angles.
    pub joints: AthleteJointPose,
    /// The trunk and feet.
    pub body: BodyPose,
    /// The height of the moving rower group above its rest, in metres.
    /// Always 0, to keep the carriage wheels on the slide rails.
    pub seat_y: f64,
    /// The Z of the moving rower group: [`ROW_SEAT_CATCH`] at the catch, then
    /// [`ROW_SEAT_TRAVEL`] to the bow.
    pub seat_z: f64,
    /// The handle height.
    pub handle_y: f64,
    /// The handle Z.
    pub handle_z: f64,
    /// The handle rotation.
    pub handle_rot_x: f64,
    /// The oar sweep angle. Positive is to the bow.
    pub oar_sweep: f64,
    /// The oar pitch about its own z, in radians: [`rower_oar_roll`] of the
    /// `blade_water` channel.
    pub oar_feather: f64,
    /// The `blade_feather` channel, 0..1.
    pub blade_feather: f64,
    /// The `arm_draw` channel, 0..1. The pose layer solves the oar yaw for
    /// the arm reach from it. `oar_sweep` is the preferred yaw of that solve.
    pub arm_draw: f64,
}

/// The SkiErg rig pose: the inputs for the reference strokes, which give the
/// pose (ADR 0022).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkiErgRigPose {
    /// The cycle fraction, 0 at the plant.
    pub cycle_frac: f64,
    /// The distance of this stroke in metres. A planted pole tip moves back
    /// by it in one cycle.
    pub stroke_meters: f64,
    /// The stroke distance for the blend of the reference strokes
    /// ([`StrokePose::blend_meters`]).
    pub blend_meters: f64,
}

/// The BikeErg rig pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeErgRigPose {
    /// The joint angles.
    pub joints: AthleteJointPose,
    /// The trunk and feet.
    pub body: BodyPose,
    /// The crank angle, continuous. At zero the left pedal is at the
    /// bottom. A positive angle moves it to the rear.
    pub crank_angle: f64,
    /// The distance that the wheels rolled (m).
    pub wheel_travel: f64,
    /// The lateral sway angle of the rider.
    pub rider_sway: f64,
}

/// The rig pose of one sport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SportRigPose {
    /// The RowErg pose.
    Rower(RowerRigPose),
    /// The SkiErg pose.
    SkiErg(SkiErgRigPose),
    /// The BikeErg pose.
    Bike(BikeErgRigPose),
}

impl SportRigPose {
    /// Returns the trunk and feet. `None` for the SkiErg.
    #[must_use]
    pub const fn body(&self) -> Option<&BodyPose> {
        match self {
            SportRigPose::Rower(rig) => Some(&rig.body),
            SportRigPose::SkiErg(_) => None,
            SportRigPose::Bike(rig) => Some(&rig.body),
        }
    }
}

/// Solves the rig pose.
///
/// `distance` is the cumulative distance in metres, which turns the bike
/// wheel. `reduce_motion` gives the neutral pose of the sport.
#[must_use]
pub fn solve_rig_pose(
    sport: Sport,
    pose: &StrokePose,
    distance: f64,
    reduce_motion: bool,
) -> SportRigPose {
    if reduce_motion {
        return reduced_pose(sport);
    }
    match sport {
        Sport::Rower => SportRigPose::Rower(solve_rower(pose)),
        Sport::Skierg => SportRigPose::SkiErg(solve_skierg(pose)),
        Sport::Bike => SportRigPose::Bike(solve_bike(pose, distance)),
    }
}

fn solve_rower(pose: &StrokePose) -> RowerRigPose {
    let graph = sample_rower_motion_graph(pose);
    let legs = unit(graph.body.leg_extension.value);
    let torso = unit(graph.body.spine_hinge.value);
    let arms = unit(graph.body.arm_draw.value);
    let feather = unit(graph.contacts.blade_feather.value);

    // The seat is nearest to the feet at the catch. The oar
    // sweep follows `arm_draw`, not `handle_travel`: during the leg drive the
    // handle is almost stationary.
    let pelvis_travel = unit(graph.body.pelvis_travel.value);
    // Only the `handle_*` outputs use `handle_travel`.
    let handle = unit(graph.body.handle_travel.value);
    let draw = unit(graph.body.arm_draw.value);
    let blade_water = unit(graph.contacts.blade_water.value);
    let seat_z = ROW_SEAT_CATCH - pelvis_travel * ROW_SEAT_TRAVEL;
    let oar_sweep = ROW_SWEEP_CATCH + draw * (ROW_SWEEP_FINISH - ROW_SWEEP_CATCH);
    let oar_feather = rower_oar_roll(blade_water);

    // The scene does not use the joint outputs below. It poses the athlete
    // from the body pose and the contact targets (ADR 0022).
    let handle_y = 0.62 - handle * 0.05 + feather * 0.03;
    let handle_z = 0.66 - handle * 0.22;
    let handle_rot_x = feather * 0.20;
    let torso_lean = -0.28 + torso * 0.46;
    let shoulder_flex = -0.22 + arms * 0.34;
    let elbow_flex = arms * 0.42;
    let hip_flex = (1.0 - legs) * 0.48;
    let knee_flex = (1.0 - legs) * 0.82;
    let ankle_dorsi = (1.0 - legs) * -0.15;

    let joints = AthleteJointPose {
        torso_lean: finite(torso_lean, 0.0),
        torso_tilt: 0.0,
        head_pitch: finite(-torso_lean * 0.3, 0.0),
        shoulder_flex_l: finite(shoulder_flex, 0.0),
        shoulder_flex_r: finite(shoulder_flex, 0.0),
        elbow_flex_l: finite(elbow_flex, 0.0),
        elbow_flex_r: finite(elbow_flex, 0.0),
        hip_flex_l: finite(hip_flex, 0.0),
        hip_flex_r: finite(hip_flex, 0.0),
        knee_flex_l: finite(knee_flex, 0.0),
        knee_flex_r: finite(knee_flex, 0.0),
        ankle_dorsi_l: finite(ankle_dorsi, 0.0),
        ankle_dorsi_r: finite(ankle_dorsi, 0.0),
    };

    let body = rower_body(
        torso,
        finite(graph.body.shoulder_set.value, 0.0),
        finite(graph.body.head_bob.value, 0.0),
        legs,
    )
    .finite_or(ROWER_UPRIGHT);

    RowerRigPose {
        joints,
        body,
        seat_y: 0.0,
        seat_z: finite(seat_z, -0.1),
        handle_y: finite(handle_y, 0.72),
        handle_z: finite(handle_z, 0.58),
        handle_rot_x: finite(handle_rot_x, 0.0),
        oar_sweep: finite(oar_sweep, 0.0),
        oar_feather: finite(oar_feather, rower_oar_roll(0.0)),
        blade_feather: feather,
        arm_draw: draw,
    }
}

fn solve_skierg(pose: &StrokePose) -> SkiErgRigPose {
    SkiErgRigPose {
        cycle_frac: finite(unit(pose.cycle_frac), 0.0),
        stroke_meters: finite(pose.stroke_meters, 0.0).max(0.0),
        blend_meters: finite(pose.blend_meters, 0.0).max(0.0),
    }
}

fn solve_bike(pose: &StrokePose, distance: f64) -> BikeErgRigPose {
    let graph = sample_bike_motion_graph(pose);
    let crank_angle = graph.crank.angle;
    // The hip angles below are hints with the scale of a 170 mm crank. The
    // solver closes the legs on the drawn pedals.
    let crank_radius = 0.17;
    let cos_crank = graph.left_pedal.rotation.cos;
    let sin_crank = graph.left_pedal.rotation.sin;
    let pedal_y_l = -crank_radius * cos_crank;
    let pedal_z_l = -crank_radius * sin_crank;
    let pedal_y_r = -pedal_y_l;
    let pedal_z_r = -pedal_z_l;
    let rider_sway = graph.body.torso_sway.value * 0.15;
    let thigh_angle_l = (pedal_z_l + 0.35).atan2(0.8 - pedal_y_l);
    let thigh_angle_r = (pedal_z_r + 0.35).atan2(0.8 - pedal_y_r);
    let left_knee = unit(graph.left_pedal.knee_lift.value);
    let right_knee = unit(graph.right_pedal.knee_lift.value);

    let joints = AthleteJointPose {
        torso_lean: finite(0.74 + graph.body.spine_lean.value, 0.74),
        torso_tilt: finite(rider_sway, 0.0),
        head_pitch: finite(0.1 + graph.body.head_stabilization.value, 0.1),
        shoulder_flex_l: finite(-0.3 + graph.body.shoulder_counter_rotation.value, -0.3),
        shoulder_flex_r: finite(-0.3 - graph.body.shoulder_counter_rotation.value, -0.3),
        elbow_flex_l: 0.4,
        elbow_flex_r: 0.4,
        hip_flex_l: finite(thigh_angle_l, 0.0),
        hip_flex_r: finite(thigh_angle_r, 0.0),
        knee_flex_l: finite(left_knee * 0.8, 0.0),
        knee_flex_r: finite(right_knee * 0.8, 0.0),
        ankle_dorsi_l: finite(graph.left_pedal.ankle_flex.value * 0.3, 0.0),
        ankle_dorsi_r: finite(graph.right_pedal.ankle_flex.value * 0.3, 0.0),
    };

    let body = bike_body(BikeBodyChannels {
        pelvis_rock: graph.body.pelvis_rock.value,
        torso_sway: graph.body.torso_sway.value,
        spine_lean: graph.body.spine_lean.value,
        shoulder_counter_rotation: graph.body.shoulder_counter_rotation.value,
        head_stabilization: graph.body.head_stabilization.value,
        load_shift: graph.left_pedal.drive.value - graph.right_pedal.drive.value,
        extension_shift: graph.left_pedal.leg_extension.value
            - graph.right_pedal.leg_extension.value,
        crank_angle,
    })
    .finite_or(bike_body(BikeBodyChannels::default()));

    BikeErgRigPose {
        joints,
        body,
        crank_angle: finite(crank_angle, 0.0),
        wheel_travel: finite(distance, 0.0),
        rider_sway: finite(rider_sway, 0.0),
    }
}

/// The neutral RowErg trunk: upright, with the shoes at the mean of the
/// catch pitch and the finish pitch.
const ROWER_UPRIGHT: BodyPose = BodyPose {
    pelvis: Attitude::LEVEL,
    torso: Attitude::LEVEL,
    girdle: Attitude::LEVEL,
    protraction: 0.0,
    neck: Attitude::LEVEL,
    head: Attitude::LEVEL,
    feet: [Attitude::pitch(0.5 * (ROW_SHOE_PITCH_CATCH + ROW_SHOE_PITCH_FINISH)); 2],
};

/// Returns the neutral pose of the sport.
#[must_use]
pub fn reduced_pose(sport: Sport) -> SportRigPose {
    match sport {
        Sport::Rower => SportRigPose::Rower(RowerRigPose {
            joints: AthleteJointPose::NEUTRAL,
            body: ROWER_UPRIGHT,
            seat_y: 0.0,
            seat_z: -0.1,
            handle_y: 0.72,
            handle_z: 0.58,
            handle_rot_x: 0.0,
            oar_sweep: 0.0,
            oar_feather: rower_oar_roll(0.0),
            blade_feather: 0.0,
            arm_draw: 0.0,
        }),
        Sport::Skierg => SportRigPose::SkiErg(SkiErgRigPose {
            cycle_frac: 0.0,
            stroke_meters: 0.0,
            blend_meters: 0.0,
        }),
        Sport::Bike => SportRigPose::Bike(BikeErgRigPose {
            joints: AthleteJointPose {
                torso_lean: 0.74,
                shoulder_flex_l: -0.3,
                shoulder_flex_r: -0.3,
                elbow_flex_l: 0.4,
                elbow_flex_r: 0.4,
                ..AthleteJointPose::NEUTRAL
            },
            body: bike_body(BikeBodyChannels::default()),
            crank_angle: 0.0,
            wheel_travel: 0.0,
            rider_sway: 0.0,
        }),
    }
}

/// Clamps a value to `[0, 1]`. A value that is not finite gives 0.
fn unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn finite(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::stroke_model::fallback_stroke_pose;

    fn poses(sport: Sport) -> Vec<StrokePose> {
        (0..=400)
            .map(|i| {
                fallback_stroke_pose(sport, f64::from(i) / 400.0 * std::f64::consts::TAU, 28.0)
            })
            .collect()
    }

    fn assert_joints_bounded(joints: &AthleteJointPose) {
        for value in [
            joints.torso_lean,
            joints.torso_tilt,
            joints.head_pitch,
            joints.shoulder_flex_l,
            joints.shoulder_flex_r,
            joints.elbow_flex_l,
            joints.elbow_flex_r,
            joints.hip_flex_l,
            joints.hip_flex_r,
            joints.knee_flex_l,
            joints.knee_flex_r,
            joints.ankle_dorsi_l,
            joints.ankle_dorsi_r,
        ] {
            assert!(
                value.is_finite() && value.abs() <= std::f64::consts::PI,
                "{value}"
            );
        }
    }

    #[test]
    fn rower_pose_stays_inside_its_calibration_ranges() {
        for pose in poses(Sport::Rower) {
            let SportRigPose::Rower(rig) = solve_rig_pose(Sport::Rower, &pose, 0.0, false) else {
                panic!("sport mismatch");
            };
            assert_joints_bounded(&rig.joints);
            assert!(
                (ROW_SEAT_CATCH - ROW_SEAT_TRAVEL - 1e-9..=ROW_SEAT_CATCH).contains(&rig.seat_z),
                "seat {}",
                rig.seat_z
            );
            assert!(
                (0.57..=0.65).contains(&rig.handle_y),
                "handle y {}",
                rig.handle_y
            );
            assert!(
                (0.44..=0.66).contains(&rig.handle_z),
                "handle z {}",
                rig.handle_z
            );
            assert!((0.0..=0.20).contains(&rig.handle_rot_x));
            assert!(
                (ROW_SWEEP_FINISH..=ROW_SWEEP_CATCH).contains(&rig.oar_sweep),
                "sweep {}",
                rig.oar_sweep
            );
            assert!((rower_oar_roll(0.0)..=rower_oar_roll(1.0)).contains(&rig.oar_feather));
            assert!((0.0..=1.0).contains(&rig.blade_feather));
            let graph = sample_rower_motion_graph(&pose);
            let expected_feather = rower_oar_roll(graph.contacts.blade_water.value);
            assert!((rig.oar_feather - expected_feather).abs() < 1e-12);
            assert!((-0.28..=0.18).contains(&rig.joints.torso_lean));
            // The knee and hip flexion have the ratio 0.82 : 0.48.
            if rig.joints.hip_flex_l > 1e-9 {
                let ratio = rig.joints.knee_flex_l / rig.joints.hip_flex_l;
                assert!((ratio - 0.82 / 0.48).abs() < 1e-9, "{ratio}");
            }
            assert_eq!(rig.joints.hip_flex_l, rig.joints.hip_flex_r);
            assert!((rig.joints.head_pitch + rig.joints.torso_lean * 0.3).abs() < 1e-12);
        }
    }

    #[test]
    fn rower_seat_leads_the_cycle_from_the_catch() {
        // The seat is nearest to the feet at the catch. The legs start their
        // drive just before the drive of the handle (`LEGS_DRIVE`), thus the
        // seat turns 0.011 of the cycle before it, and it is then within
        // 0.3 mm of the end of its travel, the oar within 0.01° of the
        // catch angle.
        let rig_at = |cycle: f64| {
            let phase = cycle.rem_euclid(1.0) * std::f64::consts::TAU;
            let pose = fallback_stroke_pose(Sport::Rower, phase, 28.0);
            let SportRigPose::Rower(rig) = solve_rig_pose(Sport::Rower, &pose, 0.0, false) else {
                panic!("sport mismatch");
            };
            rig
        };
        let (turn, nearest) = (-300..=100)
            .map(|step| f64::from(step) / 10_000.0)
            .map(|cycle| (cycle, rig_at(cycle).seat_z))
            .fold((0.0, f64::NEG_INFINITY), |best, here| {
                if here.1 > best.1 { here } else { best }
            });
        assert!(
            (-0.015..=-0.008).contains(&turn),
            "the seat turns at {turn}"
        );
        assert!((nearest - 0.357).abs() < 3e-4, "seat {nearest}");
        let catch = rig_at(0.0);
        assert!((catch.seat_z - 0.357).abs() < 3e-3, "seat {}", catch.seat_z);
        let sweep = (-300..=100)
            .map(|step| rig_at(f64::from(step) / 10_000.0).oar_sweep)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (sweep - ROW_SWEEP_CATCH).abs() < 0.01_f64.to_radians(),
            "sweep {sweep}"
        );
    }

    #[test]
    fn rower_seat_and_handle_travel_the_full_range_over_a_cycle() {
        let rigs: Vec<RowerRigPose> = poses(Sport::Rower)
            .iter()
            .map(
                |pose| match solve_rig_pose(Sport::Rower, pose, 0.0, false) {
                    SportRigPose::Rower(rig) => rig,
                    _ => panic!("sport mismatch"),
                },
            )
            .collect();
        let seat_min = rigs.iter().map(|r| r.seat_z).fold(f64::INFINITY, f64::min);
        let seat_max = rigs
            .iter()
            .map(|r| r.seat_z)
            .fold(f64::NEG_INFINITY, f64::max);
        let sweep_min = rigs
            .iter()
            .map(|r| r.oar_sweep)
            .fold(f64::INFINITY, f64::min);
        let sweep_max = rigs
            .iter()
            .map(|r| r.oar_sweep)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            seat_max - seat_min > 0.30,
            "seat travel {seat_min}..{seat_max}"
        );
        assert!(
            sweep_max - sweep_min > 0.9,
            "sweep {sweep_min}..{sweep_max}"
        );
    }

    #[test]
    fn bike_pedals_ride_the_crank_circle_and_the_wheel_rolls_on_distance() {
        for (i, pose) in poses(Sport::Bike).iter().enumerate() {
            let distance = f64::from(i as u32) * 0.5;
            let SportRigPose::Bike(rig) = solve_rig_pose(Sport::Bike, pose, distance, false) else {
                panic!("sport mismatch");
            };
            assert_joints_bounded(&rig.joints);
            assert!((rig.wheel_travel - distance).abs() < 1e-12);
            // The two shoes are half a turn apart.
            let pitch = |from_top: f64| bike_equipment::shoe_pitch(from_top);
            assert!((rig.body.feet[0].pitch - pitch(rig.crank_angle + PI)).abs() < 1e-12);
            assert!((rig.body.feet[1].pitch - pitch(rig.crank_angle)).abs() < 1e-12);
            assert!((rig.joints.elbow_flex_l - 0.4).abs() < 1e-12);
            assert!(rig.joints.torso_lean > 0.3, "{}", rig.joints.torso_lean);
        }
    }

    #[test]
    fn reduced_motion_returns_the_studio_neutral_poses() {
        let pose = fallback_stroke_pose(Sport::Rower, 1.0, 30.0);
        assert_eq!(
            solve_rig_pose(Sport::Rower, &pose, 5.0, true),
            reduced_pose(Sport::Rower)
        );
        match reduced_pose(Sport::Rower) {
            SportRigPose::Rower(rig) => {
                assert_eq!(rig.joints, AthleteJointPose::NEUTRAL);
                assert_eq!((rig.seat_z, rig.handle_y, rig.handle_z), (-0.1, 0.72, 0.58));
                assert_eq!(rig.oar_feather, rower_oar_roll(0.0));
            }
            _ => panic!("sport mismatch"),
        }
        match reduced_pose(Sport::Skierg) {
            SportRigPose::SkiErg(rig) => {
                assert_eq!(rig.cycle_frac, 0.0);
                assert_eq!((rig.stroke_meters, rig.blend_meters), (0.0, 0.0));
            }
            _ => panic!("sport mismatch"),
        }
        match reduced_pose(Sport::Bike) {
            SportRigPose::Bike(rig) => {
                assert_eq!(rig.crank_angle, 0.0);
                assert_eq!(rig.joints.torso_lean, 0.74);
            }
            _ => panic!("sport mismatch"),
        }
    }

    #[test]
    fn non_finite_inputs_fall_back_instead_of_propagating() {
        let mut pose = fallback_stroke_pose(Sport::Bike, 0.3, 80.0);
        pose.stroke_meters = f64::NAN;
        let SportRigPose::Bike(rig) = solve_rig_pose(Sport::Bike, &pose, f64::INFINITY, false)
        else {
            panic!("sport mismatch");
        };
        assert_eq!(rig.wheel_travel, 0.0);
        assert_eq!(unit(f64::NAN), 0.0);
        assert_eq!(finite(f64::NEG_INFINITY, 7.0), 7.0);
    }

    /// Expected values:
    /// - Catch (channels 0): neck −0.35·0.98 = −0.343, head
    ///   −0.75·0.98 − 0.02 = −0.755, shoes −25°.
    /// - Finish (channels 1): neck 0.1155, head 0.2475 − 0.02 + 0.12 = 0.3475,
    ///   shoes −42°.
    #[test]
    fn the_rower_trunk_swings_from_the_catch_to_the_finish() {
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} against {b}");
        let catch = rower_body(0.0, 0.0, 0.0, 0.0);
        close(catch.pelvis.pitch, 0.07);
        close(catch.torso.pitch, 0.98);
        close(catch.protraction, 0.55);
        close(catch.neck.pitch, -0.343);
        close(catch.head.pitch, -0.755);
        close(catch.feet[0].pitch, (-25.0f64).to_radians());
        let finish = rower_body(1.0, 1.0, 1.0, 1.0);
        close(finish.pelvis.pitch, -0.66);
        close(finish.torso.pitch, -0.33);
        close(finish.protraction, -0.45);
        close(finish.neck.pitch, 0.1155);
        close(finish.head.pitch, 0.3475);
        close(finish.feet[1].pitch, (-42.0f64).to_radians());
        // The lead is 0.025 of `(set − swing)`.
        let leading = rower_body(0.0, 1.0, 0.0, 0.0);
        close(leading.torso.pitch, 0.98 + 0.025);
        close(leading.pelvis.pitch, 0.07 + 0.025);
    }

    /// The shoe pitch stays in the range of the pedal angle.
    #[test]
    fn the_bike_trunk_leans_into_the_aero_position() {
        let rest = bike_body(BikeBodyChannels::default());
        assert!((rest.torso.pitch - 0.8).abs() < 1e-12);
        assert!((rest.head.pitch + 0.47).abs() < 1e-12);
        for step in 0..360 {
            let body = bike_body(BikeBodyChannels {
                crank_angle: f64::from(step).to_radians(),
                ..BikeBodyChannels::default()
            });
            for foot in body.feet {
                assert!((-0.19..=0.58).contains(&foot.pitch));
            }
        }
    }

    #[test]
    fn every_rig_carries_a_finite_body() {
        assert!(
            solve_rig_pose(
                Sport::Skierg,
                &fallback_stroke_pose(Sport::Skierg, 1.0, 30.0),
                0.0,
                false
            )
            .body()
            .is_none()
        );
        for sport in [Sport::Rower, Sport::Bike] {
            let mut pitch = (f64::INFINITY, f64::NEG_INFINITY);
            for step in 0..200 {
                let phase = f64::from(step) / 200.0 * std::f64::consts::TAU;
                let stroke = fallback_stroke_pose(sport, phase, 30.0);
                let rig = solve_rig_pose(sport, &stroke, f64::from(step) * 0.03, false);
                let body = rig.body().expect("a body");
                for attitude in [body.pelvis, body.torso, body.girdle, body.neck, body.head]
                    .into_iter()
                    .chain(body.feet)
                {
                    assert!(
                        attitude.pitch.is_finite()
                            && attitude.yaw.is_finite()
                            && attitude.roll.is_finite(),
                        "{sport:?} step {step}"
                    );
                }
                pitch = (pitch.0.min(body.torso.pitch), pitch.1.max(body.torso.pitch));
            }
            if sport == Sport::Rower {
                assert!(pitch.0 < -0.25 && pitch.1 > 0.5, "{pitch:?}");
            }
        }
    }

    #[test]
    fn a_broken_channel_falls_back_to_the_neutral_body() {
        let broken = rower_body(f64::NAN, 0.0, 0.0, 0.0).finite_or(ROWER_UPRIGHT);
        assert_eq!(broken.torso, ROWER_UPRIGHT.torso);
        assert_eq!(broken.pelvis, ROWER_UPRIGHT.pelvis);
        assert!(broken.feet[0].pitch.is_finite());
    }
}
