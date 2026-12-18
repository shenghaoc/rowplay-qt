// SPDX-License-Identifier: GPL-3.0-or-later
//! The course of each sport and the accents of the rig.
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

use noise::{NoiseFn, Perlin};
use rowplay_core::models::Sport;
use rowplay_core::replay::hull_float::rower_hull_float;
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
    /// Offset along the rig's local z in metres on the screen. The rower
    /// travels toward −z.
    pub surge: f64,
    /// Roll about the rig's local z in radians.
    pub roll: f64,
    /// Pitch about the rig's local x in radians, positive with the bow up.
    pub pitch: f64,
}

/// The part of the hull roll that buried blades remove
/// (`rollDamp = 1 − 0.8 · bladeWater`). Without it,
/// the roll sinks one blade and lifts the other during the drive.
pub(crate) const BURIED_BLADE_ROLL_DAMPING: f64 = 0.8;

/// The size of the roll noise (rad).
///
/// It gives a mean range of 1.7° in a stroke with the damping, the measured
/// mean of a single (Loschner et al., ISBS, "The effect of boat orientation
/// on boat drag", table). See `the_roll_has_the_measured_range`.
const ROLL_SIZE: f64 = 0.0301;
/// The periods of the roll noise in one stroke. No roll spectrum is
/// published.
const ROLL_CELLS: f64 = 2.0;

/// The values of one moment that make the accents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AccentCues {
    /// The vertical offset in metres.
    pub bob: f64,
    /// The pitch of the hull in radians (zero for the skier and the bike).
    pub pitch: f64,
    /// The part of the roll noise that stays, from 0 to 1 (zero for the
    /// skier and the bike).
    pub roll_share: f64,
}

impl AccentCues {
    /// Returns the cues of one sampled motion graph, with the mean speed of
    /// the athlete `speed` (m/s).
    ///
    /// The hull of the rower floats on the water
    /// ([`rowplay_core::replay::hull_float`]): its heave and its pitch are
    /// the answer to the weights and to the movement of the rower. The
    /// skis are on the snow and the bike is on the track: they have no
    /// vertical movement.
    #[must_use]
    pub fn from_graph(graph: &ReplayMotionGraph, speed: f64) -> Self {
        match graph {
            ReplayMotionGraph::Rower(graph) => {
                let float = rower_hull_float(graph, speed);
                Self {
                    bob: float.heave,
                    pitch: float.pitch,
                    roll_share: 1.0 - BURIED_BLADE_ROLL_DAMPING * graph.contacts.blade_water.value,
                }
            }
            ReplayMotionGraph::Skierg(_) | ReplayMotionGraph::Bike(_) => Self::default(),
        }
    }
}

/// Returns the roll of the hull (rad) before the damping: smooth noise over
/// the strokes. `noise` has the seed of the workout, thus the roll is a
/// function of the replay time only.
#[must_use]
pub fn roll_noise(noise: &Perlin, strokes: f64) -> f64 {
    // Gradient noise is zero at each corner of its grid, thus the line is
    // between two rows of the grid.
    ROLL_SIZE * noise.get([strokes * ROLL_CELLS, 0.5])
}

/// Returns the accents. `surge` is the displacement from the mean distance
/// in metres on the screen, positive in the direction of travel, and `roll`
/// is [`roll_noise`]. Reduced motion gives zero.
#[must_use]
pub fn accents(
    sport: Sport,
    cues: AccentCues,
    surge: f64,
    roll: f64,
    reduce_motion: bool,
) -> Accents {
    if reduce_motion {
        return Accents::default();
    }
    Accents {
        bob: finite(cues.bob),
        surge: finite(if sport == Sport::Rower { -surge } else { surge }),
        roll: finite(roll * cues.roll_share),
        pitch: finite(cues.pitch),
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::route::{Continuation, RouteNode};
    use glam::DVec3;
    use rowplay_core::replay::motion_graph::sample_motion_graph;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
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
    fn the_surge_is_in_the_direction_of_travel() {
        let cues = AccentCues {
            bob: 0.05,
            pitch: 0.002,
            roll_share: 0.5,
        };
        let row = accents(Sport::Rower, cues, 0.1, 0.02, false);
        assert_eq!(
            (row.bob, row.surge, row.roll, row.pitch),
            (0.05, -0.1, 0.01, 0.002)
        );
        assert_eq!(accents(Sport::Skierg, cues, 0.1, 0.0, false).surge, 0.1);
        assert_eq!(accents(Sport::Rower, cues, f64::NAN, 0.0, false).surge, 0.0);
        assert_eq!(
            accents(Sport::Rower, cues, 0.1, 0.02, true),
            Accents::default()
        );
    }

    fn rower_cues(cycle: f64) -> AccentCues {
        let pose = fallback_stroke_pose(Sport::Rower, cycle * 2.0 * PI, 30.0);
        AccentCues::from_graph(&sample_motion_graph(Sport::Rower, &pose), 4.3)
    }

    #[test]
    fn buried_blades_steady_the_hull_roll() {
        assert!((rower_cues(0.25).roll_share - 0.2).abs() < 1e-9);
        assert!((rower_cues(0.75).roll_share - 1.0).abs() < 1e-9);
    }

    /// The mean range in a stroke is 1.7°. The noise has no jump, and it is
    /// different for each workout.
    #[test]
    fn the_roll_has_the_measured_range() {
        let noise = Perlin::new(1001);
        let roll = |strokes: f64| {
            (roll_noise(&noise, strokes) * rower_cues(strokes.fract()).roll_share).to_degrees()
        };
        let mut sum = 0.0;
        for stroke in 0..400 {
            let values = (0..=50).map(|i| roll(f64::from(stroke) + f64::from(i) / 50.0));
            let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            });
            sum += high - low;
        }
        let mean = sum / 400.0;
        println!("mean roll range {mean:.3}");
        assert!((mean - 1.7).abs() < 0.1, "{mean}");
        let other = Perlin::new(1002);
        assert_ne!(roll_noise(&noise, 10.3), roll_noise(&other, 10.3));
        for step in 0..4000 {
            let strokes = f64::from(step) * 0.005;
            let change = roll_noise(&noise, strokes + 1e-6) - roll_noise(&noise, strokes);
            assert!(change.abs() < 1e-6, "{strokes}");
        }
    }
}
