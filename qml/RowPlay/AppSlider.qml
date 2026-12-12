// SPDX-License-Identifier: GPL-3.0-or-later
// The replay HUD's scrubber (ADR 0013, ADR 0015): a thin track, a fill in
// `Theme.scrubberFill` (3:1 on the track and the HUD) and a white knob. The
// track is thicker under the pointer and has an outline in high contrast.
import QtQuick
import QtQuick.Controls.Basic
import RowPlay

Slider {
    id: control

    readonly property bool emphasised: hovered || pressed || visualFocus

    implicitHeight: Theme.px(22)
    padding: Theme.px(2)
    hoverEnabled: true
    focusPolicy: Qt.TabFocus

    background: Rectangle {
        x: control.leftPadding
        y: control.topPadding + Math.round((control.availableHeight - height) / 2)
        implicitWidth: Theme.px(200)
        implicitHeight: control.emphasised ? Theme.px(6) : Theme.px(4)
        width: control.availableWidth
        height: implicitHeight
        radius: height / 2
        color: Theme.segmentTrack
        border.width: Theme.highContrast ? Theme.hairline : 0
        border.color: Theme.controlBorder

        Rectangle {
            width: control.visualPosition * parent.width
            height: parent.height
            radius: height / 2
            color: control.enabled ? Theme.scrubberFill : Theme.textDisabled
        }
    }

    handle: Rectangle {
        x: control.leftPadding + control.visualPosition * (control.availableWidth - width)
        y: control.topPadding + Math.round((control.availableHeight - height) / 2)
        implicitWidth: Theme.px(16)
        implicitHeight: Theme.px(16)
        radius: width / 2
        color: Theme.switchKnob
        border.width: Theme.hairline
        border.color: control.pressed || Theme.highContrast ? Theme.controlBorder
                                                            : Theme.separator
        // The knob shows only on hover, drag and keyboard focus.
        opacity: control.emphasised ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Theme.durationShort
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.easingStandard
            }
        }

        FocusRing {
            visible: control.visualFocus
            controlRadius: parent.radius
        }
    }
}
