// SPDX-License-Identifier: GPL-3.0-or-later
// The live-mode panel on the `Live` singleton. Logbook polling only, no PM5
// or Bluetooth. The controls are the style's (ADR 0015).
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

GroupBox {
    id: panel

    title: Tr.t("liveMode.title")

    readonly property string statusText: {
        if (Live.statusId === "liveMode.rateLimitRetry") {
            return Tr.t("liveMode.rateLimitRetry", { seconds: Live.statusRetrySecs })
        }
        return Live.statusId.length > 0 ? Tr.t(Live.statusId) : ""
    }

    ColumnLayout {
        width: parent.width
        spacing: Theme.spacingMedium

        // The label and hint are adjacent to the switch, because the style
        // elides a switch's own text. A click on them toggles the switch.
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spacingXLarge

            ColumnLayout {
                Layout.fillWidth: true
                spacing: Theme.spacingXxSmall

                Label {
                    Layout.fillWidth: true
                    text: Tr.t("liveMode.enabled")
                    font: Theme.body
                    color: Theme.textPrimary
                    wrapMode: Text.WordWrap
                    Accessible.name: text
                }
                Label {
                    Layout.fillWidth: true
                    text: Tr.t("liveMode.enabledHint")
                    font: Theme.subheadline
                    color: Theme.textSecondary
                    wrapMode: Text.WordWrap
                    Accessible.name: text
                }

                TapHandler {
                    enabled: enableToggle.enabled
                    onTapped: {
                        enableToggle.toggle()
                        enableToggle.toggled()
                    }
                }
            }
            Switch {
                id: enableToggle
                Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
                checked: Live.enabled
                enabled: Live.canEnable || Live.enabled
                onToggled: {
                    Live.setEnabled(checked)
                    // The store decides: it can refuse the change or clear it
                    // later.
                    checked = Qt.binding(function() { return Live.enabled })
                }
                Accessible.name: Tr.t("liveMode.enabled")
                Accessible.description: Tr.t("liveMode.enabledHint")
            }
        }

        RowLayout {
            visible: Live.enabled
            Layout.fillWidth: true
            spacing: Theme.spacingMedium

            Label {
                Layout.fillWidth: true
                text: Live.polling
                      ? Tr.t("liveMode.polling")
                      : Tr.t("liveMode.lastPollLabel") + " "
                        + (Live.lastPollText.length > 0 ? Live.lastPollText
                                                        : Tr.t("liveMode.neverUpdated"))
                font: Theme.body
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
            AppBusyIndicator {
                visible: Live.polling
                running: Live.polling
                Accessible.name: Tr.t("liveMode.polling")
            }
            Button {
                text: Tr.t("liveMode.refresh")
                enabled: Live.enabled && !Live.polling
                Accessible.name: text
                onClicked: Live.refresh()
            }
        }

        // Stays visible after a 401 or 403 signs the panel out.
        Label {
            Layout.fillWidth: true
            visible: panel.statusText.length > 0 && !Live.polling
            text: panel.statusText
            font: Theme.subheadline
            color: Theme.alertRed
            wrapMode: Text.WordWrap
            Accessible.name: text
        }

        Label {
            Layout.fillWidth: true
            visible: Live.hasWarning
            text: Tr.t("liveMode.warning", { count: Live.failureCount })
            font: Theme.subheadline
            color: Theme.alertRed
            wrapMode: Text.WordWrap
            Accessible.name: text
        }
    }
}
