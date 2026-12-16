// SPDX-License-Identifier: GPL-3.0-or-later
// The ground adjacent to the rowing water: the bed, the banks and the lawns. It has
// the grass maps of ambientCG Grass004 and a wet band along the waterline.
import QtQuick
import RowPlay.Replay

MapMaterial {
    set: "grass004"
    colorMap: true
    colorMean: Qt.vector3d(0.1269, 0.1612, 0.0343)
    occlusionMean: 0.8079
    hueOnGreen: 1.0
    // The source tile is 1.4 m. The scene draws it at two times that size,
    // which hides the repeat at the distances of the chase camera.
    tileSize: 2.8
    tint: RowingStyle.landTint
    wetHeight: 0.45
}
