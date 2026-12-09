// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import RowPlay

QtObject {
    readonly property bool dark: Replay.schemeDark
    // The water's body: what shows where it reflects little. What it
    // reflects carries the scheme (RowingWater.qml).
    readonly property color water: "#33464a"
    // The sky (RowingSky.qml): an overcast deck by day, a clearing dusk
    // at blue hour, with the tones under it that light the scene from
    // below. The dusk colours are the afterglow at the key light's bearing,
    // the belt of Venus and the earth's shadow opposite, and the lit and
    // shaded sides of its streaks of cloud.
    readonly property color skyZenith: dark ? "#7e96b9" : "#e1e7eb"
    readonly property color skyHorizon: dark ? "#aeb9cc" : "#ccd0cf"
    readonly property color skyGround: dark ? "#424e61" : "#747d7c"
    readonly property color skyAfterglow: "#e3b49a"
    readonly property color skyBelt: "#b8a9c2"
    readonly property color skyEarthShadow: "#8d9ab3"
    readonly property color skyCloudLit: "#d6a7a0"
    readonly property color skyCloudShade: "#5e6a86"
    readonly property real skyRadiance: 1.15
    // The haze is the sky's colour at the horizon, at the sky's radiance,
    // so the far bank fades into the sky behind it. The dusk horizon
    // changes with the bearing; its haze is the mean around the horizon.
    readonly property color fog: dark ? "#c4bdc7" : "#d9dddc"
    // At blue hour the buildings' windows are lit: warm, and below white
    // once tonemapped.
    readonly property vector3d windowLight: dark ? Qt.vector3d(1.0, 0.7, 0.38)
                                                 : Qt.vector3d(0, 0, 0)
    readonly property color key: dark ? "#bbcde5" : "#f3f1ea"
    readonly property real keyBrightness: Replay.effectiveQuality < 2
        ? (dark ? 0.5 : 0.85) : (dark ? 1.4 : 1.2)
    readonly property color hull: "#315784"
    readonly property color carbon: "#24282d"
    readonly property color metal: "#a0a5aa"
    readonly property color blade: "#edeee9"
    // Blender Phase 7: the round sprite the water particles are cut from.
    // Its colour is a mask; the particles take the theme's foam colour.
    readonly property color particleMask: "#ffffff"
    // Blender Phase 3: the environment's albedo lives in its vertex colours;
    // blue hour tints it cooler and darker, as the venue colours below do.
    readonly property color landTint: dark ? "#b3bfde" : "#ffffff"
    readonly property color farTint: dark ? "#b3bfde" : "#ffffff"
    readonly property color foliageTint: dark ? "#b3bfde" : "#ffffff"
    // Blender Phase 4: the course dressing's structures and furniture take
    // the same blue-hour tint as the land they stand on.
    readonly property color dressingTint: dark ? "#b3bfde" : "#ffffff"

    function venueColor(name, fallback) {
        if (name.indexOf("environment:rower:") !== 0) return fallback
        // Since Blender Phase 4 every rower venue node is hidden (the
        // environment and the dressing replace them all); the walk still
        // builds their materials, and these tones are what it built since
        // Phase 3 for the island's lawn, trees and shrubs.
        if (/grass|lawn|canopy|shrub|reed/.test(name)) return dark ? "#3d4b45" : "#5a6751"
        if (/earth|beach|pontoon|path|trunk/.test(name)) return dark ? "#657077" : "#979e99"
        if (/tower-accent/.test(name)) return dark ? "#778593" : "#8f9b9e"
        if (/tower-material|pavilion-body/.test(name)) return dark ? "#a5b2c2" : "#cbd0d0"
        return fallback
    }
}
