// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay.Replay

Model {
    id: water
    required property int tier
    // The player's hull frame (the rig group's): the water opens over its
    // cockpit. Null leaves the water whole.
    property Node cockpit: null
    // The rival's hull frame (the ghost's rig group), null without a rival.
    // Its opening shows its translucent hull from inside, so the rival
    // carries a RowingWaterWell under it.
    property Node rival: null
    // The surface's material and its tile, for RowingWaterWell.
    readonly property CustomMaterial surface: surfaceMaterial
    readonly property real tileMetres: 100 * scale.x / waterNormal.scaleU
    source: "#Rectangle"
    // Qt primitives are 100 units wide. One scene unit remains one metre.
    scale: Qt.vector3d(60, 60, 1)
    eulerRotation.x: -90
    receivesShadows: true
    castsShadows: false
    materials: CustomMaterial {
        id: surfaceMaterial
        shadingMode: CustomMaterial.Shaded
        fragmentShader: "rowing-water.frag"

        // The PrincipledMaterial values the water had before the cockpit
        // sank below it; Qt shades the custom material the same way.
        property color waterColor: RowingStyle.water
        property real metalness: 0.15
        property real roughness: water.tier === 0 ? 0.38 : 0.32
        property real specularAmount: 0.65
        property real normalStrength: water.tier === 0 ? 0.18 : 0.28
        property real tiling: waterNormal.scaleU
        property TextureInput normalTexture: TextureInput {
            texture: Texture {
                id: waterNormal
                source: "qrc:/qt/qml/RowPlay/Environments/authored/water-normal.png"
                tilingModeHorizontal: Texture.Repeat
                tilingModeVertical: Texture.Repeat
                // One 8 m tile of the Phase 3 normal map (6000 m / 750), fixed
                // in the world: the boat moves over it, it never scrolls. The
                // shader repeats it scaleU times (a custom material samples
                // the raw UVs).
                scaleU: 750
                scaleV: 750
                generateMipmaps: true
                mipFilter: Texture.Linear
            }
        }

        // The cockpit's opening at the waterline, in the hull's frame
        // (x to the athlete's right, z toward the stern): from the bow's
        // end wall to the stern's (shell.py COCKPIT_BOW, COCKPIT_STERN), and
        // half as wide as the hull's section at y 0 inset half its 7 mm
        // skin, so the edge falls between the outer skin and the cockpit's
        // inner wall and never shows. The quadratic in z fits
        // shell.section_at_height(z, 0, SKIN / 2) within 0.4 mm.
        property bool cockpitOpen: water.cockpit !== null && water.cockpit.visible
        property vector2d cockpitSpan: Qt.vector2d(-0.86, 0.99)
        property vector3d cockpitWidth: Qt.vector3d(0.22537, 0.00510, -0.00722)
        property vector3d cockpitOrigin: water.cockpit ? water.cockpit.scenePosition
                                                       : Qt.vector3d(0, 0, 0)
        property vector3d cockpitAxisX: water.cockpit
            ? water.cockpit.sceneRotation.times(Qt.vector3d(1, 0, 0))
            : Qt.vector3d(1, 0, 0)
        property vector3d cockpitAxisZ: water.cockpit
            ? water.cockpit.sceneRotation.times(Qt.vector3d(0, 0, 1))
            : Qt.vector3d(0, 0, 1)
        // The rival's opening: the same hull, in the ghost's frame.
        property bool rivalOpen: water.rival !== null
        property vector3d rivalOrigin: water.rival ? water.rival.scenePosition
                                                   : Qt.vector3d(0, 0, 0)
        property vector3d rivalAxisX: water.rival
            ? water.rival.sceneRotation.times(Qt.vector3d(1, 0, 0))
            : Qt.vector3d(1, 0, 0)
        property vector3d rivalAxisZ: water.rival
            ? water.rival.sceneRotation.times(Qt.vector3d(0, 0, 1))
            : Qt.vector3d(0, 0, 1)
    }
}
