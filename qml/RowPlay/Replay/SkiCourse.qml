// SPDX-License-Identifier: GPL-3.0-or-later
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

    // The paint is in rowplay_core::replay::theme (SnowPalette). The course
    // has flat colour at each tier.
    PrincipledMaterial { id: snow; baseColor: Replay.snowColors.snow; roughness: 0.94; metalness: 0.01 }
    PrincipledMaterial { id: packed; baseColor: Replay.snowColors.packed; roughness: 0.94; metalness: 0.01 }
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
