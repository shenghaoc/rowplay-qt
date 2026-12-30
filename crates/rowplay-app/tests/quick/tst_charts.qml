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

    StrokeAnalysisPanel {
        id: panel
        y: 400
        width: 800
    }

    DashboardScreen {
        id: dashboard
        visible: false
        width: 900
        height: 800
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

        function cleanup() {
            dashboard.visible = false
            root.forceActiveFocus()
            mouseMove(root, 850, 5)
            panel.x = 0
        }

        /// Returns the four chart cursors of the panel in Tab order.
        function cursors() {
            const found = []
            const visit = item => {
                for (const child of item.children) {
                    if (child instanceof ChartCursor) {
                        found.push(child)
                    } else {
                        visit(child)
                    }
                }
            }
            visit(panel)
            compare(found.length, 4)
            // The layout and the plot areas are ready after some frames.
            if (Detail.hasStrokes) {
                tryVerify(() => found.every(cursor => cursor.plotArea.width > 0))
            }
            return found
        }

        /// Moves the pointer on a chart. The first event only gives the start.
        function point(cursor, x) {
            mouseMove(cursor, x - 2, 5)
            mouseMove(cursor, x, 5)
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

        // The pointer can be off the line. All charts show the same stroke,
        // and only the chart with the pointer shows the card.
        function test_the_pointer_moves_the_common_cursor() {
            Detail.selectWorkout(1001)
            const [pace, power] = cursors()
            const middle = power.plotArea.x + power.plotArea.width / 2.04
            point(power, middle)
            tryVerify(() => power.shown)
            fuzzyCompare(power.readout.x, 1.0, 0.02)
            compare(pace.index, power.index)
            verify(power.cardShown)
            verify(!pace.cardShown)
            verify(power.spokenText.includes(qsTrId("replay.cHeart")))
            mouseMove(root, 850, 5)
            tryCompare(power, "index", -1)
            verify(!pace.shown)
        }

        function test_the_keyboard_moves_the_common_cursor() {
            Detail.selectWorkout(1001)
            const [pace, power] = cursors()
            pace.forceActiveFocus(Qt.TabFocusReason)
            compare(pace.index, 0)
            keyClick(Qt.Key_Right)
            compare(pace.index, 1)
            keyClick(Qt.Key_End)
            compare(pace.index, Detail.chartStrokeCount - 1)
            keyClick(Qt.Key_Right)
            compare(pace.index, Detail.chartStrokeCount - 1)
            keyClick(Qt.Key_Left)
            const index = pace.index
            compare(index, Detail.chartStrokeCount - 2)

            // The next chart keeps the stroke, and the pointer gives it back.
            keyClick(Qt.Key_Tab)
            verify(power.activeFocus)
            wait(0)
            compare(power.index, index)
            verify(power.cardShown)
            keyClick(Qt.Key_Home)
            compare(power.index, 0)

            // A different workout has different strokes.
            Detail.selectWorkout(1005)
            compare(power.index, -1)
        }

        // The view moves below a pointer that rests, for example when the
        // focus scrolls it. Qt then sends a hover event, but the user did not
        // move the pointer.
        function test_a_pointer_that_rests_does_not_move_the_cursor() {
            Detail.selectWorkout(1001)
            const pace = cursors()[0]
            const x = pace.plotArea.x + 100
            const place = pace.mapToItem(root, x, 5)
            // First, a chart that had no pointer before. Then, one that had.
            for (const start of [900, 0]) {
                panel.x = start
                waitForRendering(root)
                if (start === 0) {
                    point(pace, x)
                    tryVerify(() => pace.index > 0)
                } else {
                    mouseMove(root, place.x, place.y)
                }
                pace.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Home)
                panel.x = start === 0 ? 40 : 0
                waitForRendering(root)
                wait(50)
                compare(pace.index, 0)
                root.forceActiveFocus()
            }
        }

        // The pointer shows a different stroke while it is on a chart. Then
        // the keyboard continues from its own stroke.
        function test_the_keyboard_keeps_its_stroke_while_the_pointer_moves() {
            Detail.selectWorkout(1001)
            const [pace, power] = cursors()
            pace.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Right)
            for (const chart of [pace, power]) {
                point(chart, chart.plotArea.x + 200)
                tryVerify(() => chart.index > 2 && chart.cardShown)
                mouseMove(root, 850, 5)
                tryCompare(pace, "index", 1)
                verify(pace.cardShown)
            }
            keyClick(Qt.Key_Right)
            compare(pace.index, 2)

            // Without the pointer and the focus, no chart shows a card.
            point(power, power.plotArea.x + 200)
            tryVerify(() => power.cardShown)
            root.forceActiveFocus()
            mouseMove(root, 850, 5)
            tryCompare(power, "index", -1)
            verify(!pace.cardShown && !power.cardShown)
        }

        // Demo 9001 has no strokes, thus no chart takes the focus.
        function test_no_strokes_give_no_readout() {
            Detail.selectWorkout(9001)
            compare(Detail.nearestStroke(1.0), -1)
            compare(Detail.strokeReadout(0), null)
            for (const cursor of cursors()) {
                verify(!cursor.activeFocusOnTab)
            }
        }

        // The point under the pointer is the workout that a click opens.
        function test_a_click_on_a_pace_point_opens_its_workout() {
            Library.clearSelection()
            dashboard.visible = true
            const cursor = dashboard.paceCursor
            cursor.showInView()
            tryVerify(() => cursor.plotArea.width > 0)
            const x = cursor.plotX(3.3)
            point(cursor, x)
            tryCompare(cursor, "index", 3)
            compare(cursor.readout.rows[0].valueText, Library.paceDateTexts[3])
            mouseClick(cursor, x, 5)
            compare(Library.selectedWorkoutId, Library.paceReadout(3).workoutId)
        }

        function test_enter_on_a_pace_point_opens_its_workout() {
            Library.clearSelection()
            dashboard.visible = true
            const cursor = dashboard.paceCursor
            cursor.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_End)
            compare(cursor.index, Library.paceDateTexts.length - 1)
            keyClick(Qt.Key_Left)
            const workout = cursor.readout.workoutId
            keyClick(Qt.Key_Return)
            compare(Library.selectedWorkoutId, workout)
            verify(workout !== Library.paceReadout(0).workoutId)
        }
    }
}
