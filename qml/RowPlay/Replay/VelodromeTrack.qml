// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay

// The surface of the velodrome: velodrome-track.frag paints it from the
// texture coordinates of the track mesh. The colours come from the theme
// (Replay.trackColors), the lines from rowplay_viewmodel::replay::velodrome
// (Replay.trackPaint).
CustomMaterial {
    // From Medium up the timber shows its boards.
    property bool boards: true

    shadingMode: CustomMaterial.Shaded
    fragmentShader: "velodrome-track.frag"

    readonly property var paint: Replay.trackPaint
    readonly property var colors: Replay.trackColors

    property real detail: boards ? 1.0 : 0.0
    property real boardWidth: 0.04
    property real lap: paint.lap
    property real trackWidth: paint.width
    property real blueBandWidth: paint.blueBand
    property real paintLine: paint.line
    property real acrossWidth: paint.across
    property real measuringLine: paint.measuring
    property real sprintersLine: paint.sprinters
    property real stayersLine: paint.stayers
    property real finishLap: paint.finish
    property real finishBandWidth: paint.finishBand
    property real twoHundredLap: paint.twoHundred
    property vector2d pursuitLaps: Qt.vector2d(paint.pursuit[0], paint.pursuit[1])
    property color timberColor: colors.timber
    property color blueBandColor: colors.blueBand
    property color safetyColor: colors.safety
    property color blackColor: colors.black
    property color redColor: colors.red
    property color blueColor: colors.blue
    property color whiteColor: colors.white
}
