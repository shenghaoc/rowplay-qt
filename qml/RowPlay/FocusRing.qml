// SPDX-License-Identifier: GPL-3.0-or-later
// The keyboard focus ring of all controls (ADR 0013). It has a 1 px inner band
// in the window colour and a 2 px outer band in `Theme.focusRing`, thus one
// band contrasts with each surface. Controls show it on `visualFocus`, not on a
// mouse click. Text fields show it while they have focus.
import QtQuick
import RowPlay

Item {
    id: ring

    property real controlRadius: Theme.radiusSmall

    anchors.fill: parent
    anchors.margins: -Theme.focusRingExtent
    Accessible.ignored: true

    // The outer band.
    Rectangle {
        anchors.fill: parent
        radius: ring.controlRadius + Theme.focusRingExtent
        color: "transparent"
        border.width: Theme.focusRingWidth
        border.color: Theme.focusRing
    }

    // The inner band.
    Rectangle {
        anchors.fill: parent
        anchors.margins: Theme.focusRingWidth
        radius: ring.controlRadius + Theme.focusRingInnerWidth
        color: "transparent"
        border.width: Theme.focusRingInnerWidth
        border.color: Theme.focusRingInner
    }
}
