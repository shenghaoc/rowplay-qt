// SPDX-License-Identifier: GPL-3.0-or-later
//! The chase camera, with the ghost-comparison framing. The close-up uses
//! `closeup_camera_view`. Rust does the mathematics in `tick`, and QML only
//! assigns the results. [`mirror_view`] is the second camera of the rowing
//! water. The damping uses [`rowplay_core::replay::motion::damp_factor`],
//! thus it does not depend on the frame rate. The test
//! `constants_match_the_web_source_when_the_reference_checkout_exists` pins
//! the constants.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion::damp_factor;

/// Chase framing of one sport in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseRig {
    /// Distance behind the focus along the tangent.
    pub back: f64,
    /// Camera height.
    pub height: f64,
    /// Distance of the aim point ahead of the focus.
    pub ahead: f64,
    /// Lateral offset along the radial direction of the loop.
    pub lateral: f64,
    /// Aim height.
    pub aim_y: f64,
}

/// Returns the chase framing of a sport.
#[must_use]
pub fn rig(sport: Sport) -> ChaseRig {
    match sport {
        Sport::Rower => ChaseRig {
            back: 4.05,
            height: 1.78,
            ahead: 0.88,
            lateral: 2.16,
            aim_y: 0.84,
        },
        Sport::Skierg => ChaseRig {
            back: 3.15,
            height: 2.3,
            ahead: 0.9,
            lateral: 1.86,
            aim_y: 1.14,
        },
        Sport::Bike => ChaseRig {
            back: 3.12,
            height: 1.96,
            ahead: 0.58,
            lateral: 1.92,
            aim_y: 0.92,
        },
    }
}

/// Returns the base vertical field of view of a sport in degrees.
#[must_use]
pub(crate) fn base_fov(sport: Sport) -> f64 {
    match sport {
        Sport::Rower => 40.0,
        Sport::Skierg | Sport::Bike => 42.0,
    }
}

/// Added field of view at full speed in degrees.
pub(crate) const SPEED_CAMERA_FOV_GAIN: f64 = 2.0;
/// The desktop RowErg back distance for the 7.8 m shell.
pub(crate) const ROWER_DESKTOP_BACK: f64 = 5.4;
/// A viewport with a smaller aspect is narrow.
pub(crate) const NARROW_ASPECT: f64 = 1.25;
/// Added back distance with a ghost.
pub(crate) const GHOST_PULLBACK: f64 = 1.05;
/// Narrow back multiplier for the rower with a ghost (2.1 without).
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
    /// Metres that the live athlete moved after the previous frame. A seek
    /// gives a negative or very large value.
    pub advanced: f64,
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
    /// back until the pair is in the horizontal FOV.
    pub ghost_placement: Option<(f64, f64)>,
}

/// The camera state. Pass the state of the previous frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraState {
    /// Camera position in metres.
    pub position: [f64; 3],
    /// Aim point in metres (QML calls `lookAt` with it).
    pub aim: [f64; 3],
    /// Vertical field of view in degrees.
    pub fov: f64,
    /// Smoothed live speed in m/s.
    pub smoothed_speed: f64,
    /// `true` after the first frame.
    pub initialised: bool,
    /// The last layout mode. A change makes the camera snap.
    pub layout_mode: u8,
}

impl CameraState {
    /// Returns the state before the first frame.
    #[must_use]
    pub fn new(sport: Sport) -> Self {
        CameraState {
            position: [0.0; 3],
            aim: [0.0; 3],
            fov: base_fov(sport),
            smoothed_speed: 0.0,
            initialised: false,
            layout_mode: 0,
        }
    }
}

/// Moves the chase camera by one frame and returns the new state.
#[must_use]
pub fn chase(sport: Sport, input: CameraInput, prev: CameraState) -> CameraState {
    let base = base_fov(sport);
    let dt = if input.dt.is_finite() { input.dt } else { 0.0 };
    let advanced = if input.advanced.is_finite() {
        input.advanced
    } else {
        0.0
    };

    // The field of view increases with the speed. The estimate ignores a
    // jump as large as a seek. Reduced motion keeps the base FOV.
    let mut smoothed = prev.smoothed_speed;
    let mut fov = prev.fov;
    if input.reduce_motion {
        smoothed = 0.0;
        fov = base;
    } else {
        if dt > 0.0 && advanced >= 0.0 && advanced < dt * 120.0 {
            let inst = if advanced > 0.0 {
                (advanced / dt).min(40.0)
            } else {
                0.0
            };
            smoothed += (inst - smoothed) * damp_factor(3.0, dt);
        }
        let fov_target = base + ((smoothed - 3.0) / 6.0).clamp(0.0, 1.0) * SPEED_CAMERA_FOV_GAIN;
        let blend = if prev.initialised {
            damp_factor(2.5, dt)
        } else {
            1.0
        };
        fov += (fov_target - fov) * blend;
    }

    // A narrow stage and a ghost move the camera back. With a ghost, the
    // focus is the midpoint of the pair.
    let rig = rig(sport);
    let narrow = input.aspect < NARROW_ASPECT;
    let rower = sport == Sport::Rower;
    let ghost = input.ghost_placement;
    let ghost_pullback = if ghost.is_some() { GHOST_PULLBACK } else { 0.0 };
    let narrow_scale = if rower {
        if ghost.is_some() {
            ROWER_NARROW_GHOST_SCALE
        } else {
            2.1
        }
    } else if ghost.is_some() {
        NARROW_GHOST_SCALE
    } else {
        1.2
    };
    let base_back = if input.reduce_motion {
        (if rower { 6.2 } else { rig.back + 0.8 }) + ghost_pullback
    } else if narrow {
        (rig.back + ghost_pullback) * narrow_scale
    } else if rower {
        ROWER_DESKTOP_BACK + ghost_pullback
    } else {
        rig.back + ghost_pullback
    };
    let base_height = if input.reduce_motion {
        rig.height + 0.7
    } else {
        rig.height + if narrow { 0.3 } else { 0.0 }
    };
    let lateral = rig.lateral
        * if narrow && sport == Sport::Skierg {
            0.68
        } else {
            1.0
        };
    let ahead = rig.ahead;

    let (fx, fz) = (input.focus_x, input.focus_z);
    let (focus_x, focus_z, comparison_span) = match ghost {
        Some((gx, gz)) => ((fx + gx) * 0.5, (fz + gz) * 0.5, (fx - gx).hypot(fz - gz)),
        None => (fx, fz, 0.0),
    };
    // With a ghost, the back increases until the pair and its margin fill
    // `COMPARISON_FILL` of the horizontal half-tangent. This is correct up
    // to the largest chord of the 1 km loop.
    let vertical_half_fov = fov.to_radians() * 0.5;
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

    let tangent_len = input.tangent_x.hypot(input.tangent_z).max(1e-6);
    let (tx, tz) = (input.tangent_x / tangent_len, input.tangent_z / tangent_len);
    let focus_radius = focus_x.hypot(focus_z).max(1e-6);
    let (rx, rz) = (focus_x / focus_radius, focus_z / focus_radius);
    let chase = [
        focus_x - tx * back + rx * lateral,
        height,
        focus_z - tz * back + rz * lateral,
    ];
    let look_at = [focus_x + tx * ahead, rig.aim_y, focus_z + tz * ahead];

    let layout_mode =
        u8::from(narrow) | (u8::from(input.reduce_motion) << 1) | (u8::from(ghost.is_some()) << 2);
    let layout_changed = layout_mode != prev.layout_mode;

    let mut next = CameraState {
        position: prev.position,
        aim: prev.aim,
        fov,
        smoothed_speed: smoothed,
        initialised: true,
        layout_mode,
    };
    if !prev.initialised || (input.playing && input.reduce_motion) {
        // First frame, or reduced motion during playback: no lag.
        next.position = chase;
        next.aim = look_at;
    } else if input.playing {
        // The aim rate is lower than the position rate, so that the curve
        // of the course does not snap the horizon.
        let speed_follow = (smoothed * 0.55).min(18.0);
        let position_rate = 8.0 + speed_follow;
        let aim_rate = 6.0 + speed_follow * 0.65;
        let fp = damp_factor(position_rate, dt);
        let fa = damp_factor(aim_rate, dt);
        for i in 0..3 {
            next.position[i] = prev.position[i] + (chase[i] - prev.position[i]) * fp;
            next.aim[i] = prev.aim[i] + (look_at[i] - prev.aim[i]) * fa;
        }
    } else if advanced != 0.0 || layout_changed || distance_squared(prev.position, chase) > 9.0 {
        // A paused scene renders on demand. Snap only when the target jumps
        // (seek, workout change). The small lag from the pause stays, which
        // prevents a visible jump.
        next.position = chase;
        next.aim = look_at;
    } else if distance_squared(prev.aim, look_at) > 1.0 {
        next.aim = look_at;
    }
    for value in next.position.iter_mut().chain(next.aim.iter_mut()) {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
    if !next.fov.is_finite() {
        next.fov = base;
    }
    next
}

fn distance_squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// Near clip plane of the scene camera in metres (`ReplayScene.qml`).
pub(crate) const CLIP_NEAR: f64 = 0.1;
/// Far clip plane of the scene camera in metres (`ReplayScene.qml`).
pub(crate) const CLIP_FAR: f64 = 1000.0;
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
    position: [f64; 3],
    aim: [f64; 3],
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

    fn input(playing: bool, dt: f64, advanced: f64) -> CameraInput {
        CameraInput {
            focus_x: 0.0,
            focus_z: 30.0,
            tangent_x: 1.0,
            tangent_z: 0.0,
            advanced,
            dt,
            playing,
            aspect: 1.5,
            reduce_motion: false,
            ghost_placement: None,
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
    fn the_desktop_rower_pulls_back_to_five_point_four_metres() {
        let state = chase(
            Sport::Rower,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Rower),
        );
        assert!((state.position[0] + ROWER_DESKTOP_BACK).abs() < 1e-9);
        let mut narrow = input(true, 0.016, 0.0);
        narrow.aspect = 1.0;
        let narrow_state = chase(Sport::Rower, narrow, CameraState::new(Sport::Rower));
        assert!((narrow_state.position[0] + 4.05 * 2.1).abs() < 1e-9);
        assert!((narrow_state.position[1] - (1.78 + 0.3)).abs() < 1e-9);
    }

    #[test]
    fn playing_damps_toward_the_target_with_the_web_rates() {
        let mut state = chase(
            Sport::Bike,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Bike),
        );
        // The focus moves 2 m ahead and the camera follows exponentially.
        let mut moved = input(true, 0.1, 0.5);
        moved.focus_x = 2.0;
        let target_x = 2.0 - 3.12 + 2.0 / 2.0_f64.hypot(30.0) * 1.92;
        let before = state.position[0];
        state = chase(Sport::Bike, moved, state);
        let smoothed = 5.0 * damp_factor(3.0, 0.1);
        let expected =
            before + (target_x - before) * damp_factor(8.0 + (smoothed * 0.55).min(18.0), 0.1);
        assert!(
            (state.position[0] - expected).abs() < 1e-9,
            "{} vs {expected}",
            state.position[0]
        );
        assert!(state.position[0] > before && state.position[0] < target_x);
        // The aim rate is lower than the position rate.
        let aim_before = 0.58;
        let aim_target = 2.58;
        assert!(state.aim[0] > aim_before && state.aim[0] < aim_target);
        let position_progress = (state.position[0] - before) / (target_x - before);
        let aim_progress = (state.aim[0] - aim_before) / (aim_target - aim_before);
        assert!(aim_progress < position_progress);
    }

    #[test]
    fn the_lens_breathes_with_speed_and_stays_flat_under_reduced_motion() {
        let mut state = chase(
            Sport::Rower,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Rower),
        );
        for _ in 0..600 {
            state = chase(Sport::Rower, input(true, 0.016, 0.016 * 6.0), state);
        }
        assert!(state.smoothed_speed > 5.9 && state.smoothed_speed <= 6.0);
        assert!(state.fov > 40.9 && state.fov <= 42.0, "{}", state.fov);
        let mut reduced = input(true, 0.016, 0.1);
        reduced.reduce_motion = true;
        let state = chase(Sport::Rower, reduced, state);
        assert_eq!(state.fov, 40.0);
        assert_eq!(state.smoothed_speed, 0.0);
        assert!((state.position[0] + 6.2).abs() < 1e-9, "reduced rower back");
        assert!((state.position[1] - (1.78 + 0.7)).abs() < 1e-9);
    }

    #[test]
    fn paused_frames_keep_the_trailing_lag_but_snap_on_a_seek() {
        let mut state = chase(
            Sport::Skierg,
            input(true, 0.016, 0.0),
            CameraState::new(Sport::Skierg),
        );
        // Play one frame with the focus ahead, to make a lag.
        let rig_x = |focus_x: f64| focus_x - 3.15 + focus_x / focus_x.hypot(30.0) * 1.86;
        let mut ahead = input(true, 0.016, 0.1);
        ahead.focus_x = 0.5;
        state = chase(Sport::Skierg, ahead, state);
        let lagging = state.position;
        assert!((lagging[0] - rig_x(0.5)).abs() > 1e-6, "a lag must exist");
        // Pause without movement: no snap.
        let mut paused = ahead;
        paused.playing = false;
        paused.advanced = 0.0;
        let held = chase(Sport::Skierg, paused, state);
        assert_eq!(held.position, lagging);
        // Pause after a seek: snap to the rig.
        paused.advanced = 250.0;
        paused.focus_x = 12.0;
        let snapped = chase(Sport::Skierg, paused, held);
        assert!((snapped.position[0] - rig_x(12.0)).abs() < 1e-9);
        // A difference of more than 3 m also snaps.
        let mut far = paused;
        far.advanced = 0.0;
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
            "bike: { back: 3.12, height: 1.96, ahead: 0.58, lateral: 1.92, aimY: 0.92 }",
            "const speedFollow = Math.min(18, this.smoothedSpeed * 0.55);",
            "const positionRate = 8 + speedFollow;",
            "const aimRate = 6 + speedFollow * 0.65;",
            "this.smoothedSpeed += (inst - this.smoothedSpeed) * dampFactor(3, dt);",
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
        let state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
        let rig_bike = rig(Sport::Bike);
        // The midpoint (3, 30), not the live focus, sets the position. The
        // radial is approximately (0.0995, 0.9950), thus the lateral adds
        // 0.191 on x and 1.910 on z.
        let mid_x: f64 = 3.0;
        let mid_z: f64 = 30.0;
        let radial_len = mid_x.hypot(mid_z);
        let expected_lateral_x = mid_x / radial_len * rig_bike.lateral;
        let expected_lateral_z = mid_z / radial_len * rig_bike.lateral;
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
        // The camera is on the +z side of the midpoint.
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
        let row = chase(Sport::Rower, inp, CameraState::new(Sport::Rower));
        // A ghost with zero span adds GHOST_PULLBACK but no
        // comparisonPullback.
        let rig_row = rig(Sport::Rower);
        let expected_row_back = (rig_row.back + GHOST_PULLBACK) * ROWER_NARROW_GHOST_SCALE;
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
        let mut inp = input(true, 0.016, 0.0);
        inp.focus_x = -100.0;
        inp.aspect = 1.5;
        inp.ghost_placement = Some((100.0, 30.0));
        let state = chase(Sport::Bike, inp, CameraState::new(Sport::Bike));
        let rig_bike = rig(Sport::Bike);
        // At fov 42° and aspect 1.5, the horizontal half-tangent is
        // tan(atan(tan(21°)·1.5)) = 0.575. The necessary back is
        // (100 + 1.1) / (0.575·0.9) = 195.4 m, approximately.
        let vertical_half = (42.0f64).to_radians() * 0.5;
        let horiz_half = (vertical_half.tan() * 1.5).atan();
        let expected_required =
            (200.0f64 * 0.5 + COMPARISON_MARGIN_SPRINT) / (horiz_half.tan() * COMPARISON_FILL);
        let expected_base = rig_bike.back + GHOST_PULLBACK;
        let expected_back = expected_required.max(expected_base);
        // The height is at the 2.5 limit (200 * 0.16 = 32).
        let mid_x: f64 = 0.0;
        let mid_z: f64 = 30.0;
        let lateral = rig_bike.lateral;
        let radial_len = mid_x.hypot(mid_z);
        let lateral_x = mid_x / radial_len * lateral;
        assert!(
            (state.position[0] - (mid_x - expected_back + lateral_x)).abs() < 1e-6,
            "{} vs {}",
            state.position[0],
            mid_x - expected_back + lateral_x,
        );
        assert!(
            (state.position[1] - (rig_bike.height + COMPARISON_HEIGHT_CAP)).abs() < 1e-9,
            "height {} did not cap at {}",
            state.position[1],
            rig_bike.height + COMPARISON_HEIGHT_CAP
        );
    }

    /// Returns the clip-space coordinates of a world point through a
    /// [`mirror_view`]. The camera axes come from the full cross products,
    /// not from the shorter forms in `mirror_view`.
    fn through_mirror(view: &[f64; MIRROR_VIEW_LEN], point: [f64; 3]) -> [f64; 4] {
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let unit = |v: [f64; 3]| {
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            [v[0] / n, v[1] / n, v[2] / n]
        };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let eye = [view[0], view[1], view[2]];
        let forward = unit([view[3] - eye[0], view[4] - eye[1], view[5] - eye[2]]);
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let offset = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        let local = [
            dot(offset, right),
            dot(offset, up),
            -dot(offset, forward),
            1.0,
        ];
        let mut clip = [0.0; 4];
        for (row, value) in clip.iter_mut().enumerate() {
            *value = (0..4).map(|col| view[6 + row * 4 + col] * local[col]).sum();
        }
        clip
    }

    const CHASE_POSITION: [f64; 3] = [3.0, 2.4, 31.0];
    const CHASE_AIM: [f64; 3] = [-1.0, 0.6, 26.0];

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
            let on = through_mirror(&view, [x, 0.0, z]);
            assert!(on[3] > 0.0, "the point is in front of the camera");
            assert!(
                (on[2] / on[3] + 1.0).abs() < 1e-9,
                "water at ({x}, {z}): {on:?}"
            );
            let above = through_mirror(&view, [x, 0.4, z]);
            assert!(above[2] / above[3] > -1.0, "above the water at ({x}, {z})");
            assert!(
                above[2] / above[3] < 1.0,
                "inside the far plane at ({x}, {z})"
            );
            let under = through_mirror(&view, [x, -0.2, z]);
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
    /// -2fn / (f - n)) for n = 0.1 and f = 1000.
    #[test]
    fn the_mirror_view_falls_back_to_the_ordinary_projection() {
        let ordinary = [0.0, 0.0, -1000.1 / 999.9, -200.0 / 999.9];
        let cases = [
            mirror_view([3.0, 0.0, 31.0], CHASE_AIM, 42.0, 1.5),
            mirror_view([3.0, -1.0, 31.0], CHASE_AIM, 42.0, 1.5),
            mirror_view([3.0, 2.4, 31.0], [3.0, 0.0, 31.0], 42.0, 1.5),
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
