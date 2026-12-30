// SPDX-License-Identifier: GPL-3.0-or-later
// The charts of the detail screen and the dashboard.
import QtQuick
import QtTest
import RowPlay

Item {
    id: root
    width: 900
    height: 800

    StrokeChart {
        id: gapChart
        width: 600
        height: 150
        yMax: 200
    }

    TestCase {
        name: "Charts"
        when: windowShown

        function init() {
            failOnWarning(/Error/)
        }

        // The rule is one series, and each segment is one more. A segment
        // that goes away takes its line with it.
        function test_each_segment_is_a_line_of_its_own() {
            gapChart.segments = [[0, 140, 0.1, 145], [0.3, 150, 0.4, 155, 0.5, 160]]
            compare(gapChart.graph.seriesList.length, 3)
            compare(gapChart.graph.seriesList[1].count, 2)
            compare(gapChart.graph.seriesList[2].count, 3)
            compare(gapChart.graph.seriesList[2].at(0).x, 0.3)
            gapChart.segments = []
            compare(gapChart.graph.seriesList.length, 1)
        }
    }
}
