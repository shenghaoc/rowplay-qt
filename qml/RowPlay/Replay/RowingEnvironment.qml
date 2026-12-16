// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing environment: the terrain, the far bank and the instanced
// vegetation along the 2 km of the course. build.rs generates EnvironmentScene from
// rowing-environment.blend. Vertex colours give the albedo, and the material
// colour is the tint of the scheme.
// The shadow roles follow ADR 0016: the generated scene sets them.
pragma ComponentBehavior: Bound

import QtQuick3D
import RowPlay.Replay
import RowPlay.ReplayAssets

Node {
    id: environment
    required property int tier
    // The playback clock of the reed sway, in seconds.
    property real windTime: 0
    // The morph weight of the wind pose of each reed group (build.rs). Each
    // group has its own period and phase, thus the bank does not move in
    // lockstep. A slow wave and a fast flutter give a gust. The weight stays
    // between -0.1 and 1.0, thus the reeds lean downwind.
    readonly property list<real> reedWind: [
        gust(3.7, 0.0), gust(4.3, 2.1), gust(3.3, 4.0), gust(4.9, 1.1)
    ]
    function gust(period, phase) {
        const a = 2 * Math.PI * windTime / period + phase
        return 0.45 + 0.35 * Math.sin(a) + 0.2 * Math.sin(2.7 * a + 1.3)
    }

    RowingLandMaterial {
        id: landMaterial
        maps: environment.tier >= 1
    }
    PrincipledMaterial {
        id: farMaterial
        baseColor: RowingStyle.farTint
        vertexColorsEnabled: true
        roughness: 1.0
        specularAmount: 0.1
    }
    // The plants. Each one is a set of cards with parts of one image: the
    // branches of the species and the bark.
    component PlantMaterial: PrincipledMaterial {
        baseColor: RowingStyle.foliageTint
        baseColorMap: foliageImage
        vertexColorsEnabled: true
        alphaMode: PrincipledMaterial.Mask
        alphaCutoff: 0.4
        roughness: 0.85
        specularAmount: 0.2
    }
    Texture {
        id: foliageImage
        source: "qrc:/qt/qml/RowPlay/Environments/authored/rowing-foliage.png"
        generateMipmaps: true
        mipFilter: Texture.Linear
        tilingModeHorizontal: Texture.ClampToEdge
        tilingModeVertical: Texture.ClampToEdge
    }
    // The camera sees the two sides of a branch, thus it has no culling.
    PlantMaterial {
        id: canopyMaterial
        cullMode: Material.NoCulling
    }
    // A card of the reeds has two sides in the mesh.
    PlantMaterial {
        id: reedMaterial
        alphaCutoff: 0.35
    }

    // Beyond the reach of its mesh, a plant is a card: the side view of its
    // variant (tools/blender/impostors.py).
    component CardMaterial: PrincipledMaterial {
        id: cardMaterial
        required property string variant
        baseColor: RowingStyle.foliageTint
        baseColorMap: Texture {
            source: "qrc:/qt/qml/RowPlay/Environments/authored/impostor-" + cardMaterial.variant + ".png"
            generateMipmaps: true
            mipFilter: Texture.Linear
            tilingModeHorizontal: Texture.ClampToEdge
            tilingModeVertical: Texture.ClampToEdge
        }
        alphaMode: PrincipledMaterial.Mask
        alphaCutoff: 0.5
        roughness: 0.85
        specularAmount: 0.25
    }
    CardMaterial { id: willowCard; variant: "tree-willow" }
    CardMaterial { id: alderCard; variant: "tree-alder" }
    CardMaterial { id: birchCard; variant: "tree-birch" }
    CardMaterial { id: poplarCard; variant: "tree-poplar" }
    CardMaterial { id: shrubCard; variant: "shrub" }
    CardMaterial { id: reedCard; variant: "reeds"; alphaCutoff: 0.3 }

    EnvironmentScene {
        tier: environment.tier
        land: landMaterial
        far: farMaterial
        canopy: canopyMaterial
        reeds: reedMaterial
        reedWind: environment.reedWind
        cards: [willowCard, alderCard, birchCard, poplarCard, shrubCard, reedCard]
    }
}
