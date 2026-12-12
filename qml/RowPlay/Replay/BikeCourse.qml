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
    readonly property bool dark: Replay.schemeDark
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

    // The web's course palette for the BikeErg (renderer3d.ts SPORT_PROFILES):
    // a light tint that the plank map darkens, and the paint.
    PrincipledMaterial {
        id: timber
        baseColor: course.dark ? "#e6cfa8" : "#dbc09a"
        baseColorMap: course.planks ? plankColor : null
        roughness: 0.82
        roughnessMap: course.planks ? plankRoughness : null
        normalMap: course.plankNormals ? plankNormal : null
        normalStrength: 0.1
        metalness: 0.025
    }
    PrincipledMaterial {
        id: blueBand
        baseColor: course.dark ? "#2c5a6e" : "#7db6cc"
        baseColorMap: timber.baseColorMap
        roughness: 0.55
        roughnessMap: timber.roughnessMap
        normalMap: timber.normalMap
        normalStrength: timber.normalStrength
        metalness: 0.02
    }
    PrincipledMaterial { id: black; baseColor: course.dark ? "#2a2a2c" : "#1d1d1f"; roughness: 0.52; metalness: 0.02 }
    PrincipledMaterial { id: red; baseColor: course.dark ? "#e9685e" : "#c63f38"; roughness: 0.48; metalness: 0.02 }
    PrincipledMaterial { id: blue; baseColor: course.dark ? "#5fa4c4" : "#2f7298"; roughness: 0.5; metalness: 0.05 }
    PrincipledMaterial { id: white; baseColor: course.dark ? "#dfe7e8" : "#f4f2eb"; roughness: 0.52; metalness: 0.04 }

    Model {
        objectName: "bike-course:track"
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/bike-course/meshes/bike_track_" + course.tierName + "_mesh.mesh"
        // velodrome::Paint::ALL order.
        materials: [timber, blueBand, black, red, blue, white]
        castsShadows: false
        receivesShadows: true
    }
    Model {
        objectName: "bike-course:dashes"
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/bike-course/meshes/dash_mesh.mesh"
        materials: [blue]
        castsShadows: false
        receivesShadows: true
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
