// SPDX-License-Identifier: GPL-3.0-or-later
//! Equipment contract of the rowing shell: contact landmarks and
//! closed-chain solves.
//!
//! Geometry only, no Qt, no I/O. The shell (`rowing-shell.blend`,
//! `tools/blender/rowing-shell.md`) owns the floor, footboard and heel cups. The foot target is
//! `pose::geometry::ROW_FOOT`.

use glam::DVec3;

/// Rubber radius of the scull handle (m). The grip closes on it.
pub const SCULL_GRIP_RADIUS: f64 = 0.023;
/// Scull handle length (m).
pub const SCULL_GRIP_LENGTH: f64 = 0.30;
/// Palm anchor, inboard of the thumb stop (m).
pub const SCULL_GRIP_ANCHOR_FROM_END: f64 = 0.04;
/// Thumb opposition on the scull handle (rad, thumb-root bone frame).
pub const SCULL_THUMB_OPPOSE: f64 = 0.3;
/// Crest of the seat pad above the waterline at rest (m).
///
/// The rig origin is on the waterline, and the hull floats in equilibrium
/// (`tools/blender/rowing-shell.md`) with the 14 kg boat and the 88.8 kg athlete
/// (Busta et al. 2023, heavyweight men, scaled to this stature). The hull
/// is the 7.8 m Falcon single with an elliptic bottom, as the semicircular
/// section of a racing shell: draught 0.0843 m. The sheer at the cockpit is
/// 0.075 m above the water, the highest that keeps the hips and thighs out
/// of the gunwales.
///
/// The seat follows from the rig and not from a height above the water:
/// the heels are 0.06 m below the water, the lowest where the feet stay
/// inside the hull; the sitting surface is 0.15 m above them
/// ([`SEAT_ABOVE_HEELS`]), thus 0.09 m above the water; the swivel is
/// [`GATE_HEIGHT`] above it, 0.258 m above the water, in the 22–26 cm of the
/// rigging guides (Croker, via rowperfect.co.uk). A lower swivel lowers the
/// handles, and the hands then touch the thighs early in the recovery
/// (hero-fit).
pub const SEAT_TOP: f64 = 0.10;
/// Hull length (m): the 7.8 m Falcon single, centred on the rig origin.
pub const HULL_LENGTH: f64 = 7.8;
/// Hull stern on the rig z axis (m), the side that the athlete faces. The
/// wake starts there.
pub const HULL_STERN: f64 = HULL_LENGTH / 2.0;
/// Seat datum above the water (m): the bottom of the dish of the seat, 10 mm
/// below its crest. It is the "lowest point of the seat" of Basic Rigging.
pub const SEAT_DATUM: f64 = SEAT_TOP - 0.010;
/// Pad crest above the heel-cup floor (m). The datum is 0.15 m above the
/// heels: British Rowing, "Rigging for success", 15–20 cm from the seat to
/// the heels.
pub const SEAT_ABOVE_HEELS: f64 = 0.16;
/// Gate height (m): [`SEAT_DATUM`] to the sill below the oar sleeve, the mean
/// of the two gates. British Rowing's rigging table, men's single: 16–18 cm.
pub(crate) const GATE_HEIGHT: f64 = 0.168;
/// The starboard gate above the port gate (m). The left hand, which holds the
/// starboard (bow-side) scull, goes over the right hand. Concept2: the left
/// oarlock of the sculler is 1 cm higher; club rigging policies set the
/// bow-side gate 0.5–1.5 cm higher.
pub const GATE_DIFFERENCE: f64 = 0.010;
/// Shaft below the pin line (m, `pose::geometry::ROW_GRIP_DROP`).
pub(crate) const SCULL_SHAFT_DROP: f64 = 0.04;
/// Shaft to the stern of the pin (m). The swivel holds the sleeve between its
/// back face and its gate, and the pin goes through the barrel behind that
/// face: half of the 13 mm pin, its bushing and the back, and the radius of
/// the sleeve. The oar turns about the pin, not about its own axis.
pub const SCULL_SHAFT_OFFSET: f64 = 0.043;
/// Oarlock pin (m): lateral, height, stern side.
///
/// The rig follows real single sculls (ADR 0017, `docs/hero-fit.md`), not
/// the web `ROWER_OARLOCK` (0.88, 0.51, 0.28):
///
/// - Span 1.60 m. British Rowing: 159–160 cm. Concept2: 157–161 cm.
/// - Height, the mean of the two pins ([`oarlock`]): [`SEAT_DATUM`] +
///   `GATE_HEIGHT` + `SCULL_SLEEVE_RADIUS` + `SCULL_SHAFT_DROP` = 0.325.
/// - Fore-aft position: fitted to the athlete and the stroke together. The
///   blade is at its recovery height at the catch, as the published entry
///   has it (`motion_graph`), and the pin is where the finish is then at
///   the mean that Holt et al. 2020 measured in men's single sculls: the
///   catch is at 57.6° and the finish at 43.5° from square, against 62.0 ±
///   5.2° and 43.5 ± 2.3° (`docs/hero-fit.md`).
pub const OARLOCK: DVec3 = DVec3::new(
    0.80,
    SEAT_DATUM + GATE_HEIGHT + SCULL_SLEEVE_RADIUS + SCULL_SHAFT_DROP,
    0.267,
);
/// Returns the pin of one side (m). `side` is 1 for starboard (+x) and −1 for
/// port. The starboard pin is [`GATE_DIFFERENCE`] higher.
#[must_use]
pub fn oarlock(side: f64) -> DVec3 {
    DVec3::new(
        side * OARLOCK.x,
        OARLOCK.y + side * GATE_DIFFERENCE / 2.0,
        OARLOCK.z,
    )
}
/// The extra roll of each oar where the hands cross (rad): the left hand goes
/// up and the right hand goes down by 21 mm. With the gates, the hands are
/// 56 mm apart in height, and the lower hand passes over the thighs early in
/// the recovery (hero-fit).
pub const CROSSOVER_ROLL: f64 = 0.026;
/// The turn of the chest where the hands cross (rad). The left shoulder goes
/// to the stern, thus the left hand leads.
pub const CROSSOVER_CHEST_TURN: f64 = 0.17;
/// The extra turn of each shoulder blade where the hands cross (rad): the left
/// one goes forward and the right one goes back.
pub const CROSSOVER_PROTRACTION: f64 = 0.25;
/// Returns the weight of the crossover for the mean oar yaw (rad): 1 while the
/// handles overlap, and 0 when each hand is on its own side.
#[must_use]
pub fn crossover_weight(yaw: f64) -> f64 {
    let t = clamp((yaw.abs() - 0.50) / (0.66 - 0.50), 0.0, 1.0);
    1.0 - t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
/// Returns the roll of the boat for a crossover weight (rad), to port, the
/// side of the lower hand. It keeps the two blades at their depth in spite of
/// [`CROSSOVER_ROLL`].
#[must_use]
pub fn crossover_boat_roll(weight: f64) -> f64 {
    weight * CROSSOVER_ROLL * BLADE_OFFSET.x / (OARLOCK.x + BLADE_OFFSET.x)
}
/// Returns the oar roll of one side (rad) from the roll for the mean pin. It
/// keeps the blade at its height for the pin of that side, and it adds the
/// crossover.
#[must_use]
pub fn side_oar_roll(roll: f64, side: f64, crossover: f64) -> f64 {
    let pin = (GATE_DIFFERENCE / 2.0) / (BLADE_OFFSET.x * roll.cos());
    roll + side * (pin + crossover * CROSSOVER_ROLL)
}
/// Inboard (m): grip end to the blade side of the collar, which is on the
/// face of the swivel. British Rowing: 88–90 cm. The handles overlap by
/// `2 · 0.88 − 1.60 = 0.16` m (Concept2: 12–20 cm).
pub const SCULL_INBOARD: f64 = 0.88;
/// Oar length (m): grip end to blade tip. British Rowing: 288–290 cm.
pub(crate) const SCULL_LENGTH: f64 = 2.89;
/// The blade side of the collar from the pin axis (m): half of the swivel.
pub const SCULL_COLLAR_INSET: f64 = 0.0215;
/// Grip end to the pin axis (m).
pub const SCULL_LEVER: f64 = SCULL_INBOARD + SCULL_COLLAR_INSET;
/// Sleeve radius at the swivel sill (m).
pub(crate) const SCULL_SLEEVE_RADIUS: f64 = 0.027;
/// Blade tip from the blade leaf origin, along the shaft (m).
pub(crate) const SCULL_BLADE_TIP: f64 = 0.245;
/// Blade leaf origin in the frame of the right oar (m). It is on the axis of
/// the shaft, thus the blade rolls about the shaft. The tip is
/// `SCULL_LENGTH` − [`SCULL_LEVER`] from the pin.
pub const BLADE_OFFSET: DVec3 = DVec3::new(
    SCULL_LENGTH - SCULL_LEVER - SCULL_BLADE_TIP,
    -SCULL_SHAFT_DROP,
    SCULL_SHAFT_OFFSET,
);

/// Returns the `blade_water` that puts the leaf on the water: the blade of
/// the rest pose, which lies flat on the water when it is feathered. It is
/// the zero of [`rower_blade_height`].
#[must_use]
pub(crate) fn rower_rest_blade_water() -> f64 {
    RECOVERY_BLADE_CLEARANCE / (RECOVERY_BLADE_CLEARANCE + DRIVE_BLADE_DEPTH)
}
/// Interior elbow flexion at a full draw (rad).
pub(crate) const DRAW_FINISH_FLEXION: f64 = 1.79;
/// Elbow flexion during the drive (rad from straight). The arms hang straight
/// until the draw.
pub(crate) const DRAW_SOFT_FLEXION: f64 = 0.15;

/// Blade leaf above the water during the recovery (m): the middle of the
/// 8–10 cm that Kleshnev measures (row2k, "Blade work profile during
/// recovery", 2021, `docs/hero-fit.md`).
pub(crate) const RECOVERY_BLADE_CLEARANCE: f64 = 0.08;
/// Blade leaf below the water during the drive (m): the top edge of the
/// 0.215 m blade is just below the surface.
pub(crate) const DRIVE_BLADE_DEPTH: f64 = 0.11;

/// Returns the height of the middle of the blade above the water (m) for the
/// `blade_water` channel: 1 is buried and 0 is clear.
#[must_use]
pub(crate) fn rower_blade_height(blade_water: f64) -> f64 {
    let buried = if blade_water.is_finite() {
        clamp(blade_water, 0.0, 1.0)
    } else {
        0.0
    };
    RECOVERY_BLADE_CLEARANCE - buried * (RECOVERY_BLADE_CLEARANCE + DRIVE_BLADE_DEPTH)
}

/// Returns the oar pitch that puts the blade at [`rower_blade_height`] on
/// this rig (rad).
///
/// The roll applies before the yaw, thus the height does not change with
/// the yaw (`equipment::oar_rotations`). Solves
/// `pin_y − x · sin r + y · cos r = h` near zero (`docs/source-map.md`).
#[must_use]
pub fn rower_oar_roll(blade_water: f64) -> f64 {
    let (a, b) = (BLADE_OFFSET.x, -BLADE_OFFSET.y);
    let lift = OARLOCK.y - rower_blade_height(blade_water);
    clamp(lift / a.hypot(b), -1.0, 1.0).asin() - b.atan2(a)
}

/// Returns the shoulder-to-wrist reach for an `armDraw`.
///
/// `armDraw` is the only velocity profile of the arm chain. The elbow
/// flexion goes linearly from `DRAW_SOFT_FLEXION` to
/// `DRAW_FINISH_FLEXION`, less a 2 mm grip-contact bias on the reach.
/// The oar yaw solve follows this reach.
#[must_use]
pub fn rower_requested_wrist_reach(arm_draw: f64, upper_arm: f64, forearm: f64) -> f64 {
    let draw = clamp(arm_draw, 0.0, 1.0);
    let flexion = DRAW_SOFT_FLEXION + draw * (DRAW_FINISH_FLEXION - DRAW_SOFT_FLEXION);
    rower_reach_for_flexion(flexion, upper_arm, forearm) - 0.002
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
pub fn solve_rower_oar_yaw(
    shoulder: DVec3,
    pin_x: f64,
    pin_y: f64,
    pin_z: f64,
    signed_inboard: f64,
    blade_roll: f64,
    requested_reach: f64,
    preferred_yaw: f64,
    force_reach_boundary: bool,
) -> f64 {
    let pin_delta = DVec3::new(pin_x, pin_y, pin_z) - shoulder;
    // The Three.js XYZ Euler order sends the oar-local X vector to
    // (cos(roll)cos(yaw), sin(roll), −cos(roll)sin(yaw)).
    let roll_cos = blade_roll.cos();
    let roll_sin = blade_roll.sin();
    let projected_x = pin_delta.x * roll_cos;
    let projected_z = -pin_delta.z * roll_cos;
    let amplitude = projected_x.hypot(projected_z);
    if amplitude < 1e-8 || signed_inboard.abs() < 1e-8 {
        return preferred_yaw;
    }
    let base_distance_squared = pin_delta.length_squared() + signed_inboard * signed_inboard;
    let preferred_distance_squared = base_distance_squared
        + 2.0
            * signed_inboard
            * (projected_x * preferred_yaw.cos()
                + projected_z * preferred_yaw.sin()
                + pin_delta.y * roll_sin);
    if !force_reach_boundary
        && preferred_distance_squared <= requested_reach * requested_reach + 1e-5
    {
        return preferred_yaw;
    }
    let cosine = clamp(
        (requested_reach * requested_reach
            - base_distance_squared
            - 2.0 * signed_inboard * pin_delta.y * roll_sin)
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
    shoulder: DVec3,
    pin: DVec3,
    signed_inboard: f64,
    blade_roll: f64,
) -> f64 {
    let delta = pin - shoulder;
    let amplitude = (delta.x * blade_roll.cos()).hypot(delta.z * blade_roll.cos());
    let base = delta.length_squared() + signed_inboard * signed_inboard;
    (base + 2.0 * signed_inboard * delta.y * blade_roll.sin()
        - 2.0 * signed_inboard.abs() * amplitude)
        .max(0.0)
        .sqrt()
}

/// Returns the shoulder-to-wrist reach for `flexion` (law of cosines).
#[must_use]
pub(crate) fn rower_reach_for_flexion(flexion: f64, upper_arm: f64, forearm: f64) -> f64 {
    let clamped = clamp(flexion, 0.0, std::f64::consts::PI - 1e-3);
    (upper_arm * upper_arm + forearm * forearm + 2.0 * upper_arm * forearm * clamped.cos())
        .max(0.0)
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_arm_reaches_full_extension() {
        let reach = rower_reach_for_flexion(0.0, 0.49, 0.47);
        assert!((reach - 0.96).abs() < 1e-12);
    }

    #[test]
    fn degenerate_oar_falls_back_to_staged_yaw() {
        assert_eq!(
            solve_rower_oar_yaw(DVec3::ZERO, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.1, false),
            -1.1
        );
    }

    #[test]
    fn the_closest_grip_distance_is_the_circles_nearest_point() {
        let shoulder = DVec3::new(0.22, 0.83, -0.40);
        let pin = DVec3::new(0.88, 0.51, 0.28);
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

    /// The blade is at its clearance in the recovery and at its depth in the
    /// drive, and goes down evenly between them.
    #[test]
    fn the_blade_goes_from_its_clearance_to_its_depth() {
        let height =
            |roll: f64| OARLOCK.y - BLADE_OFFSET.x * roll.sin() + BLADE_OFFSET.y * roll.cos();
        for (buried, want) in [
            (0.0, RECOVERY_BLADE_CLEARANCE),
            (0.5, (RECOVERY_BLADE_CLEARANCE - DRIVE_BLADE_DEPTH) / 2.0),
            (1.0, -DRIVE_BLADE_DEPTH),
            (f64::NAN, RECOVERY_BLADE_CLEARANCE),
        ] {
            let got = height(rower_oar_roll(buried));
            assert!((got - want).abs() < 1e-12, "{buried}: {got} {want}");
        }
        // The 0.215 m blade is below the surface.
        assert!((0.1075..0.13).contains(&DRIVE_BLADE_DEPTH));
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
        assert!((gate - 0.168).abs() < 1e-9, "gate height {gate}");
        assert!((0.005..=0.015).contains(&GATE_DIFFERENCE));
        assert!((0.12..=0.20).contains(&overlap), "overlap {overlap}");
        assert!((0.88..=0.90).contains(&SCULL_INBOARD));
        assert!((2.88..=2.90).contains(&SCULL_LENGTH));
        assert!((BLADE_OFFSET[0] - 1.7435).abs() < 1e-12);
        // British Rowing: 15–20 cm from the seat to the heels.
        let datum_over_heels = SEAT_ABOVE_HEELS - (SEAT_TOP - SEAT_DATUM);
        assert!(
            (0.15..=0.20).contains(&(datum_over_heels + 1e-9)),
            "{datum_over_heels}"
        );
        // The rigging guides: the swivel 22–26 cm above the water.
        assert!(
            (0.22..=0.26).contains(&sill),
            "swivel above the water {sill}"
        );
        assert!(
            (SEAT_DATUM - 0.09).abs() < 1e-12,
            "sitting surface above the water"
        );
    }

    #[test]
    fn reachable_staged_yaw_passes_through() {
        // The shoulder is at the pin with a large reach: the staged yaw stays.
        let yaw = solve_rower_oar_yaw(
            DVec3::new(0.88, 0.51, 0.28),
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
