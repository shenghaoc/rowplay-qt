// SPDX-License-Identifier: GPL-3.0-or-later
// The sky of the rowing venue (ADR 0016). SkyMaterial renders rowing-sky.frag
// into a cube, which is the background and the source of the image-based
// lighting.
import QtQuick
import QtQuick3D
import RowPlay
import RowPlay.Replay

SkyMaterial {
    fragmentShader: "rowing-sky.frag"
    // The Qt default. Faces of 1024 px use four times the memory and the bake
    // time.
    radianceMapSize: 512

    // The uniforms of rowing-sky.frag, by name.
    property color zenith: RowingStyle.skyZenith
    property color horizon: RowingStyle.skyHorizon
    property color ground: RowingStyle.skyGround
    property color afterglow: RowingStyle.skyAfterglow
    property color beltOfVenus: RowingStyle.skyBelt
    property color earthShadow: RowingStyle.skyEarthShadow
    property color cloudLit: RowingStyle.skyCloudLit
    property color cloudShade: RowingStyle.skyCloudShade
    property real cloudThin: 1.12
    property real cloudThick: 0.8
    property real cloudContrast: 0.8
    property real radiance: RowingStyle.skyRadiance
    property real dusk: RowingStyle.dark ? 1 : 0
    property vector3d keyOffset: Qt.vector3d(Replay.sunOffset[0], Replay.sunOffset[1],
                                             Replay.sunOffset[2])
}
