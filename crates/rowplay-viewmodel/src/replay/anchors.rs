// SPDX-License-Identifier: GPL-3.0-or-later
//! The equipment anchor table.
//!
//! `reference/rowplay/static/replay-assets/README.md` gives the position of
//! each composite template. The scene uses the table when it clones the
//! templates onto the rig. Coordinates are metres in the space of each row.

use glam::DVec3;
use rowplay_core::replay::row_equipment::SEAT_TOP;

/// One anchor row of the asset README table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// The composite template slot.
    pub template: &'static str,
    /// Translation of the clone on the rig.
    pub position: [f32; 3],
    /// Number of clones (skis and wheels have one for each side).
    pub instances: u8,
    /// The coordinate space that the README gives for this row.
    pub space: &'static str,
}

/// Height of the crest of the seat above the carriage origin (m).
pub(crate) const ROW_SEAT_PAD_TOP: f64 = 0.118;

/// The carriage origin in the moving rower group. Its height puts the top of
/// the pad at [`row_equipment::SEAT_TOP`], 0.10 m above the water. The
/// value is f64 for composition. The static QML table is f32.
///
/// [`row_equipment::SEAT_TOP`]: rowplay_core::replay::row_equipment::SEAT_TOP
pub const ROW_SEAT_CARRIAGE: DVec3 = DVec3::new(0.0, SEAT_TOP - ROW_SEAT_PAD_TOP, -0.14);

/// Ski anchor: the base of the ski below the toe bar of the binding. Each
/// side uses `(side × 0.11, 0.021, 0.16)`. The lateral value is half of
/// `ski_equipment::TRACK_SPACING`. The height puts the base on the lane
/// (`piste::LANE_LIFT`).
pub(crate) const SKI_ANCHOR: [f32; 3] = [0.11, 0.021, 0.16];

/// The rows of the SkiErg and the BikeErg in README order. The scene does not
/// draw the RowErg templates of the pack (`rowing_shell`).
pub const ANCHORS: [Anchor; 4] = [
    Anchor {
        template: "equipment:ski:ski-assembly",
        position: SKI_ANCHOR,
        instances: 2,
        space: "ski avatar root (side × 0.11)",
    },
    Anchor {
        template: "equipment:bike:wheel-assembly",
        position: [0.0, 0.0, 0.0],
        instances: 2,
        space: "wheel-group centre, axle along local X",
    },
    Anchor {
        template: "equipment:bike:frame-assembly",
        position: [0.0, 0.0, 0.0],
        instances: 1,
        space: "bike avatar root",
    },
    Anchor {
        template: "equipment:bike:drivetrain-assembly",
        position: [0.0, 0.0, 0.0],
        instances: 1,
        space: "crank-group local (renderer rotates about X)",
    },
];

/// Returns the anchor row of one template slot.
#[must_use]
pub fn anchor(template: &str) -> Option<&'static Anchor> {
    ANCHORS.iter().find(|row| row.template == template)
}

/// Returns the position of clone `index`. The skis mirror on x.
#[must_use]
pub fn clone_position(template: &str, index: u8) -> [f32; 3] {
    let Some(row) = anchor(template) else {
        return [0.0, 0.0, 0.0];
    };
    let side: f32 = if index == 0 { 1.0 } else { -1.0 };
    match template {
        "equipment:ski:ski-assembly" => [SKI_ANCHOR[0] * side, SKI_ANCHOR[1], SKI_ANCHOR[2]],
        _ => row.position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_matches_the_readme_rows() {
        assert_eq!(ANCHORS.len(), 4);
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
    fn every_v3_template_but_the_rowing_ones_has_a_row() {
        for template in crate::replay::glb::V3_TEMPLATE_ROOTS {
            let rowing = template.starts_with("equipment:row:");
            assert_eq!(anchor(template).is_none(), rowing, "{template}");
        }
    }
}
