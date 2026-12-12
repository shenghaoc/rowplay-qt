// SPDX-License-Identifier: GPL-3.0-or-later
// The reeds of the banks. The vertex shader bends each blade in the wind, and
// Qt uses the same shader in the shadow pass and in the mirror view.
import QtQuick
import QtQuick3D
import RowPlay.Replay

CustomMaterial {
    shadingMode: CustomMaterial.Shaded
    vertexShader: "rowing-reed.vert"
    fragmentShader: "rowing-reed.frag"
    // A reed blade is one triangle, thus it has no culling.
    cullMode: Material.NoCulling
    // The uniforms of rowing-reed.vert and rowing-reed.frag, by name.
    // `windTime` is the playback clock in seconds. It stops while the replay
    // is paused, thus a paused replay draws no frames.
    property real windTime: 0
    property real windSpeed: 1.7
    // The bend of the tip in metres, for each square metre of blade height.
    property real windSway: 0.06
    // The wind direction on the water plane (x, z).
    property vector2d windDirection: Qt.vector2d(0.8, 0.6)
    property color tint: RowingStyle.foliageTint
    property real roughness: 0.8
    property real specular: 0.25
}
