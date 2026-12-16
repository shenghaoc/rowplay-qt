// SPDX-License-Identifier: GPL-3.0-or-later
// The structures and the floodlights of the SkiErg course. build.rs generates
// SkiDressingScene from ski-dressing.blend (tools/blender/export_ski_dressing.py).
// This component supplies one material for each material class of the pack.
// Vertex colours give the albedo, and the material colour is the tint of the
// scheme. The colours come from `Replay.dressingColors` (`palette::dressing_colors`),
// as the snow comes from `Replay.snowColors`. The shadow roles follow ADR 0016: the
// generated scene sets them.
import QtQuick
import QtQuick3D
import RowPlay
import RowPlay.ReplayAssets

Node {
    id: dressing
    required property int tier
    // Blue hour makes the tint cooler and darker.
    readonly property color tint: Replay.dressingColors.skierg.tint
    // The windows glow at blue hour, and the lamps are lit in both schemes.
    readonly property color glow: Replay.dressingColors.skierg.glow
    readonly property color lamp: Replay.dressingColors.skierg.lamp

    PrincipledMaterial {
        id: paint
        baseColor: dressing.tint
        vertexColorsEnabled: true
        roughness: 0.55
        specularAmount: 0.35
    }
    PrincipledMaterial {
        id: timber
        baseColor: dressing.tint
        vertexColorsEnabled: true
        roughness: 0.85
        specularAmount: 0.2
    }
    PrincipledMaterial {
        id: metal
        baseColor: dressing.tint
        vertexColorsEnabled: true
        roughness: 0.45
        metalness: 0.5
        specularAmount: 0.6
    }
    // At blue hour the windows emit warm light, as the rowing windows do.
    PrincipledMaterial {
        id: glass
        baseColor: dressing.tint
        vertexColorsEnabled: true
        emissiveFactor: Qt.vector3d(dressing.glow.r, dressing.glow.g, dressing.glow.b)
        roughness: 0.12
        specularAmount: 1.0
    }
    // The floodlight heads and the clock of the arch are lit in both schemes.
    PrincipledMaterial {
        id: lamp
        baseColor: dressing.tint
        vertexColorsEnabled: true
        emissiveFactor: Qt.vector3d(dressing.lamp.r, dressing.lamp.g, dressing.lamp.b)
        roughness: 1.0
    }

    SkiDressingScene {
        tier: dressing.tier
        paintMaterial: paint
        timberMaterial: timber
        metalMaterial: metal
        glassMaterial: glass
        lampMaterial: lamp
    }
}
