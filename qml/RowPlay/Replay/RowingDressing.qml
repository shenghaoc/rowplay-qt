// SPDX-License-Identifier: GPL-3.0-or-later
// The dressing of the rowing course. build.rs generates DressingScene from
// rowing-dressing.blend. This component supplies one material for each
// material class. Vertex colours give the albedo, and the material colour is
// the tint of the scheme.
// The shadow roles follow ADR 0016: the generated scene sets them.
pragma ComponentBehavior: Bound
import QtQuick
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
        id: dressingMetal
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.42
        metalness: 0.45
        specularAmount: 0.6
    }
    // The panes: the sky reflects in them, and a room is behind each one.
    RowingWindowMaterial {
        id: dressingWindow
    }
    // The textured surfaces. The vertex colour is the paint or the stain, and
    // the map gives its grain only.
    component Cladding: MapMaterial {
        maps: dressing.tier >= 1
        colorMap: true
        resolution: "512"
        uvSpace: true
        hueOnGreen: 1.0
        tint: RowingStyle.dressingTint
        farDetail: 0.35
        farDistance: 70
        dryRoughness: 0.8
        roughFloor: 0.5
    }
    // A tile of 1.3 m has nine boards of 145 mm and rows of nails 0.52 m
    // apart: deck boards of 140 mm on joists at 406 mm to 610 mm (IRC 2021,
    // Table R507.7). The gaps and the rows of nails make a grid that reads
    // as brick at a distance, thus the map fades from 15 m to 35 m.
    Cladding {
        id: dressingDeck
        set: "weathered_planks"
        colorMean: Qt.vector3d(0.0823, 0.0580, 0.0445)
        occlusionMean: 0.8953
        tileSize: 1.3
        broadMix: 0.25
        bump: 0.6
        nearDistance: 15
        farDistance: 35
        farDetail: 0.12
    }
    Cladding {
        id: dressingCladding
        set: "japanese_cedar_planks"
        colorMean: Qt.vector3d(0.4228, 0.1244, 0.0040)
        occlusionMean: 0.9272
        tileSize: 1.13
        broadMix: 0.3
        bump: 0.6
    }
    Cladding {
        id: dressingConcrete
        set: "concrete_wall_008"
        colorMean: Qt.vector3d(0.2665, 0.2370, 0.1619)
        occlusionMean: 0.9706
        tileSize: 2.71
    }
    Cladding {
        id: dressingRoof
        set: "box_profile_metal_sheet"
        colorMean: Qt.vector3d(0.1450, 0.0192, 0.0088)
        occlusionMean: 0.8671
        tileSize: 2.0
        broadMix: 0.0
        bump: 1.0
        dryRoughness: 0.5
        drySpecular: 0.5
    }
    PrincipledMaterial {
        id: dressingFloat
        baseColor: RowingStyle.dressingTint
        vertexColorsEnabled: true
        roughness: 0.7
        specularAmount: 0.2
    }

    // The ids differ from the properties of DressingScene (qmllint,
    // id-shadows-member).
    DressingScene {
        tier: dressing.tier
        paintMaterial: dressingPaint
        metalMaterial: dressingMetal
        windowMaterial: dressingWindow
        deckMaterial: dressingDeck
        claddingMaterial: dressingCladding
        concreteMaterial: dressingConcrete
        roofMaterial: dressingRoof
        floatMaterial: dressingFloat
    }
}
