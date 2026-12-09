// SPDX-License-Identifier: GPL-3.0-or-later
// Blender Phase 3: the rowing environment around the basin. The terrain (near
// bank to the rim), the far bank and the instanced vegetation come from
// rowing-environment.blend through build.rs, which generates the declarative
// EnvironmentScene from the exported meshes and instance tables; this component
// gives them their Direction C materials. Vertex colours carry the authored
// albedo, the material colour is the scheme's tint, and each plant's instance
// colour multiplies in as well (Qt 6.11: qt_vertColor = attr_color *
// qt_instanceColor). Nothing here casts the key light's shadow; the terrain
// receives it, as the web's banks it replaces do (High and Ultra only).
import QtQuick3D
import RowPlay.Replay
import RowPlay.ReplayAssets

Node {
    id: environment
    required property int tier

    PrincipledMaterial {
        id: landMaterial
        baseColor: RowingStyle.landTint
        vertexColorsEnabled: true
        roughness: 0.95
        specularAmount: 0.2
    }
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
    // Reed blades are single triangles: drawn from both sides.
    PrincipledMaterial {
        id: reedMaterial
        baseColor: RowingStyle.foliageTint
        vertexColorsEnabled: true
        roughness: 0.8
        specularAmount: 0.25
        cullMode: Material.NoCulling
    }

    // The far bank's tree line is cards: each tree variant drawn from the
    // side (tools/blender/impostors.py), on a rectangle that faces the basin.
    // A card is lit like the canopy it stands in for; its image carries the
    // tree's colours and its coverage.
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
