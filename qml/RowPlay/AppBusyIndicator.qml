// SPDX-License-Identifier: GPL-3.0-or-later
// The busy indicator (ADR 0013): a three-quarter ring that turns, and stays
// still under reduce motion. An exception under ADR 0015: the macOS style's
// spinner is a WebP animation, and the project's Qt installs have no WebP
// plugin.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Shapes
import RowPlay

BusyIndicator {
    id: control

    implicitWidth: Theme.px(18)
    implicitHeight: Theme.px(18)
    padding: 0

    contentItem: Item {
        id: spinner
        opacity: control.running ? 1 : 0

        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                fillColor: "transparent"
                strokeColor: Theme.textSecondary
                strokeWidth: Math.max(1.5, Theme.px(2))
                capStyle: ShapePath.RoundCap

                PathAngleArc {
                    centerX: spinner.width / 2
                    centerY: spinner.height / 2
                    radiusX: spinner.width / 2 - Theme.px(2)
                    radiusY: spinner.height / 2 - Theme.px(2)
                    startAngle: -90
                    sweepAngle: 270
                }
            }
        }

        // The period of one turn, not a transition, thus no motion token.
        RotationAnimator on rotation {
            running: control.running && control.visible && !Theme.reduceMotion
            from: 0
            to: 360
            duration: 900
            loops: Animation.Infinite
        }
    }
}
