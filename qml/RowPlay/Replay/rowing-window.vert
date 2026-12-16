// SPDX-License-Identifier: GPL-3.0-or-later
// The vertex stage of RowingWindowMaterial.qml: the coordinates of the pane
// in metres of its wall.
VARYING vec2 paneAt;

void MAIN()
{
    paneAt = UV0;
}
