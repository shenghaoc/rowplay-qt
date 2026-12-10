// SPDX-License-Identifier: GPL-3.0-or-later
//! Performance budget for the replay's pose solve: everything the backend
//! does per frame to pose the athlete and the ghost (the stroke's rig pose,
//! the body solve and the pack into the frame), for both participants,
//! stays under 1 ms a frame in a release build.
//!
//! A frame here is the player's step and the ghost's, a third of a cycle
//! apart, over one cycle of 2,000 steps per sport. The SkiErg is posed from
//! its reference strokes (`BodySolver::pose_stroke`, which `pose` hands it
//! to): once at the stroke model's own glide, and once at two glides that
//! lie between two clips, so that every frame blends. The figure is the mean
//! per frame of the fastest of three sweeps: the fastest, because a slower
//! sweep measures the machine's other load, not the solve. The test prints
//! the mean, the 99th percentile and the slowest frame of that sweep; run
//! it with `--nocapture`.
//!
//! The budget means nothing in a debug build, so the test runs only
//! without debug assertions: `cargo test --release -p rowplay-viewmodel
//! --test pose_budget -- --nocapture`. CI's Qt-free job runs it so.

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
const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

/// The whole pose solve for both participants, per frame.
const BUDGET: Duration = Duration::from_millis(1);
/// Steps in one cycle, as the dense sweep and the gate's guard step have it.
const STEPS: u32 = 2000;
/// The ghost runs this many steps behind the player.
const GHOST_LAG: u32 = STEPS / 3;
/// Sweeps per sport; the fastest is judged.
const SWEEPS: usize = 3;

/// The glides the reference-stroke path is timed at, metres: the player's
/// and the ghost's, each between two of the athlete's clips (5.7, 6.5, 8.0
/// and 9.4 m), so that every frame blends two clips.
const GLIDES: [f64; 2] = [7.2, 8.7];

/// How a participant is posed.
#[derive(Debug, Clone, Copy)]
enum Path {
    /// The stroke model's pose, as the backend's tick does.
    Model(Sport),
    /// The SkiErg's reference strokes, blended at a glide.
    Reference(f64),
}

/// Pose one participant at `step` and pack it.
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

/// One sweep's per-frame times: the player on `player`, the ghost on
/// `ghost`.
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
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).expect("the drawn grips");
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
        // One sweep to warm the caches before any is judged.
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
