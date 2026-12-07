// SPDX-License-Identifier: GPL-3.0-or-later
//! What Rust tells the Qt particle systems (Blender Phase 7): the RowErg's
//! wake, catch spray and drive mist, and the SkiErg's snow trail and pole
//! spray.
//!
//! The effects themselves are Qt Quick 3D Particles declared in QML; Qt owns
//! when a particle is emitted, where it flies and how it fades. Rust keeps
//! meaning and timing, all of it from the replay: how fast the lane is
//! travelling in the scene, when the blade is in the water, and where the
//! trail lies behind the stern. There is no speed model here: the speed is
//! the replay's, through the course mapping of [`super::course`].
//!
//! Values are read from the web's `renderer3d.ts` at the pin `173c6fa`
//! (`.kiro/specs/blender-07-water-polish/design.md`, section 5).

use rowplay_core::models::Sport;
use rowplay_core::replay::quality::QualityBudgets;
use rowplay_core::replay::row_equipment::HULL_STERN;
use rowplay_core::replay::stroke_model::StrokePose;

use super::course::{COURSE_LOOP_METERS, place};

/// Scene travel between two wake stamps, metres (web `WakeTrail.update`,
/// line 763: a stamp each 0.18 m).
pub const WAKE_STAMP_SPACING: f64 = 0.18;

/// How far behind the lane placement the RowErg's wake starts, metres: the
/// hull's stern ([`HULL_STERN`], half the 7.8 m hull, which the scene reads
/// off the hull node). The web starts its wake 4.15 m behind the placement
/// (line 2813: `liveWakeOffset = sport === "rower" ? 4.15 : 1.6`), a quarter
/// of a metre astern of its stern: a recorded divergence (the source map).
pub const WAKE_OFFSET_ROWER: f64 = HULL_STERN;

/// The same offset for the other sports (web line 2813).
pub const WAKE_OFFSET_OTHER: f64 = 1.6;

/// Height of the wake above the water plane, metres (web line 750).
pub const WAKE_HEIGHT: f64 = 0.02;

/// The web's drive-mist window: drive progress strictly between these (web
/// lines 2854–2855).
pub const MIST_DRIVE_WINDOW: (f64, f64) = (0.08, 0.78);

/// Mist droplets a second from each blade: the web's 35 % chance per frame
/// and side (line 2864) at 60 frames a second, `0.35 · 60`.
pub const MIST_RATE_PER_SIDE: f64 = 21.0;

/// The longest a wake particle lives, milliseconds. A boat that barely moves
/// would otherwise keep each particle for minutes.
pub const WAKE_LIFE_MAX_MS: u32 = 20_000;

/// The water bundle QML reads once a frame (`Replay.waterFrame`), beside the
/// 241-float frame and not in it. Offsets are exported by [`layout_json`].
pub mod bundle {
    /// 1 when the effects are on, 0 when they are not drawn.
    pub const ENABLED: usize = 0;
    /// Catches so far on the live lane; the scene bursts when it rises.
    pub const CATCH_COUNT: usize = 1;
    /// 1 while the drive mist is on.
    pub const MIST: usize = 2;
    /// The live wake's particles a second.
    pub const WAKE_RATE: usize = 3;
    /// The live wake's life span, milliseconds.
    pub const WAKE_LIFE_MS: usize = 4;
    /// The ghost wake's particles a second.
    pub const GHOST_WAKE_RATE: usize = 5;
    /// The ghost wake's life span, milliseconds.
    pub const GHOST_WAKE_LIFE_MS: usize = 6;
    /// Rises on every seek and load; the scene drops its particles.
    pub const SEEK_SERIAL: usize = 7;
    /// Where the wake emitter sits on the rig, along its z, metres.
    pub const EMITTER_Z: usize = 8;
    /// Floats in the bundle.
    pub const LENGTH: usize = 9;
}

/// The bundle's named offsets for QML (`Replay.waterLayout`), with the two
/// constants the scene needs beside them.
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
        "length": bundle::LENGTH,
        "wakeHeight": WAKE_HEIGHT,
        "stampSpacing": WAKE_STAMP_SPACING,
        "mistRate": MIST_RATE_PER_SIDE,
        // Each particle is allocated once, at the Ultra budget; the tier
        // sets the rates and the burst count, never the allocation.
        "wakeMax": QualityBudgets::MAXIMUM_WAKE_ENTRY_CAPACITY_PER_PARTICIPANT,
        "sprayMax": QualityBudgets::MAXIMUM_SPRAY_PARTICLE_CAPACITY,
    })
}

/// Whether the water effects are drawn at all.
///
/// The RowErg has its wake, spray and mist, and the SkiErg its snow trail
/// and pole spray; the BikeErg has none (web `trailColor` and `sprayOffset`,
/// lines 644–646, 672–674 and 699–701). A tier with no wake budget (Low),
/// reduce motion and the `ROWPLAY_WATER_EFFECTS=off` switch all turn them
/// off.
#[must_use]
pub fn effects_on(sport: Sport, wake_budget: u16, reduce_motion: bool, switched_off: bool) -> bool {
    has_wake(sport) && wake_budget > 0 && !reduce_motion && !switched_off
}

/// Whether the sport leaves a wake (web `trailColor`, lines 646, 674, 701:
/// RowErg and SkiErg do, BikeErg does not).
#[must_use]
pub fn has_wake(sport: Sport) -> bool {
    sport != Sport::Bike
}

/// How fast a lane travels in the scene, metres a second: the replay's speed
/// along the course, times the playback rate, mapped onto the loop of
/// `radius` (one lap is [`COURSE_LOOP_METERS`]).
#[must_use]
pub fn scene_speed(speed: f64, playback_rate: f64, radius: f64) -> f64 {
    if !speed.is_finite() || !playback_rate.is_finite() || !radius.is_finite() {
        return 0.0;
    }
    let scale = std::f64::consts::TAU * radius / COURSE_LOOP_METERS;
    (speed * playback_rate * scale).max(0.0)
}

/// The replay's speed along the course from a pace in seconds per 500 m.
#[must_use]
pub fn speed_from_pace(pace: f64) -> f64 {
    if pace.is_finite() && pace > 0.0 {
        500.0 / pace
    } else {
        0.0
    }
}

/// What a wake emitter needs: how many particles a second, and how long each
/// lives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeEmission {
    /// Particles a second.
    pub rate: f64,
    /// Life span of each particle, milliseconds.
    pub life_ms: u32,
}

/// The wake's emit rate and life span for a lane travelling at `scene_speed`
/// with a tier budget of `count` particles.
///
/// One particle each [`WAKE_STAMP_SPACING`] of scene travel is `scene_speed /
/// 0.18` a second, and `count` of them are alive when each lives `count /
/// rate` seconds. A lane that is not moving, or a tier with no wake, emits
/// nothing.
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

/// Whether the drive mist is on: the RowErg's blades are in the water in the
/// middle of the drive (web lines 2850–2856: playing, rower, drive, drive
/// progress inside [`MIST_DRIVE_WINDOW`]).
#[must_use]
pub fn mist_active(sport: Sport, stroke: &StrokePose, playing: bool) -> bool {
    playing
        && sport == Sport::Rower
        && stroke.drive
        && stroke.drive_progress > MIST_DRIVE_WINDOW.0
        && stroke.drive_progress < MIST_DRIVE_WINDOW.1
}

/// Where the wake emitter sits on the rig, along the rig's own z, metres.
///
/// The row rig is turned a further π (`course::place`), so its +z points
/// astern; the other rigs' −z does.
#[must_use]
pub fn wake_emitter_z(sport: Sport) -> f64 {
    if sport == Sport::Rower {
        WAKE_OFFSET_ROWER
    } else {
        -WAKE_OFFSET_OTHER
    }
}

/// The trail behind the stern, for laying it at once after a seek: `count`
/// stamp positions as `[x, z]` pairs in the rig's own frame, nearest the
/// stern first.
///
/// Stamp `i` is where the web's stamp point (the lane placement moved back
/// along its tangent by the sport's offset) was `i · 0.18` m of scene travel
/// ago. The rig's frame is the placement at `metres`: world offsets are
/// turned back by its yaw, so the emitter itself is at `(0, wake_emitter_z)`.
#[must_use]
pub fn wake_trail(sport: Sport, metres: f64, radius: f64, count: u16) -> Vec<f32> {
    let mut out = Vec::with_capacity(usize::from(count) * 2);
    if !radius.is_finite() || radius <= 0.0 {
        return out;
    }
    let offset = if sport == Sport::Rower {
        WAKE_OFFSET_ROWER
    } else {
        WAKE_OFFSET_OTHER
    };
    // Course metres per stamp: 0.18 m of scene is this much of the lap.
    let step = WAKE_STAMP_SPACING / (std::f64::consts::TAU * radius / COURSE_LOOP_METERS);
    let here = place(sport, metres, radius);
    let (sin, cos) = here.yaw.sin_cos();
    for i in 1..=count {
        let then = place(sport, metres - f64::from(i) * step, radius);
        let wx = then.x - then.tx * offset - here.x;
        let wz = then.z - then.tz * offset - here.z;
        // Inverse of a yaw about +Y: world = (x·cos + z·sin, −x·sin + z·cos).
        out.push((wx * cos - wz * sin) as f32);
        out.push((wx * sin + wz * cos) as f32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::course::{GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS};
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// 2π · 30 / 1000 = 0.188496 m of scene per metre of course on the live
    /// loop, 2π · 26 / 1000 = 0.163363 on the ghost's.
    #[test]
    fn scene_speed_is_the_replay_speed_on_the_loop() {
        assert!(close(
            scene_speed(4.5, 1.0, LIVE_LOOP_RADIUS),
            0.848_230,
            1e-6
        ));
        assert!(close(
            scene_speed(4.5, 1.0, GHOST_LOOP_RADIUS),
            0.735_133,
            1e-6
        ));
        // Twice the playback rate is twice the travel.
        assert!(close(
            scene_speed(4.5, 2.0, LIVE_LOOP_RADIUS),
            1.696_460,
            1e-6
        ));
        assert_eq!(scene_speed(f64::NAN, 1.0, LIVE_LOOP_RADIUS), 0.0);
        assert_eq!(scene_speed(-1.0, 1.0, LIVE_LOOP_RADIUS), 0.0);
    }

    /// A 1:51.1 pace is 500 / 111.1 = 4.5005 m/s.
    #[test]
    fn speed_comes_from_the_pace() {
        assert!(close(speed_from_pace(111.1), 4.500_45, 1e-5));
        assert_eq!(speed_from_pace(0.0), 0.0);
        assert_eq!(speed_from_pace(f64::INFINITY), 0.0);
    }

    /// At 0.848230 m/s of scene travel, one particle each 0.18 m is
    /// 0.848230 / 0.18 = 4.712389 a second; 20 are alive when each lives
    /// 20 / 4.712389 = 4.244 s, 52 when each lives 11.035 s.
    #[test]
    fn the_wake_emits_one_particle_each_stamp_spacing() {
        let medium = wake_emission(0.848_230, 20);
        assert!(close(medium.rate, 4.712_389, 1e-5));
        assert_eq!(medium.life_ms, 4244);
        let ultra = wake_emission(0.848_230, 52);
        assert!(close(ultra.rate, 4.712_389, 1e-5));
        assert_eq!(ultra.life_ms, 11_035);
        // Steady state: rate · life is the budget.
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
        // A crawl is clamped: 0.01 m/s would keep each particle 360 s.
        assert_eq!(wake_emission(0.01, 20).life_ms, WAKE_LIFE_MAX_MS);
    }

    /// The web's window: rower, playing, in the drive, progress strictly
    /// inside (0.08, 0.78).
    #[test]
    fn the_mist_runs_in_the_middle_of_the_rower_drive() {
        let mut stroke = fallback_stroke_pose(Sport::Rower, 0.0, 24.0);
        stroke.drive = true;
        stroke.drive_progress = 0.5;
        assert!(mist_active(Sport::Rower, &stroke, true));
        assert!(!mist_active(Sport::Rower, &stroke, false));
        assert!(!mist_active(Sport::Skierg, &stroke, true));
        assert!(!mist_active(Sport::Bike, &stroke, true));
        stroke.drive_progress = 0.08;
        assert!(!mist_active(Sport::Rower, &stroke, true));
        stroke.drive_progress = 0.78;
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

    /// The web's SkiErg profile: a trail (`trailColor`, `renderer3d.ts:674`)
    /// that starts 1.6 m behind the skier (`:2813`),
    /// a burst at each pole plant (`sprayOffset`, `:672`; the burst is the
    /// catch's, `:2829`), and no mist, which is the rower's alone (`:2852`).
    /// The BikeErg has neither trail nor spray (`:699-701`).
    #[test]
    fn the_skierg_has_a_trail_and_bursts_and_no_mist() {
        for (budget, on) in [(0, false), (20, true), (32, true), (52, true)] {
            assert_eq!(effects_on(Sport::Skierg, budget, false, false), on);
            assert!(!effects_on(Sport::Bike, budget, false, false));
        }
        assert!(!effects_on(Sport::Skierg, 20, true, false));
        assert!(!effects_on(Sport::Skierg, 20, false, true));
        assert_eq!(wake_emitter_z(Sport::Skierg), -1.6);
        // The trail is stamped as the rower's is: one each 0.18 m.
        let trail = wake_emission(0.848_230, 20);
        assert!(close(trail.rate, 4.712_389, 1e-5));
        // No mist anywhere in the pull.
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
        ] {
            let at = layout[key].as_u64().expect(key) as usize;
            assert!(at < bundle::LENGTH, "{key}");
        }
        assert_eq!(layout["length"], 9);
        // The web stamps the wake each 0.18 m (`renderer3d.ts:763`).
        assert_eq!(layout["stampSpacing"], 0.18);
        // The allocation is the Ultra budget (web `QUALITY.ultra`: wake 52,
        // sprayParticles 112).
        assert_eq!(layout["wakeMax"], 52);
        assert_eq!(layout["sprayMax"], 112);
    }

    #[test]
    fn only_the_bike_leaves_no_wake() {
        assert!(has_wake(Sport::Rower));
        assert!(has_wake(Sport::Skierg));
        assert!(!has_wake(Sport::Bike));
    }

    /// The row rig's +z points astern, the others' −z. The rower's wake
    /// starts at the stern of the 7.8 m hull, 3.9 m astern.
    #[test]
    fn the_emitter_sits_astern() {
        assert_eq!(wake_emitter_z(Sport::Rower), 3.9);
        assert_eq!(wake_emitter_z(Sport::Skierg), -1.6);
    }

    /// At the start line the rower's placement is (0, 30) with tangent
    /// (1, 0), so astern is −x in the world and +z on the rig. Stamp i is
    /// 0.18 m of arc further back, so about `3.9 + 0.18 · i` astern, and it
    /// curls toward the loop's centre by about `s² / 2r`.
    #[test]
    fn the_trail_runs_astern_of_the_rower() {
        let trail = wake_trail(Sport::Rower, 0.0, LIVE_LOOP_RADIUS, 20);
        assert_eq!(trail.len(), 40);
        let (x1, z1) = (f64::from(trail[0]), f64::from(trail[1]));
        assert!(close(z1, 3.9 + 0.18, 0.01), "first stamp z {z1}");
        assert!(x1.abs() < 0.05, "first stamp x {x1}");
        let (x20, z20) = (f64::from(trail[38]), f64::from(trail[39]));
        assert!(close(z20, 3.9 + 3.6, 0.05), "last stamp z {z20}");
        // Each stamp is further astern than the one before it.
        for i in 1..20 {
            assert!(trail[2 * i + 1] > trail[2 * i - 1], "stamp {i}");
        }
        // The stamp points all lie on one circle: √(30² + 3.9²).
        let here = place(Sport::Rower, 0.0, LIVE_LOOP_RADIUS);
        let (sin, cos) = here.yaw.sin_cos();
        let wx = here.x + x20 * cos + z20 * sin;
        let wz = here.z - x20 * sin + z20 * cos;
        assert!(
            close(wx.hypot(wz), 30.2524, 1e-3),
            "radius {}",
            wx.hypot(wz)
        );
    }

    /// The same trail wherever the lane is on the loop: the rig's frame
    /// turns with it.
    #[test]
    fn the_trail_is_the_same_all_round_the_loop() {
        let start = wake_trail(Sport::Rower, 0.0, LIVE_LOOP_RADIUS, 20);
        let later = wake_trail(Sport::Rower, 637.0, LIVE_LOOP_RADIUS, 20);
        for (a, b) in start.iter().zip(&later) {
            assert!((a - b).abs() < 1e-3, "{a} vs {b}");
        }
    }

    /// The skier's rig is not turned, so its trail runs along −z.
    #[test]
    fn the_trail_runs_astern_of_the_skier() {
        let trail = wake_trail(Sport::Skierg, 250.0, LIVE_LOOP_RADIUS, 20);
        assert!(close(f64::from(trail[1]), -(1.6 + 0.18), 0.01));
        assert!(wake_trail(Sport::Rower, 0.0, 0.0, 20).is_empty());
        assert!(wake_trail(Sport::Rower, 0.0, LIVE_LOOP_RADIUS, 0).is_empty());
    }
}
