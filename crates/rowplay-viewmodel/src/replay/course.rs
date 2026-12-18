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
use rowplay_core::replay::surge::GRAVITY;

use glam::{DVec2, DVec3};
use std::f64::consts::PI;

use super::route::{Continuation, Route, RouteError, RouteNode};
use super::velodrome;

/// The line of the rowing course, exported with its venue
/// (`tools/blender/export_dressing.py`).
const ROWING_LINE_JSON: &str =
    include_str!("../../../../assets/replay/authored/rowing-course-line.json");

/// The half-width of the search for the place of the ghost on the route of
/// the live boat, in steps of 0.5 m: 40 m, more than the difference of the
/// two turns of the rowing circuit.
const GHOST_SEARCH_STEPS: i32 = 80;

/// The steps of the golden section that follows the search: 0.618³⁴ of the
/// 1 m about the nearest step is 0.08 µm.
const GHOST_SECTION_STEPS: u32 = 34;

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
    /// offset, the outside of the course: the right of the line as it was
    /// drawn. It keeps its side when an open route turns back.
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

/// The chords of one turn of the rowing circuit: 1° each. The route is a
/// curve through its points. Where a straight meets a turn, its direction
/// is the mean of the two chords, a quarter of a degree from the straight:
/// with this step the route is within 1 mm of the half circle.
const TURN_STEPS: u32 = 180;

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
    /// The route of the ghost, where its lane is not the route of the live
    /// lane at an offset: the rowing circuit, on which each boat has its
    /// own turns. The ghost is then on this route, with no offset.
    ghost: Option<Route>,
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
            ghost: None,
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

    /// Returns the 2,000 m rowing course at the true scale, as the venue
    /// exports it: the live boat in lane 2 and the ghost in lane 1, each on
    /// its own circuit ([`Continuation::Circuit`]). A boat rows its race
    /// lane from the start line, turns after the finish, comes back in the
    /// return lane in the traffic water, and turns to its race lane before
    /// the start line. A turn is a half circle with half of the separation
    /// of the two lanes as its radius. The start line itself is on the way
    /// into the circuit: the fingers of the start bridge are behind it.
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
        let length = number(&line["length"]).ok_or(CourseError::Line("no length"))?;
        let (first, last) = match (nodes.first(), nodes.last()) {
            (Some(first), Some(last)) if nodes.len() > 1 => (first.position, last.position),
            _ => return Err(CourseError::Line("fewer than two points")),
        };
        let along = (last - first) / length;
        if (along.length() - 1.0).abs() > 1e-9
            || nodes
                .iter()
                .any(|node| (node.position - first).cross(along).length() > 1e-6)
        {
            return Err(CourseError::Line(
                "the line is not straight and of the length of the course",
            ));
        }
        let live = number(&line["lanes"]["live"]).ok_or(CourseError::Line("no live lane"))?;
        let ghost = number(&line["lanes"]["ghost"]).ok_or(CourseError::Line("no ghost lane"))?;
        let circuit = |key: &str| {
            number(&line["circuit"][key]).ok_or(CourseError::Line("no circuit of the boats"))
        };
        let (back, after, before) = (
            circuit("returnOffset")?,
            circuit("turnAfter")?,
            circuit("turnBefore")?,
        );
        // The right of the direction of travel, on the water.
        let across = along.cross(DVec3::Y);
        let lane = |race: f64| -> Result<Route, CourseError> {
            let radius = (back - race) / 2.0;
            let turn = before + radius;
            if !(radius > 0.0 && turn > 0.0 && after > turn) {
                return Err(CourseError::Line("the circuit has no turn"));
            }
            let at = |distance: f64, offset: f64| RouteNode {
                position: first + along * distance + across * offset,
                up: DVec3::Y,
            };
            // A half circle about `centre`, without its two ends. `sign` is
            // 1 after the finish and -1 before the start.
            let arc = |centre: f64, sign: f64| {
                (1..TURN_STEPS).map(move |step| {
                    let angle = PI * f64::from(step) / f64::from(TURN_STEPS);
                    at(
                        centre + sign * radius * angle.sin(),
                        race + radius - sign * radius * angle.cos(),
                    )
                })
            };
            // One chord of a turn. A point at this distance before a turn
            // and after it keeps the direction of the straight to its end.
            let chord = 2.0 * radius * (PI / f64::from(2 * TURN_STEPS)).sin();
            let mut lap = vec![at(0.0, race), at(turn, race), at(after - chord, race)];
            lap.push(at(after, race));
            lap.extend(arc(after, 1.0));
            lap.extend([at(after, back), at(after - chord, back)]);
            lap.extend([at(turn + chord, back), at(turn, back)]);
            lap.extend(arc(turn, -1.0));
            Ok(Route::new(&lap, Continuation::Circuit { join: 1 })?)
        };
        Ok(Course {
            sport: Sport::Rower,
            route: lane(live)?,
            scale: 1.0,
            offsets: [0.0, 0.0],
            ghost: Some(lane(ghost)?),
        })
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

    /// Returns the route of `lane` and the offset of the lane across it.
    fn line(&self, lane: Lane) -> (&Route, f64) {
        match (lane, &self.ghost) {
            (Lane::Live, _) => (&self.route, self.offsets[0]),
            (Lane::Ghost, None) => (&self.route, self.offsets[1]),
            (Lane::Ghost, Some(route)) => (route, 0.0),
        }
    }

    /// Puts the rig root of `lane` at `metres` of logged distance. A
    /// distance that is not finite gives the start line.
    #[must_use]
    pub fn place(&self, metres: f64, lane: Lane) -> Placement {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        let (route, offset) = self.line(lane);
        let here = route.at(metres * self.scale);
        let root = here.across(offset);
        let level = here.tangent.x.hypot(here.tangent.z).max(1e-9);
        let (tx, tz) = (here.tangent.x / level, here.tangent.z / level);
        let mut yaw = tx.atan2(tz);
        if self.sport == Sport::Rower {
            yaw += PI;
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

    /// Returns the distance on the screen between the live athlete at the
    /// logged distance `a` and the ghost at `b`, along the route (m): the
    /// shorter way round a closed route, and along an open route as it
    /// turns back at its ends. On the rowing circuit each boat has its own
    /// route: the ghost is put at its place on the route of the live boat
    /// ([`Course::ghost_on_live_route`]), and the gap is along that route, the
    /// shorter way round a lap. In the return lane, where the two boats
    /// are in one file, the ghost is then 19.6 m behind at the same logged
    /// distance, as on the water. The gap is not the distance between the
    /// two boats on the water: after the finish the live boat turns, and a
    /// ghost stopped on the finish line is then near it on the water and
    /// far from it along the route. A distance that is not finite gives
    /// infinity.
    #[must_use]
    pub fn gap(&self, a: f64, b: f64) -> f64 {
        if !(a - b).is_finite() {
            return f64::INFINITY;
        }
        let b = self.ghost_on_live_route(b);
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
            Continuation::Circuit { .. } => {
                let lap = self.route.lap().map_or(length, |(_, lap)| lap);
                let forward = ((a - b) * self.scale).rem_euclid(lap);
                forward.min(lap - forward)
            }
        }
    }

    /// Returns the logged distance on the route of the live boat at the
    /// place of the ghost at the logged distance `b`: the point of that
    /// route nearest to the ghost, near the same segment and share of it
    /// ([`Route::on_other_lane`]). On a straight it is the point level
    /// with the ghost, and in a turn the point on the same radius. With no
    /// route of its own, the ghost is on the route of the live boat.
    #[must_use]
    pub fn ghost_on_live_route(&self, b: f64) -> f64 {
        let Some(ghost) = &self.ghost else {
            return b;
        };
        if !b.is_finite() {
            return b;
        }
        let s = b * self.scale;
        let Some(guess) = ghost.on_other_lane(s, &self.route) else {
            return b;
        };
        if s <= 0.0 {
            return b;
        }
        let at = ghost.at(s).position;
        let off = |t: f64| (self.route.at(t).position - at).length_squared();
        // The lanes differ by the two radii of a turn: the guess is within
        // a few metres. A step of 0.5 m finds the nearest point, and a
        // golden section puts it within 0.1 µm: 34 steps, each 0.618 of
        // the one before, from 1 m. The count is fixed: at a distance with
        // a resolution of more than 0.1 µm the bracket stops getting
        // smaller, and a test of its size does not end.
        let (mut best, mut least) = (guess, off(guess));
        for step in -GHOST_SEARCH_STEPS..=GHOST_SEARCH_STEPS {
            let t = guess + f64::from(step) * 0.5;
            let d = off(t);
            if d < least {
                (best, least) = (t, d);
            }
        }
        let (mut lo, mut hi) = (best - 0.5, best + 0.5);
        let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
        for _ in 0..GHOST_SECTION_STEPS {
            let (c, d) = (hi - ratio * (hi - lo), lo + ratio * (hi - lo));
            if off(c) < off(d) {
                hi = d;
            } else {
                lo = c;
            }
        }
        f64::midpoint(lo, hi) / self.scale
    }

    /// Returns the water behind the boat at `metres` of logged distance,
    /// along its way, in metres: the course behind it and the water at that
    /// end ([`ROWING_WATER`]). A circuit has only the end behind its start
    /// line. Infinity on a closed route, which has no end, and for a
    /// distance that is not finite.
    #[must_use]
    pub fn water_behind(&self, metres: f64) -> f64 {
        if self.sport != Sport::Rower || !metres.is_finite() {
            return f64::INFINITY;
        }
        match self.route.continuation() {
            Continuation::Closed => return f64::INFINITY,
            Continuation::Circuit { .. } => return (metres * self.scale).max(0.0) + ROWING_WATER.0,
            Continuation::Open => {}
        }
        let length = self.route.length();
        let along = (metres * self.scale).rem_euclid(2.0 * length);
        if along <= length {
            along + ROWING_WATER.0
        } else {
            along - length + ROWING_WATER.1
        }
    }

    /// Returns the lane of the live athlete about `metres` of logged
    /// distance, as [`super::camera::chase_on`] reads it: for the metres
    /// along the lane from that place, to the front, the `x` and the `z`
    /// of the point and the unit normal of the course there.
    pub fn lane_about(&self, metres: f64) -> impl Fn(f64) -> [f64; 4] + '_ {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        let metre = self.lane_scale(metres, Lane::Live).max(1e-9);
        move |ahead| {
            let at = self.place(metres + ahead / metre, Lane::Live);
            [at.x, at.z, at.nx, at.nz]
        }
    }

    /// Returns the curvature of the path of `lane` on the ground plane at
    /// `metres` of logged distance (1/m): positive if the path turns to the
    /// right of the direction of travel, and zero on a straight.
    ///
    /// It is the curvature of the circle through three points of the path,
    /// [`CURVATURE_STEP`] apart on the screen.
    #[must_use]
    pub fn curvature(&self, metres: f64, lane: Lane) -> f64 {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        let step = CURVATURE_STEP / self.lane_scale(metres, lane).max(1e-9);
        let flat = |at: Placement| DVec2::new(at.x, at.z);
        let behind = flat(self.place(metres - step, lane));
        let here = self.place(metres, lane);
        let ahead = flat(self.place(metres + step, lane));
        let (a, b, c) = (flat(here) - behind, ahead - flat(here), ahead - behind);
        let sides = a.length() * b.length() * c.length();
        if sides < 1e-12 {
            return 0.0;
        }
        // Twice the area of the triangle between the points.
        let turn = a.perp_dot(b);
        // `tangent × up` is the right: (tx, 0, tz) × (0, 1, 0) = (−tz, 0, tx).
        // A turn to the right moves the tangent toward it.
        let toward =
            (b.normalize_or_zero() - a.normalize_or_zero()).dot(DVec2::new(-here.tz, here.tx));
        2.0 * turn.abs() / sides * toward.signum()
    }

    /// Returns the roll of an athlete of `lane` at `metres` who moves at
    /// `speed` (m/s), in radians about the direction of travel: positive to
    /// the right. See [`lean`]. The shell of the rower does not lean: the
    /// water holds it level.
    #[must_use]
    pub fn lean(&self, metres: f64, lane: Lane, speed: f64) -> f64 {
        if self.sport == Sport::Rower {
            return 0.0;
        }
        lean(speed, self.curvature(metres, lane))
    }

    /// Returns the metres that `lane` moves on the screen for one logged
    /// metre at `metres`: the scale, and the bend of the course for a lane
    /// with an offset.
    #[must_use]
    pub fn lane_scale(&self, metres: f64, lane: Lane) -> f64 {
        let metres = if metres.is_finite() { metres } else { 0.0 };
        let (route, offset) = self.line(lane);
        self.scale * route.lane_rate(metres * self.scale, offset)
    }
}

/// The distance on the screen between the points that give a curvature
/// (m). It is short against each bend (the tightest, the velodrome, has
/// about 20 m) and long against the rounding error of a position.
const CURVATURE_STEP: f64 = 0.5;

/// Returns the lean from the vertical of an athlete in a turn, in radians
/// toward the centre of the turn: `atan(v² · κ / g)` for the speed `v`
/// (m/s) and the signed curvature `κ` of the path (1/m).
///
/// It is the angle at which the weight and the centripetal force have their
/// sum along the line from the ground contact to the centre of mass, the
/// balance of a rider or a skier in a steady turn (D. G. Wilson, *Bicycling
/// Science*, 3rd ed., MIT Press, 2004, the chapter on steering and
/// balance). The banking of the track does not change it: the banking
/// changes the angle between the rider and the surface.
#[must_use]
pub fn lean(speed: f64, curvature: f64) -> f64 {
    if !speed.is_finite() || !curvature.is_finite() {
        return 0.0;
    }
    (speed * speed * curvature / GRAVITY).atan()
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
        for metres in [0.0, 250.0, 1234.5, 2000.0, 2006.0] {
            let live = course.place(metres, Lane::Live);
            let ghost = course.place(metres, Lane::Ghost);
            assert!(
                (live.x - (metres - 2075.0)).abs() < 1e-6,
                "{metres}: {live:?}"
            );
            assert!((live.z + 18.75).abs() < 1e-9 && (ghost.z + 31.25).abs() < 1e-9);
            assert!(
                (live.x - ghost.x).abs() < 1e-9,
                "the boats are level across the course"
            );
            assert!((live.tx - 1.0).abs() < 1e-9 && live.tz.abs() < 1e-9);
            assert!((live.yaw - (FRAC_PI_2 + PI)).abs() < 1e-9);
            assert_eq!((live.y, live.bank), (0.0, 0.0));
            assert!((course.lane_scale(metres, Lane::Ghost) - 1.0).abs() < 1e-9);
        }
        assert_eq!(
            course.place(f64::NAN, Lane::Live),
            course.place(0.0, Lane::Live)
        );
        assert!((course.gap(1500.0, 1470.5) - 29.5).abs() < 1e-6);
        assert_eq!(course.gap(f64::NAN, 3.0), f64::INFINITY);
        // Behind the start line the route is straight.
        let behind = course.place(-40.0, Lane::Live);
        assert!((behind.x + 2115.0).abs() < 1e-9 && (behind.z + 18.75).abs() < 1e-9);
    }

    /// After the finish a boat turns to the return lane in the traffic
    /// water, and before the start line it turns to its race lane. A turn
    /// is a half circle with half of the separation of the lanes as its
    /// radius. The boat is on the circle within 1 mm and along it within
    /// 0.3°, it has no jump on the whole circuit, and one logged metre is
    /// one metre of the water.
    #[test]
    fn the_rowing_circuit_has_two_half_circles_and_the_return_lane() {
        let course = Course::for_sport(Sport::Rower);
        for (lane, offset, radius) in [(Lane::Live, -18.75, 32.5), (Lane::Ghost, -31.25, 38.75)] {
            let (route, _) = course.line(lane);
            // The way in is from the start line to the end of the turn
            // before it; a lap is two straights and two half circles.
            let turn = PI * radius;
            let straight = 2008.0 - radius;
            let (from, lap) = route.lap().expect("a circuit");
            assert!((from - radius).abs() < 1e-9, "{lane:?}: {from}");
            assert!(
                (lap - 2.0 * (straight + turn)).abs() < 2e-3,
                "{lane:?}: a lap of {lap} m"
            );
            let middle = offset + radius;
            // The course distance and the offset of the boat.
            let at = |metres: f64| {
                let p = course.place(metres, lane);
                (p.x + 2075.0, p.z, p)
            };
            // The turn after the finish, about (2,008 m, the middle).
            for step in 0..=200 {
                let metres = 2008.0 + turn * f64::from(step) / 200.0;
                let (x, z, p) = at(metres);
                let out = (x - 2008.0).hypot(z - middle);
                assert!((out - radius).abs() < 1e-3, "{lane:?} {metres}: {out}");
                assert!(x >= 2008.0 - 1e-3);
                // The direction is that of the circle.
                let angle = (metres - 2008.0) / radius;
                let off = (p.tx - angle.cos()).hypot(p.tz - angle.sin());
                assert!(off < 0.005, "{lane:?} {metres}: {off}");
            }
            // The return lane: 46.25 m, to -x, the bow first.
            for metres in [
                2008.0 + turn + 1.0,
                2008.0 + turn + 900.0,
                from + lap - turn - 1.0,
            ] {
                let (x, z, p) = at(metres);
                assert!((z - 46.25).abs() < 1e-3 && (p.tx + 1.0).abs() < 1e-4);
                assert!((x - (2008.0 - (metres - 2008.0 - turn))).abs() < 2e-3);
                assert!((p.yaw - FRAC_PI_2).abs() < 1e-3, "{}", p.yaw);
                assert!((p.nz + 1.0).abs() < 1e-4, "the right of the boat");
            }
            // The turn before the start reaches the start line.
            let mut least = f64::INFINITY;
            for step in 0..=200 {
                let (x, z, _) = at(from + lap - turn * f64::from(step) / 200.0);
                let out = (x - radius).hypot(z - middle);
                assert!((out - radius).abs() < 1e-3, "{lane:?}: {out}");
                least = least.min(x);
            }
            assert!(least.abs() < 1e-3, "{lane:?}: the turn reaches {least} m");
            // The second lap is the first one.
            for metres in [from, from + 700.0, from + lap - 30.0] {
                let (first, second) = (at(metres).2, at(metres + lap).2);
                assert!((first.x - second.x).hypot(first.z - second.z) < 1e-6);
            }
            // No jump, and the true scale, over two laps and a half.
            let mut before = at(0.0).2;
            let mut metres = 0.0;
            while metres < from + 2.5 * lap {
                metres += 0.5;
                let here = at(metres).2;
                let step = (here.x - before.x).hypot(here.z - before.z);
                assert!((step - 0.5).abs() < 1e-3, "{lane:?} {metres}: {step}");
                let turned = (here.tx - before.tx).hypot(here.tz - before.tz);
                assert!(turned < 0.5 / radius * 1.4, "{lane:?} {metres}: {turned}");
                before = here;
            }
        }
        // The camera has the water behind the start line and no other end.
        assert_eq!(course.water_behind(0.0), ROWING_WATER.0);
        assert_eq!(course.water_behind(9000.0), 9000.0 + ROWING_WATER.0);
        // In the return lane the boats are in one file: the ghost is a turn
        // of 6.25 m more of radius behind, at the same logged distance.
        let in_file = course.gap(3000.0, 3000.0);
        assert!((in_file - (PI * 6.25)).abs() < 0.01, "{in_file}");
        // In the race lane, level at the same logged distance.
        assert!(course.gap(1500.0, 1500.0) < 1e-6);
        // A ghost stopped on the finish line is 80 m behind the live boat
        // in the turn after it, and nearer than that on the water.
        let stopped = course.gap(2080.0, 2000.0);
        assert!((stopped - 80.0).abs() < 1e-6, "{stopped}");
        let (live, ghost) = (
            course.place(2080.0, Lane::Live),
            course.place(2000.0, Lane::Ghost),
        );
        assert!((live.x - ghost.x).hypot(live.z - ghost.z) < stopped);
        // On opposite straights the gap is along the route, not across the
        // water between the lanes.
        let opposite = course.gap(1000.0, 3200.0);
        assert!(opposite > 1900.0, "{opposite}");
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
    /// The place of the ghost on the route of the live boat has a fixed
    /// number of steps: it ends at a distance whose resolution is more than
    /// that of the search, and at a distance that is not finite.
    #[test]
    fn the_place_of_a_far_ghost_on_the_live_route_ends() {
        let course = Course::for_sport(Sport::Rower);
        for metres in [1e9, 3e11, 1e15, 1e300] {
            assert!(course.ghost_on_live_route(metres).is_finite(), "{metres}");
            assert!(course.gap(100.0, metres).is_finite(), "{metres}");
        }
        assert!(course.ghost_on_live_route(f64::INFINITY).is_infinite());
        assert!(course.ghost_on_live_route(f64::NAN).is_nan());
        // Near the boats the place is the same as before: within 0.1 µm of
        // the point on the same radius of a turn.
        let near = course.ghost_on_live_route(2040.0);
        assert!((near - 2040.0).abs() < 40.0, "{near}");
    }

    /// The curvature is that of the circles: the scaled loop turns to the
    /// left on 30 m and on 26 m, the rowing circuit turns to the right on
    /// 32.5 m and on 38.75 m, and a straight has none.
    #[test]
    fn the_curvature_is_that_of_each_turn() {
        let ski = Course::for_sport(Sport::Skierg);
        for metres in [0.0, 100.0, 617.3, 4321.0] {
            assert!((ski.curvature(metres, Lane::Live) + 1.0 / 30.0).abs() < 1e-6);
            assert!((ski.curvature(metres, Lane::Ghost) + 1.0 / 26.0).abs() < 1e-6);
        }
        let rowing = Course::for_sport(Sport::Rower);
        for metres in [5.0, 1000.0, 1990.0] {
            assert!(
                rowing.curvature(metres, Lane::Live).abs() < 1e-9,
                "{metres}"
            );
        }
        assert!((rowing.curvature(2060.0, Lane::Live) - 1.0 / 32.5).abs() < 1e-5);
        assert!((rowing.curvature(2060.0, Lane::Ghost) - 1.0 / 38.75).abs() < 1e-5);
        assert_eq!(rowing.curvature(f64::NAN, Lane::Live), 0.0);
    }

    /// The rider leans with the speed: `atan(v²κ/g)` from the vertical, to
    /// the inside of the bend. At the speeds of the BikeErg (8 m/s to
    /// 11 m/s) that is 16° to 29° in the bends of the velodrome, on a
    /// banking of 45°. The rider is square to the track near 15 m/s. On the
    /// straights, where the track has 13°, the rider is upright.
    #[test]
    fn the_rider_leans_with_the_speed_and_not_with_the_banking() {
        let track = Course::for_sport(Sport::Bike);
        for metres in [50.0, 60.0, 70.0, 180.0, 190.0, 200.0] {
            let at = track.place(metres, Lane::Live);
            assert!((at.bank.to_degrees() - 45.0).abs() < 0.01, "{metres}");
            let slow = track.lean(metres, Lane::Live, 8.0).to_degrees();
            let fast = track.lean(metres, Lane::Live, 11.0).to_degrees();
            assert!((-16.4..-16.1).contains(&slow), "{metres}: {slow}");
            assert!((-29.0..-28.7).contains(&fast), "{metres}: {fast}");
            // To the inside: the side of the low edge of the banking.
            assert_eq!(slow.signum(), (-at.bank).signum());
            let square =
                (GRAVITY * at.bank.tan() / track.curvature(metres, Lane::Live).abs()).sqrt();
            assert!((14.7..14.9).contains(&square), "{metres}: {square}");
            assert!(
                (track.lean(metres, Lane::Live, square) + at.bank).abs() < 1e-9,
                "{metres}"
            );
        }
        for metres in [0.0, 5.0, 125.0, 245.0] {
            let at = track.place(metres, Lane::Live);
            assert!((at.bank.to_degrees() - 13.0).abs() < 0.01, "{metres}");
            assert!(track.lean(metres, Lane::Live, 11.0).to_degrees().abs() < 0.01);
        }
        // A rider that stands does not lean, and neither does a boat.
        assert_eq!(track.lean(60.0, Lane::Live, 0.0), 0.0);
        assert_eq!(lean(f64::NAN, 0.04), 0.0);
        assert_eq!(lean(9.0, f64::INFINITY), 0.0);
        assert_eq!(
            Course::for_sport(Sport::Rower).lean(2060.0, Lane::Live, 4.5),
            0.0
        );
    }

    /// The lean has no step round the lap, in either lane: a step of half
    /// the length changes it by about half as much. The largest change in 0.1 m
    /// at 11 m/s is 0.28° for the rider on the measuring line, in the
    /// transition, and 0.34° for the rider on the stayers' line, where the
    /// transition starts. Neither is at a jump of the banking: the curve of
    /// the route changes its curvature most midway between two of its
    /// points, 1 m apart, and little at a point.
    #[test]
    fn the_lean_has_no_step_round_the_velodrome() {
        let track = Course::for_sport(Sport::Bike);
        let most = |lane: Lane, step: f64| {
            let count = (250.0 / step).round() as u32;
            (0..count)
                .map(|at| {
                    let metres = f64::from(at) * step;
                    (track.lean(metres + step, lane, 11.0) - track.lean(metres, lane, 11.0)).abs()
                })
                .fold(0.0_f64, f64::max)
                .to_degrees()
        };
        for (lane, largest) in [(Lane::Live, 0.283), (Lane::Ghost, 0.342)] {
            let (whole, half) = (most(lane, 0.1), most(lane, 0.05));
            assert!((whole - largest).abs() < 0.005, "{lane:?}: {whole}");
            // A step would be as large with each length.
            assert!(half < 0.6 * whole, "{lane:?}: {whole} and {half}");
        }
    }

    /// The skier leans by the same rule. The loop has the scale 0.188, and
    /// the speed is that of the log: a skier at 4 m/s leans 3.1° on the
    /// 30 m circle.
    #[test]
    fn the_skier_leans_into_the_loop() {
        let ski = Course::for_sport(Sport::Skierg);
        let lean = ski.lean(100.0, Lane::Live, 4.0);
        assert!((lean - (-(16.0_f64 / 30.0 / GRAVITY)).atan()).abs() < 1e-6);
        assert!(
            (lean.to_degrees() + 3.11).abs() < 0.01,
            "{}",
            lean.to_degrees()
        );
    }
}
