// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing venue's sky (ADR 0016): Qt 6.12's SkyMaterial runs
// rowing-sky.frag into a cube once per scheme, shows it as the background
// and filters it into the scene's image-based lighting. The palette is
// RowingStyle's, and the glow sits at the key light's bearing.
import QtQuick
import QtQuick3D
import RowPlay
import RowPlay.Replay

SkyMaterial {
    fragmentShader: "rowing-sky.frag"
    // Qt's default, stated because the background's sharpness and the
    // cube's cost both follow it: 512 px faces show the cloud deck as
    // sharply as it is drawn, and 1024 px ones cost four times the memory
    // and the bake.
    radianceMapSize: 512

    // rowing-sky.frag's uniforms, by name.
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
