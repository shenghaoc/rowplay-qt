// SPDX-License-Identifier: GPL-3.0-or-later
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick3D
import RowPlay

// The SkiErg course: the snow ring, the two packed lanes with their grooves,
// the comb marks and the gates. build.rs makes the meshes and the instance
// tables (rowplay_viewmodel::replay::piste).
Node {
    id: course
    required property int tier
    readonly property int level: Math.max(0, Math.min(3, tier))
    readonly property string tierName: ["low", "medium", "high", "ultra"][level]

    // The paint is in rowplay_core::replay::theme (SnowPalette). From Medium
    // up, the groomed snow has the fine grain of ambientCG Snow005 and the
    // ridges of the groomer.
    component Groomed: MapMaterial {
        set: "snow005"
        maps: course.level >= 1
        tileSize: 1.5
        occlusion: 0.0
        roughFloor: 0.0
        dryRoughness: 0.94
        drySpecular: 1.0
        nearDistance: 10
        farDistance: 60
        farDetail: 0.2
        ridgeSpacing: 0.06
    }
    Groomed { id: snow; tint: Replay.snowColors.snow; bump: 0.45; ridge: maps ? 0.35 : 0.0 }
    // A ski lane is pressed flat.
    Groomed { id: packed; tint: Replay.snowColors.packed; bump: 0.2 }
    PrincipledMaterial { id: groove; baseColor: Replay.snowColors.groove; roughness: 0.96; metalness: 0.01 }
    PrincipledMaterial { id: edge; baseColor: Replay.snowColors.edge; roughness: 0.52; metalness: 0.04 }

    Model {
        objectName: "ski-course:snow"
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/ski-course/meshes/ski_course_" + course.tierName + "_mesh.mesh"
        // piste::Paint::ALL order.
        materials: [snow, packed, groove, edge]
        castsShadows: false
        receivesShadows: true
    }
    // One table for each tier: the marks and the gates stay evenly spaced,
    // thus a tier is not a prefix of the next one.
    Model {
        objectName: "ski-course:combs"
        source: "#Cube"
        materials: PrincipledMaterial {
            baseColor: Replay.snowColors.comb
            opacity: 0.18
            roughness: 0.98
        }
        castsShadows: false
        receivesShadows: true
        instancing: combTables[course.level]
        readonly property list<FileInstancing> combTables: [
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-combs-low.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-combs-medium.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-combs-high.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-combs-ultra.bin" }
        ]
    }
    Model {
        objectName: "ski-course:gates"
        source: "#Cube"
        materials: PrincipledMaterial { baseColor: Replay.snowColors.gate; roughness: 0.42; metalness: 0.05 }
        castsShadows: false
        receivesShadows: true
        instancing: gateTables[course.level]
        readonly property list<FileInstancing> gateTables: [
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-gates-low.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-gates-medium.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-gates-high.bin" },
            FileInstancing { source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/ski-gates-ultra.bin" }
        ]
    }
}
