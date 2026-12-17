// SPDX-License-Identifier: GPL-3.0-or-later
//! The performance budget for the pose solve of the replay: the rig pose,
//! the body solve and the pack into the frame, for the two participants,
//! in less than 1 ms for each frame in a release build.
//!
//! A frame is the step of the player and the step of the ghost, one third
//! of a cycle apart, across one cycle of 2,000 steps for each sport. The
//! SkiErg also runs at two glides between clips, where each frame blends.
//! The result is the mean frame time of the fastest of three sweeps,
//! because a slower sweep measures other load on the machine.
//!
//! The test runs only without debug assertions: `cargo test --release -p
//! rowplay-viewmodel --test pose_budget -- --nocapture`.

#![warn(clippy::shadow_unrelated)]

use std::time::{Duration, Instant};

use rowplay_core::models::Sport;
use rowplay_core::replay::rig_pose::solve_rig_pose;
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::read_athlete;
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::frame;
use rowplay_viewmodel::replay::grip::warped_cycle;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
const BIKE: &[u8] = include_bytes!("../../../assets/replay/authored/bike.glb");

/// The budget of the pose solve for the two participants in one frame.
const BUDGET: Duration = Duration::from_millis(1);
/// The steps in one cycle.
const STEPS: u32 = 2000;
/// The number of steps that the ghost is behind the player.
const GHOST_LAG: u32 = STEPS / 3;
/// The number of sweeps for each sport. The test uses the fastest.
const SWEEPS: usize = 3;

/// The glides (m) of the player and the ghost on the reference-stroke
/// path. Each is between two clips, thus each frame blends.
const GLIDES: [f64; 2] = [7.2, 8.7];

/// The pose source of a participant.
#[derive(Debug, Clone, Copy)]
enum Path {
    /// The pose of the stroke model.
    Model(Sport),
    /// The SkiErg reference strokes, blended at a glide.
    Reference(f64),
}

/// Poses one participant at `step` and packs the result.
fn pose_one(solver: &BodySolver, path: Path, step: u32, out: &mut [f32]) {
    let at = f64::from(step % STEPS);
    let angle = at / f64::from(STEPS) * std::f64::consts::TAU;
    match path {
        Path::Model(sport) => {
            let stroke = fallback_stroke_pose(sport, angle, 30.0);
            let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
            let posed = solver.pose(&rig, warped_cycle(stroke.warped_phase));
            BodySolver::pack(&posed, out);
        }
        Path::Reference(glide) => {
            let mut stroke = fallback_stroke_pose(Sport::Skierg, angle, 30.0);
            stroke.stroke_meters = glide;
            stroke.blend_meters = glide;
            let rig = solve_rig_pose(Sport::Skierg, &stroke, at * 3.0, false);
            BodySolver::pack(&solver.pose_stroke(&rig).posed, out);
        }
    }
}

/// Returns the frame times of one sweep.
fn sweep(solver: &BodySolver, player_path: Path, ghost_path: Path) -> Vec<Duration> {
    let mut player = frame::empty_frame();
    let mut ghost = frame::empty_frame();
    (0..STEPS)
        .map(|step| {
            let started = Instant::now();
            pose_one(solver, player_path, step, &mut player);
            pose_one(solver, ghost_path, step + STEPS - GHOST_LAG, &mut ghost);
            let spent = started.elapsed();
            std::hint::black_box((&player, &ghost));
            spent
        })
        .collect()
}

fn mean(times: &[Duration]) -> Duration {
    times.iter().sum::<Duration>() / u32::try_from(times.len()).expect("a short sweep")
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "a timing budget for release builds: run with --release"
)]
fn posing_both_participants_takes_under_a_millisecond_a_frame() {
    let athlete = read_athlete(GLB).expect("the athlete");
    let meshes = GripMeshes::read(SHELL, POLE, BIKE, GLB).expect("the drawn grips");
    let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("the grip surfaces");
    let solver = BodySolver::new(&athlete, surfaces).expect("the body solver");
    let mut over = Vec::new();
    let paths = [
        (
            "Rower".to_owned(),
            Path::Model(Sport::Rower),
            Path::Model(Sport::Rower),
        ),
        (
            "Skierg".to_owned(),
            Path::Model(Sport::Skierg),
            Path::Model(Sport::Skierg),
        ),
        (
            "Bike".to_owned(),
            Path::Model(Sport::Bike),
            Path::Model(Sport::Bike),
        ),
        (
            format!(
                "Skierg reference strokes at {} and {} m",
                GLIDES[0], GLIDES[1]
            ),
            Path::Reference(GLIDES[0]),
            Path::Reference(GLIDES[1]),
        ),
    ];
    for (name, player, ghost) in paths {
        // One sweep warms the caches.
        let _ = sweep(&solver, player, ghost);
        let mut fastest = (0..SWEEPS)
            .map(|_| sweep(&solver, player, ghost))
            .min_by_key(|times| mean(times))
            .expect("a sweep");
        let average = mean(&fastest);
        fastest.sort_unstable();
        let percentile = fastest[fastest.len() * 99 / 100];
        let slowest = fastest[fastest.len() - 1];
        println!(
            "{name}: mean {average:?} a frame (player and ghost), 99th percentile \
             {percentile:?}, slowest {slowest:?}; budget {BUDGET:?}"
        );
        if average >= BUDGET {
            over.push(format!("{name} {average:?}"));
        }
    }
    assert!(over.is_empty(), "over the {BUDGET:?} budget: {over:?}");
}
