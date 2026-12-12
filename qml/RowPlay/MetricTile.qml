// SPDX-License-Identifier: GPL-3.0-or-later
// The dashboard metric tile, without an icon.
// The label gives the meaning, thus colour is not the only cue.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import RowPlay

Pane {
    id: tile

    /// Translated label (caller resolves the locale id).
    property string label: ""
    property string value: ""
    /// Semantic colour for the value (Theme.metricColor(role)).
    property color valueColor: Theme.textPrimary

    padding: Theme.spacingXLarge
    Accessible.name: label
    Accessible.description: value

    background: Rectangle {
        color: Theme.cardBackground
        radius: Theme.radiusMedium
        border.width: Theme.cardBorderWidth
        border.color: Theme.separator
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Theme.spacingSmall

        // The only hero-size element of the card.
        Label {
            Layout.fillWidth: true
            text: tile.value
            font: Theme.heroMetric
            color: tile.valueColor
            elide: Text.ElideRight
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Theme.fontPx(18)
            Accessible.ignored: true
        }

        Label {
            Layout.fillWidth: true
            text: tile.label
            font: Theme.metricLabel
            color: Theme.textSecondary
            elide: Text.ElideRight
            Accessible.ignored: true
        }
    }
}
