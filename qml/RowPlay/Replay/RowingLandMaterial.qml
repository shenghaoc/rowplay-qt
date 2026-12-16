// SPDX-License-Identifier: GPL-3.0-or-later
// The ground adjacent to the rowing water: the bed, the banks and the lawns. The
// green of the mesh has the grass maps of ambientCG Grass004, and the bank
// and the road have the earth and the pebbles of Poly Haven grass_path_2. A
// wet band runs along the waterline.
import QtQuick
import RowPlay.Replay

MapMaterial {
    set: "grass004"
    colorMap: true
    colorMean: Qt.vector3d(0.1269, 0.1612, 0.0343)
    occlusionMean: 0.8079
    hueOnGreen: 1.0
    // The source tile is 1.4 m, and the scene draws it at that size: at two
    // times, the blades were twice their size and the lawn read as a carpet
    // near the camera. The broad sample and the patches hide the repeat.
    tileSize: 1.4
    patches: 1.0
    tint: RowingStyle.landTint
    wetHeight: 0.45
    soilSet: "grass_path_2"
    soilColorMean: Qt.vector3d(0.2841, 0.2324, 0.1368)
    soilTile: 2.0
    // The lawn goes on to the woods without an edge in its detail.
    farDistance: 95
    farDetail: 0.25
}
