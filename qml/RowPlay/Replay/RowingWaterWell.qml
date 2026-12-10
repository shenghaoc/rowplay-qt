// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay.Replay

// Water under the rival's hull, for its open cockpit. RowingWater leaves the
// rival's cockpit open so its feet and calves show above the floor that lies
// under the waterline, but the rival's hull is translucent: without this,
// the view through its opening would run on under the surface into the sky.
// It lies under the keel (0.147 under the water), in the rival's hull frame,
// so it rides the rival's bob and roll; the surface hides it everywhere but
// through that opening. It takes the surface's own values and normal tile.
Model {
    id: well
    required property RowingWater water
    // Wide and long enough for any ray through the opening to land on it
    // (the opening spans 1.85 m of the hull, 0.27 m across).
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
