// SPDX-License-Identifier: GPL-3.0-or-later
// The workout detail (ADR 0013, ADR 0015): header, metric strip, stroke
// analysis, table of splits or intervals, and targets.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

Pane {
    id: screen

    // The page margin is in the scroll view, thus the scroll bar is at the
    // pane's edge.
    padding: 0
    readonly property real pageMargin: Theme.spacingXxxLarge

    // For the QML test of the Replay reason (tests/quick/tst_library_and_detail.qml).
    readonly property alias replayButton: replayButton
    readonly property alias replayHint: replayHint

    // True when the column has space for two panes. The stroke charts are then
    // adjacent to the summary and the splits. The width comes from the pane,
    // thus a scroll bar cannot change the layout.
    readonly property bool supporting: Theme.twoPanesFit(Window.width, width, pageMargin)

    ScrollView {
        id: scroll
        anchors.fill: parent
        clip: true
        // Not `parent.width`: that is the column's own implicit width, which is
        // narrower than the pane.
        contentWidth: availableWidth
        contentHeight: content.height + 2 * screen.pageMargin
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        // The sections. One of the two layouts below places them with
        // `LayoutItemProxy`. A proxy shows the section that it controls, thus
        // an optional section sets `visible` on its proxies, not on itself.
        Item {
            id: content

            readonly property bool hasComments: Detail.hasComments
            readonly property bool hasStrip: Detail.stripJson.length > 0
            readonly property bool hasSplits: Detail.splitsJson.length > 0
            readonly property bool hasTargets: Detail.targetsJson.length > 0
            width: Math.min(scroll.availableWidth - 2 * screen.pageMargin,
                            Theme.contentMaxWidth)
            x: (scroll.availableWidth - width) / 2
            y: screen.pageMargin
            height: screen.supporting ? paneLayout.implicitHeight
                                      : columnLayout.implicitHeight

            RowLayout {
                id: header
                Layout.fillWidth: true
                spacing: Theme.spacingLarge

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingSmall

                    Label {
                        Layout.fillWidth: true
                        text: Detail.workoutType
                        font: Theme.pageTitle
                        color: Theme.textPrimary
                        elide: Text.ElideRight
                        Accessible.name: text
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Theme.spacingMedium

                        // The sport name is a trademark and has no translation.
                        Rectangle {
                            visible: Detail.sportName.length > 0
                            implicitWidth: sportLabel.implicitWidth + 2 * Theme.spacingMedium
                            implicitHeight: sportLabel.implicitHeight + Theme.spacingXSmall
                            radius: height / 2
                            color: Theme.segmentTrack
                            border.width: Theme.cardBorderWidth
                            border.color: Theme.separator

                            Label {
                                id: sportLabel
                                anchors.centerIn: parent
                                text: Detail.sportName
                                font: Theme.metricLabel
                                color: Theme.controlText
                                Accessible.name: text
                            }
                        }

                        Label {
                            Layout.fillWidth: true
                            text: [Detail.dateText, Detail.timeText,
                                   Detail.sourceText,
                                   Detail.isInterval
                                   ? qsTrId("workout.tag.interval") : ""]
                                  .filter(function(part) { return part.length > 0 })
                                  .join("  ")
                            font: Theme.subheadline
                            color: Theme.textSecondary
                            elide: Text.ElideRight
                            // Rust gives the date, time and source. QML
                            // translates the interval tag.
                            Accessible.name: Detail.isInterval
                                             ? Detail.headerAccessible + ", "
                                               + qsTrId("workout.tag.interval")
                                             : Detail.headerAccessible
                        }
                    }
                }

                // Below the button, a hint tells why Replay is not available.
                // The hint wraps in a third of the row at most.
                ColumnLayout {
                    Layout.alignment: Qt.AlignTop
                    Layout.maximumWidth: Math.max(replayButton.implicitWidth,
                                                  Math.min(Theme.px(200),
                                                           header.width / 3))
                    spacing: Theme.spacingXSmall

                    Button {
                        id: replayButton
                        Layout.alignment: Qt.AlignRight
                        text: qsTrId("common.replay")
                        highlighted: true
                        enabled: Detail.hasStrokeData && !Sync.isRunning
                        Accessible.name: text
                        Accessible.description: replayHint.visible ? replayHint.text : ""
                        onClicked: Library.requestReplay(Sync.isRunning)
                    }
                    // Plain text, thus a screen reader gets to it after the
                    // button. A disabled button takes no focus, and only some
                    // readers speak its description.
                    Label {
                        id: replayHint
                        Layout.fillWidth: true
                        visible: !Detail.hasStrokeData
                        text: qsTrId("replay.noStrokeDataHint")
                        font: Theme.subheadline
                        color: Theme.textSecondary
                        wrapMode: Text.WordWrap
                        horizontalAlignment: Text.AlignRight
                        Accessible.name: text
                    }
                }
            }

            Label {
                id: comments
                Layout.fillWidth: true
                // Running text stays at a readable width.
                Layout.maximumWidth: Theme.readableWidth
                text: Detail.comments
                font: Theme.body
                color: Theme.textSecondary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }

            // Equal, balanced columns. The caption names the metric, thus
            // colour is not the only cue.
            Rectangle {
                id: stripCard
                Layout.fillWidth: true
                implicitHeight: stripGrid.implicitHeight + 2 * Theme.spacingXLarge
                radius: Theme.radiusLarge
                color: Theme.panelBackground
                border.width: Theme.cardBorderWidth
                border.color: Theme.separator

                GridLayout {
                    id: stripGrid
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Theme.spacingXLarge
                    columns: Theme.balancedColumns(Detail.stripJson.length, width,
                                                   Theme.px(120), columnSpacing)
                    uniformCellWidths: true
                    columnSpacing: Theme.spacingLarge
                    rowSpacing: Theme.spacingXLarge

                    Repeater {
                        model: Detail.stripJson

                        ColumnLayout {
                            id: stripTile
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: Theme.spacingXSmall
                            Accessible.name: modelData.accessibleLabelId
                                             ? qsTrId(modelData.accessibleLabelId)
                                             : qsTrId(modelData.labelId)
                            Accessible.description: modelData.accessibleValue
                                                    ? modelData.accessibleValue
                                                    : modelData.valueText

                            Label {
                                Layout.fillWidth: true
                                text: qsTrId(stripTile.modelData.labelId)
                                font: Theme.metricLabel
                                color: Theme.textSecondary
                                elide: Text.ElideRight
                                Accessible.ignored: true
                            }
                            Label {
                                Layout.fillWidth: true
                                text: stripTile.modelData.valueText
                                font: Theme.stripMetric
                                color: Theme.metricColor(stripTile.modelData.role)
                                elide: Text.ElideRight
                                fontSizeMode: Text.HorizontalFit
                                minimumPixelSize: Theme.fontPx(13)
                                Accessible.ignored: true
                            }
                        }
                    }
                }
            }

            StrokeAnalysisPanel {
                id: strokePanel
                Layout.fillWidth: true
            }

            // The number column, then six metric columns aligned to the right.
            // Each column is as wide as its widest text, and the metric columns
            // share the spare width. Thus no value is elided. If the content
            // does not fit, the table scrolls horizontally in its card.
            Rectangle {
                id: splitsCard
                Layout.fillWidth: true
                implicitHeight: splitsColumn.implicitHeight + 2 * Theme.spacingXLarge
                radius: Theme.radiusLarge
                color: Theme.panelBackground
                border.width: Theme.cardBorderWidth
                border.color: Theme.separator

                // One key for each column, in the sequence of
                // `Detail.splitColumnIds`.
                readonly property var cellKeys: [
                    "numberText", "distanceText", "timeText", "paceText",
                    "cadenceText", "powerText", "hrText"
                ]
                // The widest of the header and all rows. Read the two fonts,
                // because `advanceWidth()` registers no binding dependency
                // (docs/qt-bridges-notes.md).
                readonly property var contentWidths: {
                    void headerMetrics.font
                    void valueMetrics.font
                    var ids = Detail.splitColumnIds
                    var rows = Detail.splitsJson
                    var widths = []
                    for (let c = 0; c < cellKeys.length; ++c) {
                        let w = headerMetrics.advanceWidth(qsTrId(ids[c]))
                        for (let r = 0; r < rows.length; ++r) {
                            w = Math.max(w, valueMetrics.advanceWidth(rows[r][cellKeys[c]]))
                        }
                        widths.push(Math.ceil(w) + Theme.px(4))
                    }
                    return widths
                }
                readonly property real minimumTableWidth: {
                    var sum = 0
                    for (let c = 0; c < contentWidths.length; ++c) {
                        sum += contentWidths[c]
                    }
                    return sum + (contentWidths.length - 1) * Theme.spacingLarge
                }
                readonly property real tableWidth: Math.max(splitsScroller.width,
                                                            minimumTableWidth)
                // Whole pixels: Qt Quick Layouts rounds each width up, thus
                // fractional shares clip the last column. The metric columns
                // share the spare width, and the last column gets the
                // remainder.
                readonly property var columnWidths: {
                    var n = contentWidths.length - 1
                    var spare = Math.max(0, Math.floor(tableWidth - minimumTableWidth))
                    var share = Math.floor(spare / n)
                    var widths = []
                    for (let c = 0; c < contentWidths.length; ++c) {
                        widths.push(contentWidths[c] + (c > 0 ? share : 0)
                                    + (c === n ? spare - share * n : 0))
                    }
                    return widths
                }

                FontMetrics { id: headerMetrics; font: Theme.metricLabel }
                FontMetrics { id: valueMetrics; font: Theme.tabularBody }

                ColumnLayout {
                    id: splitsColumn
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Theme.spacingXLarge
                    spacing: 0

                    Label {
                        Layout.bottomMargin: Theme.spacingLarge
                        text: qsTrId(Detail.splitsSectionId)
                        font: Theme.sectionHeadline
                        color: Theme.textPrimary
                        Accessible.name: text
                    }

                    Flickable {
                        id: splitsScroller
                        Layout.fillWidth: true
                        Layout.preferredHeight: splitsTable.implicitHeight
                                                + (interactive ? splitsScrollBar.height : 0)
                        contentWidth: splitsCard.tableWidth
                        contentHeight: splitsTable.implicitHeight
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds
                        interactive: contentWidth > width + 0.5
                        clip: true
                        ScrollBar.horizontal: ScrollBar {
                            id: splitsScrollBar
                            policy: splitsScroller.interactive ? ScrollBar.AlwaysOn
                                                               : ScrollBar.AlwaysOff
                        }

                        ColumnLayout {
                            id: splitsTable
                            width: splitsCard.tableWidth
                            spacing: 0

                            RowLayout {
                                Layout.bottomMargin: Theme.spacingSmall
                                spacing: Theme.spacingLarge

                                Repeater {
                                    model: Detail.splitColumnIds

                                    Label {
                                        required property string modelData
                                        required property int index
                                        Layout.preferredWidth: splitsCard.columnWidths[index]
                                        text: qsTrId(modelData)
                                        font: Theme.metricLabel
                                        color: Theme.textSecondary
                                        horizontalAlignment: index > 0 ? Text.AlignRight
                                                                       : Text.AlignLeft
                                        Accessible.ignored: true
                                    }
                                }
                            }

                            Repeater {
                                model: Detail.splitsJson

                                ColumnLayout {
                                    id: splitRow

                                    required property var modelData
                                    // A rest row uses the secondary text
                                    // colour. The metric colours are for work
                                    // rows.
                                    readonly property bool rest: modelData.isRest === true
                                    readonly property var tones: [
                                        Theme.textSecondary, Theme.metricDistance,
                                        Theme.textPrimary, Theme.metricPace,
                                        Theme.metricCadence, Theme.metricWatts,
                                        Theme.metricHeartRate
                                    ]

                                    Layout.fillWidth: true
                                    spacing: 0
                                    // The row number identifies the row. The
                                    // table title is the description.
                                    Accessible.name: modelData.numberText + ": "
                                                     + modelData.distanceText + ", "
                                                     + modelData.timeText + ", "
                                                     + modelData.paceText
                                    Accessible.description: qsTrId(Detail.splitsSectionId)

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: Theme.hairline
                                        color: Theme.separator
                                    }

                                    RowLayout {
                                        Layout.preferredHeight: Theme.controlHeight
                                        spacing: Theme.spacingLarge

                                        // The row number from Rust (it starts
                                        // at 1), then the six metrics.
                                        Repeater {
                                            model: splitsCard.cellKeys

                                            Label {
                                                required property string modelData
                                                required property int index
                                                Layout.preferredWidth: splitsCard.columnWidths[index]
                                                text: splitRow.modelData[modelData]
                                                font: Theme.tabularBody
                                                color: index === 0 || splitRow.rest
                                                       ? Theme.textSecondary
                                                       : splitRow.tones[index]
                                                horizontalAlignment: index > 0 ? Text.AlignRight
                                                                               : Text.AlignLeft
                                                Accessible.ignored: true
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: targetsCard
                Layout.fillWidth: true
                implicitHeight: targetsColumn.implicitHeight + 2 * Theme.spacingXLarge
                radius: Theme.radiusLarge
                color: Theme.panelBackground
                border.width: Theme.cardBorderWidth
                border.color: Theme.separator

                ColumnLayout {
                    id: targetsColumn
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Theme.spacingXLarge
                    spacing: Theme.spacingMedium

                    Label {
                        text: qsTrId("replay.targetsTitle")
                        font: Theme.sectionHeadline
                        color: Theme.textPrimary
                        Accessible.name: text
                    }

                    Repeater {
                        model: Detail.targetsJson

                        RowLayout {
                            id: targetRow
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: Theme.spacingLarge

                            Label {
                                Layout.preferredWidth: Theme.px(180)
                                text: qsTrId(targetRow.modelData.labelId)
                                font: Theme.subheadline
                                color: Theme.textSecondary
                                elide: Text.ElideRight
                                Accessible.ignored: true
                            }
                            Label {
                                Layout.fillWidth: true
                                text: targetRow.modelData.valueText
                                font: Theme.tabularBody
                                color: Theme.textPrimary
                                Accessible.name: qsTrId(targetRow.modelData.labelId) + ": "
                                                 + targetRow.modelData.valueText
                            }
                        }
                    }
                }
            }

            // One column: every section in the order above.
            ColumnLayout {
                id: columnLayout
                visible: !screen.supporting
                width: parent.width
                spacing: Theme.spacingXxLarge

                LayoutItemProxy { target: header }
                LayoutItemProxy { target: comments; visible: content.hasComments }
                LayoutItemProxy { target: stripCard; visible: content.hasStrip }
                LayoutItemProxy { target: strokePanel }
                LayoutItemProxy { target: splitsCard; visible: content.hasSplits }
                LayoutItemProxy { target: targetsCard; visible: content.hasTargets }
            }

            // The supporting pane: the summary, the splits and the targets
            // adjacent to the charts.
            ColumnLayout {
                id: paneLayout
                visible: screen.supporting
                width: parent.width
                spacing: Theme.spacingXxLarge

                LayoutItemProxy { target: header }
                LayoutItemProxy { target: comments; visible: content.hasComments }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingXxLarge

                    ColumnLayout {
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.horizontalStretchFactor: 1
                        spacing: Theme.spacingXxLarge

                        LayoutItemProxy { target: stripCard; visible: content.hasStrip }
                        LayoutItemProxy { target: splitsCard; visible: content.hasSplits }
                        LayoutItemProxy { target: targetsCard; visible: content.hasTargets }
                    }
                    ColumnLayout {
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.horizontalStretchFactor: 1
                        spacing: Theme.spacingXxLarge

                        LayoutItemProxy { target: strokePanel }
                    }
                }
            }
        }
    }
}
