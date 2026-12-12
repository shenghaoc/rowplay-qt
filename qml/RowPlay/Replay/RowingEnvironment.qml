// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing environment: the terrain, the far bank and the instanced
// vegetation. build.rs generates EnvironmentScene from
// rowing-environment.blend. Vertex colours give the albedo, and the material
// colour is the tint of the scheme.
// The shadow roles follow ADR 0016: the generated scene sets them.
import QtQuick3D
import RowPlay.Replay
import RowPlay.ReplayAssets

Node {
    id: environment
    required property int tier

    RowingLandMaterial { id: landMaterial }
    PrincipledMaterial {
        id: farMaterial
        baseColor: RowingStyle.farTint
        vertexColorsEnabled: true
        roughness: 1.0
        specularAmount: 0.1
    }
    PrincipledMaterial {
        id: canopyMaterial
        baseColor: RowingStyle.foliageTint
        vertexColorsEnabled: true
        roughness: 0.85
        specularAmount: 0.25
    }
    // A reed blade is one triangle, thus it has no culling.
    PrincipledMaterial {
        id: reedMaterial
        baseColor: RowingStyle.foliageTint
        vertexColorsEnabled: true
        roughness: 0.8
        specularAmount: 0.25
        cullMode: Material.NoCulling
    }

    // The tree line of the far bank is a set of cards. Each card shows the
    // side view of one tree variant (tools/blender/impostors.py).
    component CardMaterial: PrincipledMaterial {
        required property string variant
        baseColor: RowingStyle.foliageTint
        baseColorMap: Texture {
            source: "qrc:/qt/qml/RowPlay/Environments/authored/impostor-" + variant + ".png"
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
    CardMaterial {
        id: broadleafACard
        variant: "tree-broadleaf-a"
    }
    CardMaterial {
        id: broadleafBCard
        variant: "tree-broadleaf-b"
    }
    CardMaterial {
        id: coniferCard
        variant: "tree-conifer"
    }

    EnvironmentScene {
        tier: environment.tier
        land: landMaterial
        far: farMaterial
        canopy: canopyMaterial
        reeds: reedMaterial
        cards: [broadleafACard, broadleafBCard, coniferCard]
    }
}
