// SPDX-License-Identifier: GPL-3.0-or-later
//! The equipment anchor table.
//!
//! `reference/rowplay/static/replay-assets/README.md` gives the position of
//! each composite template. The scene uses the table when it clones the
//! templates onto the rig. Coordinates are metres in the space of each row.

use glam::DVec3;
use rowplay_core::replay::row_equipment::{OARLOCK, SEAT_TOP};

/// One anchor row of the asset README table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// The composite template slot.
    pub template: &'static str,
    /// Translation of the clone on the rig.
    pub position: [f32; 3],
    /// Yaw of the clone in radians (π mirrors the left oar rig).
    pub yaw: f32,
    /// Number of clones (skis and wheels have one for each side).
    pub instances: u8,
    /// The coordinate space that the README gives for this row.
    pub space: &'static str,
}

/// Oarlock pivots in row avatar-root coordinates. The value is the real
/// rig's [`rowplay_core::replay::row_equipment::OARLOCK`], not the README's
/// (0.88, 0.51, 0.28).
pub(crate) const OARLOCK_PIVOT: [f32; 3] = [OARLOCK.x as f32, OARLOCK.y as f32, OARLOCK.z as f32];

/// Height of the seat pad's top above the carriage origin (m,
/// `tools/blender/shell.py` `SEAT_TOP`).
pub(crate) const ROW_SEAT_PAD_TOP: f64 = 0.118;

/// The carriage origin in the moving rower group. Its height puts the top of
/// the pad at [`row_equipment::SEAT_TOP`], 0.1155 m above the water. The
/// value is f64 for composition. The static QML table is f32.
///
/// [`row_equipment::SEAT_TOP`]: rowplay_core::replay::row_equipment::SEAT_TOP
pub const ROW_SEAT_CARRIAGE: DVec3 = DVec3::new(0.0, SEAT_TOP - ROW_SEAT_PAD_TOP, -0.14);

/// Ski anchor: the base of the ski below the toe bar of the binding. Each
/// side uses `(side × 0.11, 0.021, 0.16)`. The lateral value is half of
/// `ski_equipment::TRACK_SPACING`. The height puts the base on the lane
/// (`piste::LANE_LIFT`).
pub(crate) const SKI_ANCHOR: [f32; 3] = [0.11, 0.021, 0.16];

const PI: f32 = std::f32::consts::PI;

/// The seven rows in README order.
pub const ANCHORS: [Anchor; 7] = [
    Anchor {
        template: "equipment:row:boat-assembly",
        position: [0.0, 0.0, 0.0],
        yaw: 0.0,
        instances: 1,
        space: "row avatar root",
    },
    Anchor {
        template: "equipment:row:oar-rig",
        position: OARLOCK_PIVOT,
        yaw: 0.0,
        instances: 2,
        space: "row avatar root (left clone yaws π)",
    },
    Anchor {
        template: "equipment:row:seat-carriage",
        position: [0.0, ROW_SEAT_CARRIAGE.y as f32, ROW_SEAT_CARRIAGE.z as f32],
        yaw: 0.0,
        instances: 1,
        space: "moving rower group",
    },
    Anchor {
        template: "equipment:ski:ski-assembly",
        position: SKI_ANCHOR,
        yaw: 0.0,
        instances: 2,
        space: "ski avatar root (side × 0.11)",
    },
    Anchor {
        template: "equipment:bike:wheel-assembly",
        position: [0.0, 0.0, 0.0],
        yaw: 0.0,
        instances: 2,
        space: "wheel-group centre, axle along local X",
    },
    Anchor {
        template: "equipment:bike:frame-assembly",
        position: [0.0, 0.0, 0.0],
        yaw: 0.0,
        instances: 1,
        space: "bike avatar root",
    },
    Anchor {
        template: "equipment:bike:drivetrain-assembly",
        position: [0.0, 0.0, 0.0],
        yaw: 0.0,
        instances: 1,
        space: "crank-group local (renderer rotates about X)",
    },
];

/// Returns the anchor row of one template slot.
#[must_use]
pub fn anchor(template: &str) -> Option<&'static Anchor> {
    ANCHORS.iter().find(|row| row.template == template)
}

/// Returns the yaw of clone `index` (0-based) of a template. Only the second
/// oar rig has a yaw (π).
#[must_use]
pub fn clone_yaw(template: &str, index: u8) -> f32 {
    if template == "equipment:row:oar-rig" && index == 1 {
        PI
    } else {
        0.0
    }
}

/// Returns the position of clone `index`. Skis and oarlocks mirror on x.
#[must_use]
pub fn clone_position(template: &str, index: u8) -> [f32; 3] {
    let base = match anchor(template) {
        Some(row) => row.position,
        None => return [0.0, 0.0, 0.0],
    };
    let side: f32 = if index == 0 { 1.0 } else { -1.0 };
    match template {
        "equipment:ski:ski-assembly" => [SKI_ANCHOR[0] * side, SKI_ANCHOR[1], SKI_ANCHOR[2]],
        "equipment:row:oar-rig" => [OARLOCK_PIVOT[0] * side, OARLOCK_PIVOT[1], OARLOCK_PIVOT[2]],
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_matches_the_readme_rows() {
        assert_eq!(ANCHORS.len(), 7);
        let boat = anchor("equipment:row:boat-assembly").expect("boat");
        assert_eq!(boat.instances, 1);
        assert_eq!(boat.space, "row avatar root");
        // The oarlocks are at the animated pivots, (±0.80, 0.3511, 0.28).
        assert_eq!(clone_position("equipment:row:oar-rig", 0), OARLOCK_PIVOT);
        assert_eq!(
            clone_position("equipment:row:oar-rig", 1),
            [-0.80, 0.3511, 0.28]
        );
        assert_eq!(clone_yaw("equipment:row:oar-rig", 1), PI);
        assert_eq!(clone_yaw("equipment:row:oar-rig", 0), 0.0);
        // One ski for each side at (side × 0.11, 0.021, 0.16).
        assert_eq!(clone_position("equipment:ski:ski-assembly", 0), SKI_ANCHOR);
        assert_eq!(
            clone_position("equipment:ski:ski-assembly", 1),
            [-0.11, 0.021, 0.16]
        );
        assert_eq!(
            anchor("equipment:ski:ski-assembly").expect("ski").instances,
            2
        );
        assert!(anchor("nope").is_none());
    }

    #[test]
    fn every_v3_template_has_a_row() {
        for template in crate::replay::glb::V3_TEMPLATE_ROOTS {
            assert!(anchor(template).is_some(), "{template} missing");
        }
    }
}
