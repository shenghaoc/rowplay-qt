// SPDX-License-Identifier: GPL-3.0-or-later
//! Replay asset metadata.
//!
//! The scene uses the QML components that `balsam` generates in the
//! `RowPlay.ReplayAssets` module. QML cannot address a `RuntimeLoader`
//! scene: its nodes have no `objectName` and no `children` list
//! (docs/qt-bridges-notes.md).
//!
//! `include_bytes!` embeds the V3 pack and the athlete, the same bytes that
//! `build.rs` examines. `build.rs` writes the table of grip surfaces,
//! because their measurement is too slow for start-up. In development
//! (`ROWPLAY_REPLAY_ASSETS`, or a debug build) the app validates the on-disk
//! pack at start-up.

use std::sync::LazyLock;

use rowplay_viewmodel::replay::athlete::{Athlete, ShapeVertex, read_athlete, shape_vertices};
use rowplay_viewmodel::replay::glb::{self, V3Library};
use rowplay_viewmodel::replay::grip_surface::GripSurfaces;

static LIBRARY: LazyLock<V3Library> = LazyLock::new(|| {
    glb::validate_v3(include_bytes!(
        "../../../../assets/replay/rowplay-rigs-v3.glb"
    ))
    .expect("build.rs checked the V3 pack")
});

const ATHLETE_GLB: &[u8] = include_bytes!("../../../../assets/replay/authored/rowplay-athlete.glb");

static ATHLETE: LazyLock<Athlete> =
    LazyLock::new(|| read_athlete(ATHLETE_GLB).expect("build.rs read the athlete"));

#[expect(
    clippy::unreadable_literal,
    reason = "build.rs writes the measured values in full"
)]
static GRIP_SURFACES: LazyLock<GripSurfaces> = LazyLock::new(|| {
    use glam::DVec3;
    use rowplay_core::replay::hand_grip::{
        FingerFlesh, GripSection, GripShape, GripSurface, StationFlesh, ThumbSkinPoint,
        ThumbWrapPose,
    };
    use rowplay_viewmodel::replay::bike::BikeFit;
    use rowplay_viewmodel::replay::grip_surface::{MeasuredGrip, MeasuredThumbWrap};
    include!(concat!(env!("OUT_DIR"), "/replay_grip_surfaces.rs"))
});

/// The asset mode: QML components that `balsam` generates.
pub(crate) const ASSET_MODE: &str = "balsam";

/// Returns the metadata of the bundled V3 pack.
#[must_use]
pub(crate) fn library() -> &'static V3Library {
    &LIBRARY
}

/// Returns each node name that the loaded scene must contain.
#[must_use]
pub(crate) fn scene_names() -> Vec<String> {
    let mut names: Vec<String> = LIBRARY
        .manifest
        .templates
        .iter()
        .map(|template| &template.template)
        .chain(LIBRARY.mesh_roles.iter().map(|entry| &entry.name))
        .cloned()
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Returns the athlete, read from its GLB.
#[must_use]
pub(crate) fn embedded_athlete() -> &'static Athlete {
    &ATHLETE
}

/// Returns the athlete's vertices that the corrective shapes `shapes` move,
/// for the probe of the capture gate.
#[must_use]
pub(crate) fn athlete_shape_vertices(shapes: std::ops::Range<usize>) -> Vec<ShapeVertex> {
    shape_vertices(ATHLETE_GLB, shapes).expect("build.rs read the athlete")
}

/// Returns the surfaces for the grip closure, which `build.rs` measures
/// (`grip_surface::GripSurfaces::measure`).
#[must_use]
pub(crate) fn embedded_grip_surfaces() -> &'static GripSurfaces {
    &GRIP_SURFACES
}

/// Returns the development asset directory, if one has the V3 pack.
#[must_use]
pub(crate) fn dev_assets_dir() -> Option<std::path::PathBuf> {
    let configured = std::env::var("ROWPLAY_REPLAY_ASSETS").ok();
    let fallback = cfg!(debug_assertions).then(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("replay")
            .to_string_lossy()
            .into_owned()
    });
    configured
        .or(fallback)
        .map(std::path::PathBuf::from)
        .filter(|dir| dir.join("rowplay-rigs-v3.glb").is_file())
}

/// Validates an on-disk pack again (development only).
///
/// # Errors
/// Returns the contract violation that [`glb::validate_v3`] names.
pub(crate) fn validate_on_disk(
    dev_dir: &std::path::Path,
    file: &str,
) -> Result<V3Library, glb::AssetError> {
    let bytes = std::fs::read(dev_dir.join(file))
        .map_err(|error| glb::AssetError::Container(error.to_string()))?;
    glb::validate_v3(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_viewmodel::replay::grip_surface::GripMeshes;

    fn asset(path: &str) -> Vec<u8> {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay")
            .join(path);
        std::fs::read(&full).unwrap_or_else(|error| panic!("read {}: {error}", full.display()))
    }

    /// The table that `build.rs` wrote is equal to the measurement. `{:?}`
    /// writes a float in a form that reads back exactly.
    #[test]
    fn the_written_grip_surfaces_are_the_measurement() {
        let meshes = GripMeshes::read(
            &asset("authored/rowing-shell.glb"),
            &asset("authored/ski-pole.glb"),
            &asset("authored/bike.glb"),
            &asset("authored/rowplay-athlete.glb"),
        )
        .expect("the drawn grips");
        assert_eq!(
            embedded_grip_surfaces(),
            &GripSurfaces::measure(embedded_athlete(), &meshes).expect("measured")
        );
    }
}
