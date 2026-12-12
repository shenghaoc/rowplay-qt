// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay.Replay

// The water below the hull of the rival. The hull is translucent and
// RowingWater opens the surface above its cockpit, thus this plane closes the
// view through the opening. It is below the keel (0.147 below the water) in
// the hull frame of the rival.
Model {
    id: well
    required property RowingWater water
    // Each ray through the opening (1.85 m long, 0.27 m wide) hits this plane.
    property vector2d extent: Qt.vector2d(4, 7)
    source: "#Rectangle"
    position: Qt.vector3d(0, -0.25, 0.06)
    scale: Qt.vector3d(extent.x / 100, extent.y / 100, 1)
    eulerRotation.x: -90
    receivesShadows: true
    castsShadows: false
    materials: PrincipledMaterial {
        baseColor: well.water.surface.waterColor
        metalness: well.water.surface.metalness
        roughness: well.water.surface.roughness
        specularAmount: well.water.surface.specularAmount
        normalStrength: well.water.surface.normalStrength
        normalMap: Texture {
            source: "qrc:/qt/qml/RowPlay/Environments/authored/water-normal.png"
            tilingModeHorizontal: Texture.Repeat
            tilingModeVertical: Texture.Repeat
            scaleU: well.extent.x / well.water.tileMetres
            scaleV: well.extent.y / well.water.tileMetres
            generateMipmaps: true
            mipFilter: Texture.Linear
        }
    }
}
