// SPDX-License-Identifier: GPL-3.0-or-later
// The structures of the BikeErg velodrome: the stands, the finish gantry, the
// scoreboard and the roof trusses. build.rs generates BikeDressingScene from
// bike-dressing.blend (tools/blender/export_bike_dressing.py). This component
// supplies one material for each material class of the pack. Vertex colours
// give the albedo, and the material colour is the tint of the scheme. The
// shadow roles and the reflection roles of the hall probe follow ADR 0016:
// the generated scene sets them.
import QtQuick
import QtQuick3D
import RowPlay
import RowPlay.ReplayAssets

Node {
    id: dressing
    required property int tier
    // The scene colours come from `Replay.dressingColors`, as the snow and
    // the sky colours do. Blue hour makes the tint cooler and darker.
    readonly property color tint: Replay.dressingColors.bike.tint
    // The scoreboard screen glows at blue hour, and the lamps are lit in both
    // schemes.
    readonly property color glow: Replay.dressingColors.bike.glow
    readonly property color lamp: Replay.dressingColors.bike.lamp

    PrincipledMaterial {
        id: paint
        baseColor: dressing.tint
        vertexColorsEnabled: true
        roughness: 0.8
        specularAmount: 0.25
    }
    PrincipledMaterial {
        id: metal
        baseColor: dressing.tint
        vertexColorsEnabled: true
        roughness: 0.5
        metalness: 0.45
        specularAmount: 0.6
    }
    // The scoreboard screen: dark glass that glows at blue hour.
    PrincipledMaterial {
        id: glass
        baseColor: dressing.tint
        vertexColorsEnabled: true
        emissiveFactor: Qt.vector3d(dressing.glow.r, dressing.glow.g, dressing.glow.b)
        roughness: 0.15
        specularAmount: 0.9
    }
    // The timing display of the gantry and the band of the scoreboard are lit
    // in both schemes.
    PrincipledMaterial {
        id: lamp
        baseColor: dressing.tint
        vertexColorsEnabled: true
        emissiveFactor: Qt.vector3d(dressing.lamp.r, dressing.lamp.g, dressing.lamp.b)
        roughness: 1.0
    }

    BikeDressingScene {
        tier: dressing.tier
        paintMaterial: paint
        metalMaterial: metal
        glassMaterial: glass
        lampMaterial: lamp
    }
}
