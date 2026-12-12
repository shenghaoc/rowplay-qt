// SPDX-License-Identifier: GPL-3.0-or-later
//! Equipment contract of the rowing shell: contact landmarks and
//! closed-chain solves.
//!
//! Geometry only, no Qt, no I/O. The shell (`tools/blender/shell.py`) owns
//! the floor, footboard and shoes. The foot target is
//! `pose::geometry::ROW_FOOT`.

/// Rubber radius of the scull handle (m). The grip closes on it.
pub const SCULL_GRIP_RADIUS: f64 = 0.023;
/// Scull handle length (m).
pub const SCULL_GRIP_LENGTH: f64 = 0.32;
/// Palm anchor, inboard of the thumb stop (m).
pub const SCULL_GRIP_ANCHOR_FROM_END: f64 = 0.04;
/// Thumb opposition on the scull handle (rad, thumb-root bone frame).
pub const SCULL_THUMB_OPPOSE: f64 = 0.3;
/// Crest of the seat pad above the waterline at rest (m).
///
/// The rig origin is on the waterline, and the hull floats in equilibrium
/// (`tools/blender/shell.py`) with the 14 kg boat and the 88.8 kg athlete
/// (Busta et al. 2023, heavyweight men, scaled to this stature). The hull
/// is the 7.8 m Falcon single, 0.2225 m deep, draught 0.1470 m, with the
/// finest bottom that holds the feet (`shell.py` `FULLNESS`). The sheer is
/// 0.040 m below the crest, thus the legs clear the gunwales. The crest is
/// 0.2225 − 0.1470 + 0.040 = 0.1155 m.
///
/// World Rowing (Intermediate Rigging, Figure 1) gives a seat 5 cm and a
/// swivel 22 cm above the water. Here: 0.1055 m and 0.2755 m. Tracked in
/// #259.
pub const SEAT_TOP: f64 = 0.1155;
/// Hull length (m): the 7.8 m Falcon single, centred on the rig origin.
pub const HULL_LENGTH: f64 = 7.8;
/// Hull stern on the rig z axis (m), the side that the athlete faces. The
/// wake starts there.
pub const HULL_STERN: f64 = HULL_LENGTH / 2.0;
/// Seat datum above the water (m): the flat pad top, 10 mm below the crest
/// (`shell.py` `seat_pad`). It is the "lowest point of the seat" of Basic
/// Rigging.
pub const SEAT_DATUM: f64 = SEAT_TOP - 0.010;
/// Pad crest above the heel-cup floor (m). The datum is 0.145 m above the
/// heels, below the 15–18 cm of the sculling ergonomics: the floor is 1 mm
/// from the hull skin, and a higher seat puts the calves into the slide
/// rails at the finish.
pub const SEAT_ABOVE_HEELS: f64 = 0.155;
/// Gate height (m): [`SEAT_DATUM`] to the sill below the oar sleeve. The
/// middle of the 16–18 cm of British Rowing for men.
pub const GATE_HEIGHT: f64 = 0.17;
/// Shaft below the pin line (m, `pose::geometry::ROW_GRIP_DROP`).
pub const SCULL_SHAFT_DROP: f64 = 0.04;
/// Oarlock pin (m): lateral, height, stern side.
///
/// The rig follows real single sculls (ADR 0017, `docs/hero-fit.md`), not
/// the web `ROWER_OARLOCK` (0.88, 0.51, 0.28):
///
/// - Span 1.60 m. British Rowing: 159–160 cm. Concept2: 157–161 cm.
/// - Height: [`SEAT_DATUM`] + [`GATE_HEIGHT`] + [`SCULL_SLEEVE_RADIUS`] +
///   [`SCULL_SHAFT_DROP`] = 0.3511.
/// - Fore-aft position: that of the web.
pub const OARLOCK: [f64; 3] = [
    0.80,
    SEAT_DATUM + GATE_HEIGHT + SCULL_SLEEVE_RADIUS + SCULL_SHAFT_DROP,
    0.28,
];
/// Inboard (m): grip end to the blade side of the collar, which is on the
/// pin axis. British Rowing: 88–90 cm. The handles overlap by
/// `2 · 0.88 − 1.60 = 0.16` m (Concept2: 12–20 cm).
pub const SCULL_INBOARD: f64 = 0.88;
/// Oar length (m): grip end to blade tip. British Rowing: 288–290 cm.
pub const SCULL_LENGTH: f64 = 2.89;
/// Handle cap thickness (m, `tools/blender/shell.py` `handle_cap`).
pub const SCULL_HANDLE_CAP: f64 = 0.012;
/// Sleeve radius at the swivel sill (m, `tools/blender/shell.py`
/// `blade_sleeve`).
pub const SCULL_SLEEVE_RADIUS: f64 = 0.0356;
/// Blade tip from the blade leaf origin, along the shaft (m,
/// `tools/blender/shell.py` `BLADE_TIP`).
pub const SCULL_BLADE_TIP: f64 = 0.245;
/// Blade leaf origin in the oar frame (m): 0.06 below the pin line, as in
/// the web. The tip is [`SCULL_LENGTH`] − [`SCULL_INBOARD`] from the pin.
pub const BLADE_OFFSET: [f64; 3] = [SCULL_LENGTH - SCULL_INBOARD - SCULL_BLADE_TIP, -0.06, 0.0];
/// Web pin height (m), the calibration height
/// of the web oar pitch law. See [`rower_oar_roll`].
pub const WEB_OARLOCK_HEIGHT: f64 = 0.51;
/// Web blade leaf origin: along the shaft, below it (m).
pub const WEB_BLADE_OFFSET: [f64; 2] = [1.82, -0.06];
/// Elbow corridor: maximum outboard displacement from the working plane (m).
pub const ELBOW_CORRIDOR_MAX_OUTBOARD: f64 = 0.11;
/// Elbow corridor: maximum inboard displacement (m).
pub const ELBOW_CORRIDOR_MAX_INBOARD: f64 = 0.05;
/// Elbow corridor: maximum distance behind the shoulder plane (m).
pub const ELBOW_CORRIDOR_MAX_BEHIND_SHOULDER: f64 = 0.19;
/// Elbow corridor: maximum outboard travel for each unit of rearward travel
/// during the draw.
pub const ELBOW_CORRIDOR_MAX_OUTBOARD_PER_REARWARD: f64 = 0.7;
/// Interior elbow flexion at a full draw (rad).
pub const DRAW_FINISH_FLEXION: f64 = 2.46;
/// Elbow flexion during the drive (rad from straight).
pub const DRAW_SOFT_FLEXION: f64 = 0.32;
/// Elbow-plane schedule: flexion below which the plane has no authority.
pub const ELBOW_PLANE_AUTHORITY_START: f64 = 0.14;
/// Elbow-plane schedule: flexion at which the drawn plane has full authority.
pub const ELBOW_PLANE_AUTHORITY_FULL: f64 = 0.55;
/// Plane direction for a relaxed, almost straight arm (athlete frame).
pub const ELBOW_PLANE_RELAXED: [f64; 3] = [0.32, -1.0, -0.12];
/// Drawn plane direction (athlete frame), the two-bone branch hint.
pub const ELBOW_PLANE_DRAWN: [f64; 3] = [0.02, -0.72, -0.69];
/// Outboard weight of the drawn elbow on its circle (chord frame).
pub const ELBOW_PLANE_DRAWN_OUTBOARD_WEIGHT: f64 = 0.24;
/// Down weight of the drawn elbow (chord frame): `sqrt(1 − 0.24²)`, thus the
/// pair is a unit vector.
pub const ELBOW_PLANE_DRAWN_DOWN_WEIGHT: f64 = 0.970_772_887_960_927_8;
/// Oar yaw at the catch (rad). Positive puts the inboard
/// grip ahead of the shoulders, on the stretcher side.
pub const OAR_YAW_CATCH: f64 = 0.68;
/// Oar yaw at the finish (rad), at the lower ribs.
pub const OAR_YAW_DRAW: f64 = -0.8;
/// Upper-arm length of the web avatar (m).
pub const UPPER_ARM_LENGTH: f64 = 0.39;
/// Forearm length of the web avatar (m).
pub const FOREARM_LENGTH: f64 = 0.38;

/// Blade leaf above the water during the recovery (m): the middle of the
/// 8–10 cm that Kleshnev measures (row2k, "Blade work profile during
/// recovery", 2021, `docs/hero-fit.md`).
pub const RECOVERY_BLADE_CLEARANCE: f64 = 0.09;
/// Half-width of the knee between the web height and
/// [`RECOVERY_BLADE_CLEARANCE`] in [`rower_blade_height`] (m).
pub const RECOVERY_BLADE_KNEE: f64 = 0.03;

/// Returns the blade leaf height above the water for the web oar pitch (m).
///
/// The web height is `h = 0.51 − 1.82 · sin r − 0.06 · cos r`. Near and below the water the
/// result is `h`. In the recovery `h` is approximately 0.5 m, which puts
/// the handles into the lap on this rig. Thus the limit is `c` =
/// [`RECOVERY_BLADE_CLEARANCE`], with a C¹ knee of half-width `w` =
/// [`RECOVERY_BLADE_KNEE`]: `h − (h − c + w)² / 4w`.
#[must_use]
pub fn rower_blade_height(web_roll: f64) -> f64 {
    let web = if web_roll.is_finite() { web_roll } else { 0.0 };
    let h = WEB_OARLOCK_HEIGHT - WEB_BLADE_OFFSET[0] * web.sin() + WEB_BLADE_OFFSET[1] * web.cos();
    let (c, w) = (RECOVERY_BLADE_CLEARANCE, RECOVERY_BLADE_KNEE);
    if h <= c - w {
        h
    } else if h >= c + w {
        c
    } else {
        h - (h - c + w).powi(2) / (4.0 * w)
    }
}

/// Returns the oar pitch that puts the blade leaf at [`rower_blade_height`]
/// on this rig (rad).
///
/// The roll applies before the yaw, thus the height does not change with
/// the yaw (`equipment::oar_rotations`). Solves
/// `pin_y − x · sin r + y · cos r = h` near zero (`docs/source-map.md`).
#[must_use]
pub fn rower_oar_roll(web_roll: f64) -> f64 {
    let target = rower_blade_height(web_roll);
    let (a, b) = (BLADE_OFFSET[0], -BLADE_OFFSET[1]);
    let lift = OARLOCK[1] - target;
    clamp(lift / a.hypot(b), -1.0, 1.0).asin() - b.atan2(a)
}

/// Returns the shoulder-to-wrist reach for an `armDraw`.
///
/// `armDraw` is the only velocity profile of the arm chain. The elbow
/// flexion goes linearly from [`DRAW_SOFT_FLEXION`] to
/// [`DRAW_FINISH_FLEXION`], less a 2 mm grip-contact bias on the reach.
/// The oar yaw solve follows this reach.
#[must_use]
pub fn rower_requested_wrist_reach(arm_draw: f64, upper_arm: f64, forearm: f64) -> f64 {
    let draw = clamp(arm_draw, 0.0, 1.0);
    let flexion = DRAW_SOFT_FLEXION + draw * (DRAW_FINISH_FLEXION - DRAW_SOFT_FLEXION);
    rower_reach_for_flexion(flexion, upper_arm, forearm) - 0.002
}

/// Returns the authored web oar yaw for a draw fraction. It is the staged
/// branch of the reach solve, not the rendered yaw.
#[must_use]
pub fn rower_authored_oar_yaw(arm_draw: f64) -> f64 {
    let draw = clamp(arm_draw, 0.0, 1.0);
    OAR_YAW_CATCH + draw * (OAR_YAW_DRAW - OAR_YAW_CATCH)
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}

/// Returns the yaw of a rigid oar that puts the inboard grip at the
/// requested reach from `shoulder`.
///
/// Returns `preferred_yaw` if the grip is in reach there. If not, returns
/// the root with the grip nearer to the stretcher, on the branch of
/// `preferred_yaw`.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn solve_rower_oar_yaw(
    shoulder: [f64; 3],
    pin_x: f64,
    pin_y: f64,
    pin_z: f64,
    signed_inboard: f64,
    blade_roll: f64,
    requested_reach: f64,
    preferred_yaw: f64,
    force_reach_boundary: bool,
) -> f64 {
    let pin_delta = [
        pin_x - shoulder[0],
        pin_y - shoulder[1],
        pin_z - shoulder[2],
    ];
    // The Three.js XYZ Euler order sends the oar-local X vector to
    // (cos(roll)cos(yaw), sin(roll), −cos(roll)sin(yaw)).
    let roll_cos = blade_roll.cos();
    let roll_sin = blade_roll.sin();
    let projected_x = pin_delta[0] * roll_cos;
    let projected_z = -pin_delta[2] * roll_cos;
    let amplitude = projected_x.hypot(projected_z);
    if amplitude < 1e-8 || signed_inboard.abs() < 1e-8 {
        return preferred_yaw;
    }
    let base_distance_squared = pin_delta[0] * pin_delta[0]
        + pin_delta[1] * pin_delta[1]
        + pin_delta[2] * pin_delta[2]
        + signed_inboard * signed_inboard;
    let preferred_distance_squared = base_distance_squared
        + 2.0
            * signed_inboard
            * (projected_x * preferred_yaw.cos()
                + projected_z * preferred_yaw.sin()
                + pin_delta[1] * roll_sin);
    if !force_reach_boundary
        && preferred_distance_squared <= requested_reach * requested_reach + 1e-5
    {
        return preferred_yaw;
    }
    let cosine = clamp(
        (requested_reach * requested_reach
            - base_distance_squared
            - 2.0 * signed_inboard * pin_delta[1] * roll_sin)
            / (2.0 * signed_inboard * amplitude),
        -1.0,
        1.0,
    );
    let center = projected_z.atan2(projected_x);
    let offset = cosine.acos();
    let first = center + offset;
    let second = center - offset;
    // The catch root has the inboard grip nearer to the stretcher (+Z).
    let first_grip_z = pin_z - signed_inboard * roll_cos * first.sin();
    let second_grip_z = pin_z - signed_inboard * roll_cos * second.sin();
    let selected = if first_grip_z >= second_grip_z {
        first
    } else {
        second
    };
    preferred_yaw
        + (selected - preferred_yaw)
            .sin()
            .atan2((selected - preferred_yaw).cos())
}

/// Returns the minimum distance from `shoulder` to the inboard grip for all
/// yaws (m): the result of [`solve_rower_oar_yaw`] when no yaw is in reach.
///
/// The squared distance at yaw `ψ` is `B + 2·L·(px·cos ψ + pz·sin ψ +
/// dy·sin r)`, with `B = |pin − shoulder|² + L²`. Its minimum is
/// `B + 2·L·dy·sin r − 2·|L|·hypot(px, pz)`.
#[must_use]
pub fn rower_closest_grip_distance(
    shoulder: [f64; 3],
    pin: [f64; 3],
    signed_inboard: f64,
    blade_roll: f64,
) -> f64 {
    let delta = [
        pin[0] - shoulder[0],
        pin[1] - shoulder[1],
        pin[2] - shoulder[2],
    ];
    let amplitude = (delta[0] * blade_roll.cos()).hypot(delta[2] * blade_roll.cos());
    let base = delta[0] * delta[0]
        + delta[1] * delta[1]
        + delta[2] * delta[2]
        + signed_inboard * signed_inboard;
    (base + 2.0 * signed_inboard * delta[1] * blade_roll.sin()
        - 2.0 * signed_inboard.abs() * amplitude)
        .max(0.0)
        .sqrt()
}

/// Returns the shoulder-to-wrist reach for `flexion` (law of cosines).
#[must_use]
pub fn rower_reach_for_flexion(flexion: f64, upper_arm: f64, forearm: f64) -> f64 {
    let clamped = clamp(flexion, 0.0, std::f64::consts::PI - 1e-3);
    (upper_arm * upper_arm + forearm * forearm + 2.0 * upper_arm * forearm * clamped.cos())
        .max(0.0)
        .sqrt()
}

/// Returns the elbow flexion from straight (rad) for a reach.
#[must_use]
pub fn rower_elbow_flexion(chord_length: f64, upper_arm: f64, forearm: f64) -> f64 {
    let clamped = clamp(
        chord_length,
        (upper_arm - forearm).abs() + 1e-6,
        upper_arm + forearm - 1e-6,
    );
    let cos_interior = (upper_arm * upper_arm + forearm * forearm - clamped * clamped)
        / (2.0 * upper_arm * forearm);
    std::f64::consts::PI - clamp(cos_interior, -1.0, 1.0).acos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_weights_form_a_unit_pair() {
        let norm = (ELBOW_PLANE_DRAWN_OUTBOARD_WEIGHT * ELBOW_PLANE_DRAWN_OUTBOARD_WEIGHT
            + ELBOW_PLANE_DRAWN_DOWN_WEIGHT * ELBOW_PLANE_DRAWN_DOWN_WEIGHT)
            .sqrt();
        assert!((norm - 1.0).abs() < 1e-15);
    }

    #[test]
    fn straight_arm_reaches_full_extension() {
        let reach = rower_reach_for_flexion(0.0, 0.49, 0.47);
        assert!((reach - 0.96).abs() < 1e-12);
        // The solve clamps the chord 1 µm short of full extension, as in the
        // web.
        assert!(rower_elbow_flexion(reach, 0.49, 0.47) < 1e-2);
    }

    #[test]
    fn flexion_and_reach_round_trip() {
        for flexion in [0.3, 0.9, 1.8, 2.46] {
            let reach = rower_reach_for_flexion(flexion, 0.49, 0.47);
            let back = rower_elbow_flexion(reach, 0.49, 0.47);
            assert!((back - flexion).abs() < 1e-9, "{flexion}: {back}");
        }
    }

    #[test]
    fn degenerate_oar_falls_back_to_staged_yaw() {
        assert_eq!(
            solve_rower_oar_yaw([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.1, false),
            -1.1
        );
    }

    #[test]
    fn the_closest_grip_distance_is_the_circles_nearest_point() {
        let shoulder = [0.22, 0.83, -0.40];
        let pin = [0.88, 0.51, 0.28];
        for (inboard, roll) in [(-0.82f64, 0.0f64), (-0.82, -0.12), (0.82, 0.07)] {
            let grip = |yaw: f64| {
                [
                    pin[0] + inboard * roll.cos() * yaw.cos(),
                    pin[1] + inboard * roll.sin(),
                    pin[2] - inboard * roll.cos() * yaw.sin(),
                ]
            };
            let distance = |yaw: f64| {
                let g = grip(yaw);
                ((g[0] - shoulder[0]).powi(2)
                    + (g[1] - shoulder[1]).powi(2)
                    + (g[2] - shoulder[2]).powi(2))
                .sqrt()
            };
            let sampled = (0..200_000)
                .map(|i| distance(f64::from(i) / 200_000.0 * std::f64::consts::TAU))
                .fold(f64::INFINITY, f64::min);
            let closest = rower_closest_grip_distance(shoulder, pin, inboard, roll);
            // Sweep step 3.1e-5 rad: at most approximately 1e-10 m above the
            // minimum.
            assert!(
                (closest - sampled).abs() < 1e-9,
                "{inboard} {roll}: {closest} {sampled}"
            );
            let yaw = solve_rower_oar_yaw(
                shoulder, pin[0], pin[1], pin[2], inboard, roll, 0.1, 0.4, true,
            );
            assert!((distance(yaw) - closest).abs() < 1e-12);
        }
    }

    /// Manual calculation for the web pitch 0.28. The web leaf is at
    /// 0.51 − 1.82 · 0.276 356 − 0.06 · 0.961 055 = −0.050 631. Here
    /// `1.765 · sin r + 0.06 · cos r = 0.401 731`, thus
    /// r = asin(0.401 731 / 1.766 020) − 0.033 981 = 0.195 506, to 1e-5.
    #[test]
    fn the_real_rig_holds_the_webs_blade_height() {
        assert!((rower_oar_roll(0.28) - 0.195_506).abs() < 1e-5);
        let height =
            |pin: f64, leaf: [f64; 2], roll: f64| pin - leaf[0] * roll.sin() + leaf[1] * roll.cos();
        // Near and below the water (web leaf below c − w = 0.06) the height
        // is that of the web.
        for web in [0.22, 0.24, 0.26, 0.28, 0.32] {
            let want = height(WEB_OARLOCK_HEIGHT, WEB_BLADE_OFFSET, web);
            assert!(want <= RECOVERY_BLADE_CLEARANCE - RECOVERY_BLADE_KNEE);
            let got = height(
                OARLOCK[1],
                [BLADE_OFFSET[0], BLADE_OFFSET[1]],
                rower_oar_roll(web),
            );
            assert!((got - want).abs() < 1e-12, "{web}: {got} {want}");
        }
        // In the recovery the web leaf is 0.49–0.56 m up. Here: 0.09 m.
        for web in [-0.06, -0.04, -0.02, 0.0] {
            let got = height(
                OARLOCK[1],
                [BLADE_OFFSET[0], BLADE_OFFSET[1]],
                rower_oar_roll(web),
            );
            assert!(
                (got - RECOVERY_BLADE_CLEARANCE).abs() < 1e-12,
                "{web}: {got}"
            );
        }
    }

    /// The knee is C¹ and monotonic.
    #[test]
    fn the_recovery_cap_bends_smoothly() {
        let (c, w) = (RECOVERY_BLADE_CLEARANCE, RECOVERY_BLADE_KNEE);
        let at = |h: f64| {
            // Invert h_web: the web pitch with the leaf at h.
            let (along, below) = (WEB_BLADE_OFFSET[0], -WEB_BLADE_OFFSET[1]);
            let pitch = ((WEB_OARLOCK_HEIGHT - h) / along.hypot(below)).asin() - below.atan2(along);
            rower_blade_height(pitch)
        };
        let eps = 1e-6;
        assert!((at(c - w) - (c - w)).abs() < 1e-9);
        assert!((at(c + w) - c).abs() < 1e-9);
        assert!(((at(c - w + eps) - at(c - w - eps)) / (2.0 * eps) - 1.0).abs() < 1e-3);
        assert!(((at(c + w + eps) - at(c + w - eps)) / (2.0 * eps)).abs() < 1e-3);
        let mut last = f64::NEG_INFINITY;
        for i in 0..=120 {
            let h = c - w - 0.03 + f64::from(i) * 0.001;
            let got = at(h);
            assert!(got >= last - 1e-12 && got <= c + 1e-12, "{h}: {got}");
            last = got;
        }
    }

    /// The rig is in the real-world bounds (`docs/hero-fit.md`), except the
    /// heights from the hull equilibrium and the floor.
    #[test]
    fn the_rig_sits_inside_the_real_single_scull_bounds() {
        let span = 2.0 * OARLOCK[0];
        let sill = OARLOCK[1] - SCULL_SHAFT_DROP - SCULL_SLEEVE_RADIUS;
        let gate = sill - SEAT_DATUM;
        let overlap = 2.0 * SCULL_INBOARD - span;
        assert!((1.59..=1.60).contains(&span), "span {span}");
        assert!((0.16..=0.18).contains(&gate), "gate height {gate}");
        assert!((gate - 0.17).abs() < 1e-9, "gate height {gate}");
        assert!((0.12..=0.20).contains(&overlap), "overlap {overlap}");
        assert!((0.88..=0.90).contains(&SCULL_INBOARD));
        assert!((2.88..=2.90).contains(&SCULL_LENGTH));
        assert!((BLADE_OFFSET[0] - 1.765).abs() < 1e-12);
        // The datum is 0.145 above the heels, below the 0.15–0.18 range.
        assert!((SEAT_ABOVE_HEELS - 0.155).abs() < 1e-12);
        let datum_over_heels = SEAT_ABOVE_HEELS - (SEAT_TOP - SEAT_DATUM);
        assert!(
            (datum_over_heels - 0.145).abs() < 1e-9,
            "{datum_over_heels}"
        );
        // Hull equilibrium: datum 0.1055 (Figure 1: 0.05), sill 0.2755 (World
        // Rowing: 0.22). Tracked in #259.
        assert!(
            (SEAT_TOP - 0.1155).abs() < 1e-12,
            "seat crest above the water"
        );
        assert!(
            (SEAT_DATUM - 0.1055).abs() < 1e-12,
            "sitting surface above the water"
        );
        assert!(
            (sill - 0.2755).abs() < 1e-9,
            "swivel above the water {sill}"
        );
    }

    #[test]
    fn reachable_staged_yaw_passes_through() {
        // The shoulder is at the pin with a large reach: the staged yaw stays.
        let yaw = solve_rower_oar_yaw(
            [0.88, 0.51, 0.28],
            0.88,
            0.51,
            0.28,
            0.78,
            0.0,
            2.0,
            -1.1,
            false,
        );
        assert_eq!(yaw, -1.1);
    }
}
