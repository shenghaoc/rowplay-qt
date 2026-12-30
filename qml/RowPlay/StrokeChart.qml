// SPDX-License-Identifier: GPL-3.0-or-later
// One stroke chart: a line over distance, with optional split boundaries and
// an average rule. A gap in the data divides the line into segments.
// Each boundary and rule is a LineSeries of two points. The negated pace axis
// uses ticks that Rust formats.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQml.Models
import QtGraphs
import RowPlay

Rectangle {
    id: chart

    property string titleText: ""
    property real yMin: 0
    property real yMax: 1
    property color seriesColor: Theme.metricPace
    /// One [x0,y0,…] array from the bridge for each segment.
    property var segments: []
    /// NaN hides the rule.
    property real ruleY: NaN
    /// In chart units.
    property var boundaryLines: []
    property string accessibleText: titleText
    /// Optional Y ticks that Rust formats, from yMin to yMax, and their
    /// labels.
    property var axisValues: []
    property var axisLabels: []
    /// The left inset that stacked charts share, to align their plot origins.
    property real minimumLabelOverflow: 0

    readonly property bool customTicks: axisValues !== undefined && axisValues !== null
                                        && axisValues.length > 1
    readonly property real labelOverflow: customTicks
                                          ? ChartUtils.yLabelOverflow(axisLabels, tickMetrics)
                                          : 0

    FontMetrics {
        id: tickMetrics
        font: Theme.chartLabel
    }

    // Wide Rust labels have no axis line and no tick marks.
    Binding {
        target: yAxis
        property: "color"
        value: "transparent"
        when: chart.customTicks
    }

    readonly property alias graph: view

    color: "transparent"
    Accessible.name: accessibleText

    readonly property real xMax: {
        var max = 0
        for (let s = 0; s < segments.length; ++s) {
            let flat = segments[s]
            for (let i = 0; i < flat.length; i += 2) {
                max = Math.max(max, flat[i])
            }
        }
        for (let b = 0; b < boundaryLines.length; b++) {
            max = Math.max(max, boundaryLines[b])
        }
        return max > 0 ? max * 1.02 : 1
    }

    Column {
        anchors.fill: parent
        spacing: Theme.spacingXxSmall

        Label {
            id: title
            visible: chart.titleText.length > 0
            text: chart.titleText
            font: Theme.metricLabel
            color: Theme.textSecondary
            Accessible.ignored: true
        }

        GraphsView {
            id: view
            width: parent.width
            height: parent.height - (title.visible ? title.height + parent.spacing : 0)
            marginLeft: Math.max(chart.labelOverflow, chart.minimumLabelOverflow)
            theme: ChartTheme {}

            axisX: ValueAxis {
                min: 0
                max: chart.xMax
                labelsVisible: false
                gridVisible: false
                subGridVisible: false
            }
            axisY: ValueAxis {
                id: yAxis
                min: chart.yMin
                max: chart.yMax
                subTickCount: 0
                labelDecimals: 0
                lineVisible: false
                // Approximately four ticks, because the automatic interval
                // gives labels that overlap. An axis with Rust labels has one
                // tick for each value.
                tickAnchor: chart.customTicks ? chart.yMin : 0
                tickInterval: chart.customTicks
                              ? ChartUtils.spanInterval(chart.yMin, chart.yMax,
                                                        chart.axisValues.length)
                              : ChartUtils.niceInterval(chart.yMax - chart.yMin, 4)
                // Qt Graphs gives this item the width of its 40 px column and
                // height 0 at the tick.
                labelDelegate: Item {
                    property string text
                    implicitWidth: tickLabel.implicitWidth
                    implicitHeight: tickLabel.implicitHeight
                    Text {
                        id: tickLabel
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: chart.customTicks
                              ? ChartUtils.nearestLabel(chart.axisValues,
                                                        chart.axisLabels, parent.text)
                              : parent.text
                        font: Theme.chartLabel
                        color: Theme.textSecondary
                    }
                }
            }

            LineSeries {
                id: ruleLine
                visible: isFinite(chart.ruleY)
                color: Qt.alpha(chart.seriesColor, 0.55)
                width: 1
                strokeStyle: LineSeries.StrokeStyle.DashLine
                dashPattern: [5, 4]
            }
        }
    }

    // One line for each segment, above the boundaries and the rule. A
    // LineSeries is not an Item, thus a Repeater creates nothing.
    Instantiator {
        model: chart.segments

        delegate: LineSeries {
            required property var modelData
            color: chart.seriesColor
            width: 2
            Component.onCompleted: replace(ChartUtils.points(modelData))
        }

        onObjectAdded: function(index, object) {
            view.addSeries(object)
        }
        onObjectRemoved: function(index, object) {
            view.removeSeries(object)
        }
    }

    // The split boundaries.
    Instantiator {
        id: boundarySeries
        model: chart.boundaryLines

        delegate: LineSeries {
            required property var modelData
            color: Qt.alpha(Theme.textSecondary, 0.35)
            width: 1
            strokeStyle: LineSeries.StrokeStyle.DashLine
            Component.onCompleted: replace(
                ChartUtils.vrule(modelData, chart.yMin, chart.yMax))
        }

        onObjectAdded: function(index, object) {
            view.insertSeries(0, object)
        }
        onObjectRemoved: function(index, object) {
            view.removeSeries(object)
        }
    }

    onYMinChanged: reloadDecorations()
    onYMaxChanged: reloadDecorations()
    onXMaxChanged: reloadDecorations()
    onRuleYChanged: reloadDecorations()
    onBoundaryLinesChanged: reloadBoundaries()
    Component.onCompleted: reloadDecorations()

    function reloadDecorations() {
        if (isFinite(ruleY)) {
            ruleLine.replace(ChartUtils.rule(0, xMax, ruleY))
        }
        reloadBoundaries()
    }

    function reloadBoundaries() {
        // A new model creates the series again. A new Y range sets the span of
        // the series that exist.
        for (let i = 0; i < boundarySeries.count; ++i) {
            let series = boundarySeries.objectAt(i) as LineSeries
            if (series) {
                series.replace(ChartUtils.vrule(chart.boundaryLines[i], yMin, yMax))
            }
        }
    }
}
