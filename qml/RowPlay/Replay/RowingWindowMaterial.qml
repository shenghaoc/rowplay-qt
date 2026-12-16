// SPDX-License-Identifier: GPL-3.0-or-later
// The glass of the rowing venue (rowing-window.frag). One material gives each
// window a room, and needs no texture and no geometry behind the pane.
import QtQuick
import QtQuick3D

CustomMaterial {
    shadingMode: CustomMaterial.Shaded
    vertexShader: "rowing-window.vert"
    fragmentShader: "rowing-window.frag"

    // The width, the height and the depth of a room, in metres.
    property vector3d room: Qt.vector3d(3.6, 2.75, 4.5)
    // The light in the rooms: lamps at blue hour, and daylight from the
    // windows before it.
    property vector3d lamps: RowingStyle.windowLight
    property real daylight: RowingStyle.dark ? 0.02 : 0.16
}
