// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay

// The BikeErg track: the timber ring, the blue band and the UCI markings,
// and the lane dashes between the riders' lines. build.rs makes the meshes
// and the dash tables (rowplay_viewmodel::replay::velodrome).
Node {
    id: course
    required property int tier
    readonly property string tierName: ["low", "medium", "high", "ultra"][Math.max(0, Math.min(3, tier))]
    // High and Ultra put the plank maps on the timber and the blue band,
    // Ultra its normal map too (TierSettings.texture_sets, normal_maps).
    readonly property bool planks: tier >= 2
    readonly property bool plankNormals: tier >= 3
    readonly property string plankSet: "qrc:/qt/qml/RowPlay/Environments/environments/brown-planks-03/brown-planks-03-"

    Texture {
        id: plankColor
        source: course.planks ? course.plankSet + "diffuse-512.jpg" : ""
        tilingModeHorizontal: Texture.Repeat; tilingModeVertical: Texture.Repeat
        generateMipmaps: true; mipFilter: Texture.Linear
    }
    Texture {
        id: plankRoughness
        source: course.planks ? course.plankSet + "roughness-512.jpg" : ""
        tilingModeHorizontal: Texture.Repeat; tilingModeVertical: Texture.Repeat
        generateMipmaps: true; mipFilter: Texture.Linear
    }
    Texture {
        id: plankNormal
        source: course.plankNormals ? course.plankSet + "normal-gl-512.jpg" : ""
        tilingModeHorizontal: Texture.Repeat; tilingModeVertical: Texture.Repeat
        generateMipmaps: true; mipFilter: Texture.Linear
    }

    // The paint is in rowplay_core::replay::theme (TrackPalette), as are the
    // other venue palettes: a light tint that the plank map darkens, and the
    // lines. Without the maps, the timber and the blue band have the tint
    // times the mean colour of the colour map (`timberPlain`,
    // `blueBandPlain`), and the roughness times the mean of the roughness
    // map (`plankRoughness`), thus each tier has the same mean albedo and
    // roughness.
    PrincipledMaterial {
        id: timber
        baseColor: course.planks ? Replay.trackColors.timber : Replay.trackColors.timberPlain
        baseColorMap: course.planks ? plankColor : null
        roughness: 0.82 * (course.planks ? 1 : Replay.trackColors.plankRoughness)
        roughnessMap: course.planks ? plankRoughness : null
        normalMap: course.plankNormals ? plankNormal : null
        normalStrength: 0.1
        metalness: 0.025
    }
    PrincipledMaterial {
        id: blueBand
        baseColor: course.planks ? Replay.trackColors.blueBand : Replay.trackColors.blueBandPlain
        baseColorMap: timber.baseColorMap
        roughness: 0.55 * (course.planks ? 1 : Replay.trackColors.plankRoughness)
        roughnessMap: timber.roughnessMap
        normalMap: timber.normalMap
        normalStrength: timber.normalStrength
        metalness: 0.02
    }
    PrincipledMaterial { id: black; baseColor: Replay.trackColors.black; roughness: 0.52; metalness: 0.02 }
    PrincipledMaterial { id: red; baseColor: Replay.trackColors.red; roughness: 0.48; metalness: 0.02 }
    PrincipledMaterial { id: blue; baseColor: Replay.trackColors.blue; roughness: 0.5; metalness: 0.05 }
    PrincipledMaterial { id: white; baseColor: Replay.trackColors.white; roughness: 0.52; metalness: 0.04 }

    Model {
        objectName: "bike-course:track"
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/bike-course/meshes/bike_track_" + course.tierName + "_mesh.mesh"
        // velodrome::Paint::ALL order.
        materials: [timber, blueBand, black, red, blue, white]
        castsShadows: false
        receivesShadows: true
        // The hall probe lights the track, and the track is in its cube
        // (`castsReflections` is true by default).
        receivesReflections: true
    }
    Model {
        objectName: "bike-course:dashes"
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/bike-course/meshes/dash_mesh.mesh"
        materials: [blue]
        castsShadows: false
        receivesShadows: true
        receivesReflections: true
        // One table for each tier: the dashes stay evenly spaced, thus a
        // tier is not a prefix of the next one.
        instancing: dashTables[Math.max(0, Math.min(3, course.tier))]
        readonly property list<FileInstancing> dashTables: [
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/bike-dashes-low.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/bike-dashes-medium.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/bike-dashes-high.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/bike-dashes-ultra.bin" }
        ]
    }
}
