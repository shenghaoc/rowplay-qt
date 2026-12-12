// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay.Replay
import RowPlay.ReplayAssets

Model {
    id: water
    required property int tier
    // The hull frame of the player. The water opens above its cockpit. Null
    // gives no opening.
    property Node cockpit: null
    // The hull frame of the rival, or null. The rival has a RowingWaterWell
    // below its opening.
    property Node rival: null
    // For RowingWaterWell.
    readonly property CustomMaterial surface: surfaceMaterial
    readonly property real tileMetres: 100 * scale.x / waterNormal.scaleU
    // The view that draws the scene mirrored in the water plane. Null on the
    // Low tier.
    property Item mirror: null
    // The size of the main view in pixels.
    property vector2d viewSize: Qt.vector2d(1, 1)
    source: "#Rectangle"
    // A Qt primitive is 100 units wide. One scene unit is 1 m.
    scale: Qt.vector3d(60, 60, 1)
    eulerRotation.x: -90
    receivesShadows: true
    castsShadows: false
    materials: CustomMaterial {
        id: surfaceMaterial
        shadingMode: CustomMaterial.Shaded
        fragmentShader: "rowing-water.frag"

        // With a mirror image, the colour is the body below the reflection
        // (rowing-water.frag).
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
                // One tile of the normal map is 8 m (6000 m / 750), fixed in
                // the world. The shader repeats it scaleU times, because a
                // custom material samples the raw UVs.
                scaleU: 750
                scaleV: 750
                generateMipmaps: true
                mipFilter: Texture.Linear
            }
        }

        // The mirror image (ADR 0016). The waves move the sample sideways by
        // `ripple`, and Fresnel's law adds it at `mirrorStrength`.
        property bool mirrorOn: water.mirror !== null
        property real ripple: 0.012
        property real mirrorStrength: 0.85
        property vector2d viewSize: water.viewSize
        property TextureInput mirrorTexture: TextureInput {
            enabled: water.mirror !== null
            texture: Texture { sourceItem: water.mirror }
        }

        // The opening of the cockpit, in the hull frame: x to the right of the
        // athlete, y up, z to the stern. It goes between the end walls (shell.py
        // COCKPIT_BOW, COCKPIT_STERN). Its width is the hull section at the
        // waterline, inset by half of the 7 mm skin, thus the edge does not show.
        // build.rs generates the section law (RowingHullSections) from the hull
        // extras. The floor is 0.04 below the water.
        property vector2d hullSpan: RowingHullSections.span
        property vector4d hullBeamLow: RowingHullSections.beamLow
        property vector2d hullBeamHigh: RowingHullSections.beamHigh
        property vector4d hullBelow: RowingHullSections.below
        property vector2d hullAbove: RowingHullSections.above
        property bool cockpitOpen: water.cockpit !== null && water.cockpit.visible
        property vector3d cockpitOrigin: water.cockpit ? water.cockpit.scenePosition
                                                       : Qt.vector3d(0, 0, 0)
        property vector3d cockpitAxisX: water.cockpit
            ? water.cockpit.sceneRotation.times(Qt.vector3d(1, 0, 0))
            : Qt.vector3d(1, 0, 0)
        property vector3d cockpitAxisY: water.cockpit
            ? water.cockpit.sceneRotation.times(Qt.vector3d(0, 1, 0))
            : Qt.vector3d(0, 1, 0)
        property vector3d cockpitAxisZ: water.cockpit
            ? water.cockpit.sceneRotation.times(Qt.vector3d(0, 0, 1))
            : Qt.vector3d(0, 0, 1)
        // The opening of the rival, in the ghost frame.
        property bool rivalOpen: water.rival !== null
        property vector3d rivalOrigin: water.rival ? water.rival.scenePosition
                                                   : Qt.vector3d(0, 0, 0)
        property vector3d rivalAxisX: water.rival
            ? water.rival.sceneRotation.times(Qt.vector3d(1, 0, 0))
            : Qt.vector3d(1, 0, 0)
        property vector3d rivalAxisY: water.rival
            ? water.rival.sceneRotation.times(Qt.vector3d(0, 1, 0))
            : Qt.vector3d(0, 1, 0)
        property vector3d rivalAxisZ: water.rival
            ? water.rival.sceneRotation.times(Qt.vector3d(0, 0, 1))
            : Qt.vector3d(0, 0, 1)
    }
}
