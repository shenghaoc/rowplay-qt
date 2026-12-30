// SPDX-License-Identifier: GPL-3.0-or-later
// The dashboard (ADR 0013): metric tiles, personal-best cards and two trend
// charts. rowplay-viewmodel renders all values.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtGraphs
import RowPlay

Pane {
    id: screen

    readonly property alias paceCursor: trendCursor

    // The page margin is in the scroll view, thus the scroll bar is at the
    // pane's edge.
    padding: 0
    readonly property real pageMargin: Theme.spacingXxxLarge

    // True when the column has space for two charts side by side. The width
    // comes from the pane, thus a scroll bar cannot change the layout.
    readonly property bool chartsSideBySide: Theme.twoPanesFit(Window.width, width, pageMargin)

    ScrollView {
        id: scroll
        anchors.fill: parent
        clip: true
        // Not `parent.width`: that is the column's own implicit width, which is
        // narrower than the pane.
        contentWidth: availableWidth
        contentHeight: content.implicitHeight + 2 * screen.pageMargin
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        ColumnLayout {
            id: content
            width: Math.min(scroll.availableWidth - 2 * screen.pageMargin,
                            Theme.contentMaxWidth)
            x: (scroll.availableWidth - width) / 2
            y: screen.pageMargin
            spacing: Theme.spacingXxLarge

            Label {
                text: qsTrId("nav.dashboard")
                font: Theme.pageTitle
                color: Theme.textPrimary
                Accessible.name: text
            }

            // Equal columns, balanced to prevent a row with one tile. In one
            // row, a tile is `tileMaxWidth` wide at most.
            GridLayout {
                Layout.fillWidth: true
                Layout.maximumWidth: columns < Library.tilesJson.length
                                     ? Number.POSITIVE_INFINITY
                                     : columns * Theme.tileMaxWidth + (columns - 1) * columnSpacing
                columns: Theme.balancedColumns(Library.tilesJson.length, content.width,
                                               Theme.px(180), columnSpacing)
                uniformCellWidths: true
                columnSpacing: Theme.spacingLarge
                rowSpacing: Theme.spacingLarge

                Repeater {
                    model: Library.tilesJson

                    MetricTile {
                        required property var modelData
                        Layout.fillWidth: true
                        label: qsTrId(modelData.labelId)
                        value: modelData.valueText
                        valueColor: Theme.metricColor(modelData.role)
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: Theme.spacingMedium
                // The `Repeater` has the count. A `GridLayout` has none.
                visible: pbRepeater.count > 0

                Label {
                    text: qsTrId("dashboard.pbTitle")
                    font: Theme.sectionHeadline
                    color: Theme.textPrimary
                    Accessible.name: text
                }

                GridLayout {
                    Layout.fillWidth: true
                    Layout.maximumWidth: columns < Library.pbCardsJson.length
                                         ? Number.POSITIVE_INFINITY
                                         : columns * Theme.tileMaxWidth
                                           + (columns - 1) * columnSpacing
                    columns: Theme.balancedColumns(Library.pbCardsJson.length, content.width,
                                                   Theme.px(150), columnSpacing)
                    uniformCellWidths: true
                    columnSpacing: Theme.spacingMedium
                    rowSpacing: Theme.spacingMedium

                    Repeater {
                        id: pbRepeater
                        model: Library.pbCardsJson

                        Pane {
                            id: pbCard
                            required property var modelData
                            Layout.fillWidth: true
                            padding: Theme.spacingLarge
                            Accessible.name: modelData.label + " "
                                             + modelData.sportName + " "
                                             + qsTrId("dashboard.pbTag")
                            Accessible.description: modelData.timeText + ", "
                                                    + modelData.paceText + ", "
                                                    + modelData.dateText

                            background: Rectangle {
                                color: Theme.cardBackground
                                radius: Theme.radiusMedium
                                border.width: Theme.cardBorderWidth
                                border.color: Theme.separator
                            }

                            ColumnLayout {
                                anchors.fill: parent
                                spacing: Theme.spacingXSmall

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: Theme.spacingSmall

                                    Label {
                                        text: pbCard.modelData.label
                                        font: Theme.bodyEmphasized
                                        color: Theme.textPrimary
                                        Accessible.ignored: true
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        text: pbCard.modelData.sportName
                                        font: Theme.subheadline
                                        color: Theme.textSecondary
                                        elide: Text.ElideRight
                                        Accessible.ignored: true
                                    }
                                }

                                Label {
                                    Layout.fillWidth: true
                                    text: pbCard.modelData.timeText
                                    font: Theme.cardMetric
                                    color: Theme.metricDuration
                                    elide: Text.ElideRight
                                    Accessible.ignored: true
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: pbCard.modelData.paceText
                                    font: Theme.metricLabel
                                    color: Theme.metricPace
                                    elide: Text.ElideRight
                                    Accessible.ignored: true
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: pbCard.modelData.dateText
                                    font: Theme.metricLabel
                                    color: Theme.textSecondary
                                    elide: Text.ElideRight
                                    Accessible.ignored: true
                                }
                            }
                        }
                    }
                }
            }

            // Side by side, each chart is as tall as the taller one.
            GridLayout {
                Layout.fillWidth: true
                columns: screen.chartsSideBySide ? 2 : 1
                uniformCellWidths: true
                columnSpacing: Theme.spacingXxLarge
                rowSpacing: Theme.spacingXxLarge

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: Theme.chartHeight + sportTitle.implicitHeight
                                            + 3 * Theme.spacingXLarge
                    color: Theme.panelBackground
                    radius: Theme.radiusLarge
                    border.width: Theme.cardBorderWidth
                    border.color: Theme.separator
                    Accessible.name: qsTrId("dashboard.bySport")

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: Theme.spacingXLarge
                        spacing: Theme.spacingLarge

                        Label {
                            id: sportTitle
                            text: qsTrId("dashboard.bySport")
                            font: Theme.sectionHeadline
                            color: Theme.textPrimary
                            Accessible.ignored: true
                        }

                        GraphsView {
                            id: sportChart
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            theme: ChartTheme {}

                            axisX: BarCategoryAxis {
                                categories: Library.sportBarLabels
                                gridVisible: false
                                subGridVisible: false
                                labelsVisible: true
                            }
                            axisY: ValueAxis {
                                min: 0
                                max: sportChart.barMax
                                titleText: Library.distanceAxis
                                titleFont.pixelSize: Theme.chartLabel.pixelSize
                                titleVisible: true
                                labelDecimals: 0
                                subTickCount: 0
                                lineVisible: false
                                tickInterval: ChartUtils.niceInterval(sportChart.barMax, 4)
                            }

                            // Headroom for the labels and bars. A display
                            // constant, not a formatted metric.
                            readonly property real barMax: {
                                var max = 0
                                for (let i = 0; i < Library.sportBarValues.length; i++) {
                                    max = Math.max(max, Library.sportBarValues[i])
                                }
                                return max > 0 ? max * 1.15 : 1
                            }

                            BarSeries {
                                id: sportBars
                                barWidth: 0.5
                                labelsVisible: false
                                BarSet {
                                    id: sportBarSet
                                    color: Theme.metricDistance
                                    borderWidth: 0
                                }
                            }
                        }
                    }
                }

                // The pace axis is negated, thus faster is up. Rust renders the
                // tick labels.
                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: Theme.chartHeight + trendTitle.implicitHeight
                                            + trendSubtitle.implicitHeight
                                            + 4 * Theme.spacingXLarge
                    color: Theme.panelBackground
                    radius: Theme.radiusLarge
                    border.width: Theme.cardBorderWidth
                    border.color: Theme.separator
                    Accessible.name: qsTrId("dashboard.trendTitle")

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: Theme.spacingXLarge
                        spacing: Theme.spacingSmall

                        Label {
                            id: trendTitle
                            text: qsTrId("dashboard.trendTitle")
                            font: Theme.sectionHeadline
                            color: Theme.textPrimary
                            Accessible.ignored: true
                        }
                        Label {
                            id: trendSubtitle
                            Layout.bottomMargin: Theme.spacingMedium
                            text: qsTrId("dashboard.likeForLike").arg(Library.paceSportName)
                            font: Theme.subheadline
                            color: Theme.textSecondary
                            Accessible.ignored: true
                        }

                        FontMetrics {
                            id: paceTickMetrics
                            font: Theme.chartLabel
                        }

                        GraphsView {
                            id: paceChart
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            marginLeft: ChartUtils.yLabelOverflow(Library.paceAxisLabels,
                                                                  paceTickMetrics)
                            theme: ChartTheme {}

                            // Only each `step`-th point has a date label,
                            // counted from the newest, thus long dates do not
                            // overlap. Half a label of space stays on the right
                            // for the newest label.
                            readonly property real widestDate: ChartUtils.widestLabel(
                                Library.paceDateTexts, paceTickMetrics)
                            readonly property int dateLabelStep: ChartUtils.labelStep(
                                Library.paceDateTexts.length, widestDate, plotArea.width,
                                Theme.spacingMedium)
                            marginRight: Math.max(20, Math.ceil(widestDate / 2))

                            axisX: ValueAxis {
                                id: dateAxis
                                min: -0.5
                                max: Math.max(0.5, Library.paceDateTexts.length - 0.5)
                                tickAnchor: Math.max(0, Library.paceDateTexts.length - 1)
                                tickInterval: paceChart.dateLabelStep
                                subTickCount: 0
                                gridVisible: false
                                // An index axis. Rust renders each point's
                                // date.
                                labelDelegate: Item {
                                    property string text
                                    implicitWidth: dateLabel.implicitWidth
                                    implicitHeight: dateLabel.implicitHeight
                                    Text {
                                        id: dateLabel
                                        text: {
                                            var idx = Math.round(parseFloat(parent.text))
                                            if (isNaN(idx)) {
                                                return ""
                                            }
                                            var dates = Library.paceDateTexts
                                            return idx >= 0 && idx < dates.length
                                                   ? dates[idx] : ""
                                        }
                                        font: Theme.chartLabel
                                        color: Theme.textSecondary
                                    }
                                }
                            }
                            axisY: ValueAxis {
                                id: paceAxis
                                min: Library.paceDomainLow
                                max: Library.paceDomainHigh
                                tickAnchor: Library.paceDomainLow
                                tickInterval: ChartUtils.spanInterval(Library.paceDomainLow,
                                                                      Library.paceDomainHigh,
                                                                      Library.paceAxisValues.length)
                                subTickCount: 0
                                // No axis line, tick marks or title: the title
                                // overlaps the labels, and each tick already
                                // shows "/500m".
                                color: "transparent"
                                titleVisible: false
                                labelDelegate: Item {
                                    property string text
                                    implicitWidth: paceLabel.implicitWidth
                                    implicitHeight: paceLabel.implicitHeight
                                    Text {
                                        id: paceLabel
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: ChartUtils.nearestLabel(
                                                  Library.paceAxisValues,
                                                  Library.paceAxisLabels,
                                                  parent.text)
                                        font: Theme.chartLabel
                                        color: Theme.textSecondary
                                    }
                                }
                            }

                            LineSeries {
                                id: paceLine
                                color: Theme.metricPace
                                width: 2
                            }
                        }
                    }

                    ChartCursor {
                        id: trendCursor
                        parent: paceChart
                        anchors.fill: parent
                        plotArea: paceChart.plotArea
                        xMin: dateAxis.min
                        xMax: dateAxis.max
                        yMin: Library.paceDomainLow
                        yMax: Library.paceDomainHigh
                        count: Library.paceDateTexts.length
                        nearest: x => Library.nearestPacePoint(x)
                        readout: Library.paceReadout(index)
                        markY: readout?.y
                        opens: true
                        Accessible.name: qsTrId("dashboard.trendTitle") + ", "
                                         + Library.paceSportName
                        onOpened: function(index) {
                            Library.selectWorkout(Library.paceReadout(index).workoutId)
                        }
                    }
                }
            }
        }
    }

    // One `replace()` for each change.
    function reloadSeries() {
        trendCursor.position.reset()
        sportBarSet.values = Library.sportBarValues
        paceLine.replace(ChartUtils.points(Library.paceSeries))
    }

    Component.onCompleted: reloadSeries()

    Connections {
        target: Library
        function onLibraryChanged() {
            screen.reloadSeries()
        }
    }
}
