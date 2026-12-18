// SPDX-License-Identifier: GPL-3.0-or-later
//! The entry of the blade that sizes the catch spray
//! (`rowplay_viewmodel::replay::water::blade_entry_speed`) against the oar
//! of the posed rower.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion_graph::BLADE_CENTRE_WET;
use rowplay_core::replay::rig_pose::solve_rig_pose;
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::read_athlete;
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::grip::warped_cycle;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::water::{
    BLADE_LEVER, ENTRY_OAR_ANGLE, ENTRY_OAR_RATE, blade_entry_speed,
};

fn solver() -> BodySolver {
    let athlete = read_athlete(include_bytes!(
        "../../../assets/replay/authored/rowplay-athlete.glb"
    ))
    .expect("the athlete");
    let meshes = GripMeshes::read(
        include_bytes!("../../../assets/replay/authored/rowing-shell.glb"),
        include_bytes!("../../../assets/replay/authored/ski-pole.glb"),
        include_bytes!("../../../assets/replay/authored/bike.glb"),
    )
    .expect("the equipment");
    let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("the grips");
    BodySolver::new(&athlete, surfaces).expect("the solver")
}

/// The oar angles of the posed rower at the entry of the blade centre, for
/// the port oar and the starboard oar (rad), and their rates (rad for one
/// drive). The hands of a sculler are not at one place on the boat, thus
/// the two oars differ by 0.26°.
const POSED: [(f64, f64); 2] = [(0.931_317, 0.884_10), (0.935_860, 0.939_55)];

/// The oar angle and its rate at the entry of the blade centre are those of
/// the posed rower at each rate: the angle is a function of the drive
/// progress only. The spray has the mean of the two oars.
#[test]
fn the_blade_entry_is_that_of_the_posed_rower() {
    let solver = solver();
    for rate in [16.0, 20.0, 24.0, 30.0, 34.7, 40.0, 44.0] {
        let fraction = fallback_stroke_pose(Sport::Rower, 0.01, rate).drive_frac;
        let yaw = |progress: f64| {
            let stroke = fallback_stroke_pose(
                Sport::Rower,
                progress * fraction * std::f64::consts::TAU,
                rate,
            );
            assert!(stroke.drive && (stroke.drive_progress - progress).abs() < 1e-9);
            let rig = solve_rig_pose(Sport::Rower, &stroke, 0.0, false);
            solver
                .pose(&rig, warped_cycle(stroke.warped_phase))
                .oar_yaw
                .expect("the oars")
        };
        let entry = BLADE_CENTRE_WET.0;
        let step = 0.002;
        let (before, at, after) = (yaw(entry - step), yaw(entry), yaw(entry + step));
        for (side, (angle, turn)) in POSED.into_iter().enumerate() {
            let found = at[side].abs();
            let turned = (before[side].abs() - after[side].abs()) / (2.0 * step);
            assert!(
                (found - angle).abs() < 1e-5,
                "oar {side} is at {found} rad at the entry at {rate} spm"
            );
            assert!(
                (turned - turn).abs() < 1e-4,
                "oar {side} turns {turned} rad for one drive at the entry at {rate} spm"
            );
        }
    }
    let mean = |value: fn(&(f64, f64)) -> f64| POSED.iter().map(value).sum::<f64>() / 2.0;
    assert!((ENTRY_OAR_ANGLE - mean(|oar| oar.0)).abs() < 5e-5);
    assert!((ENTRY_OAR_RATE - mean(|oar| oar.1)).abs() < 5e-5);
}

/// The speed of the blade through the water at its entry, for the hull
/// speeds and the drive times of the model's strokes.
#[test]
fn the_blade_goes_in_faster_than_the_web_threw_its_spray() {
    // No blade without a drive, and no number that is not finite.
    assert_eq!(blade_entry_speed(4.0, 0.0), 0.0);
    assert_eq!(blade_entry_speed(f64::NAN, 0.8), 0.0);
    // A boat that stands: the blade has the speed of its turn about the pin.
    let turn = ENTRY_OAR_RATE / 0.9 * BLADE_LEVER;
    assert!((blade_entry_speed(0.0, 0.9) - turn).abs() < 1e-12);
    // The speed across the boat does not depend on the hull speed, thus
    // the blade is never slower than that part.
    for hull in [0.0, 2.0, 4.0, 6.0] {
        let speed = blade_entry_speed(hull, 0.9);
        assert!(
            speed >= turn * ENTRY_OAR_ANGLE.sin() - 1e-12,
            "{hull}: {speed}"
        );
    }
    for rate in [20.0, 30.0, 34.7] {
        let stroke = fallback_stroke_pose(Sport::Rower, 0.01, rate);
        let drive = stroke.stroke_seconds * stroke.drive_frac;
        println!(
            "rate {rate}: drive {drive:.3} s, oar {:.3} rad/s, blade {:.2}/{:.2}/{:.2} m/s at 3/4/5 m/s",
            ENTRY_OAR_RATE / drive,
            blade_entry_speed(3.0, drive),
            blade_entry_speed(4.0, drive),
            blade_entry_speed(5.0, drive),
        );
    }
}
