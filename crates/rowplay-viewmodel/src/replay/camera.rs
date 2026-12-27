// SPDX-License-Identifier: GPL-3.0-or-later
//! The chase camera, with the ghost-comparison framing. The BikeErg and
//! the RowErg frame the pair only while the ghost is close along the course
//! ([`GHOST_FRAME_ENGAGE`], [`ROWER_GHOST_FRAME_ENGAGE`]), and the BikeErg
//! fits the pair in the vertical FOV as well ([`BIKE_PAIR_BOX`]). The
//! close-up uses `closeup_camera_view`. Rust does the mathematics in
//! `tick`, and QML only assigns the results. [`mirror_view`] is the second
//! camera of the rowing water. The damping uses
//! [`rowplay_geometry::motion::damp_factor`], thus it does not depend
//! on the frame rate. The test
//! `constants_match_the_web_source_when_the_reference_checkout_exists` pins
//! the constants.

use glam::DVec3;
use rowplay_core::models::Sport;
use rowplay_geometry::motion::damp_factor;

/// Chase framing of one sport in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseRig {
    /// Distance behind the focus along the tangent.
    pub back: f64,
    /// Camera height.
    pub height: f64,
    /// Distance of the aim point ahead of the focus.
    pub ahead: f64,
    /// Lateral offset to the outside of the course (the right of the
    /// direction of travel). The BikeErg camera takes it to the inside.
    pub lateral: f64,
    /// Aim height.
    pub aim_y: f64,
}

/// Returns the chase framing of a sport.
#[must_use]
pub fn rig(sport: Sport) -> ChaseRig {
    match sport {
        // The RowErg rig is not the web's. This is the shot of a race
        // broadcast: a long lens on the stern quarter, low over the water.
        // The lens brings the bank and the lines of buoys near to the boat,
        // and the boat fills the picture. The pair has the same rig and
        // lens: on the straight 2,000 m line (ADR 0030) the comparison
        // pullback puts the camera 21 m to 64 m behind the midpoint of the
        // pair on a viewport of aspect 1.25 to 2.4, within the engage and
        // release gaps. The camera stays over the water that the boats use
        // (`CameraInput::water_behind`): where the pullback needs more
        // room than the water has, as on a portrait viewport at the start
        // line, the camera stops at the end of the water and the lens
        // opens until the pair is in the picture.
        Sport::Rower => ChaseRig {
            back: 10.4,
            height: 1.5,
            ahead: 0.5,
            lateral: 4.7,
            aim_y: 0.7,
        },
        Sport::Skierg => ChaseRig {
            back: 3.15,
            height: 2.3,
            ahead: 0.9,
            lateral: 1.86,
            aim_y: 1.14,
        },
        // The velodrome rig is not the web's (3.12 m back, aim 0.58 m
        // ahead): that framing looks down at the rider, and on a banked
        // 250 m track the picture is timber only. This rig is farther back
        // and aims down the track, thus the track ahead and the hall are
        // in the picture.
        Sport::Bike => ChaseRig {
            back: 5.4,
            height: 2.0,
            ahead: 5.0,
            lateral: 1.4,
            aim_y: 1.0,
        },
    }
}

/// Returns the base vertical field of view of a sport in degrees.
#[must_use]
pub(crate) fn base_fov(sport: Sport) -> f64 {
    match sport {
        Sport::Rower => 20.0,
        Sport::Skierg | Sport::Bike => 42.0,
    }
}

/// Added field of view at full speed in degrees.
pub(crate) const SPEED_CAMERA_FOV_GAIN: f64 = 2.0;
/// A viewport with a smaller aspect is narrow.
pub(crate) const NARROW_ASPECT: f64 = 1.25;
/// Added back distance with a ghost.
pub(crate) const GHOST_PULLBACK: f64 = 1.05;
/// Narrow back multiplier for the rower alone.
pub(crate) const ROWER_NARROW_SCALE: f64 = 1.58;
/// Narrow back multiplier for the pair of rowers.
pub(crate) const ROWER_NARROW_GHOST_SCALE: f64 = 2.12;
/// Narrow back multiplier for the other sports with a ghost (1.2 without).
pub(crate) const NARROW_GHOST_SCALE: f64 = 1.38;
/// Margin in metres of the pair in the horizontal FOV, RowErg value.
pub(crate) const COMPARISON_MARGIN_ROWER: f64 = 1.6;
/// The margin for the SkiErg and the BikeErg.
pub(crate) const COMPARISON_MARGIN_SPRINT: f64 = 1.1;
/// Fraction of the horizontal half-tangent that the pair can fill.
pub(crate) const COMPARISON_FILL: f64 = 0.9;
/// Added height for each metre of comparison span.
pub(crate) const COMPARISON_HEIGHT_RATE: f64 = 0.16;
/// Maximum added height from [`COMPARISON_HEIGHT_RATE`].
pub(crate) const COMPARISON_HEIGHT_CAP: f64 = 2.5;
/// The corners of a BikeErg rig that the pair framing keeps in the
/// vertical FOV: (metres ahead of the root, metres above the track). The
/// wheels of `bike.glb` touch the track 0.76 m behind and 0.88 m ahead of
/// the root, and the box goes up over the head of the rider.
pub(crate) const BIKE_PAIR_BOX: [(f64, f64); 4] =
    [(-0.8, 0.0), (0.9, 0.0), (-0.8, 1.6), (0.9, 1.6)];
/// The farthest that the vertical fit of the BikeErg pair moves the camera
/// back from the horizontal fit, in metres.
const BIKE_PAIR_FIT_REACH: f64 = 40.0;
/// The farthest that the fit of the SkiErg pair moves the camera back from
/// the fit of the span, in metres: two diameters of the loop.
const LOOP_PAIR_FIT_REACH: f64 = 120.0;
/// The BikeErg frames the pair when the ghost comes within this gap along
/// the lap, in metres.
pub const GHOST_FRAME_ENGAGE: f64 = 20.0;
/// The BikeErg follows the rider alone when the ghost passes this gap
/// along the lap, in metres. The band between the two gaps keeps the
/// camera from pumping when the gap crosses one value and back.
pub const GHOST_FRAME_RELEASE: f64 = 30.0;
/// The RowErg frames the pair when the ghost comes within this gap, as drawn
/// along the course: one and a half lengths of the 7.8 m shell, in metres.
pub const ROWER_GHOST_FRAME_ENGAGE: f64 = 12.0;
/// The RowErg follows the rower alone when the ghost passes this gap, as
/// drawn along the course, in metres.
pub const ROWER_GHOST_FRAME_RELEASE: f64 = 18.0;

/// The least room that the bound of the water leaves the camera, in metres:
/// the back distance of the RowErg rig. A course gives more than this at
/// each place; the floor keeps the lens finite for an input that does not.
const WATER_ROOM_MIN: f64 = 10.4;
/// Half of the length of the single scull in metres (7.8 m).
const SHELL_HALF: f64 = 3.9;
/// The part of the horizontal half-tangent that the ends of the two shells
/// fill at the most, where the lens opens for them in a turn.
const PAIR_LENS_FILL: f64 = 0.95;
/// The widest lens of the rowing pair in degrees: that of the other sports.
const PAIR_LENS_WIDEST: f64 = 42.0;
/// [`chase_on`] takes an aim that is farther than this from the athlete
/// along the lane as the aim before a seek, in metres. During playback
/// the lag is the speed over the rate of the damping: at most 2 m at
/// 11 m/s and four times the speed.
const SEEK_SNAP: f64 = 100.0;

/// The camera inputs of one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraInput {
    /// The live focus (the rig root on the loop) in metres.
    pub focus_x: f64,
    /// See `focus_x`.
    pub focus_z: f64,
    /// Unit course tangent at the focus.
    pub tangent_x: f64,
    /// See `tangent_x`.
    pub tangent_z: f64,
    /// Unit normal of the course at the focus on the ground plane: the side
    /// of a positive lane offset ([`rowplay_geometry::course::Placement::nx`]). The
    /// camera stands on this side (on the inside on the velodrome): the
    /// right of the boat, which is the inside of each turn of the rowing
    /// circuit.
    pub normal_x: f64,
    /// See `normal_x`.
    pub normal_z: f64,
    /// The speed of the live athlete in m/s, from the distance curve
    /// (`ReplayState::position`).
    pub speed: f64,
    /// The replay seconds for each second of wall time.
    pub playback_rate: f64,
    /// `true` if the athlete moved after the previous frame. A paused scene
    /// then had a seek.
    pub moved: bool,
    /// Seconds after the previous frame.
    pub dt: f64,
    /// `true` during playback.
    pub playing: bool,
    /// Viewport aspect ratio (width / height).
    pub aspect: f64,
    /// The reduce-motion preference.
    pub reduce_motion: bool,
    /// Ghost position `(x, z)` in the frame of the focus, if a ghost is
    /// present. The camera then frames the midpoint of the pair and moves
    /// back until the pair is in the horizontal FOV. The BikeErg camera
    /// also moves back until the pair is in the vertical FOV.
    pub ghost_placement: Option<(f64, f64)>,
    /// The distance between the live athlete and the ghost along the
    /// course as drawn, the shorter way around the lap, in metres
    /// ([`rowplay_geometry::course::Course::gap`]): along the route, not across the
    /// water. Infinity without a ghost. The SkiErg camera does not read it.
    pub ghost_gap: f64,
    /// The water behind the live focus, along the tangent, in metres
    /// ([`rowplay_geometry::course::Course::water_behind`]). The camera stands no
    /// farther back. Infinity where the course has no such end.
    pub water_behind: f64,
    /// The logged distance of the live athlete in metres. [`chase_on`]
    /// keeps the place of the camera along the lane against it.
    pub along: f64,
    /// The metres of the lane for each logged metre at the focus
    /// ([`rowplay_geometry::course::Course::lane_scale`]).
    pub metre: f64,
    /// The direction of travel of the ghost on the ground plane. A zero
    /// vector gives the direction of the live athlete. In a turn of the
    /// rowing circuit the two boats do not point the same way, and the
    /// lens takes the ends of each shell.
    pub ghost_tangent: (f64, f64),
}

/// The camera state. Pass the state of the previous frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraState {
    /// Camera position in metres.
    pub position: DVec3,
    /// Aim point in metres (QML calls `lookAt` with it).
    pub aim: DVec3,
    /// Vertical field of view in degrees.
    pub fov: f64,
    /// `true` after the first frame.
    pub initialised: bool,
    /// The last layout mode. A change makes the camera snap.
    pub layout_mode: u8,
    /// `true` while the camera frames the pair. On the BikeErg and
    /// the RowErg the flag holds the framing through the band between the
    /// engage gap and the release gap.
    pub framing_ghost: bool,
    /// The place of the camera on the lane of the live athlete: the logged
    /// distance in metres, and the metres across the lane. [`chase_on`]
    /// reads it.
    pub eye: [f64; 2],
    /// The place of the aim on the lane, as `eye`.
    pub aim_on: [f64; 2],
}

impl CameraState {
    /// Returns the state before the first frame.
    #[must_use]
    pub fn new(sport: Sport) -> Self {
        CameraState {
            position: DVec3::ZERO,
            aim: DVec3::ZERO,
            fov: base_fov(sport),
            initialised: false,
            layout_mode: 0,
            framing_ghost: false,
            eye: [0.0; 2],
            aim_on: [0.0; 2],
        }
    }
}

/// Moves the chase camera by one frame and returns the new state, for an
/// athlete on a straight line through the focus along the tangent.
#[must_use]
pub fn chase(sport: Sport, input: CameraInput, prev: CameraState) -> CameraState {
    let (tx, tz) = unit(input.tangent_x, input.tangent_z, (0.0, 1.0));
    let (rx, rz) = unit(input.normal_x, input.normal_z, (-tz, tx));
    let (fx, fz) = (input.focus_x, input.focus_z);
    // The place of a point on the line: the metres along it from the focus
    // and the metres across it.
    let turn = tx * rz - tz * rx;
    let on_line = |point: DVec3| {
        let (x, z) = (point.x - fx, point.z - fz);
        if turn.abs() > 1e-9 {
            [(x * rz - z * rx) / turn, (tx * z - tz * x) / turn]
        } else {
            [x * tx + z * tz, x * rx + z * rz]
        }
    };
    follow(
        sport,
        input,
        prev,
        [on_line(prev.position), on_line(prev.aim)],
        |ahead| [fx + tx * ahead, fz + tz * ahead, rx, rz],
    )
}

/// Moves the chase camera by one frame and returns the new state, for an
/// athlete on a lane with bends.
///
/// `lane` gives a point of the lane of the live athlete: for the metres
/// along the lane from the focus, to the front, it returns the `x` and the
/// `z` of the point and the unit normal of the course there
/// ([`rowplay_geometry::course::Placement`]). The camera and its aim have their lag
/// along the lane and across it, not in the scene: behind an athlete in a
/// bend, the camera is on the bend. A lag in the scene takes the camera
/// across the inside of the bend, and more so at a higher playback rate.
#[must_use]
pub fn chase_on(
    sport: Sport,
    input: CameraInput,
    prev: CameraState,
    lane: impl Fn(f64) -> [f64; 4],
) -> CameraState {
    let metre = if input.metre.is_finite() && input.metre > 0.0 {
        input.metre
    } else {
        1.0
    };
    let along = if input.along.is_finite() {
        input.along
    } else {
        0.0
    };
    let before = |[at, across]: [f64; 2]| [(at - along) * metre, across];
    let mut prev = prev;
    // A seek takes the athlete far along the lane. The camera does not fly
    // the whole way: it starts again at the athlete.
    // The aim is the test: it is never more than a few metres from the
    // athlete, and the camera of a pair can stand far back.
    let aim_away = before(prev.aim_on)[0].abs();
    if prev.initialised && (aim_away.is_nan() || aim_away > SEEK_SNAP) {
        prev.initialised = false;
    }
    follow(
        sport,
        input,
        prev,
        [before(prev.eye), before(prev.aim_on)],
        lane,
    )
}

/// Returns the unit vector of `(x, z)`, or `fallback` for a vector that is
/// too short or not finite.
fn unit(x: f64, z: f64, fallback: (f64, f64)) -> (f64, f64) {
    let length = x.hypot(z);
    if length > 1e-6 && length.is_finite() {
        (x / length, z / length)
    } else {
        fallback
    }
}

/// The frame of the chase camera. `before` is the camera and its aim on the
/// previous frame, each as the metres along the lane from the present focus
/// and the metres across the lane. `lane` is that of [`chase_on`].
fn follow(
    sport: Sport,
    input: CameraInput,
    prev: CameraState,
    before: [[f64; 2]; 2],
    lane: impl Fn(f64) -> [f64; 4],
) -> CameraState {
    // The camera frames the pair only while the ghost is close along the
    // course. A ghost on the far side would put the midpoint of the pair in
    // the infield or on the bank, and the comparison pullback would shrink
    // the athletes to a few pixels. The engage and release gaps
    // differ, thus the framing does not pump when the gap wanders about
    // one value.
    let gaps = match sport {
        Sport::Bike => Some((GHOST_FRAME_ENGAGE, GHOST_FRAME_RELEASE)),
        Sport::Rower => Some((ROWER_GHOST_FRAME_ENGAGE, ROWER_GHOST_FRAME_RELEASE)),
        Sport::Skierg => None,
    };
    let ghost = input.ghost_placement.filter(|_| {
        gaps.is_none_or(|(engage, release)| {
            input.ghost_gap <= if prev.framing_ghost { release } else { engage }
        })
    });
    let rower = sport == Sport::Rower;
    let base = base_fov(sport);
    let narrow = input.aspect < NARROW_ASPECT;
    let layout_mode =
        u8::from(narrow) | (u8::from(input.reduce_motion) << 1) | (u8::from(ghost.is_some()) << 2);
    let layout_changed = layout_mode != prev.layout_mode;
    let dt = if input.dt.is_finite() { input.dt } else { 0.0 };
    let speed = if input.speed.is_finite() {
        input.speed.max(0.0)
    } else {
        0.0
    };

    // The field of view increases with the speed of the athlete. The speed
    // has no jump, thus the lens has no smoothing of its own and a seek
    // gives the same lens as playback. Reduced motion keeps the base FOV.
    let lens = if input.reduce_motion {
        base
    } else {
        base + ((speed - 3.0) / 6.0).clamp(0.0, 1.0) * SPEED_CAMERA_FOV_GAIN
    };

    // A narrow stage and a ghost move the camera back. With a ghost, the
    // focus is the midpoint of the pair.
    let rig = rig(sport);
    let ghost_pullback = if ghost.is_some() { GHOST_PULLBACK } else { 0.0 };
    let narrow_scale = if rower {
        if ghost.is_some() {
            ROWER_NARROW_GHOST_SCALE
        } else {
            ROWER_NARROW_SCALE
        }
    } else if ghost.is_some() {
        NARROW_GHOST_SCALE
    } else {
        1.2
    };
    let base_back = if input.reduce_motion {
        rig.back + 0.8 + ghost_pullback
    } else if narrow {
        (rig.back + ghost_pullback) * narrow_scale
    } else {
        rig.back + ghost_pullback
    };
    let base_height = if input.reduce_motion {
        rig.height + 0.7
    } else {
        rig.height + if narrow { 0.3 } else { 0.0 }
    };
    // On the velodrome the banking rises to the outside, thus the camera
    // keeps to the inside of the rider, above the blue band.
    let side = if sport == Sport::Bike { -1.0 } else { 1.0 };
    let lateral = side
        * rig.lateral
        * if narrow && sport == Sport::Skierg {
            0.68
        } else {
            1.0
        };
    let ahead = rig.ahead;

    let (fx, fz) = (input.focus_x, input.focus_z);
    let (tx, tz) = unit(input.tangent_x, input.tangent_z, (0.0, 1.0));
    // The outside of the course is the normal of its route: the radial
    // direction of the loop, the outside of the velodrome and, on the
    // rowing circuit, the right of the boat.
    let (rx, rz) = unit(input.normal_x, input.normal_z, (-tz, tx));
    // The pair of the SkiErg has no gate: the ghost can be on the far side
    // of the loop, a chord of 56 m away. The camera of that pair stands
    // back from the midpoint of the chord on a straight line, that of the
    // tangent at the focus: 56 m back along the lane is a third of the way
    // round the loop, with the pair out of the picture.
    let straight = sport == Sport::Skierg && ghost.is_some();
    // The point at `along` metres along the lane from the focus and
    // `across` metres across it, at the height `up`.
    let place = |[along, across, up]: [f64; 3]| {
        let [x, z, nx, nz] = if straight {
            [fx + tx * along, fz + tz * along, rx, rz]
        } else {
            lane(along)
        };
        DVec3::new(x + nx * across, up, z + nz * across)
    };
    // With a ghost, the camera frames the midpoint of the pair. On the
    // velodrome and on the water the ghost is near, thus its place on the
    // lane is its place in the frame of the focus. On the SkiErg loop the
    // frame of the focus is that of the camera.
    let (focus_along, focus_across, comparison_span) = match ghost {
        Some((gx, gz)) => {
            let (x, z) = (gx - fx, gz - fz);
            ((x * tx + z * tz) * 0.5, (x * rx + z * rz) * 0.5, x.hypot(z))
        }
        None => (0.0, 0.0, 0.0),
    };
    // With a ghost, the back increases until the pair and its margin fill
    // `COMPARISON_FILL` of the horizontal half-tangent. This is correct up
    // to the largest chord of the SkiErg loop. On the velodrome and on the
    // water the gate above holds the gap along the course to the release
    // gap.
    let vertical_half_fov = lens.to_radians() * 0.5;
    let horizontal_half_fov = (vertical_half_fov.tan() * input.aspect.max(0.01)).atan();
    let comparison_margin = if rower {
        COMPARISON_MARGIN_ROWER
    } else {
        COMPARISON_MARGIN_SPRINT
    };
    let required_back = if ghost.is_some() {
        (comparison_span * 0.5 + comparison_margin)
            / (horizontal_half_fov.tan() * COMPARISON_FILL).max(0.05)
    } else {
        base_back
    };
    let comparison_pullback = (required_back - base_back).max(0.0);
    let back = base_back + comparison_pullback;
    let height =
        base_height + (comparison_span * COMPARISON_HEIGHT_RATE).min(COMPARISON_HEIGHT_CAP);

    // The camera stays over the water. `room` is the water behind the
    // framed point. Where the fit above needs more, the camera stands at
    // the end of the water and the lens opens until the pair is in the
    // same part of the picture.
    let room = if input.water_behind.is_nan() {
        f64::INFINITY
    } else {
        (input.water_behind + focus_along).max(WATER_ROOM_MIN)
    };
    let (back, lens) = if back > room {
        let half = (comparison_span * 0.5 + comparison_margin) / (room * COMPARISON_FILL);
        let open = 2.0 * (half / input.aspect.max(0.01)).atan().to_degrees();
        (room, open.max(lens))
    } else {
        (back, lens)
    };
    let eye = |distance: f64| [focus_along - distance, focus_across + lateral, height];
    let aim = [focus_along + ahead, focus_across, rig.aim_y];
    let look_at = place(aim);
    // The BikeErg rig aims down the track, thus on a wide viewport the
    // horizontal fit can put the nearer rider below the picture. The
    // camera then also moves back until both rigs are in the vertical FOV.
    let back = match ghost {
        Some((gx, gz)) if sport == Sport::Bike => fit_bike_pair(
            back,
            vertical_half_fov.tan(),
            [DVec3::new(fx, 0.0, fz), DVec3::new(gx, 0.0, gz)],
            DVec3::new(tx, 0.0, tz),
            |distance| place(eye(distance)),
            look_at,
        ),
        // The fit of the span is that of a pair across the picture. A ghost
        // a quarter of the loop ahead is along the view also, and the
        // nearer athlete is then at the edge of a wide picture. The camera
        // moves back until the two athletes are in the horizontal FOV.
        Some((gx, gz)) if straight => fit_loop_pair(
            back,
            horizontal_half_fov.tan(),
            [DVec3::new(fx, 0.0, fz), DVec3::new(gx, 0.0, gz)],
            |distance| place(eye(distance)),
            look_at,
        ),
        _ => back,
    };
    let chase = eye(back);
    // In a turn of the rowing circuit the camera is on the turn behind the
    // boat and sees a shell from the side: the fit above, which is that
    // of a straight, then has an end of a shell out of the picture. The
    // lens opens until the ends of the shell of the live boat are in it,
    // and those of the ghost while the camera frames it. On a straight the
    // fit has them in the picture, and the lens stays.
    let lens = if rower {
        let camera = place(chase);
        let forward = (look_at - camera).normalize_or_zero();
        let right = forward.cross(DVec3::Y).normalize_or_zero();
        let (ux, uz) = unit(input.ghost_tangent.0, input.ghost_tangent.1, (tx, tz));
        let mut needed: f64 = 0.0;
        let shells =
            std::iter::once((fx, fz, tx, tz)).chain(ghost.map(|(gx, gz)| (gx, gz, ux, uz)));
        for (x, z, ax, az) in shells {
            for end in [-SHELL_HALF, SHELL_HALF] {
                let to = DVec3::new(x + ax * end, 0.0, z + az * end) - camera;
                let depth = to.dot(forward);
                if depth > CLIP_NEAR {
                    needed = needed.max(to.dot(right).abs() / depth);
                }
            }
        }
        let open = 2.0
            * (needed / (PAIR_LENS_FILL * input.aspect.max(0.01)))
                .atan()
                .to_degrees();
        lens.max(open.min(PAIR_LENS_WIDEST))
    } else {
        lens
    };

    // The camera and its aim of the previous frame, on the lane.
    let [was_eye, was_aim] = before;
    let mut eye_now = [was_eye[0], was_eye[1], prev.position.y];
    let mut aim_now = [was_aim[0], was_aim[1], prev.aim.y];
    let apart = |a: [f64; 3], b: [f64; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    // `true` for a part that this frame did not move: it keeps its place in
    // the scene.
    let (mut eye_kept, mut aim_kept) = (false, false);
    if !prev.initialised || (input.playing && input.reduce_motion) {
        // First frame, or reduced motion during playback: no lag.
        eye_now = chase;
        aim_now = aim;
    } else if input.playing {
        // The aim rate is lower than the position rate, so that the curve
        // of the course does not snap the horizon.
        let speed_follow = (speed * input.playback_rate.max(0.0) * 0.55).min(18.0);
        let position_rate = 8.0 + speed_follow;
        let aim_rate = 6.0 + speed_follow * 0.65;
        let fp = damp_factor(position_rate, dt);
        let fa = damp_factor(aim_rate, dt);
        for i in 0..3 {
            eye_now[i] += (chase[i] - eye_now[i]) * fp;
            aim_now[i] += (aim[i] - aim_now[i]) * fa;
        }
    } else if input.moved || layout_changed || apart(eye_now, chase) > 9.0 {
        // A paused scene renders on demand. Snap only when the target jumps
        // (seek, workout change). The small lag from the pause stays, which
        // prevents a visible jump.
        eye_now = chase;
        aim_now = aim;
    } else if apart(aim_now, aim) > 1.0 {
        aim_now = aim;
        eye_kept = true;
    } else {
        (eye_kept, aim_kept) = (true, true);
    }
    // The lag of the camera does not take it past the end of the water.
    if focus_along - eye_now[0] > room {
        eye_now[0] = focus_along - room;
        eye_kept = false;
    }
    let metre = if input.metre.is_finite() && input.metre > 0.0 {
        input.metre
    } else {
        1.0
    };
    let along = if input.along.is_finite() {
        input.along
    } else {
        0.0
    };
    let mut next = CameraState {
        position: if eye_kept {
            prev.position
        } else {
            place(eye_now)
        },
        aim: if aim_kept { prev.aim } else { place(aim_now) },
        fov: lens,
        initialised: true,
        layout_mode,
        framing_ghost: ghost.is_some(),
        eye: [along + eye_now[0] / metre, eye_now[1]],
        aim_on: [along + aim_now[0] / metre, aim_now[1]],
    };
    for value in [&mut next.position, &mut next.aim] {
        *value = DVec3::select(value.is_finite_mask(), *value, DVec3::ZERO);
    }
    next
}

/// Returns the least back distance, from `back` up, at which every corner
/// of [`BIKE_PAIR_BOX`] on both `roots` is within `COMPARISON_FILL` of the
/// vertical half-tangent. `along` is the direction of travel, and `eye`
/// gives the camera position for a back distance; the camera looks at
/// `aim`. The roots are on the track of the live rider: the ghost rides
/// higher up the banking, which lifts it in the picture. A corner that the
/// camera sees below its aim goes up in the picture as the camera moves
/// back, thus a bisection finds the distance.
fn fit_bike_pair(
    back: f64,
    half_tangent: f64,
    roots: [DVec3; 2],
    along: DVec3,
    eye: impl Fn(f64) -> DVec3,
    aim: DVec3,
) -> f64 {
    let fits = |distance: f64| {
        let camera = eye(distance);
        let forward = (aim - camera).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);
        roots.iter().all(|&root| {
            BIKE_PAIR_BOX.iter().all(|&(ahead, rise)| {
                let to = root + along * ahead + DVec3::Y * rise - camera;
                let depth = to.dot(forward);
                depth > CLIP_NEAR && to.dot(up).abs() <= depth * half_tangent * COMPARISON_FILL
            })
        })
    };
    if fits(back) {
        return back;
    }
    // `far` is always a distance that fits.
    let (mut near, mut far) = (back, back + BIKE_PAIR_FIT_REACH);
    if !fits(far) {
        return far;
    }
    for _ in 0..40 {
        let middle = f64::midpoint(near, far);
        if fits(middle) {
            far = middle;
        } else {
            near = middle;
        }
    }
    far
}

/// Returns the least back distance, from `back` up, at which the two
/// `roots` are within `COMPARISON_FILL` of the horizontal half-tangent.
/// `eye` gives the camera position for a back distance; the camera looks
/// at `aim`. A bisection finds the distance, as in [`fit_bike_pair`].
fn fit_loop_pair(
    back: f64,
    half_tangent: f64,
    roots: [DVec3; 2],
    eye: impl Fn(f64) -> DVec3,
    aim: DVec3,
) -> f64 {
    let fits = |distance: f64| {
        let camera = eye(distance);
        let forward = (aim - camera).normalize_or_zero();
        let right = forward.cross(DVec3::Y).normalize_or_zero();
        roots.iter().all(|&root| {
            let to = root - camera;
            let depth = to.dot(forward);
            depth > CLIP_NEAR && to.dot(right).abs() <= depth * half_tangent * COMPARISON_FILL
        })
    };
    if fits(back) {
        return back;
    }
    // `far` is always a distance that fits.
    let (mut near, mut far) = (back, back + LOOP_PAIR_FIT_REACH);
    if !fits(far) {
        return far;
    }
    for _ in 0..40 {
        let middle = f64::midpoint(near, far);
        if fits(middle) {
            far = middle;
        } else {
            near = middle;
        }
    }
    far
}

/// Near clip plane of the scene camera in metres (`ReplayScene.qml`).
pub(crate) const CLIP_NEAR: f64 = 0.1;
/// Far clip plane of the scene camera in metres (`ReplayScene.qml`).
pub(crate) const CLIP_FAR: f64 = 3000.0;
/// Number of floats in a [`mirror_view`]: position, aim, projection.
pub const MIRROR_VIEW_LEN: usize = 22;

/// Returns the view for the mirror image of the rowing water: the camera
/// reflected in the water plane (`y = 0`).
///
/// The result is the mirrored position, the mirrored aim and the projection
/// matrix in row-major order with OpenGL's depth range (-1 to 1), as a Quick
/// 3D `CustomCamera` takes it.
///
/// The depth row of the projection puts the near plane in the water plane
/// (Lengyel, "Oblique View Frustum Depth Projection and Clipping", 2005).
/// This clips the objects below the surface. If the plane has no solution
/// (the camera at or below the water, or a vertical view), the result is the
/// ordinary projection.
#[must_use]
pub fn mirror_view(
    position: DVec3,
    aim: DVec3,
    fov_degrees: f64,
    aspect: f64,
) -> [f64; MIRROR_VIEW_LEN] {
    let eye = [position[0], -position[1], position[2]];
    let target = [aim[0], -aim[1], aim[2]];
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let tangent = (fov_degrees.to_radians() / 2.0).tan();
    let (near, far) = (CLIP_NEAR, CLIP_FAR);
    let x_scale = 1.0 / (aspect * tangent);
    let y_scale = 1.0 / tangent;
    let depth_scale = -(far + near) / (far - near);
    let depth_offset = -2.0 * far * near / (far - near);
    let mut depth_row = [0.0, 0.0, depth_scale, depth_offset];

    // The axes of the mirrored camera: right, up and back. The up reference
    // is the world's +y.
    let forward = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
    let length =
        (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2]).sqrt();
    let level = (forward[0] * forward[0] + forward[2] * forward[2]).sqrt();
    if eye[1] < -1e-6 && length > 1e-9 && level > 1e-6 * length {
        let back_y = -forward[1] / length;
        // right = forward x up is level, thus its y is 0.
        let right_y = 0.0;
        let up_y = level / length;
        // The water plane in camera space. The camera is on its negative
        // side.
        let plane = [right_y, up_y, back_y, eye[1]];
        // The corner of the far plane that is farthest along the plane
        // normal, through the inverse of the ordinary projection.
        let corner = [
            plane[0].signum() / x_scale,
            plane[1].signum() / y_scale,
            -1.0,
            (1.0 + depth_scale) / depth_offset,
        ];
        let reach = plane[0] * corner[0]
            + plane[1] * corner[1]
            + plane[2] * corner[2]
            + plane[3] * corner[3];
        if reach.is_finite() && reach > 1e-12 {
            let scale = 2.0 / reach;
            depth_row = [
                plane[0] * scale,
                plane[1] * scale,
                plane[2] * scale + 1.0,
                plane[3] * scale,
            ];
        }
    }
    let mut view = [0.0; MIRROR_VIEW_LEN];
    view[..3].copy_from_slice(&eye);
    view[3..6].copy_from_slice(&target);
    view[6] = x_scale;
    view[11] = y_scale;
    view[14..18].copy_from_slice(&depth_row);
    view[20] = -1.0;
    for value in &mut view {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DMat4, DVec4};

    fn input(playing: bool, dt: f64, speed: f64) -> CameraInput {
        CameraInput {
            focus_x: 0.0,
            focus_z: 30.0,
            tangent_x: 1.0,
            tangent_z: 0.0,
            normal_x: 0.0,
            normal_z: 1.0,
            speed,
            playback_rate: 1.0,
            moved: false,
            dt,
            playing,
            aspect: 1.5,
            reduce_motion: false,
            ghost_placement: None,
            ghost_gap: f64::INFINITY,
            water_behind: f64::INFINITY,
            along: 0.0,
            metre: 1.0,
            ghost_tangent: (0.0, 0.0),
        }
    }

    #[test]
    fn the_first_frame_snaps_to_the_rig_and_the_base_lens() {
        let state = chase(
            Sport::Skierg,
            input(true, 1.0 / 60.0, 0.05),
            CameraState::new(Sport::Skierg),
        );
        let rig = rig(Sport::Skierg);
        // Focus (0, 30), tangent +x, radial +z.
        assert!((state.position[0] + rig.back).abs() < 1e-9);
        assert!((state.position[1] - rig.height).abs() < 1e-9);
        assert!((state.position[2] - (30.0 + rig.lateral)).abs() < 1e-9);
        assert!((state.aim[0] - rig.ahead).abs() < 1e-9);
        assert!((state.aim[1] - rig.aim_y).abs() < 1e-9);
        assert!((state.aim[2] - 30.0).abs() < 1e-9);
        assert!(state.initialised);
        assert!(
            (state.fov - 42.0).abs() < 1e-9,
            "no speed yet: {}",
            state.fov
        );
    }

    #[test]
    fn the_rower_and_the_pair_have_the_long_lens() {
        let state = chase(
            Sport::Rower,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Rower),
        );
        let solo = rig(Sport::Rower);
        assert!((state.position[0] + solo.back).abs() < 1e-9);
        assert_eq!(state.fov, 20.0);
        // The whole 7.8 m shell is in the picture, from its stern to its bow.
        let half = (state.fov.to_radians() * 0.5).tan() * 1.5;
        let forward = (state.aim - state.position).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        for x in [-3.9, 3.9] {
            let end = DVec3::new(x, 0.1, 30.0) - state.position;
            assert!((end.dot(right) / end.dot(forward)).abs() < half, "x {x}");
        }

        // The pair on the exported 2,000 m line, side by side at 1,000 m:
        // the same long lens, and both shells in the picture from stern to
        // bow. The camera stays on the side away from the ghost lane.
        let course = rowplay_geometry::course::Course::for_sport(Sport::Rower);
        let live = course.place(1000.0, rowplay_geometry::course::Lane::Live);
        let ghost = course.place(1000.0, rowplay_geometry::course::Lane::Ghost);
        let mut pair = input(false, 0.0, 0.0);
        pair.moved = true;
        pair.focus_x = live.x;
        pair.focus_z = live.z;
        pair.tangent_x = live.tx;
        pair.tangent_z = live.tz;
        pair.normal_x = live.nx;
        pair.normal_z = live.nz;
        pair.ghost_placement = Some((ghost.x, ghost.z));
        pair.ghost_gap = 0.0;
        for aspect in [1.0, 1.5, 16.0 / 9.0, 2.4] {
            pair.aspect = aspect;
            let framed = chase(Sport::Rower, pair, state);
            assert!(framed.framing_ghost);
            assert_eq!(framed.fov, 20.0);
            assert!(framed.position[0] <= live.x - (solo.back + GHOST_PULLBACK));
            assert!(
                framed.position[2] > f64::midpoint(live.z, ghost.z),
                "{}",
                framed.position[2]
            );
            let pair_half = (framed.fov.to_radians() * 0.5).tan() * aspect;
            let pair_forward = (framed.aim - framed.position).normalize();
            let pair_right = pair_forward.cross(DVec3::Y).normalize();
            for boat in [live, ghost] {
                for x in [-3.9, 3.9] {
                    let end = DVec3::new(boat.x + x, 0.1, boat.z) - framed.position;
                    assert!(
                        (end.dot(pair_right) / end.dot(pair_forward)).abs() < pair_half,
                        "aspect {aspect}, x {x}"
                    );
                }
            }
        }

        // The lens of the pair is the lens of the rower alone: playing into
        // the pair does not change it.
        let mut playing = pair;
        playing.playing = true;
        playing.dt = 0.016;
        playing.speed = 1.0;
        playing.aspect = 1.5;
        let changing = chase(Sport::Rower, playing, state);
        assert_eq!(changing.fov, 20.0);

        let mut narrow = input(true, 0.016, 0.0);
        narrow.aspect = 1.0;
        let narrow_state = chase(Sport::Rower, narrow, CameraState::new(Sport::Rower));
        assert!((narrow_state.position[0] + solo.back * ROWER_NARROW_SCALE).abs() < 1e-9);
        assert!((narrow_state.position[1] - (solo.height + 0.3)).abs() < 1e-9);
    }

    #[test]
    fn playing_damps_toward_the_target_with_the_web_rates() {
        let mut state = chase(
            Sport::Bike,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Bike),
        );
        // The focus moves 2 m ahead and the camera follows exponentially.
        let mut moved = input(true, 0.1, 5.0);
        moved.focus_x = 2.0;
        // The BikeErg lateral is across the direction of travel (+x), thus
        // it adds nothing on x.
        let target_x = 2.0 - rig(Sport::Bike).back;
        let before = state.position[0];
        state = chase(Sport::Bike, moved, state);
        let expected = before + (target_x - before) * damp_factor(8.0 + 5.0 * 0.55, 0.1);
        assert!(
            (state.position[0] - expected).abs() < 1e-9,
            "{} vs {expected}",
            state.position[0]
        );
        assert!(state.position[0] > before && state.position[0] < target_x);
        // The aim rate is lower than the position rate.
        let aim_before = rig(Sport::Bike).ahead;
        let aim_target = 2.0 + aim_before;
        assert!(state.aim[0] > aim_before && state.aim[0] < aim_target);
        let position_progress = (state.position[0] - before) / (target_x - before);
        let aim_progress = (state.aim[0] - aim_before) / (aim_target - aim_before);
        assert!(aim_progress < position_progress);
    }

    /// The lens is 2 degrees wider at 9 m/s than at 3 m/s, and it is a
    /// function of the speed alone: the frames before do not change it.
    #[test]
    fn the_lens_breathes_with_speed_and_stays_flat_under_reduced_motion() {
        let fresh = CameraState::new(Sport::Rower);
        for (speed, fov) in [
            (0.0, 20.0),
            (3.0, 20.0),
            (6.0, 21.0),
            (9.0, 22.0),
            (20.0, 22.0),
        ] {
            let first = chase(Sport::Rower, input(true, 0.016, speed), fresh);
            assert!((first.fov - fov).abs() < 1e-12, "{speed}: {}", first.fov);
            let mut state = chase(Sport::Rower, input(true, 0.016, 1.0), fresh);
            for _ in 0..50 {
                state = chase(Sport::Rower, input(true, 0.016, 8.0), state);
            }
            state = chase(Sport::Rower, input(true, 0.016, speed), state);
            assert_eq!(state.fov, first.fov);
        }
        let mut reduced = input(true, 0.016, 6.0);
        reduced.reduce_motion = true;
        let state = chase(Sport::Rower, reduced, fresh);
        assert_eq!(state.fov, 20.0);
        let solo = rig(Sport::Rower);
        assert!((state.position[0] + solo.back + 0.8).abs() < 1e-9);
        assert!((state.position[1] - (solo.height + 0.7)).abs() < 1e-9);
        assert_eq!(
            chase(Sport::Rower, input(true, 0.016, f64::NAN), fresh).fov,
            20.0
        );
    }

    #[test]
    fn paused_frames_keep_the_trailing_lag_but_snap_on_a_seek() {
        let mut state = chase(
            Sport::Skierg,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Skierg),
        );
        // Play one frame with the focus ahead, to make a lag.
        // The course normal stays +z: the lateral offset adds nothing to x.
        let rig_x = |focus_x: f64| focus_x - 3.15;
        let mut ahead = input(true, 0.016, 0.1);
        ahead.focus_x = 0.5;
        state = chase(Sport::Skierg, ahead, state);
        let lagging = state.position;
        assert!((lagging[0] - rig_x(0.5)).abs() > 1e-6, "a lag must exist");
        // Pause without movement: no snap.
        let mut paused = ahead;
        paused.playing = false;
        let held = chase(Sport::Skierg, paused, state);
        assert_eq!(held.position, lagging);
        // Pause after a seek: snap to the rig.
        paused.moved = true;
        paused.focus_x = 12.0;
        let snapped = chase(Sport::Skierg, paused, held);
        assert!((snapped.position[0] - rig_x(12.0)).abs() < 1e-9);
        // A difference of more than 3 m also snaps.
        let mut far = paused;
        far.moved = false;
        far.focus_x = 40.0;
        let snapped_far = chase(Sport::Skierg, far, snapped);
        assert!((snapped_far.position[0] - rig_x(40.0)).abs() < 1e-9);
    }

    #[test]
    fn constants_match_the_web_source_when_the_reference_checkout_exists() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/rowplay/src/lib/replay/renderer3d.ts");
        let Ok(source) = std::fs::read_to_string(&path) else {
            eprintln!("skipping: {} not checked out", path.display());
            return;
        };
        for needle in [
            "rower: { back: 4.05, height: 1.78, ahead: 0.88, lateral: 2.16, aimY: 0.84 }",
            "skierg: { back: 3.15, height: 2.3, ahead: 0.9, lateral: 1.86, aimY: 1.14 }",
            "const speedFollow = Math.min(18, this.smoothedSpeed * 0.55);",
            "const positionRate = 8 + speedFollow;",
            "const aimRate = 6 + speedFollow * 0.65;",
            "this.camera.position.distanceToSquared(this.chase) > 9",
            "this.cameraAim.distanceToSquared(this.lookAt) > 1",
            "const narrow = this.camera.aspect < 1.25;",
            "? 5.4 + ghostPullback",
            "const ghostPullback = state.ghost ? 1.05 : 0;",
            "this.sport === \"rower\" ? (state.ghost ? 2.12 : 2.1) : state.ghost ? 1.38 : 1.2;",
            "const comparisonMargin = this.sport === \"rower\" ? 1.6 : 1.1;",
            "Math.tan(horizontalHalfFov) * 0.9",
            "Math.min(2.5, comparisonSpan * 0.16)",
        ] {
            assert!(
                source.contains(needle),
                "renderer3d.ts no longer contains {needle:?}"
            );
        }
        let fov_block = source
            .find("const BASE_CAMERA_FOV")
            .map(|at| &source[at..at + 400])
            .expect("BASE_CAMERA_FOV");
        assert!(
            fov_block.contains("rower: 40")
                && fov_block.contains("skierg: 42")
                && fov_block.contains("bike: 42"),
            "{fov_block}"
        );
        assert!(source.contains("const SPEED_CAMERA_FOV_GAIN = 2"));
    }

    #[test]
    fn ghost_pullback_and_midpoint_focus_engage_when_ghost_is_placed() {
        // BikeErg, aspect 1.5, ghost 6 m ahead along +x.
        let mut inp = input(true, 0.016, 0.0);
        inp.ghost_placement = Some((6.0, 30.0));
        inp.ghost_gap = 6.0;
        let state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
        let rig_bike = rig(Sport::Bike);
        // The midpoint (3, 30), not the live focus, sets the position. The
        // BikeErg camera is on the inside of the direction of travel (+x):
        // the lateral is -1.92 on z.
        let mid_x: f64 = 3.0;
        let mid_z: f64 = 30.0;
        let expected_lateral_x = 0.0;
        let expected_lateral_z = -rig_bike.lateral;
        let base_back = rig_bike.back + GHOST_PULLBACK;
        // The back is the base back minimum.
        let back = mid_x - state.position[0] + expected_lateral_x;
        assert!(back > base_back - 1e-9, "back {back} < base {base_back}");
        // comparisonSpan * 0.16 = 0.96, below the 2.5 limit.
        let expected_height = rig_bike.height + 6.0 * COMPARISON_HEIGHT_RATE;
        assert!(
            (state.position[1] - expected_height).abs() < 1e-9,
            "{}",
            state.position[1]
        );
        // The camera is on the -z side of the midpoint, inside the lap.
        assert!(
            (state.position[2] - (mid_z + expected_lateral_z - back * 0.0)).abs() < 1e-3,
            "{} vs mid+lateral_z={}",
            state.position[2],
            mid_z + expected_lateral_z
        );
        // The aim also follows the midpoint.
        assert!((state.aim[0] - (mid_x + rig_bike.ahead)).abs() < 1e-9);
        assert!((state.aim[2] - mid_z).abs() < 1e-9);
    }

    #[test]
    fn narrow_ghost_widens_the_pullback_scale_per_sport() {
        // Narrow aspect 1.0 with a ghost.
        let mut inp = input(true, 0.016, 0.0);
        inp.aspect = 1.0;
        inp.ghost_placement = Some((0.0, 30.0)); // Same lane as live (0 span).
        inp.ghost_gap = 0.0;
        let row = chase(Sport::Rower, inp, CameraState::new(Sport::Rower));
        // A ghost with zero span adds GHOST_PULLBACK but no
        // comparisonPullback.
        let expected_row_back =
            (rig(Sport::Rower).back + GHOST_PULLBACK) * ROWER_NARROW_GHOST_SCALE;
        assert!(
            (row.position[0] + expected_row_back).abs() < 1e-9,
            "{} vs {expected_row_back}",
            row.position[0]
        );
        let ski = chase(Sport::Skierg, inp, CameraState::new(Sport::Skierg));
        let rig_ski = rig(Sport::Skierg);
        let expected_ski_back = (rig_ski.back + GHOST_PULLBACK) * NARROW_GHOST_SCALE;
        // SkiErg narrow: the lateral also has the scale 0.68.
        let lateral = rig_ski.lateral * 0.68;
        let mid_z: f64 = 30.0;
        let mid_x: f64 = 0.0;
        let radial_len = mid_x.hypot(mid_z);
        let expected_ski_x = mid_x - expected_ski_back + mid_x / radial_len * lateral;
        assert!(
            (ski.position[0] - expected_ski_x).abs() < 1e-9,
            "{} vs {expected_ski_x}",
            ski.position[0]
        );
    }

    #[test]
    fn a_wide_pair_forces_comparison_pullback_from_the_horizontal_fov() {
        // A 200 m gap between live and ghost must keep the pair in view.
        // The SkiErg loop frames the pair at any distance.
        let mut inp = input(true, 0.016, 0.0);
        inp.focus_x = -100.0;
        inp.aspect = 1.5;
        inp.ghost_placement = Some((100.0, 30.0));
        let state = chase(Sport::Skierg, inp, CameraState::new(Sport::Skierg));
        let rig_ski = rig(Sport::Skierg);
        // At fov 42° and aspect 1.5, the horizontal half-tangent is
        // tan(atan(tan(21°)·1.5)) = 0.575. The necessary back is
        // (100 + 1.1) / (0.575·0.9) = 195.4 m, approximately.
        let vertical_half = (42.0f64).to_radians() * 0.5;
        let horiz_half = (vertical_half.tan() * 1.5).atan();
        let expected_required =
            (200.0f64 * 0.5 + COMPARISON_MARGIN_SPRINT) / (horiz_half.tan() * COMPARISON_FILL);
        let expected_base = rig_ski.back + GHOST_PULLBACK;
        let expected_back = expected_required.max(expected_base);
        // The height is at the 2.5 limit (200 * 0.16 = 32).
        let mid_x: f64 = 0.0;
        let mid_z: f64 = 30.0;
        let lateral = rig_ski.lateral;
        let radial_len = mid_x.hypot(mid_z);
        let lateral_x = mid_x / radial_len * lateral;
        assert!(
            (state.position[0] - (mid_x - expected_back + lateral_x)).abs() < 1e-6,
            "{} vs {}",
            state.position[0],
            mid_x - expected_back + lateral_x,
        );
        assert!(
            (state.position[1] - (rig_ski.height + COMPARISON_HEIGHT_CAP)).abs() < 1e-9,
            "height {} did not cap at {}",
            state.position[1],
            rig_ski.height + COMPARISON_HEIGHT_CAP
        );
        assert!(state.framing_ghost);
    }

    #[test]
    fn a_far_ghost_on_the_velodrome_leaves_the_camera_on_the_rider() {
        // The ghost on the opposite straight: 125 m along the lap. The
        // camera follows the rider alone, with no midpoint, no pullback
        // and no added height.
        let mut inp = input(true, 0.016, 0.0);
        inp.ghost_placement = Some((40.0, -30.0));
        inp.ghost_gap = 125.0;
        let state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
        let rig_bike = rig(Sport::Bike);
        assert!(!state.framing_ghost);
        // Focus (0, 30), tangent +x; the BikeErg lateral is to the inside
        // (-z here).
        assert!((state.position[0] + rig_bike.back).abs() < 1e-9);
        assert!((state.position[1] - rig_bike.height).abs() < 1e-9);
        assert!((state.position[2] - (30.0 - rig_bike.lateral)).abs() < 1e-9);
        assert!((state.aim[0] - rig_bike.ahead).abs() < 1e-9);
        assert!((state.aim[2] - 30.0).abs() < 1e-9);
    }

    #[test]
    fn the_velodrome_framing_holds_through_the_hysteresis_band() {
        let mut inp = input(true, 0.016, 0.0);
        inp.ghost_placement = Some((10.0, 30.0));
        inp.ghost_gap = 10.0;
        let mut state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
        assert!(state.framing_ghost, "engaged below the engage gap");
        // In the band between the two gaps: the framing holds.
        inp.ghost_gap = (GHOST_FRAME_ENGAGE + GHOST_FRAME_RELEASE) * 0.5;
        state = chase(Sport::Bike, inp, state);
        assert!(state.framing_ghost, "held through the band");
        // Past the release gap: the rider alone.
        inp.ghost_gap = GHOST_FRAME_RELEASE + 0.1;
        state = chase(Sport::Bike, inp, state);
        assert!(!state.framing_ghost, "released past the release gap");
        // Back in the band: not framed again until the engage gap.
        inp.ghost_gap = (GHOST_FRAME_ENGAGE + GHOST_FRAME_RELEASE) * 0.5;
        state = chase(Sport::Bike, inp, state);
        assert!(!state.framing_ghost, "the band does not re-engage");
        inp.ghost_gap = GHOST_FRAME_ENGAGE;
        state = chase(Sport::Bike, inp, state);
        assert!(state.framing_ghost, "re-engaged at the engage gap");
    }

    #[test]
    fn the_velodrome_pair_keeps_both_riders_in_the_picture() {
        use rowplay_geometry::course::{Course, Lane};
        let course = Course::for_sport(Sport::Bike);
        let place = |_: Sport, metres: f64, lane: Lane| course.place(metres, lane);
        // Asserts that every corner of the two rigs is in the picture, and
        // returns the lowest corner in normalised device coordinates.
        let lowest = |aspect: f64, lap: f64, gap: f64| {
            let live = place(Sport::Bike, lap, Lane::Live);
            let ghost = place(Sport::Bike, lap + gap, Lane::Ghost);
            let mut inp = input(false, 0.0, 0.0);
            inp.focus_x = live.x;
            inp.focus_z = live.z;
            inp.tangent_x = live.tx;
            inp.tangent_z = live.tz;
            inp.normal_x = live.nx;
            inp.normal_z = live.nz;
            inp.aspect = aspect;
            inp.ghost_placement = Some((ghost.x, ghost.z));
            inp.ghost_gap = f64::abs(gap);
            let state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
            assert!(state.framing_ghost);
            // The backend lifts the chase view with the live rig.
            let eye = state.position + DVec3::new(0.0, live.y, 0.0);
            let forward = (state.aim - state.position).normalize();
            let right = forward.cross(DVec3::Y).normalize();
            let up = right.cross(forward);
            let half = (state.fov.to_radians() * 0.5).tan();
            let mut lowest = f64::INFINITY;
            for rig in [live, ghost] {
                for (ahead, rise) in BIKE_PAIR_BOX {
                    let corner =
                        DVec3::new(rig.x + rig.tx * ahead, rig.y + rise, rig.z + rig.tz * ahead);
                    let to = corner - eye;
                    let depth = to.dot(forward);
                    let (x, y) = (
                        to.dot(right) / (depth * half * aspect),
                        to.dot(up) / (depth * half),
                    );
                    assert!(
                        depth > CLIP_NEAR && x.abs() <= 1.0 && y.abs() <= 1.0,
                        "aspect {aspect}, lap {lap}, gap {gap}: ({x:.2}, {y:.2})"
                    );
                    lowest = lowest.min(y);
                }
            }
            lowest
        };
        // The paused comparison at 250 m and 258 m on a viewport of aspect
        // 2: the horizontal fit alone puts the wheels of the live rider
        // below the picture. The camera moves back until they are at the
        // edge of the fill, and no farther.
        assert!((lowest(2.0, 250.0, 8.0) + COMPARISON_FILL).abs() < 1e-6);
        // The ghost ahead and behind within the engage gap, on the
        // straights and on the bends, on narrow and wide viewports.
        for aspect in [1.0, 1.5, 16.0 / 9.0, 2.0, 2.4] {
            for lap in [0.0, 40.0, 62.5, 100.0, 125.0, 165.0, 187.5, 230.0] {
                for gap in [-20.0, -8.0, -2.0, 2.0, 8.0, 14.0, 20.0] {
                    lowest(aspect, lap, gap);
                }
            }
        }
    }

    #[test]
    fn the_rower_camera_frames_the_ghost_only_while_it_is_close() {
        // The ghost is on the opposite side of the loop: the camera is the
        // camera of a rower without a ghost.
        let alone = chase(
            Sport::Rower,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Rower),
        );
        let mut inp = input(true, 0.016, 0.0);
        inp.ghost_placement = Some((0.0, -26.0));
        inp.ghost_gap = rowplay_geometry::course::Course::for_sport(Sport::Rower).gap(0.0, 500.0);
        let far = chase(Sport::Rower, inp, CameraState::new(Sport::Rower));
        assert!(!far.framing_ghost);
        assert_eq!((far.position, far.aim), (alone.position, alone.aim));
        // The same hysteresis as on the velodrome.
        inp.ghost_placement = Some((4.0, 26.0));
        let between = f64::midpoint(ROWER_GHOST_FRAME_ENGAGE, ROWER_GHOST_FRAME_RELEASE);
        let mut state = far;
        for (gap, framed) in [
            (between, false),
            (ROWER_GHOST_FRAME_ENGAGE, true),
            (between, true),
            (ROWER_GHOST_FRAME_RELEASE + 0.1, false),
            (between, false),
        ] {
            inp.ghost_gap = gap;
            state = chase(Sport::Rower, inp, state);
            assert_eq!(state.framing_ghost, framed, "gap {gap}");
        }
    }

    /// After the finish the live boat turns, and a ghost stopped on the
    /// finish line is near it on the water but far behind along the race:
    /// the camera follows the athlete alone, and frames the pair again
    /// only once the two are close along the route.
    #[test]
    fn the_rower_camera_drops_a_ghost_stopped_behind_on_the_route() {
        use rowplay_geometry::course::Course;
        let course = Course::for_sport(Sport::Rower);
        // Framed while close, then the ghost stops on the line.
        let mut state = CameraState::new(Sport::Rower);
        state.framing_ghost = true;
        let stopped = rowing_pair(&course, 2080.0, 2000.0, input(true, 0.016, 0.0));
        assert!(
            stopped.ghost_gap > ROWER_GHOST_FRAME_RELEASE,
            "{}",
            stopped.ghost_gap
        );
        let mut alone = stopped;
        alone.ghost_placement = None;
        let solo = chase(Sport::Rower, alone, state);
        state = chase(Sport::Rower, stopped, state);
        assert!(!state.framing_ghost);
        assert_eq!((state.position, state.aim), (solo.position, solo.aim));
        // Inside the release but outside the engage distance it stays alone.
        let near = rowing_pair(&course, 2015.0, 2000.0, input(true, 0.016, 0.0));
        assert!(
            near.ghost_gap > ROWER_GHOST_FRAME_ENGAGE && near.ghost_gap < ROWER_GHOST_FRAME_RELEASE
        );
        state = chase(Sport::Rower, near, state);
        assert!(!state.framing_ghost);
    }

    /// Returns the clip-space coordinates of a world point through a
    /// [`mirror_view`]. The camera axes come from the full cross products,
    /// not from the shorter forms in `mirror_view`.
    fn through_mirror(view: &[f64; MIRROR_VIEW_LEN], point: DVec3) -> DVec4 {
        let eye = DVec3::from_slice(&view[0..3]);
        let forward = (DVec3::from_slice(&view[3..6]) - eye).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);
        let offset = point - eye;
        let local = DVec4::new(offset.dot(right), offset.dot(up), -offset.dot(forward), 1.0);
        // The projection is row-major in the view.
        DMat4::from_cols_slice(&view[6..22]).transpose() * local
    }

    const CHASE_POSITION: DVec3 = DVec3::new(3.0, 2.4, 31.0);
    const CHASE_AIM: DVec3 = DVec3::new(-1.0, 0.6, 26.0);

    /// The inputs of the camera for the boats at two logged distances on
    /// the rowing circuit.
    fn rowing_pair(
        course: &rowplay_geometry::course::Course,
        metres: f64,
        rival: f64,
        mut pair: CameraInput,
    ) -> CameraInput {
        use rowplay_geometry::course::Lane;
        let live = course.place(metres, Lane::Live);
        let ghost = course.place(rival, Lane::Ghost);
        pair.focus_x = live.x;
        pair.focus_z = live.z;
        pair.tangent_x = live.tx;
        pair.tangent_z = live.tz;
        pair.normal_x = live.nx;
        pair.normal_z = live.nz;
        pair.ghost_placement = Some((ghost.x, ghost.z));
        pair.ghost_gap = course.gap(metres, rival);
        pair.water_behind = course.water_behind(metres);
        pair.along = metres;
        pair.metre = course.lane_scale(metres, Lane::Live);
        pair.ghost_tangent = (ghost.tx, ghost.tz);
        pair
    }

    /// The camera of the pair stays over the water that the boats use, on
    /// the whole circuit and on each viewport, and both shells stay in the
    /// picture while the camera frames them. On a portrait viewport at the
    /// start line the fit needs more water than the 100 m behind the line:
    /// the lens opens. The water is the open water of
    /// `tools/blender/export_environment.py`: 100 m behind the start line,
    /// 165 m after the finish line, 40 m to the left of the centreline and
    /// 50 m to its right.
    #[test]
    fn the_rowing_camera_stays_over_the_water() {
        use rowplay_geometry::course::{Course, Lane, ROWING_WATER};
        let course = Course::for_sport(Sport::Rower);
        let over_water = |camera: DVec3, what: &str| {
            let (along, across) = (camera.x + 2075.0, camera.z);
            assert!(
                (-ROWING_WATER.0 - 1e-9..=2000.0 + ROWING_WATER.1).contains(&along)
                    && (-40.0..=50.0).contains(&across),
                "{what}: camera at {along:.1} m, {across:.1} m across"
            );
        };
        let (mut widest, mut opened, mut framed_in_turn) = (0.0_f64, false, 0);
        // The start, the race lane, the finish, the turn after it (2,008 m
        // to 2,110 m), the return lane, the turn before the start and the
        // second lap.
        let places = [
            0.0, 3.0, 20.0, 80.0, 1000.0, 1990.0, 2000.0, 2003.0, 2030.0, 2060.0, 2100.0, 2130.0,
            3000.0, 4070.0, 4100.0, 4150.0, 4190.0, 5000.0,
        ];
        for aspect in [0.45, 0.6, 0.8, 1.0, 1.5, 16.0 / 9.0, 2.4] {
            for metres in places {
                for gap in [-18.0, -12.0, 0.0, 12.0, 18.0_f64] {
                    let rival = metres + gap;
                    if rival < 0.0 {
                        continue;
                    }
                    let mut pair = input(false, 0.0, 0.0);
                    pair.aspect = aspect;
                    let pair = rowing_pair(&course, metres, rival, pair);
                    let mut framing = CameraState::new(Sport::Rower);
                    framing.framing_ghost = true;
                    let framed = chase_on(Sport::Rower, pair, framing, course.lane_about(metres));
                    let what = format!("aspect {aspect}, {metres} m, gap {gap}");
                    over_water(framed.position, &what);
                    assert_eq!(
                        framed.framing_ghost,
                        pair.ghost_gap <= ROWER_GHOST_FRAME_RELEASE,
                        "{what}"
                    );
                    if !framed.framing_ghost {
                        continue;
                    }
                    let live = course.place(metres, Lane::Live);
                    let ghost = course.place(rival, Lane::Ghost);
                    framed_in_turn += u32::from(live.tx.abs() < 0.99);
                    opened |= framed.fov > 20.0 + 1e-9;
                    widest = widest.max(framed.fov);
                    let half = (framed.fov.to_radians() * 0.5).tan() * aspect;
                    let forward = (framed.aim - framed.position).normalize();
                    let right = forward.cross(DVec3::Y).normalize();
                    for boat in [live, ghost] {
                        for end in [-3.9, 3.9] {
                            let to =
                                DVec3::new(boat.x + boat.tx * end, 0.1, boat.z + boat.tz * end)
                                    - framed.position;
                            assert!(
                                (to.dot(right) / to.dot(forward)).abs() < half,
                                "{what}, end {end}"
                            );
                        }
                    }
                }
            }
        }
        assert!(opened, "no viewport needs the wider lens");
        assert!(framed_in_turn > 0, "no pair in a turn");
        // At the start line the widest lens is 31.8°, on a viewport of
        // aspect 0.45 with the ghost 18 m ahead. In the turn after the
        // finish it is 37.8°, on that viewport with the ghost 12 m ahead:
        // less than the 42° of the other sports.
        assert!(widest < base_fov(Sport::Bike), "{widest}");

        // The lag of a playing camera does not take it off the water: two
        // boats that leave the start line at 5 m/s and row a lap and a
        // half, at eight times the speed, on a portrait viewport.
        let mut state = CameraState::new(Sport::Rower);
        state.framing_ghost = true;
        let mut metres = 0.0;
        while metres < 6500.0 {
            let mut pair = input(true, 1.0 / 60.0, 5.0);
            pair.aspect = 0.45;
            pair.playback_rate = 8.0;
            let pair = rowing_pair(&course, metres, metres, pair);
            state = chase_on(Sport::Rower, pair, state, course.lane_about(metres));
            over_water(state.position, &format!("playing at {metres} m"));
            metres += 8.0 * 5.0 / 60.0;
        }
    }

    /// The lag of the camera is along the lane. Behind a rider in a bend of
    /// the velodrome, the camera of [`chase_on`] keeps its distance from
    /// the measuring line at each playback rate. The camera of [`chase`],
    /// with its lag in the scene, is more than 0.5 m off that distance.
    #[test]
    fn the_camera_follows_a_bend_and_does_not_cut_it() {
        use rowplay_geometry::course::{Course, Lane};
        let course = Course::for_sport(Sport::Bike);
        // The distance of a point from the lane of the live rider, to the
        // right of the direction of travel, at the nearest of its metres.
        let from_lane = |point: DVec3, near: f64| {
            let mut best = (f64::INFINITY, 0.0);
            for step in -400..=400 {
                let at = course.place(near + f64::from(step) * 0.05, Lane::Live);
                let (x, z) = (point.x - at.x, point.z - at.z);
                if x.hypot(z) < best.0 {
                    best = (x.hypot(z), x * at.nx + z * at.nz);
                }
            }
            best.1
        };
        let speed = 11.0;
        let mut on_lane = [0.0_f64; 2];
        let mut in_scene = [0.0_f64; 2];
        for (rate, slot) in [(1.0, 0), (4.0, 1)] {
            let mut lane_state = CameraState::new(Sport::Bike);
            let mut scene_state = CameraState::new(Sport::Bike);
            let mut metres = 0.0;
            // Two laps: the second one is the measurement.
            while metres < 500.0 {
                let live = course.place(metres, Lane::Live);
                let mut frame = input(true, 1.0 / 60.0, speed);
                frame.playback_rate = rate;
                frame.focus_x = live.x;
                frame.focus_z = live.z;
                frame.tangent_x = live.tx;
                frame.tangent_z = live.tz;
                frame.normal_x = live.nx;
                frame.normal_z = live.nz;
                frame.along = metres;
                frame.metre = course.lane_scale(metres, Lane::Live);
                lane_state = chase_on(Sport::Bike, frame, lane_state, course.lane_about(metres));
                scene_state = chase(Sport::Bike, frame, scene_state);
                if metres > 250.0 {
                    // The camera of the rig is 1.4 m to the inside.
                    let rig = rig(Sport::Bike);
                    let near = metres - rig.back;
                    on_lane[slot] = on_lane[slot]
                        .max((from_lane(lane_state.position, near) + rig.lateral).abs());
                    in_scene[slot] = in_scene[slot]
                        .max((from_lane(scene_state.position, near) + rig.lateral).abs());
                }
                metres += rate * speed / 60.0;
            }
        }
        // Along the lane: the camera is 1.4 m inside the line within 1 cm.
        assert!(on_lane[0] < 0.01 && on_lane[1] < 0.01, "{on_lane:?}");
        // In the scene: it is 0.67 m and 0.63 m off its place in the bends.
        // Its target is on the tangent 5.4 m behind the rider, which is
        // 0.6 m outside a bend of 25 m, and its lag is a chord of the bend.
        // The lag is no longer at four times the speed, because the rate of
        // the damping increases with the speed of the playback.
        assert!(in_scene[0] > 0.5 && in_scene[1] > 0.5, "{in_scene:?}");
    }

    /// The place of `point` in the picture of `state` at `aspect`: its
    /// depth (m), and its `x` in the picture, from −1 at the left edge to 1
    /// at the right one.
    fn across_picture(state: &CameraState, aspect: f64, point: DVec3) -> (f64, f64) {
        let forward = (state.aim - state.position).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        let to = point - state.position;
        let depth = to.dot(forward);
        let half = (state.fov.to_radians() * 0.5).tan();
        (depth, to.dot(right) / (depth * half * aspect))
    }

    /// The pair of the SkiErg has no gate. With the ghost on the far side
    /// of the loop, the camera stands back from the midpoint of the pair on
    /// a straight line, and the two athletes are in the picture. Back along
    /// the lane, the camera is a third of the way round the loop.
    #[test]
    fn the_skierg_pair_on_the_far_side_of_the_loop_is_in_the_picture() {
        use rowplay_geometry::course::{Course, Lane};
        let course = Course::for_sport(Sport::Skierg);
        for (metres, rival) in [
            (1000.0, 1500.0),
            (1000.0, 1250.0),
            (1000.0, 1125.0),
            (1000.0, 1375.0),
            (1000.0, 1750.0),
            (300.0, 290.0),
            (40.0, 2040.0),
        ] {
            for aspect in [0.6, 1.5, 2.2] {
                let live = course.place(metres, Lane::Live);
                let ghost = course.place(rival, Lane::Ghost);
                let mut frame = input(true, 1.0 / 60.0, 3.0);
                frame.aspect = aspect;
                frame.focus_x = live.x;
                frame.focus_z = live.z;
                frame.tangent_x = live.tx;
                frame.tangent_z = live.tz;
                frame.normal_x = live.nx;
                frame.normal_z = live.nz;
                frame.ghost_placement = Some((ghost.x, ghost.z));
                frame.ghost_gap = course.gap(metres, rival);
                frame.ghost_tangent = (ghost.tx, ghost.tz);
                frame.along = metres;
                frame.metre = course.lane_scale(metres, Lane::Live);
                let mut state = CameraState::new(Sport::Skierg);
                // The first frame, and frames of playback after it.
                for _ in 0..3 {
                    state = chase_on(Sport::Skierg, frame, state, course.lane_about(metres));
                    assert!(state.framing_ghost);
                    for at in [live, ghost] {
                        let (depth, x) =
                            across_picture(&state, aspect, DVec3::new(at.x, 0.9, at.z));
                        assert!(
                            depth > CLIP_NEAR && x.abs() <= 1.0,
                            "{metres} m and {rival} m at {aspect}: depth {depth:.1}, x {x:.2}"
                        );
                    }
                }
            }
        }
    }

    /// In a turn of the rowing circuit the camera of a boat with no ghost
    /// is on the turn behind it and sees the shell from the side: the lens
    /// opens until the two ends of the shell are in the picture. On a
    /// straight the lens is that of the rig.
    #[test]
    fn the_shell_of_a_solo_boat_is_in_the_picture_in_a_turn() {
        use rowplay_geometry::course::{Course, Lane};
        let course = Course::for_sport(Sport::Rower);
        let solo = |metres: f64, aspect: f64| {
            let live = course.place(metres, Lane::Live);
            let mut frame = input(true, 1.0 / 60.0, 3.0);
            frame.aspect = aspect;
            frame.focus_x = live.x;
            frame.focus_z = live.z;
            frame.tangent_x = live.tx;
            frame.tangent_z = live.tz;
            frame.normal_x = live.nx;
            frame.normal_z = live.nz;
            frame.water_behind = course.water_behind(metres);
            frame.along = metres;
            frame.metre = course.lane_scale(metres, Lane::Live);
            let on_lane = chase_on(
                Sport::Rower,
                frame,
                CameraState::new(Sport::Rower),
                course.lane_about(metres),
            );
            (
                live,
                on_lane,
                chase(Sport::Rower, frame, CameraState::new(Sport::Rower)),
            )
        };
        for aspect in [0.6, 1.5, 2.2] {
            // On the straights the lens is that of the rig on a line.
            for metres in [200.0, 1000.0, 1900.0, 2600.0, 3500.0] {
                let (_, on_lane, on_line) = solo(metres, aspect);
                assert_eq!(on_lane.fov, on_line.fov, "{metres} m at {aspect}");
            }
            // In the two turns the ends of the shell are in the picture.
            let mut widest: f64 = 0.0;
            let mut metres = 2000.0;
            while metres < 4400.0 {
                let (live, state, _) = solo(metres, aspect);
                for end in [-SHELL_HALF, SHELL_HALF] {
                    let point = DVec3::new(live.x + live.tx * end, 0.0, live.z + live.tz * end);
                    let (depth, x) = across_picture(&state, aspect, point);
                    assert!(
                        depth > CLIP_NEAR && x.abs() <= 1.0,
                        "{metres} m at {aspect}: depth {depth:.1}, x {x:.2}"
                    );
                }
                widest = widest.max(state.fov);
                metres += 5.0;
            }
            // A picture of 2.2 to 1 has the shell in it with no change.
            if aspect <= 1.5 {
                assert!(widest > base_fov(Sport::Rower) + 1.0, "{aspect}: {widest}");
            }
        }
    }

    /// The mirror pose is the camera pose with a negative height.
    #[test]
    fn the_mirror_view_is_the_camera_reflected_in_the_water() {
        let view = mirror_view(CHASE_POSITION, CHASE_AIM, 42.0, 1.5);
        assert_eq!(view[..3], [3.0, -2.4, 31.0]);
        assert_eq!(view[3..6], [-1.0, -0.6, 26.0]);
    }

    /// A point on the water has depth -1, a point above it is in the
    /// frustum, and a point below it is before the near plane.
    #[test]
    fn the_mirror_view_clips_at_the_water() {
        let view = mirror_view(CHASE_POSITION, CHASE_AIM, 42.0, 1.5);
        for (x, z) in [(-1.0, 26.0), (-8.0, 12.0), (5.0, 20.0), (-40.0, -90.0)] {
            let on = through_mirror(&view, DVec3::new(x, 0.0, z));
            assert!(on[3] > 0.0, "the point is in front of the camera");
            assert!(
                (on[2] / on[3] + 1.0).abs() < 1e-9,
                "water at ({x}, {z}): {on:?}"
            );
            let above = through_mirror(&view, DVec3::new(x, 0.4, z));
            assert!(above[2] / above[3] > -1.0, "above the water at ({x}, {z})");
            assert!(
                above[2] / above[3] < 1.0,
                "inside the far plane at ({x}, {z})"
            );
            let under = through_mirror(&view, DVec3::new(x, -0.2, z));
            assert!(under[2] / under[3] < -1.0, "under the water at ({x}, {z})");
        }
    }

    /// Only the depth row is different from the ordinary projection. The
    /// expected rows are 1 / (aspect * tan(21 deg)) and 1 / tan(21 deg).
    #[test]
    fn the_mirror_view_keeps_the_perspective() {
        let view = mirror_view(CHASE_POSITION, CHASE_AIM, 42.0, 1.5);
        let tangent = 21.0_f64.to_radians().tan();
        let expected_x = [1.0 / (1.5 * tangent), 0.0, 0.0, 0.0];
        let expected_y = [0.0, 1.0 / tangent, 0.0, 0.0];
        for col in 0..4 {
            assert!((view[6 + col] - expected_x[col]).abs() < 1e-12);
            assert!((view[10 + col] - expected_y[col]).abs() < 1e-12);
        }
        assert_eq!(view[18..22], [0.0, 0.0, -1.0, 0.0]);
    }

    /// Without a water plane, the depth row is (0, 0, -(f + n) / (f - n),
    /// -2fn / (f - n)) for n = 0.1 and f = 3000.
    #[test]
    fn the_mirror_view_falls_back_to_the_ordinary_projection() {
        let ordinary = [0.0, 0.0, -3000.1 / 2999.9, -600.0 / 2999.9];
        let cases = [
            mirror_view(DVec3::new(3.0, 0.0, 31.0), CHASE_AIM, 42.0, 1.5),
            mirror_view(DVec3::new(3.0, -1.0, 31.0), CHASE_AIM, 42.0, 1.5),
            mirror_view(
                DVec3::new(3.0, 2.4, 31.0),
                DVec3::new(3.0, 0.0, 31.0),
                42.0,
                1.5,
            ),
        ];
        for view in cases {
            for col in 0..4 {
                assert!((view[14 + col] - ordinary[col]).abs() < 1e-12, "{view:?}");
            }
        }
        let odd = mirror_view(CHASE_POSITION, CHASE_AIM, 42.0, f64::NAN);
        assert!(odd.iter().all(|value| value.is_finite()));
    }
}
