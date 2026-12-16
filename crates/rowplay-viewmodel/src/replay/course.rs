// SPDX-License-Identifier: GPL-3.0-or-later
//! The course of each sport and the sport motion profiles.
//!
//! A [`Course`] is a [`Route`], a scale and the offset of each [`Lane`]
//! across the route. The target scale is 1: one metre on the screen for each
//! logged metre (ADR 0030). Two venues export their line and row at that
//! scale:
//!
//! - The RowErg rows the 2,000 m course of the rowing venue
//!   (`rowing-course-line.json`, [`Course::rowing`]): the live boat in
//!   lane 2, the ghost in lane 1.
//! - The BikeErg rides the 250 m velodrome ([`super::velodrome`],
//!   [`Course::velodrome`]): the live rider on the measuring line, the ghost
//!   on the stayers' line, up and down the banking.
//!
//! The SkiErg has no line from its venue and keeps the scaled loop
//! ([`Course::scaled_loop`]): 1,000 logged metres are one lap of a circle of
//! 30 m.
//!
//! The rig yaws to the tangent. The row rig turns π more, because the rower
//! faces the stern.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion_graph::ReplayMotionGraph;

use glam::DVec3;

use super::route::{Continuation, Route, RouteError, RouteNode};
use super::velodrome;

/// The line of the rowing course, exported with its venue
/// (`tools/blender/export_dressing.py`).
const ROWING_LINE_JSON: &str =
    include_str!("../../../../assets/replay/authored/rowing-course-line.json");

/// The logged metres of one lap of the scaled loop.
pub(crate) const COURSE_LOOP_METERS: f64 = 1000.0;
/// Radius of the live lane of the scaled loop in metres.
pub const LIVE_LOOP_RADIUS: f64 = 30.0;
/// Radius of the comparison lane of the scaled loop in metres.
pub const GHOST_LOOP_RADIUS: f64 = 26.0;

/// The accent amplitudes of one sport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SportProfile {
    /// Bob amplitude in metres.
    pub bob_amp: f64,
    /// Surge amplitude in metres.
    pub surge_amp: f64,
    /// `true` if the rig rolls (only the shell).
    pub roll: bool,
}

/// Returns the accent amplitudes of a sport.
#[must_use]
pub fn profile(sport: Sport) -> SportProfile {
    match sport {
        Sport::Rower => SportProfile {
            bob_amp: 0.13,
            surge_amp: 0.48,
            roll: true,
        },
        Sport::Skierg => SportProfile {
            bob_amp: 0.08,
            surge_amp: 1.45,
            roll: false,
        },
        Sport::Bike => SportProfile {
            bob_amp: 0.03,
            surge_amp: 0.0,
            roll: false,
        },
    }
}

/// The lane of a participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// The athlete of the workout.
    Live,
    /// The comparison.
    Ghost,
}

/// The position and the direction of the rig root on the course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// World x in metres.
    pub x: f64,
    /// World y in metres: the height of the surface under the rig.
    pub y: f64,
    /// World z in metres.
    pub z: f64,
    /// Unit tangent x on the ground plane (direction of travel).
    pub tx: f64,
    /// Unit tangent z on the ground plane.
    pub tz: f64,
    /// Unit normal x on the ground plane: the side of a positive lane
    /// offset, the outside of the course. It keeps its side when an open
    /// route turns back.
    pub nx: f64,
    /// Unit normal z on the ground plane.
    pub nz: f64,
    /// Rig yaw about +Y in radians (`atan2(tx, tz)`, plus π for the shell).
    pub yaw: f64,
    /// The banking in radians, positive if the right of the direction of
    /// travel is high: the rig leans by it about its direction of travel,
    /// into the bend. Only the velodrome is banked.
    pub bank: f64,
}

/// The water that the boats of the rowing venue use behind the start line
/// and after the finish line, in metres: `OPEN` of
/// `tools/blender/export_environment.py`, which keeps the plants and the
/// structures out of it. The basin has 130 m and 200 m
/// (`tools/blender/rowing_course.py`); the start tower and the cuts to the
/// second channel are in the rest.
pub const ROWING_WATER: (f64, f64) = (100.0, 165.0);

/// The course of one sport: a route, its scale and its lanes.
#[derive(Debug, Clone, PartialEq)]
pub struct Course {
    sport: Sport,
    route: Route,
    /// Metres along the route for each logged metre.
    scale: f64,
    /// The offset of the live lane and of the ghost lane across the route,
    /// in metres to the right.
    offsets: [f64; 2],
}

impl Course {
    /// Makes a course. `scale` is the metres along the route for each logged
    /// metre, and 1 is the true scale. The offsets of the lanes are in
    /// metres to the right of the route.
    #[must_use]
    pub fn new(
        sport: Sport,
        route: Route,
        scale: f64,
        live_offset: f64,
        ghost_offset: f64,
    ) -> Self {
        Course {
            sport,
            route,
            scale,
            offsets: [live_offset, ghost_offset],
        }
    }

    /// Returns the scaled loop: a circle of [`LIVE_LOOP_RADIUS`], which one
    /// lap of [`COURSE_LOOP_METERS`] logged metres goes round. The scale is
    /// 2π · 30 / 1000, approximately 0.19. The ghost is
    /// [`GHOST_LOOP_RADIUS`] from the centre.
    ///
    /// # Errors
    ///
    /// The radius is a positive constant, thus the route has no error.
    pub fn scaled_loop(sport: Sport) -> Result<Self, RouteError> {
        let route = Route::circle(LIVE_LOOP_RADIUS)?;
        let scale = route.length() / COURSE_LOOP_METERS;
        Ok(Self::new(
            sport,
            route,
            scale,
            0.0,
            GHOST_LOOP_RADIUS - LIVE_LOOP_RADIUS,
        ))
    }

    /// Returns the 2,000 m rowing course at the true scale: the centreline
    /// of the lanes from the start to the finish, an open route, and the
    /// lanes of the live boat and the ghost, as the venue exports them. A
    /// workout longer than the course turns back at the finish and rows it
    /// again the other way ([`Continuation::Open`]).
    ///
    /// # Errors
    ///
    /// A [`CourseError`] if the line is not the export that this reads.
    pub fn rowing() -> Result<Self, CourseError> {
        let line: serde_json::Value =
            serde_json::from_str(ROWING_LINE_JSON).map_err(|_| CourseError::Line("not JSON"))?;
        if line["closed"].as_bool() != Some(false) {
            return Err(CourseError::Line("the rowing course is not an open line"));
        }
        let number = |value: &serde_json::Value| value.as_f64().filter(|x| x.is_finite());
        let points = line["points"]
            .as_array()
            .ok_or(CourseError::Line("no points"))?;
        let mut nodes = Vec::with_capacity(points.len());
        let mut previous: Option<(f64, DVec3)> = None;
        for point in points {
            let course =
                number(&point["course"]).ok_or(CourseError::Line("a point has no course"))?;
            let position = point["position"]
                .as_array()
                .filter(|xyz| xyz.len() == 3)
                .and_then(|xyz| {
                    Some(DVec3::new(
                        number(&xyz[0])?,
                        number(&xyz[1])?,
                        number(&xyz[2])?,
                    ))
                })
                .ok_or(CourseError::Line("a point has no position"))?;
            // The distance between two points is the difference of their
            // course distances: the route is then at the true scale.
            if let Some((before, at)) = previous
                && ((position - at).length() - (course - before)).abs() > 1e-6
            {
                return Err(CourseError::Line(
                    "the points are not at their course distances",
                ));
            }
            previous = Some((course, position));
            nodes.push(RouteNode {
                position,
                up: DVec3::Y,
            });
        }
        let route = Route::new(&nodes, Continuation::Open)?;
        let length = number(&line["length"]).ok_or(CourseError::Line("no length"))?;
        if (route.length() - length).abs() > 1e-6 {
            return Err(CourseError::Line(
                "the route is not the length of the course",
            ));
        }
        let live = number(&line["lanes"]["live"]).ok_or(CourseError::Line("no live lane"))?;
        let ghost = number(&line["lanes"]["ghost"]).ok_or(CourseError::Line("no ghost lane"))?;
        Ok(Self::new(Sport::Rower, route, 1.0, live, ghost))
    }

    /// Returns the velodrome at the true scale: the measuring line of the
    /// exported track ([`velodrome::point`]), one node for each metre of the
    /// lap, with the up direction of the banking. The scale makes one lap of
    /// the route [`velodrome::LAP`] logged metres; it is 1 within the
    /// smoothing of the route. The ghost is on the stayers' line, across the
    /// banking from the live rider.
    ///
    /// # Errors
    ///
    /// A [`RouteError`] if the exported line has no direction or no surface
    /// at a node.
    pub fn velodrome() -> Result<Self, RouteError> {
        let nodes: Vec<RouteNode> = (0..velodrome::LAP as u32)
            .map(|lap| {
                let point = velodrome::point(f64::from(lap), velodrome::LIVE_RULING);
                let [tx, tz] = point.tangent;
                let tangent = DVec3::new(tx, 0.0, tz);
                // Across the track, to the right of the direction of travel,
                // up the banking; the up direction of the surface is at a
                // right angle to it and to the tangent.
                let (sin, cos) = point.bank.sin_cos();
                let across = DVec3::new(-tz, 0.0, tx) * cos + DVec3::Y * sin;
                RouteNode {
                    position: DVec3::from_array(point.position),
                    up: across.cross(tangent),
                }
            })
            .collect();
        let route = Route::new(&nodes, Continuation::Closed)?;
        let scale = route.length() / velodrome::LAP;
        Ok(Self::new(
            Sport::Bike,
            route,
            scale,
            0.0,
            velodrome::GHOST_RULING - velodrome::LIVE_RULING,
        ))
    }

    /// Returns the course of a sport: the rowing course and the velodrome at
    /// the true scale, and the scaled loop for the SkiErg.
    #[must_use]
    pub fn for_sport(sport: Sport) -> Self {
        static ROWING: std::sync::OnceLock<Course> = std::sync::OnceLock::new();
        static VELODROME: std::sync::OnceLock<Course> = std::sync::OnceLock::new();
        match sport {
            Sport::Rower => ROWING
                .get_or_init(|| {
                    Self::rowing().expect("rowing-course-line.json is the export of the venue")
                })
                .clone(),
            Sport::Bike => VELODROME
                .get_or_init(|| {
                    Self::velodrome().expect("velodrome-line.json is the export of the source")
                })
                .clone(),
            Sport::Skierg => {
                Self::scaled_loop(sport).expect("the loop radius is a positive constant")
            }
        }
    }

    /// Returns the sport.
    #[must_use]
    pub fn sport(&self) -> Sport {
        self.sport
    }

    /// Returns the metres along the route for each logged metre.
    #[must_use]
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Returns the route.
    #[must_use]
    pub fn route(&self) -> &Route {
        &self.route
    }

    fn offset(&self, lane: Lane) -> f64 {
        self.offsets[match lane {
            Lane::Live => 0,
            Lane::Ghost => 1,
        }]
    }

    /// Puts the rig root of `lane` at `metres` of logged distance. A
    /// distance that is not finite gives the start line.
    #[must_use]
    pub fn place(&self, metres: f64, lane: Lane) -> Placement {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        let here = self.route.at(metres * self.scale);
        let root = here.across(self.offset(lane));
        let level = here.tangent.x.hypot(here.tangent.z).max(1e-9);
        let (tx, tz) = (here.tangent.x / level, here.tangent.z / level);
        let mut yaw = tx.atan2(tz);
        if self.sport == Sport::Rower {
            yaw += std::f64::consts::PI;
        }
        // The right of the direction of travel. On the way back along an
        // open route, the normal is on the left.
        let right = here.tangent.cross(here.up);
        let flat = here.normal.x.hypot(here.normal.z).max(1e-9);
        Placement {
            x: root.x,
            y: root.y,
            z: root.z,
            tx,
            tz,
            nx: here.normal.x / flat,
            nz: here.normal.z / flat,
            yaw,
            bank: right.y.atan2(right.x.hypot(right.z)),
        }
    }

    /// Returns the distance on the screen between the logged distances `a`
    /// and `b` along the route (m): the shorter way round a closed route, and
    /// along an open route as it turns back at its ends. A distance that is
    /// not finite gives infinity.
    #[must_use]
    pub fn gap(&self, a: f64, b: f64) -> f64 {
        if !(a - b).is_finite() {
            return f64::INFINITY;
        }
        let length = self.route.length();
        match self.route.continuation() {
            Continuation::Closed => {
                let forward = ((a - b) * self.scale).rem_euclid(length);
                forward.min(length - forward)
            }
            Continuation::Open => {
                let fold = |metres: f64| {
                    let s = (metres * self.scale).rem_euclid(2.0 * length);
                    if s > length { 2.0 * length - s } else { s }
                };
                (fold(a) - fold(b)).abs()
            }
        }
    }

    /// Returns the water behind the boat at `metres` of logged distance,
    /// along its direction of travel, in metres: the course behind it and
    /// the water at that end ([`ROWING_WATER`]). Infinity on a closed
    /// route, which has no end, and for a distance that is not finite.
    #[must_use]
    pub fn water_behind(&self, metres: f64) -> f64 {
        if self.sport != Sport::Rower
            || self.route.continuation() != Continuation::Open
            || !metres.is_finite()
        {
            return f64::INFINITY;
        }
        let length = self.route.length();
        let along = (metres * self.scale).rem_euclid(2.0 * length);
        if along <= length {
            along + ROWING_WATER.0
        } else {
            along - length + ROWING_WATER.1
        }
    }

    /// Returns the metres that `lane` moves on the screen for one logged
    /// metre at `metres`: the scale, and the bend of the course for a lane
    /// with an offset.
    #[must_use]
    pub fn lane_scale(&self, metres: f64, lane: Lane) -> f64 {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        self.scale * self.route.lane_rate(metres * self.scale, self.offset(lane))
    }
}

/// The line of a venue is not the export that [`Course`] reads.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CourseError {
    /// The file has not the form of the export.
    #[error("the course line is not the export: {0}")]
    Line(&'static str),
    /// The points make no route.
    #[error(transparent)]
    Route(#[from] RouteError),
}

/// The accents of the rig for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Accents {
    /// Vertical offset in metres.
    pub bob: f64,
    /// Longitudinal offset in metres, negative along the rower's local z.
    pub surge: f64,
    /// Roll about the rig's local z in radians.
    pub roll: f64,
}

/// The part of the hull roll that buried blades remove
/// (`rollDamp = 1 − 0.8 · bladeWater`). Without it,
/// the roll sinks one blade and lifts the other during the drive.
pub(crate) const BURIED_BLADE_ROLL_DAMPING: f64 = 0.8;

/// The motion-graph channel values that make the accents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AccentCues {
    /// The rower's `accents.vertical`, the skier's `accents.rebound`, zero
    /// for the bike.
    pub vertical: f64,
    /// The `accents.surge` channel (zero for the bike).
    pub surge: f64,
    /// The rower's `contacts.bladeWater`, from 0 (clear) to 1 (buried).
    pub blade_water: f64,
}

impl AccentCues {
    /// Returns the cues of one sampled motion graph.
    #[must_use]
    pub fn from_graph(graph: &ReplayMotionGraph) -> Self {
        match graph {
            ReplayMotionGraph::Rower(graph) => Self {
                vertical: graph.accents.vertical.value,
                surge: graph.accents.surge.value,
                blade_water: graph.contacts.blade_water.value,
            },
            ReplayMotionGraph::Skierg(graph) => Self {
                vertical: graph.accents.rebound.value,
                surge: graph.accents.surge.value,
                blade_water: 0.0,
            },
            ReplayMotionGraph::Bike(_) => Self::default(),
        }
    }
}

/// Returns the accents. `anim_phase` is the renderer's
/// free clock ([`advance_anim_phase`]) and `cadence` is the stroke rate.
/// Reduced motion gives zero.
#[must_use]
pub fn accents(
    sport: Sport,
    cues: AccentCues,
    anim_phase: f64,
    cadence: f64,
    reduce_motion: bool,
) -> Accents {
    let profile = profile(sport);
    if reduce_motion {
        return Accents::default();
    }
    let bob = if profile.bob_amp == 0.0 {
        0.0
    } else {
        cues.vertical * profile.bob_amp
    };
    let surge = if profile.surge_amp == 0.0 {
        0.0
    } else {
        cues.surge * profile.surge_amp
    };
    let surge = if sport == Sport::Rower { -surge } else { surge };
    let roll = if profile.roll {
        let ambient = (anim_phase + cadence * 0.05).sin() * 0.035;
        let stroke = cues.surge * 0.045;
        let steadiness = 1.0 - BURIED_BLADE_ROLL_DAMPING * cues.blade_water;
        (ambient + stroke) * steadiness
    } else {
        0.0
    };
    Accents {
        bob: finite(bob),
        surge: finite(surge),
        roll: finite(roll),
    }
}

/// Moves the renderer's free phase forward
/// (`animPhase += (2.4 + spm / 13) · dt`).
#[must_use]
pub fn advance_anim_phase(
    anim_phase: f64,
    spm: f64,
    dt: f64,
    playing: bool,
    reduce_motion: bool,
) -> f64 {
    if !playing || reduce_motion || !dt.is_finite() || dt <= 0.0 {
        return anim_phase;
    }
    let spm = if spm.is_finite() { spm } else { 0.0 };
    anim_phase + (2.4 + spm / 13.0) * dt
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::route::{Continuation, RouteNode};
    use glam::DVec3;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn place(sport: Sport, metres: f64) -> Placement {
        Course::for_sport(sport).place(metres, Lane::Live)
    }

    #[test]
    fn a_kilometre_is_one_lap_and_the_tangent_follows_the_circle() {
        let start = place(Sport::Skierg, 0.0);
        assert!((start.x).abs() < 1e-12 && (start.z - 30.0).abs() < 1e-12);
        assert!((start.tx - 1.0).abs() < 1e-12 && start.tz.abs() < 1e-12);
        assert!((start.yaw - FRAC_PI_2).abs() < 1e-12);
        let quarter = place(Sport::Skierg, 250.0);
        assert!((quarter.x - 30.0).abs() < 1e-6 && quarter.z.abs() < 1e-6);
        assert!(quarter.tx.abs() < 1e-6 && (quarter.tz + 1.0).abs() < 1e-6);
        let lap = place(Sport::Skierg, 1000.0);
        assert!((lap.x - start.x).abs() < 1e-6 && (lap.z - start.z).abs() < 1e-6);
        for metres in [0.0, 137.5, 600.0, 999.9] {
            let p = place(Sport::Skierg, metres);
            assert!((p.tx * p.tx + p.tz * p.tz - 1.0).abs() < 1e-12);
            assert!((p.x * p.x + p.z * p.z - 900.0).abs() < 1e-5);
            assert_eq!((p.y, p.bank), (0.0, 0.0));
        }
    }

    /// The route gives the position of the old loop: `a = metres / 1000 ·
    /// 2π`, `(r·sin a, r·cos a)` with r = 30 and r = 26.
    #[test]
    fn the_route_keeps_the_scaled_loop() {
        for sport in [Sport::Skierg] {
            let course = Course::for_sport(sport);
            for (lane, radius) in [(Lane::Live, 30.0), (Lane::Ghost, 26.0)] {
                for step in 0..400 {
                    let metres = f64::from(step) * 31.7;
                    let (sin, cos) = (metres / 1000.0 * 2.0 * PI).sin_cos();
                    let p = course.place(metres, lane);
                    assert!((p.x - radius * sin).abs() < 1e-5, "{metres}: {p:?}");
                    assert!((p.z - radius * cos).abs() < 1e-5, "{metres}: {p:?}");
                }
            }
        }
    }

    /// 2π · 30 / 1000 and 2π · 26 / 1000 metres for each logged metre.
    #[test]
    fn the_scale_of_the_loop_is_explicit() {
        let course = Course::for_sport(Sport::Skierg);
        assert!((course.scale() - 0.188_495_6).abs() < 1e-7);
        assert!((course.lane_scale(321.0, Lane::Live) - 0.188_495_6).abs() < 1e-7);
        assert!((course.lane_scale(321.0, Lane::Ghost) - 0.163_362_8).abs() < 1e-6);
    }

    /// At the true scale, one logged metre is one metre on the screen, also
    /// after the end of an open course.
    #[test]
    fn a_route_can_run_at_the_true_scale() {
        let nodes = [0.0, 1000.0, 2000.0].map(|x| RouteNode {
            position: DVec3::new(x, 0.0, 0.0),
            up: DVec3::Y,
        });
        let route = Route::new(&nodes, Continuation::Open).expect("a straight");
        let course = Course::new(Sport::Rower, route, 1.0, 0.0, 12.5);
        let at = |metres, lane| course.place(metres, lane);
        assert!((at(1234.5, Lane::Live).x - 1234.5).abs() < 1e-6);
        assert!((at(1234.5, Lane::Ghost).z - 12.5).abs() < 1e-9);
        // 5,500 m: there, back, and 1,500 m out again.
        assert!((at(5500.0, Lane::Live).x - 1500.0).abs() < 1e-6);
        let back = at(2500.0, Lane::Ghost);
        assert!((back.x - 1500.0).abs() < 1e-6 && (back.z - 12.5).abs() < 1e-9);
        assert!((back.tx + 1.0).abs() < 1e-9, "the boat comes back");
        assert!((course.lane_scale(700.0, Lane::Ghost) - 1.0).abs() < 1e-9);
    }

    /// The rowing course is the exported line at one metre for each logged
    /// metre: the start at x = −2,075 m, the finish at −75 m, travel to +x,
    /// the live boat in lane 2 and the ghost in lane 1. The shell travels bow
    /// first: its yaw is that of the direction of travel and π more.
    #[test]
    fn the_rowing_course_is_the_exported_line_at_the_true_scale() {
        let course = Course::for_sport(Sport::Rower);
        assert_eq!(course.scale(), 1.0);
        assert!((course.route().length() - 2000.0).abs() < 1e-9);
        for metres in [0.0, 250.0, 1234.5, 2000.0] {
            let live = course.place(metres, Lane::Live);
            let ghost = course.place(metres, Lane::Ghost);
            assert!(
                (live.x - (metres - 2075.0)).abs() < 1e-6,
                "{metres}: {live:?}"
            );
            assert!((live.z + 18.75).abs() < 1e-9 && (ghost.z + 31.25).abs() < 1e-9);
            assert_eq!(live.x, ghost.x, "the boats are level across the course");
            assert!((live.tx - 1.0).abs() < 1e-9 && live.tz.abs() < 1e-9);
            assert!((live.yaw - (FRAC_PI_2 + PI)).abs() < 1e-9);
            assert_eq!((live.y, live.bank), (0.0, 0.0));
            assert!((course.lane_scale(metres, Lane::Ghost) - 1.0).abs() < 1e-9);
        }
        // After the finish the boat turns back in its lane.
        let back = course.place(2100.0, Lane::Live);
        assert!((back.x + 175.0).abs() < 1e-6 && (back.z + 18.75).abs() < 1e-9);
        assert!((back.tx + 1.0).abs() < 1e-9);
        assert_eq!(
            course.place(f64::NAN, Lane::Live),
            course.place(0.0, Lane::Live)
        );
        assert!((course.gap(1500.0, 1470.5) - 29.5).abs() < 1e-9);
        assert!(
            (course.gap(2100.0, 1900.0)).abs() < 1e-9,
            "level after the turn"
        );
        assert_eq!(course.gap(f64::NAN, 3.0), f64::INFINITY);
    }

    /// The velodrome course is the exported measuring line: at each metre of
    /// the lap it is within 1 cm and 0.2° of the track of
    /// [`velodrome::point`], for the live rider on the measuring line and
    /// the ghost on the stayers' line, with the height and the banking, over
    /// three laps.
    #[test]
    fn the_velodrome_course_is_the_exported_track_at_the_true_scale() {
        let course = Course::for_sport(Sport::Bike);
        assert!((course.scale() - 1.0).abs() < 1e-3, "{}", course.scale());
        for tenth in 0..2500 {
            let metres = f64::from(tenth) / 10.0 + 250.0 * f64::from(tenth % 3);
            for (lane, ruling) in [
                (Lane::Live, velodrome::LIVE_RULING),
                (Lane::Ghost, velodrome::GHOST_RULING),
            ] {
                let track = velodrome::point(metres, ruling);
                let p = course.place(metres, lane);
                let [x, y, z] = track.position;
                let off = (p.x - x).hypot(p.y - y).hypot(p.z - z);
                assert!(off < 0.01, "{metres} {lane:?}: {off} m");
                assert!(
                    (p.bank - track.bank).abs() < 0.2_f64.to_radians(),
                    "{metres}"
                );
                // The rider faces along the measuring line. Where the bends
                // ease in, the stayers' line runs up to 0.7° off it.
                let turn = if lane == Lane::Live { 0.001 } else { 0.012 };
                assert!((p.tx - track.tangent[0]).abs() < turn, "{metres} {lane:?}");
                assert!(
                    (p.yaw - p.tx.atan2(p.tz)).abs() < 1e-12,
                    "a rider faces forward"
                );
            }
        }
        assert!((course.gap(10.0, 240.0) - 20.0 * course.scale()).abs() < 1e-9);
        // The shorter way round, whole laps apart, and half a lap.
        assert!((course.gap(40.0, 10.0) - 30.0 * course.scale()).abs() < 1e-9);
        assert!(course.gap(3.0 * velodrome::LAP + 5.0, 5.0) < 1e-9);
        assert!(
            (course.gap(0.0, velodrome::LAP / 2.0) - course.route().length() / 2.0).abs() < 1e-9
        );
        assert_eq!(course.gap(f64::INFINITY, 5.0), f64::INFINITY);
    }

    #[test]
    fn accents_scale_the_cues_by_the_sport_profile() {
        let cues = AccentCues {
            vertical: 0.5,
            surge: 1.0,
            blade_water: 0.0,
        };
        let row = accents(Sport::Rower, cues, 0.0, 30.0, false);
        assert!((row.bob - 0.065).abs() < 1e-12);
        assert!((row.surge + 0.48).abs() < 1e-12, "rower surge is negative");
        assert!((row.roll - ((1.5_f64).sin() * 0.035 + 0.045)).abs() < 1e-12);
        let ski = accents(Sport::Skierg, cues, 0.0, 30.0, false);
        assert!((ski.bob - 0.04).abs() < 1e-12);
        assert!((ski.surge - 1.45).abs() < 1e-12);
        assert_eq!(ski.roll, 0.0);
        let bike = accents(Sport::Bike, cues, 0.0, 30.0, false);
        assert!((bike.bob - 0.015).abs() < 1e-12);
        assert_eq!(bike.surge, 0.0);
        assert_eq!(
            accents(Sport::Rower, cues, 3.0, 30.0, true),
            Accents::default()
        );
    }

    #[test]
    fn buried_blades_steady_the_hull_roll() {
        let clear = AccentCues {
            vertical: 0.2,
            surge: 0.6,
            blade_water: 0.0,
        };
        let buried = AccentCues {
            blade_water: 1.0,
            ..clear
        };
        let half = AccentCues {
            blade_water: 0.5,
            ..clear
        };
        let free = accents(Sport::Rower, clear, 0.4, 28.0, false);
        let steadied = accents(Sport::Rower, buried, 0.4, 28.0, false);
        assert!((steadied.roll - free.roll * 0.2).abs() < 1e-15);
        let partly = accents(Sport::Rower, half, 0.4, 28.0, false);
        assert!((partly.roll - free.roll * 0.6).abs() < 1e-15);
        assert_eq!((steadied.bob, steadied.surge), (free.bob, free.surge));
    }

    #[test]
    fn the_anim_phase_only_advances_while_playing() {
        assert_eq!(advance_anim_phase(1.0, 26.0, 0.1, false, false), 1.0);
        assert_eq!(advance_anim_phase(1.0, 26.0, 0.1, true, true), 1.0);
        let advanced = advance_anim_phase(1.0, 26.0, 0.1, true, false);
        assert!((advanced - (1.0 + (2.4 + 2.0) * 0.1)).abs() < 1e-12);
        assert_eq!(
            advance_anim_phase(1.0, f64::NAN, 0.5, true, false),
            1.0 + 2.4 * 0.5
        );
    }
}
