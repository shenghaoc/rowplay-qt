// SPDX-License-Identifier: GPL-3.0-or-later
//! Rowing-shell equipment contract (Phase 7): the port of the web's
//! `rowRig.ts` contact landmarks and closed-chain solves.
//!
//! The physical landmarks of the authored shell (scull grip, oarlock,
//! seat, elbow corridor/plane, draw flexions) plus the rigid oar yaw solve
//! and the law-of-cosines elbow conversions. Pure geometry, Qt-free and
//! I/O-free like the rest of `rowplay-core`. Evaluation order mirrors the
//! web module (ported by reading its source). The web's foot-contact and
//! stretcher constants are not carried: the cockpit's floor, footboard and
//! shoes are the shell's (`tools/blender/shell.py`) and the foot's target
//! is `pose::geometry::ROW_FOOT`.

/// Scull handle rubber radius (m) — the grip closure's equipment surface.
pub const SCULL_GRIP_RADIUS: f64 = 0.023;
/// Scull handle length (m).
pub const SCULL_GRIP_LENGTH: f64 = 0.32;
/// Palm anchor inboard of the flat thumb stop (m).
pub const SCULL_GRIP_ANCHOR_FROM_END: f64 = 0.04;
/// Scull-handle thumb opposition closing onto the rubber (rad, thumb-root
/// bone frame; web `gripContractFor` rower branch).
pub const SCULL_THUMB_OPPOSE: f64 = 0.3;
/// The seat pad's top above the waterline at rest (m), where the hull
/// floats.
///
/// The rig's frame keeps its origin on the waterline, and the water lies
/// where the hull floats in equilibrium (`tools/blender/shell.py`,
/// "Hull"): its volume under the water, at 1000 kg/m³, carries the boat's
/// 14 kg and the athlete's 88.8 kg (Busta et al. 2023's heavyweight men,
/// scaled to this athlete's stature). The hull is Falcon's 7.8 m single,
/// 0.2225 m deep; its sheer stands 0.040 under the seat's top, as close as
/// the athlete's legs clear its gunwales. Its bottom is the finest that
/// holds the athlete's feet (`shell.py` `FULLNESS`), and it draws 0.1470 m.
/// So the pad's crest stands 0.2225 − 0.1470 + 0.040 = 0.1155 m above the
/// water, and its sitting surface [`SEAT_DATUM`] 0.1055 m.
///
/// World Rowing's Intermediate Rigging, Figure 1, draws the sculling seat
/// 5 cm above the water (B), the swivel 17 cm above the seat (A) and 22 cm
/// above the water (C). Here the seat's sitting surface stands 0.1055 m
/// above the water (the crest 0.1155 m) and the swivel's sill 0.2755 m: a
/// recorded mismatch, tracked in #259. Basic Rigging's gate above the seat
/// (16–18 cm) and the seat above the heels (15–18 cm) are measured from the
/// seat's lowest point; a finer bottom would float the hull deeper but put
/// the feet into its skin.
pub const SEAT_TOP: f64 = 0.1155;
/// The hull's length (m): Falcon's 7.8 m single, which `shell.py` draws
/// centred on the rig's origin (`rowing_shell.rs`,
/// `the_hull_is_the_7_8_m_shell`, holds the drawn hull to it).
pub const HULL_LENGTH: f64 = 7.8;
/// The hull's stern on the rig's z (m): half its length astern of the rig's
/// origin, the way the athlete faces. The wake starts there.
pub const HULL_STERN: f64 = HULL_LENGTH / 2.0;
/// The seat's sitting surface above the water (m): the pad's flat top under
/// the sitting bones, 10 mm under its rear crest and outside its relief
/// channel (`shell.py` `seat_pad`). It is this project's reading of Basic
/// Rigging's "lowest point of the seat", the datum of the gate height and of
/// the seat's height over the heel cups.
pub const SEAT_DATUM: f64 = SEAT_TOP - 0.010;
/// The pad's crest above the heel cups' floor (m), which sets the floor in
/// `shell.py`; from the sitting surface the seat stands 0.145 m over the
/// heels, under the sculling ergonomics' 15–18 cm, a recorded mismatch: the
/// floor already lies 1 mm from the hull's inner skin, so the heels cannot
/// go lower, and a higher seat would put the calves into the slide rails
/// at the finish.
pub const SEAT_ABOVE_HEELS: f64 = 0.155;
/// Gate height (m): the seat's sitting surface [`SEAT_DATUM`] to the sill
/// the oar's sleeve rests on, the middle of British Rowing's 16–18 cm for
/// men.
pub const GATE_HEIGHT: f64 = 0.17;
/// How far the oar's shaft runs below the pin line (m,
/// `pose::geometry::ROW_GRIP_DROP`).
pub const SCULL_SHAFT_DROP: f64 = 0.04;
/// Oarlock pin position (m): lateral, height, stern-side.
///
/// The rig follows real single sculls (owner decision 2026-12-08, ADR 0017
/// decision 5; bounds and sources in `docs/blender-phase6-references.md`,
/// "Rig bounds"), an intended divergence from the web's `ROWER_OARLOCK`
/// (0.88, 0.51, 0.28) until rowplay takes it back:
///
/// - **Span 1.60 m** (x = 0.80 per side): inside British Rowing's 159–160 cm
///   for a man's single and Concept2's 157–161 cm, at the top of the first for
///   a 1.876 m athlete.
/// - **Gate height** [`GATE_HEIGHT`] over the seat's sitting surface
///   [`SEAT_DATUM`]: the sleeve's bottom sits [`SCULL_SLEEVE_RADIUS`] below
///   the shaft, which runs [`SCULL_SHAFT_DROP`] below the pin line, so the
///   pin stands at 0.1055 + 0.17 + 0.0356 + 0.04 = 0.3511, and the swivel's
///   sill 0.2755 above the water (the rigging's is 0.22; see [`SEAT_TOP`]).
/// - The fore-aft station is the web's.
pub const OARLOCK: [f64; 3] = [
    0.80,
    SEAT_DATUM + GATE_HEIGHT + SCULL_SLEEVE_RADIUS + SCULL_SHAFT_DROP,
    0.28,
];
/// Inboard (m): the end of the grip to the blade side of the collar
/// (Concept2's definition), the middle of British Rowing's 88–90 cm. The
/// collar's blade side sits on the pin's axis, so the handles overlap by
/// `2 · 0.88 − 1.60 = 0.16` m with the oars square, the middle of
/// Concept2's 12–20 cm.
pub const SCULL_INBOARD: f64 = 0.88;
/// Overall oar length (m): the end of the grip to the blade's tip
/// (Concept2's definition), the middle of British Rowing's 288–290 cm. The
/// tip stands `2.89 − 0.88 = 2.01` m outboard of the pin.
pub const SCULL_LENGTH: f64 = 2.89;
/// The handle cap's thickness beyond the grip's thumb end (m,
/// `tools/blender/shell.py` `handle_cap`).
pub const SCULL_HANDLE_CAP: f64 = 0.012;
/// The sleeve's radius where it rests on the swivel's sill (m,
/// `tools/blender/shell.py` `blade_sleeve`).
pub const SCULL_SLEEVE_RADIUS: f64 = 0.0356;
/// The blade's tip beyond the blade leaf's origin along the shaft (m,
/// `tools/blender/shell.py` `BLADE_TIP`).
pub const SCULL_BLADE_TIP: f64 = 0.245;
/// The blade leaf's origin in the oar frame (m): its tip lands at
/// [`SCULL_LENGTH`] − [`SCULL_INBOARD`] from the pin, 0.06 below the pin
/// line like the web's `blade.position.set(side * 1.82, -0.06, 0)`.
pub const BLADE_OFFSET: [f64; 3] = [SCULL_LENGTH - SCULL_INBOARD - SCULL_BLADE_TIP, -0.06, 0.0];
/// The web's pin height (m, `rowRig.ts` `ROWER_OARLOCK`), which its oar
/// pitch law was calibrated on; [`rower_oar_roll`] holds the blade at the
/// height that law gives there.
pub const WEB_OARLOCK_HEIGHT: f64 = 0.51;
/// The web's blade leaf origin along and below the shaft (m,
/// `renderer3dRowAvatar.ts`).
pub const WEB_BLADE_OFFSET: [f64; 2] = [1.82, -0.06];
/// Elbow corridor: maximum outboard displacement from the working plane (m).
pub const ELBOW_CORRIDOR_MAX_OUTBOARD: f64 = 0.11;
/// Elbow corridor: token inboard excursion toward the spine (m).
pub const ELBOW_CORRIDOR_MAX_INBOARD: f64 = 0.05;
/// Elbow corridor: how far the joint may trail the shoulder plane (m).
pub const ELBOW_CORRIDOR_MAX_BEHIND_SHOULDER: f64 = 0.19;
/// Elbow corridor: ceiling of outboard excursion over rearward travel while
/// drawing (recalibrated 0.5 → 0.7 with the flat-wrist sculling grip).
pub const ELBOW_CORRIDOR_MAX_OUTBOARD_PER_REARWARD: f64 = 0.7;
/// Interior elbow flexion at a full draw (rad).
pub const DRAW_FINISH_FLEXION: f64 = 2.46;
/// Soft elbow unlock held through the drive (rad from straight).
pub const DRAW_SOFT_FLEXION: f64 = 0.32;
/// Elbow-plane schedule: flexion below which the plane has no authority.
pub const ELBOW_PLANE_AUTHORITY_START: f64 = 0.14;
/// Elbow-plane schedule: flexion at which the drawn plane owns the joint.
pub const ELBOW_PLANE_AUTHORITY_FULL: f64 = 0.55;
/// Relaxed near-straight plane direction, athlete frame.
pub const ELBOW_PLANE_RELAXED: [f64; 3] = [0.32, -1.0, -0.12];
/// Drawn plane direction, athlete frame (two-bone branch hint).
pub const ELBOW_PLANE_DRAWN: [f64; 3] = [0.02, -0.72, -0.69];
/// Chord-frame outboard station of the drawn elbow on its circle.
pub const ELBOW_PLANE_DRAWN_OUTBOARD_WEIGHT: f64 = 0.24;
/// Chord-frame down station of the drawn elbow on its circle
/// (web `Math.sqrt(1 - 0.24 * 0.24)`; pinned here so the pair stays unit).
pub const ELBOW_PLANE_DRAWN_DOWN_WEIGHT: f64 = 0.970_772_887_960_927_8;
/// Authored oar yaw at the catch (rad, web `OAR_YAW_CATCH`): positive puts the
/// inboard grip ahead of the shoulders toward the stretcher.
pub const OAR_YAW_CATCH: f64 = 0.68;
/// Authored oar yaw at the finish (rad, web `OAR_DRAW_YAW`): the drive crosses
/// the pin normal and finishes on the athlete-facing side at the lower ribs.
pub const OAR_YAW_DRAW: f64 = -0.8;
/// Upper-arm length the web's procedural avatar reach is built from (m).
pub const UPPER_ARM_LENGTH: f64 = 0.39;
/// Forearm length the web's procedural avatar reach is built from (m).
pub const FOREARM_LENGTH: f64 = 0.38;

/// How high the blade leaf rides above the water through the recovery (m).
///
/// Kleshnev's recovery measurements put the mid-recovery vertical oar angle
/// at about 2.5°, 8–10 cm above the water (row2k, "Blade work profile during
/// recovery", 2021; `docs/blender-phase6-references.md`, "Cockpit bounds");
/// this is the middle of that.
pub const RECOVERY_BLADE_CLEARANCE: f64 = 0.09;
/// Half the width of the soft knee where [`rower_blade_height`] leaves the
/// web's height for [`RECOVERY_BLADE_CLEARANCE`] (m).
pub const RECOVERY_BLADE_KNEE: f64 = 0.03;

/// The blade leaf's height above the water for the web's oar pitch, on the
/// real rig (m).
///
/// The web pitches the oar `bladeWater · 0.28 + armDraw · 0.04` about its
/// own z, calibrated so the spoon buries just below the water from its pin
/// at 0.51 with the leaf 1.82 out (`renderer3dRowAvatar.ts` `placeOars`):
/// its leaf stands at `h_web = 0.51 − 1.82 · sin r + (−0.06) · cos r`. Near
/// and under the water this keeps that height, so the blade enters, buries
/// and leaves the water where the web's does. Through the recovery the
/// web's leaf rides about 0.5 m up, which its high pin allows; on the real
/// rig that height would drop the handles into the athlete's lap, so it is
/// capped at [`RECOVERY_BLADE_CLEARANCE`]. The cap is a C¹ quadratic knee
/// [`RECOVERY_BLADE_KNEE`] either side of the clearance: below `c − w` the
/// height is the web's, above `c + w` it is `c`, and between it is
/// `h − (h − c + w)² / 4w`.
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

/// The oar pitch on this rig that puts the blade leaf at
/// [`rower_blade_height`], radians.
///
/// The real rig's pin and leaf differ from the web's ([`OARLOCK`],
/// [`BLADE_OFFSET`]), so the web's pitch would leave the blade in the air.
/// The roll is applied first, in the oar's frame, so the leaf's height
/// `pin_y − x · sin r + y · cos r` does not depend on the yaw (see
/// `equipment::oar_rotations`); this solves
/// `pin_y − x · sin r + y · cos r = h` for `r` on the branch near zero: with
/// `a = x`, `b = −y`, `a · sin r + b · cos r = hypot(a, b) · sin(r +
/// atan2(b, a))` (`docs/source-map.md`, "Rower rig").
#[must_use]
pub fn rower_oar_roll(web_roll: f64) -> f64 {
    let target = rower_blade_height(web_roll);
    let (a, b) = (BLADE_OFFSET[0], -BLADE_OFFSET[1]);
    let lift = OARLOCK[1] - target;
    clamp(lift / a.hypot(b), -1.0, 1.0).asin() - b.atan2(a)
}

/// The web's requested shoulder→wrist reach for a given `armDraw`
/// (`renderer3dRowAvatar.ts` `requestedRowerWristReach`).
///
/// The armDraw channel is the **only velocity profile in the arm chain**: it
/// schedules the elbow's interior flexion affinely from the soft long-arm
/// unlock ([`DRAW_SOFT_FLEXION`]) to the measured production finish fold
/// ([`DRAW_FINISH_FLEXION`]), the law of cosines converts that flexion into a
/// reach, and the rigid-oar solve places the handle on that shrinking sphere.
/// The web subtracts a 2 mm grip-contact bias. This is the arm-authority
/// schedule: the oar yaw is solved to *meet* this reach, not the reverse.
#[must_use]
pub fn rower_requested_wrist_reach(arm_draw: f64, upper_arm: f64, forearm: f64) -> f64 {
    let draw = clamp(arm_draw, 0.0, 1.0);
    let flexion = DRAW_SOFT_FLEXION + draw * (DRAW_FINISH_FLEXION - DRAW_SOFT_FLEXION);
    rower_reach_for_flexion(flexion, upper_arm, forearm) - 0.002
}

/// The web's authored oar yaw for a draw fraction (`OAR_YAW_CATCH +
/// draw·(OAR_YAW_DRAW − OAR_YAW_CATCH)`): the staged branch the reach solve
/// falls back to and wraps onto, not the rendered yaw.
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

/// Continuous yaw branch on a rigid oar's inboard circle satisfying a
/// requested shoulder-to-grip reach (web `solveRowerOarYaw`).
///
/// `shoulder` is the joint position; the pin, signed inboard lever,
/// blade-depth roll, requested reach, staged `preferred_yaw` and the
/// reach-boundary override mirror the web signature. Returns the staged yaw
/// whenever the shoulder can already reach it, else the physical root whose
/// inboard grip sits farther toward the stretcher, wrapped onto the staged
/// branch so the oar never takes a ±2π jump.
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
    // Three's XYZ Euler order sends an oar-local X vector to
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
    // The catch is the root whose inboard grip sits farther toward the
    // stretcher (+Z).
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

/// The nearest the inboard grip comes to `shoulder` as the oar yaws, metres:
/// the distance [`solve_rower_oar_yaw`] meets when no yaw reaches the
/// requested sphere and it settles on the circle's closest point. Same
/// arguments as that solve.
///
/// The squared grip distance over yaw `ψ` is
/// `B + 2·L·(px·cos ψ + pz·sin ψ + dy·sin r)`, with `B = |pin − shoulder|² +
/// L²` and `(px, pz)` the pin offset's horizontal part scaled by `cos r`;
/// its minimum is `B + 2·L·dy·sin r − 2·|L|·hypot(px, pz)`.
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

/// Shoulder→wrist reach that yields `flexion` for the given segment pair
/// (web `rowerReachForFlexion`, law of cosines).
#[must_use]
pub fn rower_reach_for_flexion(flexion: f64, upper_arm: f64, forearm: f64) -> f64 {
    let clamped = clamp(flexion, 0.0, std::f64::consts::PI - 1e-3);
    (upper_arm * upper_arm + forearm * forearm + 2.0 * upper_arm * forearm * clamped.cos())
        .max(0.0)
        .sqrt()
}

/// Elbow flexion (radians away from a straight arm) for a given reach
/// (web `rowerElbowFlexion`).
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
        // The elbow solve clamps the chord 1 µm short of full extension to
        // stay clear of the straight-arm singularity, so the recovered
        // flexion is small but nonzero — exactly like the web's clamp.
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

    /// The closest distance is the minimum of the grip's distance over a
    /// dense sweep of yaws, and the solve lands on it when the request is
    /// shorter. Grip positions follow the oar's Euler-XYZ composition,
    /// written out here: local X goes to (cos r·cos ψ, sin r, −cos r·sin ψ).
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
            // The sweep's spacing is 3.1e-5 rad, so it can sit up to
            // ~1e-10 m above the true minimum.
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

    /// Hand arithmetic for the web's buried pitch 0.28: sin 0.28 =
    /// 0.276 356, cos 0.28 = 0.961 055, so the web's leaf sits at 0.51 −
    /// 1.82 · 0.276 356 − 0.06 · 0.961 055 = −0.050 631. On this rig
    /// `1.765 · sin r + 0.06 · cos r = 0.3511 + 0.050 631 = 0.401 731`;
    /// hypot(1.765, 0.06) = 1.766 020 and atan2(0.06, 1.765) = 0.033 981,
    /// so r = asin(0.401 731 / 1.766 020) − 0.033 981 = asin(0.227 478) −
    /// 0.033 981 = 0.229 487 − 0.033 981 = 0.195 506 (to 1e-5, the rounding
    /// of the figures above).
    #[test]
    fn the_real_rig_holds_the_webs_blade_height() {
        assert!((rower_oar_roll(0.28) - 0.195_506).abs() < 1e-5);
        let height =
            |pin: f64, leaf: [f64; 2], roll: f64| pin - leaf[0] * roll.sin() + leaf[1] * roll.cos();
        // Near and under the water (the web's leaf below c − w = 0.06, a
        // pitch above about 0.217) the height is the web's exactly: the blade
        // enters (h = 0 near pitch 0.25), buries and leaves where the web's
        // does.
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
        // Through the recovery the web's leaf rides 0.49–0.56 m up (pitch
        // −0.06 to −0.02); the real rig's clears the water by 0.09 m.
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

    /// The knee is C¹: the height and its slope agree at both ends, and the
    /// height never decreases as the web's rises (sampled every 1 mm of the
    /// web's height through the knee and 3 cm beyond).
    #[test]
    fn the_recovery_cap_bends_smoothly() {
        let (c, w) = (RECOVERY_BLADE_CLEARANCE, RECOVERY_BLADE_KNEE);
        let at = |h: f64| {
            // The web pitch whose leaf stands at h: invert h_web on the web's rig.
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

    /// The rig and the cockpit inside the real-world bounds
    /// (`docs/blender-phase6-references.md`, "Rig bounds" and "Cockpit
    /// bounds"), from the constants: span, gate height over the seat's
    /// sitting surface, overlap, inboard and length. The seat and the swivel
    /// above the water follow where the hull floats, and the sitting surface
    /// over the heels follows the floor: outside the rigging's ranges by a
    /// recorded amount (see [`SEAT_TOP`], [`SEAT_ABOVE_HEELS`]).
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
        // The crest over the heel cups' floor sets the floor; from the
        // sitting surface the seat stands 0.145 over the heels, under the
        // 0.15–0.18 range: a recorded mismatch (see SEAT_ABOVE_HEELS).
        assert!((SEAT_ABOVE_HEELS - 0.155).abs() < 1e-12);
        let datum_over_heels = SEAT_ABOVE_HEELS - (SEAT_TOP - SEAT_DATUM);
        assert!(
            (datum_over_heels - 0.145).abs() < 1e-9,
            "{datum_over_heels}"
        );
        // Where the hull floats. The sitting surface 0.1055 against Figure
        // 1's 0.05 above the water, and the sill 0.1055 + 0.17 = 0.2755
        // against World Rowing's 0.22: recorded mismatches, tracked in #259.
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
        // Shoulder at the pin with a generous reach: the staged yaw holds.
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
