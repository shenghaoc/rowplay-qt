// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay
import RowPlay.ReplayAssets

// The SkiErg environment: the foothills and the range, the snowdrifts at
// the course, and the conifer forest. build.rs converts the meshes of
// ski-environment.blend, one of each part for each tier, and generates
// SkiForestScene from the conifer variants, their instance tables and the
// cards of the ridges. The vendored venue has no hills, no snowbanks and
// no trees. Vertex colours give the albedo, and the material colour is the
// tint of the scheme.
Node {
    id: environment
    required property int tier
    readonly property string tierName: ["low", "medium", "high", "ultra"][Math.max(0, Math.min(3, tier))]
    readonly property string meshes: "qrc:/qt/qml/RowPlay/ReplayAssets/ski-environment/meshes/environment_ski_"

    PrincipledMaterial {
        id: land
        baseColor: Replay.snowColors.land
        vertexColorsEnabled: true
        roughness: 0.95
    }

    Model {
        objectName: "environment:ski:terrain"
        source: environment.meshes + "terrain_" + environment.tierName + "_mesh.mesh"
        materials: [land]
        castsShadows: false
        receivesShadows: false
    }
    // The drifts stand at the course, thus they receive the shadow of the
    // key light at High and Ultra.
    Model {
        objectName: "environment:ski:drifts"
        source: environment.meshes + "drifts_" + environment.tierName + "_mesh.mesh"
        materials: [land]
        castsShadows: false
        receivesShadows: true
    }

    PrincipledMaterial {
        id: treeMaterial
        baseColor: Replay.snowColors.land
        vertexColorsEnabled: true
        roughness: 0.9
        specularAmount: 0.2
    }
    // The ridges carry cards. Each card shows the side view of one conifer
    // variant (tools/blender/impostors.py).
    component CardMaterial: PrincipledMaterial {
        id: cardMaterial
        required property string variant
        baseColor: Replay.snowColors.land
        baseColorMap: Texture {
            source: "qrc:/qt/qml/RowPlay/Environments/authored/impostor-ski-" + cardMaterial.variant + ".png"
            generateMipmaps: true
            mipFilter: Texture.Linear
            tilingModeHorizontal: Texture.ClampToEdge
            tilingModeVertical: Texture.ClampToEdge
        }
        alphaMode: PrincipledMaterial.Mask
        alphaCutoff: 0.5
        roughness: 0.9
        specularAmount: 0.2
    }
    CardMaterial {
        id: spruceCard
        variant: "spruce"
    }
    CardMaterial {
        id: firCard
        variant: "fir"
    }
    CardMaterial {
        id: youngSpruceCard
        variant: "young-spruce"
    }

    // Nothing here casts a shadow, as the rowing forest (ADR 0016).
    SkiForestScene {
        tier: environment.tier
        tree: treeMaterial
        cards: [spruceCard, firCard, youngSpruceCard]
    }
}
