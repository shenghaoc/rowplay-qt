// SPDX-License-Identifier: GPL-3.0-or-later
// The library sidebar. Keyboard: the arrows move and select, Enter and Space
// choose, Escape clears.
//
// The fields, the sort menu and the rows are the style's own controls
// (ADR 0013, ADR 0015). Below the expanded width class, the shell shows the
// panel in a drawer, which closes when the user chooses a workout.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

Pane {
    id: panel

    /// True while the panel is the drawer of the shell. Then Escape in the
    /// list closes the drawer and does not clear the selection.
    property bool inDrawer: false

    /// The user chose a workout with a click, Enter or Space. The arrows
    /// select but do not emit this signal.
    signal workoutChosen()

    /// For StandardKey.Find of the shell.
    function focusSearch() {
        searchField.forceActiveFocus(Qt.ShortcutFocusReason)
        searchField.selectAll()
    }

    /// For the open drawer, thus the arrows work immediately.
    function focusList() {
        listView.forceActiveFocus(Qt.OtherFocusReason)
    }

    function choose(workoutId) {
        Library.selectWorkout(workoutId)
        workoutChosen()
    }

    /// For the runtime-error gate.
    function enterDateRange(from, to) {
        dateFromField.text = from
        dateToField.text = to
        applyDateRange()
    }

    /// For the runtime-error gate. Types a date range with real key events
    /// (`keys`) and Tab, thus editingFinished and the reset of the Library
    /// model run from key delivery. Returns the focus target of Tab, the range
    /// in Library and the row count.
    function typeDateRange(keys, from, to) {
        dateFromField.clear()
        dateToField.clear()
        dateFromField.forceActiveFocus(Qt.TabFocusReason)
        keys.type(from)
        keys.tab()
        const tabbedToTo = dateToField.activeFocus
        if (!tabbedToTo)
            dateToField.forceActiveFocus(Qt.TabFocusReason)
        keys.type(to)
        keys.tab()
        return "focus " + (tabbedToTo ? "moved" : "stayed")
                + " | range " + Library.dateFrom + " " + Library.dateTo
                + " | rows " + Library.filteredCount + " of " + Library.totalCount
                + " | view " + listView.count
    }

    /// For the runtime-error gate.
    function showSortMenu(open) {
        if (open) {
            sortMenu.open()
        } else {
            sortMenu.close()
        }
    }

    /// For the gate's access-key contract.
    function sortMenuOpened() {
        return sortMenu.opened
    }

    /// The sort menu items in field order, for the gate's access-key contract.
    function sortMenuItems() {
        const items = []
        for (let i = 0; i < sortMenu.count; ++i) {
            const item = sortMenu.itemAt(i) as MenuItem
            if (item && item.checkable) {
                items.push(item)
            }
        }
        return items
    }

    // The search row is in the band of the content toolbar.
    topPadding: Math.round((Theme.toolbarHeight - Theme.controlHeight) / 2)
    leftPadding: Theme.spacingMedium + Theme.px(2)
    rightPadding: Theme.spacingMedium + Theme.px(2)
    bottomPadding: 0

    background: Rectangle {
        color: Theme.sidebarBackground
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Theme.spacingMedium

        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spacingXSmall

            // A TextField, because SearchField draws no placeholder.
            TextField {
                id: searchField
                Layout.fillWidth: true
                placeholderText: qsTrId("workoutList.searchComments")
                Accessible.name: qsTrId("workoutList.search")
                // Debounce the filter. A rebuild of 5000 workouts takes
                // approximately 65 ms.
                onTextChanged: searchDebounce.restart()
            }

            ToolButton {
                id: sortButton
                display: AbstractButton.IconOnly
                icon.name: Glyphs.iconName("arrow.up.arrow.down")
                icon.source: Glyphs.iconSource("arrow.up.arrow.down")
                icon.color: enabled ? Theme.textPrimary : Theme.textDisabled
                icon.width: Theme.iconSize
                icon.height: Theme.iconSize
                text: qsTrId("workoutList.sortGroup")
                focusPolicy: Qt.TabFocus
                hoverEnabled: true
                Accessible.name: text
                ToolTip.visible: hovered && !sortMenu.visible
                ToolTip.delay: 600
                ToolTip.text: text
                onClicked: sortMenu.open()

                Menu {
                    id: sortMenu
                    y: sortButton.height + Theme.spacingXSmall

                    Repeater {
                        model: Library.sortFieldIds

                        MenuItem {
                            required property string modelData
                            required property int index
                            readonly property bool active: Library.sortFieldIndex === index

                            // The sort arrow is after the label, because an
                            // item icon moves the label out of line. Each
                            // field has an access key (Tr.m, ADR 0019).
                            text: active ? Tr.m(modelData) + (Library.sortAscending ? " ↑" : " ↓")
                                         : Tr.m(modelData)
                            checkable: true
                            checked: active
                            Accessible.name: active ? qsTrId(modelData) + (Library.sortAscending ? " ↑" : " ↓")
                                                    : qsTrId(modelData)
                            // A click on the active field reverses its
                            // direction.
                            onTriggered: {
                                Library.toggleSort(index)
                                checked = Qt.binding(function() { return active })
                            }
                        }
                    }
                }
            }
        }

        Timer {
            id: searchDebounce
            interval: 250
            onTriggered: Library.setSearchText(searchField.text)
        }

        // The date-range filter. A label names each field, thus the
        // placeholder can show the format. The message below a refused field
        // tells the mistake.
        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Theme.spacingSmall
            rowSpacing: Theme.spacingXSmall

            Repeater {
                model: ["workoutList.dateFrom", "workoutList.dateTo"]

                Label {
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    text: qsTrId(modelData)
                    font: Theme.subheadline
                    color: Theme.textSecondary
                    elide: Text.ElideRight
                    // The field has the name.
                    Accessible.ignored: true
                }
            }

            TextField {
                id: dateFromField
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                placeholderText: qsTrId("workoutList.dateFormat")
                Accessible.name: qsTrId("workoutList.dateFrom")
                Accessible.description: panel.dateFromMessage || placeholderText
                onEditingFinished: panel.applyDateRange()
            }

            TextField {
                id: dateToField
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                placeholderText: qsTrId("workoutList.dateFormat")
                Accessible.name: qsTrId("workoutList.dateTo")
                Accessible.description: panel.dateToMessage || placeholderText
                onEditingFinished: panel.applyDateRange()
            }

            Repeater {
                model: [panel.dateFromMessage, panel.dateToMessage]

                Label {
                    required property string modelData
                    required property int index
                    Layout.row: 2
                    Layout.column: index
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    visible: modelData.length > 0
                    text: modelData
                    font: Theme.subheadline
                    color: Theme.alertRed
                    wrapMode: Text.WordWrap
                    // The field gives the message to screen readers.
                    Accessible.ignored: true
                }
            }
        }

        Label {
            Layout.fillWidth: true
            Layout.leftMargin: Theme.spacingXSmall
            Layout.topMargin: Theme.spacingXxSmall
            text: qsTrId("workoutList.matching", Library.filteredCount)
            font: Theme.subheadline
            color: Theme.textSecondary
            elide: Text.ElideRight
            Accessible.name: text
        }

        Label {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: Library.filteredCount === 0
            text: Library.cacheError.length > 0 ? Library.cacheError
                                                : qsTrId("workoutList.empty")
            color: Library.cacheError.length > 0 ? Theme.alertRed
                                                 : Theme.textSecondary
            font: Theme.body
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
            Accessible.name: text
        }

        // The container lets the focus ring go around the list. A ListView
        // clips its children to its content.
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: Library.filteredCount > 0

            // The ScrollView gives space to a scroll bar that is not transient
            // (macOS with a mouse, Windows, Fusion).
            ScrollView {
                id: listScroll
                anchors.fill: parent

                ListView {
                    id: listView
                    clip: true
                    model: Library
                    spacing: Theme.spacingXxSmall
                    bottomMargin: Theme.spacingMedium
                    // The model resets on each rebuild, thus the selection
                    // uses the workout id.
                    currentIndex: -1
                    // True if the selected row is in view. A search, a filter
                    // or a scroll can move it out of view.
                    readonly property bool selectionInView: {
                        const top = contentY
                        const bottom = contentY + height
                        const rows = contentItem.children
                        for (let i = 0; i < rows.length; ++i) {
                            const row = rows[i]
                            if (row.selected === true && row.visible
                                    && row.y + row.height > top && row.y < bottom) {
                                return true
                            }
                        }
                        return false
                    }
                    Keys.onPressed: function(event) {
                        if (event.key === Qt.Key_Escape && !panel.inDrawer) {
                            Library.clearSelection()
                            event.accepted = true
                        }
                    }

                    // Each row of a day has section_text.
                    section.property: "section_text"
                    section.delegate: Label {
                        required property string section
                        width: ListView.view.width
                        topPadding: Theme.spacingMedium
                        bottomPadding: Theme.spacingXxSmall
                        leftPadding: Theme.spacingSmall
                        text: section
                        font: Theme.sidebarSection
                        color: Theme.textSecondary
                        elide: Text.ElideRight
                        Accessible.ignored: true
                    }

                    // A row is the item delegate of the style, with the
                    // workout data as its content (the list-delegate exception
                    // of ADR 0015). While the list has no focus, the selected
                    // row shows a neutral wash.
                    delegate: ItemDelegate {
                        id: rowItem

                        // The role names are the QModelItem field names.
                        required property int workout_id
                        required property string title
                        required property string time_text
                        required property string distance_text
                        required property string pace_text
                        required property string sport_key
                        required property string sport_name
                        required property bool is_pb
                        required property string section_text
                        required property string accessible_text

                        width: ListView.view.width
                        highlighted: selected && listView.activeFocus
                        focusPolicy: Qt.NoFocus
                        Accessible.name: accessible_text
                        Accessible.role: Accessible.ListItem

                        readonly property bool selected: Library.selectedWorkoutId === workout_id
                        readonly property color primaryText: highlighted ? palette.highlightedText
                                                                         : Theme.textPrimary
                        readonly property color secondaryText: highlighted ? palette.highlightedText
                                                                           : Theme.textSecondary

                        onClicked: {
                            // A click gives focus to the list.
                            listView.forceActiveFocus(Qt.MouseFocusReason)
                            panel.choose(rowItem.workout_id)
                        }

                        contentItem: Item {
                            implicitWidth: rowContent.implicitWidth
                            implicitHeight: rowContent.implicitHeight

                            Rectangle {
                                anchors.fill: parent
                                visible: rowItem.selected && !listView.activeFocus
                                color: Theme.selectionFillInactive
                                radius: Theme.radiusSmall
                                border.width: Theme.highContrast ? Theme.px(2) : 0
                                border.color: Theme.selectionOutline
                                Accessible.ignored: true
                            }

                            RowLayout {
                                id: rowContent
                                anchors.fill: parent
                                spacing: Theme.spacingMedium

                                // The sport badge. A sport has no metric
                                // colour.
                                Rectangle {
                                    Layout.preferredWidth: Theme.px(28)
                                    Layout.preferredHeight: Theme.px(28)
                                    radius: Theme.radiusSmall + 1
                                    color: Qt.alpha(rowItem.primaryText, 0.08)
                                    Accessible.ignored: true

                                    Icon {
                                        anchors.centerIn: parent
                                        name: "sport." + rowItem.sport_key
                                        size: Theme.iconSize
                                        color: rowItem.secondaryText
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: Theme.px(1)

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: Theme.spacingSmall

                                        Label {
                                            Layout.fillWidth: true
                                            text: rowItem.title
                                            font: Theme.bodyEmphasized
                                            color: rowItem.primaryText
                                            elide: Text.ElideRight
                                            Accessible.ignored: true
                                        }

                                        Rectangle {
                                            visible: rowItem.is_pb
                                            Layout.preferredHeight: pbLabel.implicitHeight + Theme.px(2)
                                            Layout.preferredWidth: pbLabel.implicitWidth
                                                                   + 2 * Theme.spacingSmall
                                            radius: height / 2
                                            color: Theme.comparisonOrange
                                            Accessible.ignored: true

                                            Label {
                                                id: pbLabel
                                                anchors.centerIn: parent
                                                text: qsTrId("dashboard.pbTag")
                                                font: Theme.compactLabel
                                                color: Theme.textOn(Theme.comparisonOrange)
                                            }
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: Theme.spacingSmall

                                        // The section heading has the day. The
                                        // distance moves below the time if the two
                                        // do not fit, as with the date of a
                                        // different day. The widths are full
                                        // pixels, to keep the Flow on the pixel
                                        // grid.
                                        Flow {
                                            id: metaFlow
                                            Layout.fillWidth: true
                                            spacing: Theme.spacingSmall

                                            Label {
                                                width: Math.min(Math.ceil(implicitWidth), metaFlow.width)
                                                visible: text.length > 0
                                                text: rowItem.time_text
                                                font: Theme.metricLabel
                                                color: rowItem.secondaryText
                                                elide: Text.ElideRight
                                                Accessible.ignored: true
                                            }
                                            Label {
                                                width: Math.min(Math.ceil(implicitWidth), metaFlow.width)
                                                text: rowItem.distance_text
                                                font: Theme.metricLabel
                                                color: rowItem.secondaryText
                                                elide: Text.ElideRight
                                                Accessible.ignored: true
                                            }
                                        }

                                        Label {
                                            text: rowItem.pace_text
                                            font: Theme.tabularBody
                                            color: rowItem.primaryText
                                            Layout.alignment: Qt.AlignRight | Qt.AlignTop
                                            Accessible.ignored: true
                                        }
                                    }
                                }
                            }
                        }

                        Keys.onReturnPressed: panel.choose(rowItem.workout_id)
                        Keys.onEnterPressed: panel.choose(rowItem.workout_id)
                        Keys.onSpacePressed: panel.choose(rowItem.workout_id)
                    }

                    onCurrentIndexChanged: {
                        if (currentIndex < 0 || currentIndex >= count) {
                            return
                        }
                        var item = itemAtIndex(currentIndex)
                        if (item !== null) {
                            // qmllint: itemAtIndex() returns the delegate as Item; workout_id is its required property.
                            // qmllint disable missing-property
                            Library.selectWorkout(item.workout_id)
                            // qmllint enable missing-property
                        }
                    }

                    // The list accepts focus, thus the arrows work before a
                    // click on a row.
                    activeFocusOnTab: true
                }
            }

            // If no selected row is in view, the ring around the list shows
            // the keyboard focus.
            FocusRing {
                visible: listView.activeFocus && !listView.selectionInView
                controlRadius: Theme.radiusSmall
                anchors.bottomMargin: Theme.px(2)
            }
        }
    }

    // The message about the mistake in each date field, or "".
    readonly property string dateFromMessage: dateMessage(dateFromError)
    readonly property string dateToMessage: dateMessage(dateToError)
    property string dateFromError: ""
    property string dateToError: ""

    function dateMessage(errorId) {
        if (errorId === "workoutList.dateWrongFormat") {
            return qsTrId(errorId).arg(Library.dayKeyExample)
        }
        return errorId.length > 0 ? qsTrId(errorId) : ""
    }

    function applyDateRange() {
        dateFromError = Library.dayKeyError(dateFromField.text)
        dateToError = Library.dayKeyError(dateToField.text)
        if (!dateFromError && !dateToError) {
            Library.setDateRange(dateFromField.text, dateToField.text)
        }
    }
}
