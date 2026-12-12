// SPDX-License-Identifier: GPL-3.0-or-later
// The Qt Graphs theme of all charts (ADR 0013): transparent backgrounds, a 1 px
// main grid, no sub-grid, a hairline axis and secondary-colour labels. Each
// chart sets the axis switches on its own `ValueAxis`.
import QtQuick
import QtGraphs
// Qt Graphs loads this module itself, and the deployment tools do not find it.
// This import makes them package it (docs/qt-bridges-notes.md).
import QtGraphs2D.impl
import RowPlay

GraphsTheme {
    colorScheme: Theme.dark ? GraphsTheme.ColorScheme.Dark
                            : GraphsTheme.ColorScheme.Light
    backgroundVisible: false
    plotAreaBackgroundVisible: false
    gridVisible: true
    labelBackgroundVisible: false
    labelBorderVisible: false
    labelTextColor: Theme.textSecondary
    labelFont.pixelSize: Theme.chartLabel.pixelSize
    axisXLabelFont.pixelSize: Theme.chartLabel.pixelSize
    axisYLabelFont.pixelSize: Theme.chartLabel.pixelSize

    grid.mainColor: Theme.chartGrid
    grid.subColor: "transparent"
    grid.mainWidth: 1
    grid.subWidth: 1

    axisX.mainColor: Theme.chartAxis
    axisX.subColor: "transparent"
    axisX.mainWidth: 1
    axisX.subWidth: 1
    axisX.labelTextColor: Theme.textSecondary

    axisY.mainColor: Theme.chartAxis
    axisY.subColor: "transparent"
    axisY.mainWidth: 1
    axisY.subWidth: 1
    axisY.labelTextColor: Theme.textSecondary
}
