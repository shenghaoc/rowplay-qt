// SPDX-License-Identifier: GPL-3.0-or-later
//! The data that Rust gives to the Qt particle systems: the RowErg wake,
//! catch spray and drive mist, and the SkiErg snow trail and pole spray.
//!
//! Qt Quick 3D Particles in QML control the emission, the flight and the
//! fade. Rust supplies the timing from the replay. The speed is that of
//! the distance curve (`ReplayState::position`) at the scale of
//! [`super::course`]. This module has no speed model.
//!
//! `docs/water-effects.md` gives the source of each value.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion_graph::BLADE_CENTRE_WET;
use rowplay_core::replay::quality::QualityBudgets;
use rowplay_core::replay::row_equipment::{BLADE_OFFSET, HULL_STERN};
use rowplay_core::replay::stroke_model::StrokePose;
use rowplay_core::replay::surge::GRAVITY;

use super::course::{Course, Lane};

/// The scene travel between two wake stamps (m).
pub(crate) const WAKE_STAMP_SPACING: f64 = 0.18;

/// The distance from the lane placement back to the start of the RowErg
/// wake (m): the stern of the hull (`docs/water-effects.md`).
pub(crate) const WAKE_OFFSET_ROWER: f64 = HULL_STERN;

/// The wake offset for the other sports (m).
pub(crate) const WAKE_OFFSET_OTHER: f64 = 1.6;

/// The height of the wake above the water plane (m).
pub(crate) const WAKE_HEIGHT: f64 = 0.02;

/// The mist is on while the drive progress is strictly between these
/// values: the centre of the blade is in the water.
pub(crate) const MIST_DRIVE_WINDOW: (f64, f64) = BLADE_CENTRE_WET;

/// The mist droplets for each second and blade: a 35 % chance for each frame
/// at 60 frames for each second.
pub(crate) const MIST_RATE_PER_SIDE: f64 = 21.0;

/// The pin of the oarlock to the middle of the blade leaf (m): the lever of
/// the blade about the pin ([`BLADE_OFFSET`]).
pub const BLADE_LEVER: f64 = BLADE_OFFSET.x;

/// The oar angle of the posed rower when the centre of the blade goes into
/// the water, in radians from the line across the boat, toward the bow: the
/// start of [`MIST_DRIVE_WINDOW`]. It is a record of the posed body, the
/// mean of the two oars (53.4° and 53.6°), and
/// `the_blade_entry_is_that_of_the_posed_rower` of `tests/blade_entry.rs`
/// compares it.
pub const ENTRY_OAR_ANGLE: f64 = 0.933_59;

/// The rate of the oar angle at that time, in radians for one unit of the
/// drive progress, toward the stern. The angle is a function of the drive
/// progress only, thus the angular speed is this rate over the time of the
/// drive. A record, as [`ENTRY_OAR_ANGLE`]: the oars have 0.884 and 0.940.
pub const ENTRY_OAR_RATE: f64 = 0.911_83;

/// The direction of a droplet of the spray: to the side, up and astern.
/// It is the direction of the web's start velocity (0.7, 2.125 and
/// 0.8 m/s). No source gives the direction of the spray of a blade.
pub const SPRAY_DIRECTION: [f64; 3] = [0.294_61, 0.894_34, 0.336_69];

/// The variation of the start velocity of a droplet for each axis, as a
/// part of the spray speed: the web's 0.35, 0.775 and 0.35 m/s over its
/// 2.376 m/s.
pub const SPRAY_VARIATION: [f64; 3] = [0.147_3, 0.326_2, 0.147_3];

/// The spray speed of the SkiErg pole plant (m/s): the size of the web's
/// start velocity. No source gives the speed of the snow off a basket.
pub const POLE_SPRAY_SPEED: f64 = 2.376;

/// The maximum life of a wake particle (ms), for a very slow boat.
pub const WAKE_LIFE_MAX_MS: u32 = 20_000;

/// The offsets of the water bundle that QML reads for each frame
/// (`Replay.waterFrame`). [`layout_json`] exports them.
pub mod bundle {
    /// 1 when the effects are on.
    pub const ENABLED: usize = 0;
    /// The catch count of the live lane. An increase starts a burst.
    pub const CATCH_COUNT: usize = 1;
    /// 1 while the drive mist is on.
    pub const MIST: usize = 2;
    /// The rate of the live wake (particles for each second).
    pub const WAKE_RATE: usize = 3;
    /// The particle life of the live wake (ms).
    pub const WAKE_LIFE_MS: usize = 4;
    /// The rate of the ghost wake (particles for each second).
    pub const GHOST_WAKE_RATE: usize = 5;
    /// The particle life of the ghost wake (ms).
    pub const GHOST_WAKE_LIFE_MS: usize = 6;
    /// A counter of seeks and loads. On a change, the scene removes its
    /// particles.
    pub const SEEK_SERIAL: usize = 7;
    /// The z of the wake emitter on the rig (m).
    pub const EMITTER_Z: usize = 8;
    /// The mean start speed of a droplet of the catch spray (m/s).
    pub const SPRAY_SPEED: usize = 9;
    /// The number of floats in the bundle.
    pub const LENGTH: usize = 10;
}

/// Returns the bundle offsets and two scene constants for QML
/// (`Replay.waterLayout`).
#[must_use]
pub fn layout_json() -> serde_json::Value {
    serde_json::json!({
        "enabled": bundle::ENABLED,
        "catchCount": bundle::CATCH_COUNT,
        "mist": bundle::MIST,
        "wakeRate": bundle::WAKE_RATE,
        "wakeLifeMs": bundle::WAKE_LIFE_MS,
        "ghostWakeRate": bundle::GHOST_WAKE_RATE,
        "ghostWakeLifeMs": bundle::GHOST_WAKE_LIFE_MS,
        "seekSerial": bundle::SEEK_SERIAL,
        "emitterZ": bundle::EMITTER_Z,
        "spraySpeed": bundle::SPRAY_SPEED,
        "sprayDirection": SPRAY_DIRECTION,
        "sprayVariation": SPRAY_VARIATION,
        "gravity": GRAVITY,
        "length": bundle::LENGTH,
        "wakeHeight": WAKE_HEIGHT,
        "stampSpacing": WAKE_STAMP_SPACING,
        "mistRate": MIST_RATE_PER_SIDE,
        // The allocation is always the Ultra budget. The tier sets the rates.
        "wakeMax": QualityBudgets::MAXIMUM_WAKE_ENTRY_CAPACITY_PER_PARTICIPANT,
        "sprayMax": QualityBudgets::MAXIMUM_SPRAY_PARTICLE_CAPACITY,
    })
}

/// Returns `true` if the scene draws the water effects.
///
/// The BikeErg has none. A tier without a wake budget, reduced motion and
/// `ROWPLAY_WATER_EFFECTS=off` turn the effects off.
#[must_use]
pub fn effects_on(sport: Sport, wake_budget: u16, reduce_motion: bool, switched_off: bool) -> bool {
    has_wake(sport) && wake_budget > 0 && !reduce_motion && !switched_off
}

#[must_use]
pub(crate) fn has_wake(sport: Sport) -> bool {
    sport != Sport::Bike
}

/// Returns the scene speed of a lane (m/s). `scale` is the scene metres for
/// each logged metre ([`Course::lane_scale`]).
#[must_use]
pub fn scene_speed(speed: f64, playback_rate: f64, scale: f64) -> f64 {
    if !speed.is_finite() || !playback_rate.is_finite() || !scale.is_finite() {
        return 0.0;
    }
    (speed * playback_rate * scale).max(0.0)
}

/// Returns the speed of the middle of a blade through the water when it
/// goes in (m/s), for a hull at `hull_speed` (m/s) and a drive of
/// `drive_seconds`.
///
/// The blade turns about the pin at the angular speed of the oar,
/// [`ENTRY_OAR_RATE`] over the time of the drive, on the lever
/// [`BLADE_LEVER`]. At the oar angle `θ` ([`ENTRY_OAR_ANGLE`]) that
/// velocity is `cos θ` toward the stern and `sin θ` away from the boat. The
/// pin moves with the hull. The water does not move.
#[must_use]
pub fn blade_entry_speed(hull_speed: f64, drive_seconds: f64) -> f64 {
    if !hull_speed.is_finite() || !drive_seconds.is_finite() || drive_seconds <= 0.0 {
        return 0.0;
    }
    let turn = ENTRY_OAR_RATE / drive_seconds * BLADE_LEVER;
    let (sin, cos) = ENTRY_OAR_ANGLE.sin_cos();
    (hull_speed.max(0.0) - turn * cos).hypot(turn * sin)
}

/// The emission of a wake emitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeEmission {
    /// Particles for each second.
    pub rate: f64,
    /// The life of each particle (ms).
    pub life_ms: u32,
}

/// Returns the wake emission for a lane at `scene_speed` and a budget of
/// `count` particles.
///
/// The rate is one particle for each `WAKE_STAMP_SPACING` of travel. A
/// life of `count / rate` seconds keeps `count` particles alive.
#[must_use]
pub fn wake_emission(scene_speed: f64, count: u16) -> WakeEmission {
    if count == 0 || !scene_speed.is_finite() || scene_speed <= 1e-6 {
        return WakeEmission {
            rate: 0.0,
            life_ms: WAKE_LIFE_MAX_MS,
        };
    }
    let rate = scene_speed / WAKE_STAMP_SPACING;
    let life_ms = (f64::from(count) / rate * 1000.0).round();
    WakeEmission {
        rate,
        life_ms: (life_ms.clamp(1.0, f64::from(WAKE_LIFE_MAX_MS))) as u32,
    }
}

/// Returns `true` if the drive mist is on: the replay plays and the RowErg
/// drive progress is in `MIST_DRIVE_WINDOW`.
#[must_use]
pub fn mist_active(sport: Sport, stroke: &StrokePose, playing: bool) -> bool {
    playing
        && sport == Sport::Rower
        && stroke.drive
        && stroke.drive_progress > MIST_DRIVE_WINDOW.0
        && stroke.drive_progress < MIST_DRIVE_WINDOW.1
}

/// Returns the z of the wake emitter on the rig (m). [`Course::place`] turns
/// the row rig by π, thus its +z points astern. For the other rigs, −z
/// points astern.
#[must_use]
pub fn wake_emitter_z(sport: Sport) -> f64 {
    if sport == Sport::Rower {
        WAKE_OFFSET_ROWER
    } else {
        -WAKE_OFFSET_OTHER
    }
}

/// Returns the trail behind the stern for a seek: `count` stamp positions
/// as `[x, z]` pairs in the rig frame, nearest first.
///
/// `surge` is the displacement of the hull from the mean distance in logged
/// metres ([`super::race::Playback::surge`]): the trail is behind the hull
/// as the scene draws it, and its stamps are where that stern was.
///
/// The scene draws the hull on its rig, which is on the lane at the mean
/// distance with the direction of the lane there, and moves the hull along
/// that direction by the surge. A stamp has the same frame: it is the stern
/// of a hull on the rig at the mean distance of that time, with the surge.
/// Thus in a turn the trail starts at the stern that the scene draws, and
/// not at the stern of a hull that the surge takes round the turn, which
/// is 0.058 m to the side at a surge of 0.48 m.
///
/// Stamp `i` is the point `i · 0.18` m of scene travel before. The trail
/// stops at the start line: no wake is behind it. The rig frame is the
/// placement at `metres`.
#[must_use]
pub fn wake_trail(course: &Course, metres: f64, surge: f64, lane: Lane, count: u16) -> Vec<f32> {
    let mut out = Vec::with_capacity(usize::from(count) * 2);
    let scale = course.lane_scale(metres, lane);
    if count == 0 || !scale.is_finite() || scale <= 0.0 {
        return out;
    }
    let offset = if course.sport() == Sport::Rower {
        WAKE_OFFSET_ROWER
    } else {
        WAKE_OFFSET_OTHER
    };
    // The course metres for each stamp.
    let step = WAKE_STAMP_SPACING / scale;
    let here = course.place(metres, lane);
    let (sin, cos) = here.yaw.sin_cos();
    let surge = if surge.is_finite() { surge } else { 0.0 };
    // The stern on the rig, in metres of the scene toward the bow.
    let stern = surge * scale - offset;
    for i in 1..=count {
        let behind = metres - f64::from(i) * step;
        if behind.is_nan() || behind + surge < 0.0 {
            break;
        }
        let then = course.place(behind, lane);
        let wx = then.x + then.tx * stern - here.x;
        let wz = then.z + then.tz * stern - here.z;
        // The inverse of a yaw about +Y.
        out.push((wx * cos - wz * sin) as f32);
        out.push((wx * sin + wz * cos) as f32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn scale(lane: Lane) -> f64 {
        Course::for_sport(Sport::Rower).lane_scale(0.0, lane)
    }

    /// The rowing course is at the true scale: one metre of scene for each
    /// logged metre in both lanes, at the start and the finish too.
    #[test]
    fn scene_speed_is_the_replay_speed_on_the_course() {
        for lane in [Lane::Live, Lane::Ghost] {
            for metres in [0.0, 1000.0, 2000.0] {
                let scale = Course::for_sport(Sport::Rower).lane_scale(metres, lane);
                assert!(close(scene_speed(4.5, 1.0, scale), 4.5, 1e-9), "{metres}");
                assert!(close(scene_speed(4.5, 2.0, scale), 9.0, 1e-9), "{metres}");
            }
        }
        assert_eq!(scene_speed(f64::NAN, 1.0, scale(Lane::Live)), 0.0);
        assert_eq!(scene_speed(-1.0, 1.0, scale(Lane::Live)), 0.0);
    }

    /// At 0.848230 m/s, the rate is 0.848230 / 0.18 = 4.712389 particles for
    /// each second. A life of 4.244 s keeps 20 alive, and 11.035 s keeps 52.
    #[test]
    fn the_wake_emits_one_particle_each_stamp_spacing() {
        let medium = wake_emission(0.848_230, 20);
        assert!(close(medium.rate, 4.712_389, 1e-5));
        assert_eq!(medium.life_ms, 4244);
        let ultra = wake_emission(0.848_230, 52);
        assert!(close(ultra.rate, 4.712_389, 1e-5));
        assert_eq!(ultra.life_ms, 11_035);
        assert!(close(
            medium.rate * f64::from(medium.life_ms) / 1000.0,
            20.0,
            0.01
        ));
    }

    #[test]
    fn a_still_lane_or_an_empty_tier_emits_nothing() {
        assert_eq!(wake_emission(0.0, 20).rate, 0.0);
        assert_eq!(wake_emission(0.848, 0).rate, 0.0);
        assert_eq!(wake_emission(f64::NAN, 20).rate, 0.0);
        // A speed of 0.01 m/s gives a life of 360 s without the clamp.
        assert_eq!(wake_emission(0.01, 20).life_ms, WAKE_LIFE_MAX_MS);
    }

    #[test]
    fn the_mist_runs_in_the_middle_of_the_rower_drive() {
        let mut stroke = fallback_stroke_pose(Sport::Rower, 0.0, 24.0);
        stroke.drive = true;
        stroke.drive_progress = 0.5;
        assert!(mist_active(Sport::Rower, &stroke, true));
        assert!(!mist_active(Sport::Rower, &stroke, false));
        assert!(!mist_active(Sport::Skierg, &stroke, true));
        assert!(!mist_active(Sport::Bike, &stroke, true));
        stroke.drive_progress = 0.104;
        assert!(!mist_active(Sport::Rower, &stroke, true));
        stroke.drive_progress = 0.845;
        assert!(!mist_active(Sport::Rower, &stroke, true));
        stroke.drive_progress = 0.5;
        stroke.drive = false;
        assert!(!mist_active(Sport::Rower, &stroke, true));
    }

    #[test]
    fn the_effects_are_off_at_low_under_reduce_motion_and_by_the_switch() {
        assert!(effects_on(Sport::Rower, 20, false, false));
        assert!(!effects_on(Sport::Rower, 0, false, false));
        assert!(!effects_on(Sport::Rower, 20, true, false));
        assert!(!effects_on(Sport::Rower, 20, false, true));
        assert!(!effects_on(Sport::Bike, 20, false, false));
    }

    /// The SkiErg trail starts 1.6 m behind the skier. The BikeErg has no
    /// effects.
    #[test]
    fn the_skierg_has_a_trail_and_bursts_and_no_mist() {
        for (budget, on) in [(0, false), (20, true), (32, true), (52, true)] {
            assert_eq!(effects_on(Sport::Skierg, budget, false, false), on);
            assert!(!effects_on(Sport::Bike, budget, false, false));
        }
        assert!(!effects_on(Sport::Skierg, 20, true, false));
        assert!(!effects_on(Sport::Skierg, 20, false, true));
        assert_eq!(wake_emitter_z(Sport::Skierg), -1.6);
        let trail = wake_emission(0.848_230, 20);
        assert!(close(trail.rate, 4.712_389, 1e-5));
        let mut stroke = fallback_stroke_pose(Sport::Skierg, 0.0, 42.0);
        stroke.drive = true;
        for progress in [0.0, 0.08, 0.3, 0.5, 0.78, 1.0] {
            stroke.drive_progress = progress;
            assert!(!mist_active(Sport::Skierg, &stroke, true), "{progress}");
        }
    }

    #[test]
    fn the_layout_names_every_offset() {
        let layout = layout_json();
        for key in [
            "enabled",
            "catchCount",
            "mist",
            "wakeRate",
            "wakeLifeMs",
            "ghostWakeRate",
            "ghostWakeLifeMs",
            "seekSerial",
            "emitterZ",
            "spraySpeed",
        ] {
            let at = layout[key].as_u64().expect(key) as usize;
            assert!(at < bundle::LENGTH, "{key}");
        }
        assert_eq!(layout["length"], 10);
        // The droplets fall with the standard gravity, and their direction
        // is a unit vector.
        assert_eq!(layout["gravity"], 9.806_65);
        let unit = SPRAY_DIRECTION.iter().map(|part| part * part).sum::<f64>();
        assert!(close(unit, 1.0, 1e-4), "{unit}");
        assert_eq!(layout["stampSpacing"], 0.18);
        // The Ultra budget.
        assert_eq!(layout["wakeMax"], 52);
        assert_eq!(layout["sprayMax"], 112);
    }

    #[test]
    fn only_the_bike_leaves_no_wake() {
        assert!(has_wake(Sport::Rower));
        assert!(has_wake(Sport::Skierg));
        assert!(!has_wake(Sport::Bike));
    }

    /// The rower wake starts at the stern of the 7.8 m hull, 3.9 m astern.
    #[test]
    fn the_emitter_sits_astern() {
        assert_eq!(wake_emitter_z(Sport::Rower), 3.9);
        assert_eq!(wake_emitter_z(Sport::Skierg), -1.6);
    }

    /// At 100 m, the live boat is at x = −1,975 m in lane 2, with tangent
    /// +x. Thus astern is −x in the world and +z on the rig. Stamp `i` is
    /// `3.9 + 0.18 · i` astern, on the straight line of the lane.
    #[test]
    fn the_trail_runs_astern_of_the_rower() {
        let course = Course::for_sport(Sport::Rower);
        let trail = wake_trail(&course, 100.0, 0.0, Lane::Live, 20);
        assert_eq!(trail.len(), 40);
        for i in 0..20 {
            let (x, z) = (f64::from(trail[2 * i]), f64::from(trail[2 * i + 1]));
            let astern = 3.9 + 0.18 * (i as f64 + 1.0);
            assert!(close(z, astern, 1e-4), "stamp {i} z {z}");
            assert!(x.abs() < 1e-4, "stamp {i} x {x}");
        }
        // The trail stops at the start line: 1 m from it, five stamps.
        assert_eq!(wake_trail(&course, 1.0, 0.0, Lane::Live, 20).len(), 10);
        assert!(wake_trail(&course, 0.0, 0.0, Lane::Live, 20).is_empty());
    }

    /// The trail is the same on each straight of the circuit. In the turn
    /// after the finish it follows the boat round the half circle of
    /// 32.5 m: each stamp is the stern of the hull, 3.9 m astern of a place
    /// of the boat on the circle.
    #[test]
    fn the_trail_is_the_same_all_along_the_course() {
        let course = Course::for_sport(Sport::Rower);
        let start = wake_trail(&course, 100.0, 0.0, Lane::Live, 20);
        for metres in [637.0, 1999.0, 2500.0, 5000.0] {
            let later = wake_trail(&course, metres, 0.0, Lane::Live, 20);
            for (a, b) in start.iter().zip(&later) {
                assert!((a - b).abs() < 1e-3, "{metres}: {a} vs {b}");
            }
        }
        let turned = wake_trail(&course, 2060.0, 0.0, Lane::Live, 20);
        let here = course.place(2060.0, Lane::Live);
        let (sin, cos) = here.yaw.sin_cos();
        for stamp in turned.chunks(2) {
            let (x, z) = (f64::from(stamp[0]), f64::from(stamp[1]));
            let (world_x, world_z) = (here.x + x * cos + z * sin, here.z - x * sin + z * cos);
            // The centre of the turn is at 2,008 m, 13.75 m across. A point
            // 3.9 m along the tangent of a circle of 32.5 m is 32.733 m from
            // its centre.
            let out = (world_x + 2075.0 - 2008.0).hypot(world_z - 13.75);
            assert!((out - 32.5_f64.hypot(3.9)).abs() < 0.01, "{out}");
        }
    }

    /// The skier rig has no turn, thus its trail goes along −z.
    #[test]
    fn the_trail_runs_astern_of_the_skier() {
        let trail = wake_trail(
            &Course::for_sport(Sport::Skierg),
            250.0,
            0.0,
            Lane::Live,
            20,
        );
        assert!(close(f64::from(trail[1]), -(1.6 + 0.18), 0.01));
        assert!(wake_trail(&Course::for_sport(Sport::Rower), 0.0, 0.0, Lane::Live, 0).is_empty());
    }

    /// The trail is behind the hull as the scene draws it: with a surge of
    /// 0.25 m toward the bow, each stamp is 0.25 m nearer to the bow than
    /// the stamp of the mean distance, and a surge that is not finite
    /// counts as zero.
    #[test]
    fn the_trail_is_behind_the_hull_with_its_surge() {
        let course = Course::for_sport(Sport::Rower);
        let mean = wake_trail(&course, 500.0, 0.0, Lane::Live, 20);
        let ahead = wake_trail(&course, 500.0, 0.25, Lane::Live, 20);
        assert_eq!((mean.len(), ahead.len()), (40, 40));
        for (stamp, moved) in mean.chunks(2).zip(ahead.chunks(2)) {
            assert!(close(f64::from(moved[0]), f64::from(stamp[0]), 1e-4));
            // The +z of the row rig points astern.
            assert!(close(f64::from(moved[1]), f64::from(stamp[1]) - 0.25, 1e-4));
        }
        assert_eq!(wake_trail(&course, 500.0, f64::NAN, Lane::Live, 20), mean);
        // The same for the skier, whose −z points astern, on the scale of
        // the loop: 0.25 m of the log are 0.047 m on the screen.
        let loop_course = Course::for_sport(Sport::Skierg);
        let scale = loop_course.lane_scale(250.0, Lane::Live);
        let level = wake_trail(&loop_course, 250.0, 0.0, Lane::Live, 4);
        let moved = wake_trail(&loop_course, 250.0, 0.25, Lane::Live, 4);
        assert!(close(
            f64::from(moved[1]),
            f64::from(level[1]) + 0.25 * scale,
            1e-3
        ));
    }

    /// In a turn the trail starts at the stern of the hull as the scene
    /// draws it: on the rig at the mean distance, moved by the surge along
    /// the direction of the rig. With a surge of 0.48 m in the turn of
    /// 32.5 m, the two stamps nearest to the hull are on a line that goes
    /// through that stern within 2 mm. The stern of a hull that the surge
    /// takes round the turn is 0.058 m to the side of it.
    #[test]
    fn the_trail_in_a_turn_starts_at_the_stern_that_the_scene_draws() {
        let course = Course::for_sport(Sport::Rower);
        for (metres, surge) in [
            (2060.0, 0.48),
            (2060.0, -0.2),
            (2090.0, 0.48),
            (4130.0, 0.3),
        ] {
            let trail = wake_trail(&course, metres, surge, Lane::Live, 3);
            let [x1, z1, x2, z2] = [0, 1, 2, 3].map(|at| f64::from(trail[at]));
            // The +z of the row rig points astern.
            let (x, z) = (2.0 * x1 - x2, 2.0 * z1 - z2);
            assert!(x.abs() < 0.002, "{metres} m, {surge} m: {x} m to the side");
            assert!(
                (z - (WAKE_OFFSET_ROWER - surge)).abs() < 0.002,
                "{metres} m, {surge} m: {z} m astern"
            );
        }
    }

    /// The wake has the rate of the hull speed: a hull that the stroke
    /// moves at 1 m/s more than the mean distance makes its stamps that
    /// much faster, one for each 0.18 m of its own travel.
    #[test]
    fn the_wake_rate_follows_the_hull_speed() {
        let mean = wake_emission(scene_speed(4.0, 1.0, 1.0), 52);
        let fast = wake_emission(scene_speed(5.0, 1.0, 1.0), 52);
        assert!(
            close(mean.rate, 4.0 / WAKE_STAMP_SPACING, 1e-9),
            "{}",
            mean.rate
        );
        assert!(
            close(fast.rate, 5.0 / WAKE_STAMP_SPACING, 1e-9),
            "{}",
            fast.rate
        );
    }
}
