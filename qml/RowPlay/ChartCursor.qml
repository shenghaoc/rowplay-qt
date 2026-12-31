// SPDX-License-Identifier: GPL-3.0-or-later
// The cursor of a chart: a line and a mark at one point, and a card with its
// values. The pointer moves it, and so do the arrow keys, Home and End.
// Put it on the GraphsView with the same size.
//
// Qt Graphs gives no hover signal between two points of a line or in a gap
// (docs/qt-bridges-notes.md), thus a HoverHandler on the full chart moves the
// cursor. Rust finds the nearest point and gives its values.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

Item {
    id: cursor

    /// The plot area of the GraphsView, and the ranges of its axes.
    required property rect plotArea
    required property real xMin
    required property real xMax
    required property real yMin
    required property real yMax
    /// The number of points.
    required property int count
    property ChartCursorState position: ChartCursorState {}
    /// Returns the point nearest to an x value of the axis.
    required property var nearest
    /// The values of the point: { x, title, rows: [{ labelId, valueText, role }] },
    /// or null.
    required property var readout
    /// The y value of the mark. It is undefined or null in a gap.
    property var markY
    property color markColor: Theme.metricPace
    /// True if a click or Enter opens the point.
    property bool opens: false

    signal opened(int index)

    /// The point with the cursor, or -1.
    readonly property int index: position.index
    readonly property bool cardShown: shown && position.cardChart === cursor

    readonly property bool shown: readout !== null && readout !== undefined
    readonly property real lineX: shown ? plotX(readout.x) : 0
    readonly property string spokenText: {
        if (!shown) {
            return ""
        }
        const parts = readout.title ? [readout.title] : []
        for (const row of readout.rows) {
            parts.push(qsTrId(row.labelId) + " " + row.valueText)
        }
        return parts.join(", ")
    }

    function plotX(x) {
        return plotArea.x + (x - xMin) / (xMax - xMin) * plotArea.width
    }

    function nearestTo(px) {
        return nearest(xMin + (px - plotArea.x) / plotArea.width * (xMax - xMin))
    }

    function step(target) {
        if (count > 0) {
            position.stepTo(cursor, Math.max(0, Math.min(count - 1, target)))
            Accessible.announce(spokenText)
        }
    }

    // The chart can be out of view when Tab gives it the focus.
    function showInView() {
        for (let item = parent; item; item = item.parent) {
            const view = item as Flickable
            if (view && view.contentHeight > view.height) {
                view.positionViewAtChild(cursor, Flickable.Contain)
                return
            }
        }
    }

    activeFocusOnTab: count > 0
    onActiveFocusChanged: {
        if (activeFocus) {
            showInView()
            position.stepTo(cursor, Math.max(0, position.keyIndex))
        } else {
            position.focusLeft(cursor)
        }
    }
    Keys.onLeftPressed: step(position.keyIndex - 1)
    Keys.onRightPressed: step(position.keyIndex + 1)
    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_Home) {
            step(0)
            event.accepted = true
        } else if (event.key === Qt.Key_End) {
            step(count - 1)
            event.accepted = true
        }
    }
    Keys.onReturnPressed: function(event) {
        event.accepted = openPoint(index)
    }
    Keys.onEnterPressed: function(event) {
        event.accepted = openPoint(index)
    }

    function openPoint(point) {
        if (!opens || point < 0) {
            return false
        }
        opened(point)
        return true
    }

    Accessible.role: Accessible.Chart
    Accessible.focusable: count > 0
    Accessible.focused: activeFocus
    Accessible.description: spokenText
    Accessible.onPressAction: openPoint(index)

    HoverHandler {
        id: hover
        enabled: cursor.count > 0
        cursorShape: cursor.opens ? Qt.PointingHandCursor : Qt.ArrowCursor
        // Qt also sends a hover event when the chart moves below a pointer
        // that rests. The cursor of the keyboard must then stay. Thus the
        // first event only gives the start position.
        property var lastPosition: null
        onPointChanged: {
            const place = point.scenePosition
            if (hovered && lastPosition !== null && place !== lastPosition) {
                cursor.position.pointTo(cursor, cursor.nearestTo(point.position.x))
            }
            lastPosition = hovered ? place : null
        }
        onHoveredChanged: {
            if (!hovered) {
                lastPosition = null
                cursor.position.pointerLeft(cursor)
            }
        }
    }

    TapHandler {
        enabled: cursor.opens && cursor.count > 0
        onTapped: function(eventPoint) {
            cursor.openPoint(cursor.nearestTo(eventPoint.position.x))
        }
    }

    FocusRing {
        visible: cursor.activeFocus
    }

    Rectangle {
        visible: cursor.shown
        x: Math.round(cursor.lineX - width / 2)
        y: cursor.plotArea.y
        width: Theme.ruleWidth
        height: cursor.plotArea.height
        color: Theme.textSecondary
    }

    Rectangle {
        readonly property real position: (cursor.yMax - Number(cursor.markY))
                                         / (cursor.yMax - cursor.yMin)
        visible: cursor.shown && cursor.markY !== null && cursor.markY !== undefined
        width: Theme.px(9)
        height: width
        radius: width / 2
        x: cursor.lineX - width / 2
        y: visible ? cursor.plotArea.y + position * cursor.plotArea.height - height / 2 : 0
        color: cursor.markColor
        border.width: Theme.px(2)
        border.color: Theme.panelBackground
    }

    // The card is adjacent to the line and stays in the chart.
    Rectangle {
        id: card
        readonly property real gap: Theme.spacingLarge
        readonly property bool fitsRight: cursor.lineX + gap + width <= cursor.width
        visible: cursor.cardShown
        width: values.implicitWidth + 2 * Theme.spacingMedium
        height: values.implicitHeight + 2 * Theme.spacingSmall
        x: Math.max(0, fitsRight ? cursor.lineX + gap : cursor.lineX - gap - width)
        y: Math.max(0, Math.min(cursor.height - height,
                                cursor.plotArea.y + (cursor.plotArea.height - height) / 2))
        radius: Theme.radiusSmall
        color: Theme.windowBackground
        border.width: Theme.outlineWidth
        border.color: Theme.separator

        ColumnLayout {
            id: values
            anchors.centerIn: parent
            spacing: Theme.spacingXxSmall

            Label {
                visible: text.length > 0
                Layout.maximumWidth: Theme.px(220)
                text: cursor.shown && cursor.readout.title ? cursor.readout.title : ""
                font: Theme.sectionHeadline
                color: Theme.textPrimary
                elide: Text.ElideRight
                Accessible.ignored: true
            }

            Repeater {
                model: cursor.shown ? cursor.readout.rows : []

                RowLayout {
                    id: row
                    required property var modelData
                    spacing: Theme.spacingLarge

                    Label {
                        Layout.fillWidth: true
                        text: qsTrId(row.modelData.labelId)
                        font: Theme.metricLabel
                        color: Theme.textSecondary
                        Accessible.ignored: true
                    }
                    Label {
                        text: row.modelData.valueText
                        font: Theme.metricLabel
                        color: Theme.metricColor(row.modelData.role)
                        Accessible.ignored: true
                    }
                }
            }
        }
    }
}
