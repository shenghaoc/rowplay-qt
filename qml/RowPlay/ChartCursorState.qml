// SPDX-License-Identifier: GPL-3.0-or-later
// The point with the cursor. Charts with the same points can have one state in
// common. The pointer and the keyboard each have a point of their own, thus the
// keyboard continues from its point when the pointer goes away.
import QtQuick

QtObject {
    property int pointerIndex: -1
    property int keyIndex: -1
    /// The chart below the pointer, and the chart with the keyboard focus.
    property Item pointerChart: null
    property Item focusedChart: null

    /// The chart that shows the card with the values.
    readonly property Item cardChart: pointerChart ?? focusedChart
    /// The point that the charts show, or -1.
    readonly property int index: pointerChart ? pointerIndex : focusedChart ? keyIndex : -1

    function pointTo(chart, index) {
        pointerIndex = index
        pointerChart = chart
    }

    function pointerLeft(chart) {
        if (pointerChart === chart) {
            pointerChart = null
        }
    }

    /// A key or a new focus takes the cursor from a pointer that rests.
    function stepTo(chart, index) {
        keyIndex = index
        focusedChart = chart
        pointerChart = null
    }

    function focusLeft(chart) {
        if (focusedChart === chart) {
            focusedChart = null
        }
    }

    /// The charts have new points.
    function reset() {
        pointerIndex = -1
        keyIndex = -1
    }
}
