// SPDX-License-Identifier: GPL-3.0-or-later
// The dressing of the rowing course. build.rs generates DressingScene from
// rowing-dressing.blend. This component supplies one material for each
// material class. Vertex colours give the albedo, and the material colour is
// the tint of the scheme.
// The shadow roles follow ADR 0016: the generated scene sets them.
import QtQuick3D
import RowPlay.Replay
import RowPlay.ReplayAssets

Node {
    id: dressing
    required property int tier

    PrincipledMaterial {
        id: paintMaterial
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.6
        specularAmount: 0.35
    }
    PrincipledMaterial {
        id: timberMaterial
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.85
        specularAmount: 0.2
    }
    PrincipledMaterial {
        id: metalMaterial
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.42
        metalness: 0.45
        specularAmount: 0.6
    }
    PrincipledMaterial {
        id: glassMaterial
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        emissiveFactor: RowingStyle.windowLight
        roughness: 0.12
        specularAmount: 1.0
    }
    PrincipledMaterial {
        id: floatMaterial
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.7
        specularAmount: 0.2
    }
    // The lawn and the beach of the island.
    RowingLandMaterial { id: groundMaterial }

    DressingScene {
        tier: dressing.tier
        paintMaterial: paintMaterial
        timberMaterial: timberMaterial
        metalMaterial: metalMaterial
        glassMaterial: glassMaterial
        floatMaterial: floatMaterial
        groundMaterial: groundMaterial
    }
}
