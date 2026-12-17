// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import RowPlay

QtObject {
    readonly property bool dark: Replay.schemeDark
    // The body colour of the water, which shows where the reflection is weak.
    readonly property color water: "#33464a"
    // The sky (RowingSky.qml): an overcast deck in daylight, and a dusk at
    // blue hour. skyGround lights the scene from below.
    readonly property color skyZenith: dark ? "#7e96b9" : "#e1e7eb"
    readonly property color skyHorizon: dark ? "#aeb9cc" : "#ccd0cf"
    readonly property color skyGround: dark ? "#424e61" : "#747d7c"
    readonly property color skyAfterglow: "#e3b49a"
    readonly property color skyBelt: "#b8a9c2"
    readonly property color skyEarthShadow: "#8d9ab3"
    readonly property color skyCloudLit: "#d6a7a0"
    readonly property color skyCloudShade: "#5e6a86"
    readonly property real skyRadiance: 1.15
    // The haze is the horizon colour of the sky, thus the far bank fades into
    // the sky. The dusk haze is the mean around the horizon.
    readonly property color fog: dark ? "#c4bdc7" : "#d9dddc"
    // At blue hour the windows emit warm light, below white after the tonemap.
    readonly property vector3d windowLight: dark ? Qt.vector3d(1.0, 0.7, 0.38)
                                                 : Qt.vector3d(0, 0, 0)
    readonly property color key: dark ? "#bbcde5" : "#f3f1ea"
    readonly property real keyBrightness: Replay.effectiveQuality < 2
        ? (dark ? 0.5 : 0.85) : (dark ? 1.4 : 1.2)
    // The boat. The livery is in the vertex colours of the painted parts.
    readonly property color paint: "#ffffff"
    readonly property color carbon: "#24282d"
    readonly property color alloy: "#aeb3b8"
    // The mask colour of the particle sprite.
    readonly property color particleMask: "#ffffff"
    // Blue hour makes the tints cooler and darker.
    readonly property color landTint: dark ? "#b3bfde" : "#ffffff"
    readonly property color farTint: dark ? "#b3bfde" : "#ffffff"
    readonly property color foliageTint: dark ? "#b3bfde" : "#ffffff"
    readonly property color dressingTint: dark ? "#b3bfde" : "#ffffff"
}
