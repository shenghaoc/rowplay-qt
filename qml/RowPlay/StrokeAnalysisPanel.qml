// SPDX-License-Identifier: GPL-3.0-or-later
// The stroke analysis. Each series has 500 points at most and loads with one
// replace(). The charts are in one tonal card (ADR 0013).
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

ColumnLayout {
    id: panel

    spacing: Theme.spacingMedium

    // The empty state.
    Rectangle {
        Layout.fillWidth: true
        visible: !Detail.hasStrokes
        implicitHeight: emptyColumn.implicitHeight + 2 * Theme.spacingXLarge
        radius: Theme.radiusLarge
        color: Theme.panelBackground
        border.width: Theme.cardBorderWidth
        border.color: Theme.separator

        ColumnLayout {
            id: emptyColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: Theme.spacingXLarge
            spacing: Theme.spacingXSmall

            Label {
                Layout.fillWidth: true
                text: qsTrId("workoutList.strokeNo")
                font: Theme.sectionHeadline
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
            Label {
                Layout.fillWidth: true
                text: qsTrId("inspector.noStrokeData")
                font: Theme.body
                color: Theme.textSecondary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
        }
    }

    Rectangle {
        Layout.fillWidth: true
        visible: Detail.hasStrokes
        implicitHeight: chartsColumn.implicitHeight + 2 * Theme.spacingXLarge
        radius: Theme.radiusLarge
        color: Theme.panelBackground
        border.width: Theme.cardBorderWidth
        border.color: Theme.separator

        ColumnLayout {
            id: chartsColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Theme.spacingXLarge
            spacing: Theme.spacingLarge

            // The header and the summary numbers. Rust supplies the values.
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Theme.spacingXSmall

                Label {
                    text: qsTrId("inspector.sectionPerStroke")
                    font: Theme.sectionHeadline
                    color: Theme.textPrimary
                    Accessible.name: text
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: Theme.spacingXLarge

                    Label {
                        text: qsTrId("replay.mStrokeCount") + ": " + Detail.strokeCount
                        font: Theme.subheadline
                        color: Theme.textSecondary
                        Accessible.name: text
                    }
                    Label {
                        text: qsTrId("replay.mAvgPace") + ": " + Detail.averagePaceText
                        font: Theme.subheadline
                        color: Theme.textSecondary
                        Accessible.name: text
                    }
                    Label {
                        text: qsTrId("replay.mAvgPower") + ": "
                              + Detail.averageWattsText + " W"
                        font: Theme.subheadline
                        color: Theme.textSecondary
                        Accessible.name: text
                    }
                }
            }

            // Pace, negated so that faster is up.
            StrokeChart {
                id: paceChart
                Layout.fillWidth: true
                Layout.preferredHeight: Theme.chartStrokeHeight
                titleText: qsTrId("replay.cPace")
                yMin: Detail.paceDomainLow
                yMax: Detail.paceDomainHigh
                // The plotted values are negated seconds per 500 m.
                axisValues: Detail.paceAxisValues
                axisLabels: Detail.paceAxisLabels
                seriesColor: Theme.metricPace
                flatSeries: Detail.paceSeries
                ruleY: Detail.averagePaceRuleY
                boundaryLines: Detail.splitBoundaries
                accessibleText: qsTrId("replay.cPace") + ", " + Detail.averagePaceText
            }

            StrokeChart {
                Layout.fillWidth: true
                Layout.preferredHeight: Theme.chartStrokeHeight
                titleText: qsTrId("replay.cPower") + " (W)"
                minimumLabelOverflow: paceChart.labelOverflow
                yMin: 0
                yMax: Math.max(Detail.peakWatts, Detail.averageWatts, 1.0) * 1.1
                seriesColor: Theme.metricWatts
                flatSeries: Detail.powerSeries
                ruleY: Detail.averageWatts > 0 ? Detail.averageWatts : NaN
                boundaryLines: Detail.splitBoundaries
                accessibleText: qsTrId("replay.cPower") + ", "
                                + Detail.averageWattsText + " W"
            }

            // The heart-rate chart draws only the first segment without a gap,
            // not the segments after a belt dropout (docs/source-map.md).
            GridLayout {
                Layout.fillWidth: true
                columns: width >= 2 * Theme.px(240) + columnSpacing ? 2 : 1
                columnSpacing: Theme.spacingXLarge
                rowSpacing: Theme.spacingLarge

                StrokeChart {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: Theme.chartStrokeHeight
                    titleText: qsTrId("replay.cRate")
                    minimumLabelOverflow: paceChart.labelOverflow
                    yMin: 0
                    yMax: Detail.rateMax > 0 ? Detail.rateMax * 1.15 : 40
                    seriesColor: Theme.metricCadence
                    flatSeries: Detail.rateSeries
                    ruleY: NaN
                    boundaryLines: Detail.splitBoundaries
                    accessibleText: qsTrId("replay.cRate")
                }

                StrokeChart {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: Theme.chartStrokeHeight
                    titleText: qsTrId("replay.cHeart")
                    minimumLabelOverflow: paceChart.labelOverflow
                    yMin: 0
                    yMax: Detail.hrMax > 0 ? Detail.hrMax * 1.15 : 180
                    seriesColor: Theme.metricHeartRate
                    flatSeries: Detail.hrSegmentsJson.length > 0
                                ? Detail.hrSegmentsJson[0] : []
                    ruleY: NaN
                    boundaryLines: Detail.splitBoundaries
                    accessibleText: qsTrId("replay.cHeart")
                }
            }

            Label {
                Layout.alignment: Qt.AlignRight
                text: qsTrId("dashboard.distance") + " (" + Detail.distanceAxis + ")"
                font: Theme.metricLabel
                color: Theme.textSecondary
                Accessible.name: text
            }
        }
    }
}
