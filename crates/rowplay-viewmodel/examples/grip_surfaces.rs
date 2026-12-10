// SPDX-License-Identifier: GPL-3.0-or-later
//! Print the grip closure's surfaces as measured on the drawn equipment
//! (`replay::grip_surface`): per sport and hand, the shape the measurement
//! chose, its seat radius, how round the drawn sections are about the
//! closure's axis, the radii, the measured and the drawn axial extents, and
//! a SkiErg profile and BikeErg section summary. Figures are in mm,
//! truncated toward zero.

#![warn(clippy::shadow_unrelated)]

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{GripShape, section_basis};
use rowplay_viewmodel::replay::athlete::{Side, read_athlete};
use rowplay_viewmodel::replay::body::athlete_hand_frame;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mm(metres: f64) -> String {
    if metres.is_finite() {
        format!("{:.2}", (metres * 100_000.0).trunc() / 100.0)
    } else {
        "inf".to_owned()
    }
}

/// The distance from the axis to the nearest point of an edge (m).
fn edge_distance([a, b]: [[f64; 2]; 2]) -> f64 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let squared = along[0] * along[0] + along[1] * along[1];
    let t = if squared > 0.0 {
        (-(a[0] * along[0] + a[1] * along[1]) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a[0] + t * along[0]).hypot(a[1] + t * along[1])
}

/// Where the ray from the axis along `direction` last crosses the outline
/// (m), if it does.
fn exit(edges: &[[[f64; 2]; 2]], direction: [f64; 2]) -> Option<f64> {
    let mut far = None;
    for &[a, b] in edges {
        let along = [b[0] - a[0], b[1] - a[1]];
        let denominator = direction[0] * along[1] - direction[1] * along[0];
        if denominator.abs() < 1e-15 {
            continue;
        }
        let t = (a[0] * along[1] - a[1] * along[0]) / denominator;
        let u = (a[0] * direction[1] - a[1] * direction[0]) / denominator;
        if t >= 0.0 && (0.0..=1.0).contains(&u) {
            far = Some(far.map_or(t, |far: f64| far.max(t)));
        }
    }
    far
}

/// A summary of sections: per station (every tenth) whether the axis lies
/// inside the drawn outline, the outline's nearest and farthest points from
/// the axis, and where the ray toward the palm leaves it; then over every
/// station, how many leave the axis outside and the largest half-spread of
/// an outline about the axis where it encloses it (its departure from
/// round).
fn print_sections(sections: &[rowplay_core::replay::hand_grip::GripSection], palm: [f64; 2]) {
    let mut outside = 0;
    let mut departs = 0.0_f64;
    for (index, section) in sections.iter().enumerate() {
        // Crossings of the ray along +x from the axis: odd is inside.
        let crossings = section
            .edges
            .iter()
            .filter(|[a, b]| {
                (a[1] > 0.0) != (b[1] > 0.0) && {
                    let x = a[0] + (0.0 - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                    x > 0.0
                }
            })
            .count();
        let inside = crossings % 2 == 1;
        let near = section
            .edges
            .iter()
            .map(|&edge| edge_distance(edge))
            .fold(f64::INFINITY, f64::min);
        let far = section
            .edges
            .iter()
            .flat_map(|edge| edge.iter().map(|point| point[0].hypot(point[1])))
            .fold(0.0, f64::max);
        if inside {
            departs = departs.max(0.5 * (far - near));
        } else {
            outside += 1;
        }
        if index % 10 == 0 {
            println!(
                "    a {} axis {} near {} far {} palm {}",
                mm(section.axial),
                if inside { "inside" } else { "outside" },
                mm(near),
                mm(far),
                exit(&section.edges, palm).map_or("-".to_owned(), mm),
            );
        }
    }
    println!(
        "    the axis lies outside the drawn outline at {outside} of {} stations; where it is inside, an outline departs up to {} from round about it",
        sections.len(),
        mm(departs)
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let athlete = read_athlete(include_bytes!(
        "../../../assets/replay/authored/rowplay-athlete.glb"
    ))?;
    let meshes = GripMeshes::read(
        include_bytes!("../../../assets/replay/authored/rowing-shell.glb"),
        include_bytes!("../../../assets/replay/authored/ski-pole.glb"),
        include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb"),
    )?;
    let surfaces = GripSurfaces::measure(&athlete, &meshes)?;
    for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
        for side in Side::BOTH {
            let grip = surfaces.grip(sport, side);
            let kind = match &grip.surface.shape {
                GripShape::Cylinder => "cylinder".to_owned(),
                GripShape::Revolution(profile) => format!("revolution, {} stations", profile.len()),
                GripShape::Sections(sections) => format!("sections, {} stations", sections.len()),
            };
            println!(
                "{sport:?} {side:?}: {kind}; seat {} ; round within {} ; radii {} ; extent {}..{} ; drawn {}..{}",
                mm(grip.surface.radius),
                grip.roundness.map_or("-".to_owned(), mm),
                grip.radii.map_or("-".to_owned(), |[low, high]| format!(
                    "{}..{}",
                    mm(low),
                    mm(high)
                )),
                mm(grip.extent[0]),
                mm(grip.extent[1]),
                mm(grip.drawn[0]),
                mm(grip.drawn[1]),
            );
            if side == Side::Right
                && let GripShape::Revolution(profile) = &grip.surface.shape
            {
                for station in profile.iter().step_by(4) {
                    println!("    a {} r {}", mm(station[0]), mm(station[1]));
                }
            }
            if side == Side::Right
                && let GripShape::Sections(sections) = &grip.surface.shape
            {
                // The palm's station and direction across the axis, as the
                // seat is solved (`grip_surface`'s `seat_on`).
                let frame = athlete_hand_frame(&athlete, side);
                let thumbward = frame.thumbward(side.sign());
                let centre = frame.channel_centre(grip.surface.radius);
                let [first, second] = section_basis(centre, thumbward);
                let palm = sub(frame.palm_contact, centre);
                let axial = dot(palm, thumbward);
                let across = sub(palm, thumbward.map(|value| value * axial));
                let length = dot(across, across).sqrt();
                let direction = [dot(across, first) / length, dot(across, second) / length];
                println!(
                    "    the palm's station {} mm, its direction across the axis [{:.4}, {:.4}]",
                    mm(axial),
                    direction[0],
                    direction[1]
                );
                print_sections(sections, direction);
            }
        }
    }
    Ok(())
}
