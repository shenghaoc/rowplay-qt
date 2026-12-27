// SPDX-License-Identifier: GPL-3.0-or-later
// The settings screen. docs/source-map.md records each substituted locale id.
//
// The page is one column of GroupBox groups of the style's own controls, at
// most `Theme.readableWidth` wide (ADR 0013, ADR 0015). Notes are below the
// groups or in row details, not in tooltips. Back navigation, Escape and the
// settings toggle of the toolbar close the page.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

Pane {
    id: screen

    // The page margin is in the scroll view, thus the scroll bar is at the
    // edge of the pane.
    padding: 0
    readonly property real pageMargin: Theme.spacingXxxLarge

    // Returns the label of a replay quality tier id (Settings.qualityIds).
    function qualityLabel(id) {
        switch (id) {
        case "low": return Tr.t("replay.qualityLow")
        case "medium": return Tr.t("replay.qualityMedium")
        case "high": return Tr.t("replay.qualityHigh")
        case "ultra": return Tr.t("replay.qualityUltra")
        }
        return id
    }
    // For the gate walk, which logs them.
    readonly property var qualityOptions: qualityCombo.model.map(function(option) {
        return option.text
    })
    readonly property int qualityShownIndex: qualityCombo.currentIndex

    readonly property string syncStatusText: {
        if (Settings.demoModeEnabled && !Settings.hasToken) {
            return Tr.t("settings.syncDemo")
        }
        if (Sync.statusId === "sync.incrementalDone") {
            return Tr.t("sync.incrementalDone", { total: Sync.statusTotal })
        }
        // The line does not show `Sync.statusSkipped`, because the i18n parity
        // check accepts only web keys.
        if (Sync.statusId === "sync.done") {
            return Tr.t("sync.done", { added: Sync.statusAdded,
                                       total: Sync.statusTotal })
        }
        if (Sync.statusId === "sync.failed") {
            return Sync.statusMessage.length > 0
                   ? Tr.t("sync.errorHint", { message: Sync.statusMessage })
                   : Tr.t("sync.failed")
        }
        if (Sync.statusTotal > 0) {
            return Sync.statusDate.length > 0
                   ? Tr.t("settings.lastSync", { total: Sync.statusTotal,
                                                 date: Sync.statusDate })
                   : Tr.t("settings.partialCache", { n: Sync.statusTotal })
        }
        return ""
    }

    // True if the status line reports a failure. Then the line is red and
    // offers the retry.
    readonly property bool syncFailed: !(Settings.demoModeEnabled && !Settings.hasToken)
                                       && Sync.statusId === "sync.failed"

    readonly property string tokenStatusText: Settings.statusTextId.length > 0
                                              ? Tr.t(Settings.statusTextId) : ""

    // The gate compares it with Settings.keychainAvailable.
    readonly property bool keychainNoticeShown: keychainNotice.visible
    // The note below the token group, empty with a token. Its end tells where
    // the token goes, thus it follows `Settings.keychainAvailable`.
    readonly property string tokenNoteText: Settings.hasToken
        ? ""
        : Tr.t("token.introBefore") + Tr.t("token.introLink")
          + Tr.t(Settings.keychainAvailable ? "token.introAfterKeychain"
                                            : "token.introAfterNoKeychain")

    // The delete section shows with cached workouts and no token.
    readonly property bool cachedDataDeleteShown: !Settings.hasToken
                                                  && Library.hasCachedWorkouts
    // True if the page offers to delete the cached account data. The gate logs
    // it.
    readonly property bool accountDeleteOffered: Settings.hasToken || cachedDataDeleteShown

    // The label of a row and its optional detail line.
    component RowLabel: ColumnLayout {
        property string text: ""
        property string detail: ""
        property color detailColor: Theme.textSecondary
        Layout.fillWidth: true
        spacing: Theme.spacingXxSmall

        Label {
            Layout.fillWidth: true
            visible: parent.text.length > 0
            text: parent.text
            font: Theme.body
            color: Theme.textPrimary
            wrapMode: Text.WordWrap
            Accessible.name: text
        }
        Label {
            Layout.fillWidth: true
            visible: parent.detail.length > 0
            text: parent.detail
            font: Theme.subheadline
            color: parent.detailColor
            wrapMode: Text.WordWrap
            Accessible.name: text
        }
    }

    // A switch adjacent to its label and detail. The label wraps, and a click
    // on it toggles the switch.
    component SwitchRow: RowLayout {
        id: switchRow
        property alias text: rowLabel.text
        property alias detail: rowLabel.detail
        property alias checked: rowSwitch.checked
        signal toggled()
        Layout.fillWidth: true
        spacing: Theme.spacingXLarge

        RowLabel {
            id: rowLabel
            TapHandler {
                onTapped: {
                    rowSwitch.toggle()
                    rowSwitch.toggled()
                }
            }
        }
        Switch {
            id: rowSwitch
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            onToggled: switchRow.toggled()
            Accessible.name: rowLabel.text
            Accessible.description: rowLabel.detail
        }
    }

    // The note below a group.
    component Note: Label {
        Layout.fillWidth: true
        Layout.leftMargin: Theme.spacingXSmall
        Layout.rightMargin: Theme.spacingXSmall
        visible: text.length > 0
        font: Theme.subheadline
        color: Theme.textSecondary
        wrapMode: Text.WordWrap
        Accessible.name: text
    }

    ScrollView {
        id: scroll
        anchors.fill: parent
        clip: true
        contentWidth: availableWidth
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        Item {
            width: scroll.availableWidth
            implicitHeight: form.implicitHeight + 2 * screen.pageMargin

            ColumnLayout {
                id: form
                anchors.horizontalCenter: parent.horizontalCenter
                y: screen.pageMargin
                width: Math.min(parent.width - 2 * screen.pageMargin, Theme.readableWidth)
                spacing: Theme.spacingXxLarge

                // Two columns if a label and its control fit side by side.
                readonly property int columns: width >= Theme.px(460) ? 2 : 1

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingXSmall

                    Label {
                        Layout.fillWidth: true
                        text: Tr.t("settings.title")
                        font: Theme.pageTitle
                        color: Theme.textPrimary
                        wrapMode: Text.WordWrap
                        Accessible.name: text
                    }
                    Label {
                        text: Tr.t("settings.appVersion", { version: Settings.appVersion })
                        font: Theme.subheadline
                        color: Theme.textSecondary
                        Accessible.name: text
                    }
                }

                // Library / demo mode ------------------------------------
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingSmall

                    GroupBox {
                        Layout.fillWidth: true
                        title: Tr.t("settings.eyebrow")

                        SwitchRow {
                            width: parent.width
                            // A desktop supplement id: `common.demoMode` of
                            // the web is a lower-case badge.
                            text: Tr.t("settings.demoMode")
                            checked: Settings.demoModeEnabled
                            onToggled: {
                                Settings.setDemoModeEnabled(checked)
                                checked = Qt.binding(function() {
                                    return Settings.demoModeEnabled
                                })
                            }
                        }
                    }
                    Note { text: Tr.t("settings.factDemo") }
                }

                // Replay quality + reduce motion -------------------------
                // The reduce-motion id is a desktop supplement
                // (docs/source-map.md).
                GroupBox {
                    Layout.fillWidth: true

                    GridLayout {
                        width: parent.width
                        columns: form.columns
                        columnSpacing: Theme.spacingXLarge
                        rowSpacing: Theme.spacingMedium

                        RowLabel { text: Tr.t("replay.quality") }
                        ComboBox {
                            id: qualityCombo
                            Layout.preferredWidth: Theme.px(220)
                            // A language change replaces this model, and
                            // ComboBox then resets a selection by
                            // currentIndex. Select by value (the tier id) to
                            // keep the stored tier.
                            model: Settings.qualityIds.map(function(id) {
                                return { value: id, text: screen.qualityLabel(id) }
                            })
                            textRole: "text"
                            valueRole: "value"
                            currentValue: Settings.qualityIds[Settings.qualityIndex]
                            onActivated: function(index) {
                                Settings.setQualityIndex(index)
                            }
                            Accessible.name: Tr.t("replay.quality")
                        }

                        SwitchRow {
                            Layout.columnSpan: form.columns
                            text: Tr.t("settings.reduceMotion")
                            checked: Settings.reduceReplayMotion
                            onToggled: {
                                Settings.setReduceReplayMotion(checked)
                                checked = Qt.binding(function() {
                                    return Settings.reduceReplayMotion
                                })
                            }
                        }
                    }
                }

                // Concept2 token -----------------------------------------
                // The Log out control shows the connected state.
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingSmall

                    GroupBox {
                        Layout.fillWidth: true
                        title: Tr.t("token.title")

                        ColumnLayout {
                            width: parent.width
                            spacing: Theme.spacingMedium

                            // Not connected: the token field and the one
                            // prominent action of the page.
                            RowLabel {
                                visible: !Settings.hasToken
                                text: Tr.t("token.apiToken")
                                detail: screen.tokenStatusText
                                detailColor: Settings.statusIsError ? Theme.alertRed
                                                                    : Theme.textSecondary
                            }
                            RowLayout {
                                visible: !Settings.hasToken
                                Layout.fillWidth: true
                                spacing: Theme.spacingMedium

                                TextField {
                                    id: tokenField
                                    Layout.fillWidth: true
                                    echoMode: TextInput.Password
                                    placeholderText: Tr.t("token.placeholder")
                                    Accessible.name: Tr.t("token.apiToken")
                                    onAccepted: saveTokenButton.clicked()
                                }
                                Button {
                                    id: saveTokenButton
                                    text: Tr.t("token.connect")
                                    highlighted: true
                                    enabled: tokenField.text.trim().length > 0
                                    Accessible.name: text
                                    onClicked: {
                                        // The token crosses the bridge one time,
                                        // into SecretToken and the OS keychain.
                                        // Clear the field immediately.
                                        Settings.saveToken(tokenField.text)
                                        tokenField.text = ""
                                    }
                                }
                            }

                            // Connected: the status and Log out replace the
                            // token row.
                            RowLayout {
                                visible: Settings.hasToken
                                Layout.fillWidth: true
                                spacing: Theme.spacingMedium

                                RowLabel {
                                    detail: screen.tokenStatusText
                                    detailColor: Settings.statusIsError ? Theme.alertRed
                                                                        : Theme.textSecondary
                                }
                                // A sync does not disable the button, because
                                // Log out cancels the sync first.
                                Button {
                                    text: Settings.signingOut ? Tr.t("common.loading")
                                                              : Tr.t("auth.logout")
                                    enabled: !Settings.signingOut
                                    Accessible.name: text
                                    onClicked: disconnectDialog.open()
                                }
                            }

                            // The OS keychain gave no answer (no Secret
                            // Service, or a locked or denied keychain). The
                            // notice is in the UI, not only in the log.
                            Label {
                                id: keychainNotice
                                Layout.fillWidth: true
                                visible: !Settings.keychainAvailable
                                text: Tr.t("token.keychainUnavailable")
                                font: Theme.subheadline
                                color: Theme.alertRed
                                wrapMode: Text.WordWrap
                                Accessible.name: text
                            }
                        }
                    }
                    Note { text: screen.tokenNoteText }
                }

                // Cached workouts without a token ------------------------
                // The keychain can lose the token while the cache keeps the
                // workouts, and Log out shows only with a token. This section
                // uses the same flow: the confirmation, then
                // `Settings.logOut`.
                GroupBox {
                    Layout.fillWidth: true
                    visible: screen.cachedDataDeleteShown
                    title: Tr.t("settings.deleteTitle")

                    RowLayout {
                        width: parent.width
                        spacing: Theme.spacingMedium

                        RowLabel {
                            detail: Tr.t("settings.deleteNote")
                        }
                        Button {
                            text: Settings.signingOut ? Tr.t("common.loading")
                                                      : Tr.t("settings.deleteAction")
                            enabled: !Settings.signingOut
                            Accessible.name: text
                            onClicked: disconnectDialog.open()
                        }
                    }
                }

                // Sync ---------------------------------------------------
                // The incremental sync is the default. The full re-sync is
                // slower.
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spacingSmall

                    GroupBox {
                        id: syncGroup
                        Layout.fillWidth: true
                        title: Tr.t("settings.syncTitle")

                        ColumnLayout {
                            width: parent.width
                            spacing: Theme.spacingMedium

                            GridLayout {
                                columns: incremental.implicitWidth + columnSpacing
                                         + full.implicitWidth <= parent.width ? 2 : 1
                                columnSpacing: Theme.spacingMedium
                                rowSpacing: Theme.spacingMedium

                                Button {
                                    id: incremental
                                    text: Tr.t("settings.syncIncremental")
                                    enabled: Sync.canSync
                                    Accessible.name: text
                                    onClicked: Sync.start()
                                }
                                Button {
                                    id: full
                                    text: Tr.t("settings.syncFull")
                                    enabled: Sync.canSync
                                    Accessible.name: text
                                    onClicked: Sync.startFull()
                                }
                            }

                            // During a sync: the progress and Cancel. Rust
                            // formats the counts.
                            RowLayout {
                                visible: Sync.isRunning
                                Layout.fillWidth: true
                                spacing: Theme.spacingMedium

                                RowLabel {
                                    text: Sync.progressTotal > 0
                                          ? Tr.t("sync.inProgress") + " " + Sync.progressText
                                          : Tr.t("sync.loading")
                                }
                                ProgressBar {
                                    Layout.preferredWidth: Theme.px(140)
                                    from: 0
                                    to: 1
                                    indeterminate: Sync.progressFraction < 0
                                    value: Sync.progressFraction < 0 ? 0 : Sync.progressFraction
                                    Accessible.name: Tr.t("sync.inProgress")
                                }
                                Button {
                                    text: Tr.t("workoutList.compareCancel")
                                    Accessible.name: text
                                    onClicked: Sync.cancel()
                                }
                            }

                            // The last result is a status line, not a dialog.
                            // The retry uses the mode that failed.
                            RowLayout {
                                visible: !Sync.isRunning && screen.syncStatusText.length > 0
                                Layout.fillWidth: true
                                spacing: Theme.spacingMedium

                                RowLabel {
                                    text: screen.syncFailed ? Tr.t("sync.failed") : ""
                                    detail: !screen.syncFailed ? screen.syncStatusText
                                            : Sync.statusMessage.length > 0
                                              ? Tr.t("sync.errorHint",
                                                     { message: Sync.statusMessage })
                                              : ""
                                    detailColor: screen.syncFailed ? Theme.alertRed
                                                                   : Theme.textSecondary
                                }
                                Button {
                                    visible: screen.syncFailed
                                    text: Tr.t("sync.retry")
                                    enabled: Sync.canSync
                                    Accessible.name: text
                                    onClicked: Sync.retry()
                                }
                            }
                        }
                    }
                    Note { text: Tr.t("settings.syncNote") }
                }

                LiveModePanel {
                    Layout.fillWidth: true
                }

                // Units, timezone, language ------------------------------
                GroupBox {
                    Layout.fillWidth: true

                    GridLayout {
                        width: parent.width
                        columns: form.columns
                        columnSpacing: Theme.spacingXLarge
                        rowSpacing: Theme.spacingMedium

                        RowLabel { text: Tr.t("workoutList.sortDistance") }
                        ComboBox {
                            id: unitCombo
                            Layout.preferredWidth: Theme.px(220)
                            // The unit symbols (km, mi) have no translation.
                            model: Settings.unitLabels
                            Component.onCompleted: currentIndex = Settings.distanceUnitIndex
                            onActivated: function(index) {
                                Settings.setDistanceUnitIndex(index)
                            }
                            Accessible.name: Tr.t("workoutList.sortDistance")
                        }

                        RowLabel {
                            text: Tr.t("settings.timezoneLabel")
                            detail: Tr.t("settings.timezoneNote")
                        }
                        // The field filters the 48 entries (the view-model
                        // matches them), and the pop-up lists the matches.
                        ColumnLayout {
                            Layout.preferredWidth: Theme.px(220)
                            spacing: Theme.spacingXSmall

                            TextField {
                                id: timezoneFilter
                                Layout.fillWidth: true
                                placeholderText: Tr.t("workoutList.search")
                                // The view-model reads 64 characters of a
                                // filter at most.
                                maximumLength: 64
                                Accessible.name: Tr.t("workoutList.search")
                                Accessible.description: Tr.t("settings.timezoneLabel")
                            }
                            ComboBox {
                                id: timezoneCombo
                                Layout.fillWidth: true
                                readonly property string utcLabel: Tr.t("settings.timezoneUtcDefault")
                                readonly property var labels: [utcLabel].concat(Settings.timezoneLabels)
                                /// The indices that the filter keeps, in order.
                                readonly property var matches: {
                                    if (timezoneFilter.text.length === 0) {
                                        let all = []
                                        for (let i = 0; i < labels.length; ++i) {
                                            all.push(i)
                                        }
                                        return all
                                    }
                                    return Settings.timezoneMatches(timezoneFilter.text, utcLabel)
                                }
                                property int homeIndex: Settings.homeTimezoneIndex
                                model: matches.map(function(i) { return labels[i] })
                                currentIndex: matches.indexOf(homeIndex)
                                displayText: labels[homeIndex] !== undefined ? labels[homeIndex] : ""
                                onActivated: function(index) {
                                    Settings.setHomeTimezoneIndex(matches[index])
                                    timezoneFilter.text = ""
                                }
                                Accessible.name: Tr.t("settings.timezoneLabel")
                                Accessible.description: Tr.t("settings.timezoneNote")
                            }
                        }

                        RowLabel { text: Tr.t("lang.switch") }
                        ComboBox {
                            id: languageCombo
                            Layout.preferredWidth: Theme.px(220)
                            model: Settings.languageNames
                            Component.onCompleted: currentIndex = Settings.languageIndex
                            onActivated: function(index) {
                                Settings.setLanguageIndex(index)
                            }
                            Accessible.name: Tr.t("lang.switch")
                        }
                    }
                }
            }
        }
    }

    Connections {
        target: Settings
        function onSettingsChanged() {
            unitCombo.currentIndex = Settings.distanceUnitIndex
            timezoneCombo.homeIndex = Settings.homeTimezoneIndex
            languageCombo.currentIndex = Settings.languageIndex
        }
    }

    // Log out deletes the cached workouts and the replay data, then the token.
    // The dialog asks first. "Log out" tells the user what the button does. On
    // Windows and Linux the buttons have access keys (ADR 0019).
    Dialog {
        id: disconnectDialog
        anchors.centerIn: parent
        // Set an explicit width. With an implicit width, the Dialog and its
        // content make a binding loop.
        width: Math.min(screen.width - 2 * Theme.spacingXLarge, Theme.px(420))
        title: Settings.hasToken ? Tr.t("auth.logout") : Tr.t("settings.deleteTitle")
        modal: true
        footer: DialogButtonBox {
            Button {
                readonly property string label: Settings.hasToken ? "auth.logout"
                                                                  : "settings.deleteAction"
                text: Tr.m(label)
                Accessible.name: Tr.t(label)
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                id: cancelButton
                text: Tr.m("workoutList.compareCancel")
                Accessible.name: Tr.t("workoutList.compareCancel")
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
        }

        // The layout prevents a binding loop on the implicit height of the
        // dialog.
        ColumnLayout {
            width: parent.width

            Label {
                Layout.fillWidth: true
                text: Tr.t("settings.deleteConfirm")
                font: Theme.body
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
        }

        onAccepted: Settings.logOut()
    }

    /// Types `text` into the timezone filter ("" clears it and closes the
    /// list), opens the list of matches and returns how many the filter
    /// keeps. The QML test (tests/quick/tst_settings_screen.qml) calls it.
    function filterTimezones(text) {
        timezoneFilter.text = text
        if (text.length === 0) {
            timezoneCombo.popup.close()
            return 0
        }
        timezoneCombo.popup.open()
        return timezoneCombo.matches.length
    }

    /// The logout dialog, for the gate's contract.
    property alias logoutDialog: disconnectDialog
    property alias logoutCancelButton: cancelButton

    /// For the runtime-error gate. Demo mode does not show the button that
    /// opens the dialog.
    function showLogoutDialog(open) {
        if (open) {
            disconnectDialog.open()
        } else {
            disconnectDialog.close()
        }
    }
}
