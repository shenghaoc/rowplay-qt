// SPDX-License-Identifier: GPL-3.0-or-later
// The live-mode panel on the `Live` singleton. Logbook polling only, no PM5
// or Bluetooth. The controls are the style's (ADR 0015).
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

GroupBox {
    id: panel

    title: qsTrId("liveMode.title")

    readonly property string statusText: {
        if (Live.statusId === "liveMode.rateLimitRetry") {
            return qsTrId("liveMode.rateLimitRetry").arg(Live.statusRetrySecs)
        }
        return Live.statusId.length > 0 ? qsTrId(Live.statusId) : ""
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
                    text: qsTrId("liveMode.enabled")
                    font: Theme.body
                    color: Theme.textPrimary
                    wrapMode: Text.WordWrap
                    Accessible.name: text
                }
                Label {
                    Layout.fillWidth: true
                    text: qsTrId("liveMode.enabledHint")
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
                Accessible.name: qsTrId("liveMode.enabled")
                Accessible.description: qsTrId("liveMode.enabledHint")
            }
        }

        RowLayout {
            visible: Live.enabled
            Layout.fillWidth: true
            spacing: Theme.spacingMedium

            Label {
                Layout.fillWidth: true
                text: Live.polling
                      ? qsTrId("liveMode.polling")
                      : qsTrId("liveMode.lastPollLabel") + " "
                        + (Live.lastPollText.length > 0 ? Live.lastPollText
                                                        : qsTrId("liveMode.neverUpdated"))
                font: Theme.body
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
            AppBusyIndicator {
                visible: Live.polling
                running: Live.polling
                Accessible.name: qsTrId("liveMode.polling")
            }
            Button {
                text: qsTrId("liveMode.refresh")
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
            text: qsTrId("liveMode.warning", Live.failureCount)
            font: Theme.subheadline
            color: Theme.alertRed
            wrapMode: Text.WordWrap
            Accessible.name: text
        }
    }
}
