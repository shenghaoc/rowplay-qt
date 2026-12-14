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
        id: dressingPaint
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.6
        specularAmount: 0.35
    }
    PrincipledMaterial {
        id: dressingTimber
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.85
        specularAmount: 0.2
    }
    PrincipledMaterial {
        id: dressingMetal
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.42
        metalness: 0.45
        specularAmount: 0.6
    }
    PrincipledMaterial {
        id: dressingGlass
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        emissiveFactor: RowingStyle.windowLight
        roughness: 0.12
        specularAmount: 1.0
    }
    PrincipledMaterial {
        id: dressingFloat
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.7
        specularAmount: 0.2
    }
    // The lawn and the beach of the island.
    RowingLandMaterial {
        id: dressingGround
        maps: dressing.tier >= 1
    }

    // The ids differ from the properties of DressingScene (qmllint,
    // id-shadows-member).
    DressingScene {
        tier: dressing.tier
        paintMaterial: dressingPaint
        timberMaterial: dressingTimber
        metalMaterial: dressingMetal
        glassMaterial: dressingGlass
        floatMaterial: dressingFloat
        groundMaterial: dressingGround
    }
}
