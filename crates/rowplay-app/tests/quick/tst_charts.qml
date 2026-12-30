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

    StrokeChart {
        id: distanceChart
        y: 200
        width: 600
        height: 150
    }

    TextMetrics {
        id: labelWidth
        font: Theme.chartLabel
    }

    TestCase {
        name: "Charts"
        when: windowShown

        function initTestCase() {
            Settings.setDemoModeEnabled(true)
            Library.reload()
        }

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

        // Demo 1001 is 2000 m. A narrow chart has fewer ticks, thus its
        // labels do not overlap.
        function test_distance_labels_fit_the_width_and_the_unit() {
            Detail.selectWorkout(1001)
            compare(distanceChart.xTicks.labels, ["0.0", "0.5", "1.0", "1.5", "2.0"])
            for (const width of [600, 300, 150]) {
                distanceChart.width = width
                const ticks = distanceChart.xTicks
                verify(ticks.labels.length > 1, "no labels at " + width)
                labelWidth.text = ticks.labels[1]
                const step = ticks.values[1] / distanceChart.xMax
                             * distanceChart.graph.plotArea.width
                verify(step > labelWidth.advanceWidth, "labels overlap at " + width)
            }
            verify(distanceChart.xTicks.labels.length < 5)
            distanceChart.width = 600
            Settings.setDistanceUnitIndex(1)
            Detail.refresh()
            compare(distanceChart.xTicks.labels[2], "0.4")
            Settings.setDistanceUnitIndex(0)
            Detail.refresh()
        }
    }
}
