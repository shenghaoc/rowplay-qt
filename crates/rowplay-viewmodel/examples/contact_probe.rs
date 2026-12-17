// SPDX-License-Identifier: GPL-3.0-or-later
//! Prints the logical pose of the athlete as JSON, at the debug-clock steps of
//! the native capture: the grip closure of each hand, then for each step the
//! hand targets, the residuals, the oar yaw, the wrist metrics and the joint
//! transforms. `--dense` prints all 2000 steps. See `docs/athlete.md`.

#![warn(clippy::shadow_unrelated)]

use glam::DVec3;
use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
use rowplay_core::replay::rig_pose::solve_rig_pose;
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::{Side, read_athlete};
use rowplay_viewmodel::replay::body::{BodySolver, skin_locals};
use rowplay_viewmodel::replay::grip::{
    athlete_closure_options, athlete_grip_table, athlete_hand_chains, warped_cycle,
};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::pose::rig_targets;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let athlete_glb = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
    let athlete = read_athlete(athlete_glb)?;
    let meshes = GripMeshes::read(
        include_bytes!("../../../assets/replay/authored/rowing-shell.glb"),
        include_bytes!("../../../assets/replay/authored/ski-pole.glb"),
        include_bytes!("../../../assets/replay/authored/bike.glb"),
        athlete_glb,
    )?;
    let solver = BodySolver::new(&athlete, GripSurfaces::measure(&athlete, &meshes)?)?;
    let dense = std::env::args().any(|arg| arg == "--dense");
    let mut reports = Vec::new();
    for (sport, name, steps) in [
        (Sport::Rower, "rower", &[0, 380, 760, 1380][..]),
        (Sport::Skierg, "skierg", &[1900, 0, 300, 540, 1100][..]),
        (Sport::Bike, "bike", &[0, 500][..]),
    ] {
        let mut closure = Vec::new();
        let mut grips = Vec::new();
        for side in Side::BOTH {
            let frame = solver.hand_frame(side);
            let chains = athlete_hand_chains(&athlete, side)?;
            let grip = solver.measured_grip(sport, side);
            let surface = &grip.surface;
            let options = athlete_closure_options(&athlete, sport, side, frame, &chains, grip);
            let solved = solve_hand_grip_closure_with_frame(&chains, &options, frame);
            closure.push(json!({
                "side": side.sign(),
                "seat_radius": surface.radius,
                "chains": chains.iter().map(|chain| json!({
                    "digit": chain.digit,
                    "tip_length": chain.tip_length,
                    "joints": chain.joints.iter()
                        .map(|joint| json!({"name": joint.helper, "position": joint.position}))
                        .collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "contacts": solved.contacts.iter().map(|contact| json!({
                    "digit": contact.digit,
                    "distance": contact.surface_distance,
                    "segment_distance": contact.segment_surface_distance,
                    "contact": contact.contact,
                    "tip": contact.tip,
                })).collect::<Vec<_>>(),
                "flex": solved.poses.iter()
                    .map(|pose| json!({
                        "helper": pose.helper,
                        "flex": pose.flex,
                        "oppose": pose.oppose,
                        "turn": pose.turn.map(|turn| turn.to_array()),
                    }))
                    .collect::<Vec<_>>(),
            }));
            grips.push(athlete_grip_table(&athlete, sport, side, frame, grip)?);
        }
        let all: Vec<u32>;
        let steps: &[u32] = if dense {
            all = (0..2000).collect();
            &all
        } else {
            steps
        };
        let samples: Vec<_> = steps
            .iter()
            .map(|&step| {
                let at = f64::from(step);
                let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
                let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
                let targets = rig_targets(&rig, &meshes.bike_fit);
                let posed = solver.pose(&rig, warped_cycle(stroke.warped_phase));
                // The SkiErg has no rig targets. Its poles give the grips.
                let hands = match (posed.poles, targets) {
                    (Some([left, right]), _) => [left.root, right.root],
                    (None, Some(targets)) => {
                        [targets.contacts.left_hand, targets.contacts.right_hand]
                    }
                    (None, None) => [DVec3::NAN; 2],
                };
                let pelvis = targets.map_or(posed.locals[0].translation, |targets| {
                    targets.contacts.pelvis
                });
                let locals = skin_locals(&athlete, &posed, &grips);
                json!({
                    "step": step,
                    "cycle": stroke.cycle_frac,
                    "drive_frac": stroke.drive_frac,
                    "pelvis": pelvis,
                    "hand_targets": hands,
                    "hand_residuals": [posed.residuals.left_hand, posed.residuals.right_hand],
                    "oar_yaw": posed.oar_yaw,
                    "wrist": posed.wrist.map_or_else(
                        || json!("unavailable"),
                        |wrists| json!(wrists.map(|wrist| json!({
                            "twist": wrist.twist,
                            "flexion": wrist.flexion,
                            "deviation": wrist.deviation,
                            "requested_twist": wrist.requested_twist,
                            "clamped_swing": wrist.clamped_swing,
                        }))),
                    ),
                    "locals": athlete.joints.iter().zip(&locals)
                        .map(|(joint, local)| json!({
                            "name": joint.name,
                            "translation": local.translation,
                            "rotation": local.rotation,
                        }))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        reports.push(json!({"sport": name, "closure": closure, "samples": samples}));
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}
