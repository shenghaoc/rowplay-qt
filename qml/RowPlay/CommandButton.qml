// SPDX-License-Identifier: GPL-3.0-or-later
// A command's tool button (ADR 0015), for the toolbar and the replay HUD: the
// style's `ToolButton` with the platform's icon and a tooltip with the label
// and shortcut. A press hides the tooltip, which can stay above an open
// menu. With focus, Space presses the button, not the replay's play / pause.
import QtQuick
import QtQuick.Controls
import RowPlay

ToolButton {
    /// Glyph key (Glyphs.paths / Glyphs.platformNames).
    property string glyph: ""
    /// The shortcut in the platform's notation (`Tr.keys(shortcut)`), or "".
    property string shortcutText: ""
    property bool tipDismissed: false

    display: AbstractButton.IconOnly
    icon.name: Glyphs.iconName(glyph)
    icon.source: Glyphs.iconSource(glyph)
    icon.color: enabled ? Theme.textPrimary : Theme.textDisabled
    icon.width: Theme.iconSize
    icon.height: Theme.iconSize
    focusPolicy: Qt.TabFocus
    hoverEnabled: true
    Accessible.name: text
    ToolTip.visible: hovered && !tipDismissed && text.length > 0
    ToolTip.delay: 600
    ToolTip.text: shortcutText.length > 0 ? text + " (" + shortcutText + ")" : text
    onPressed: tipDismissed = true
    onHoveredChanged: tipDismissed = false
    Keys.onShortcutOverride: function(event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) {
            event.accepted = true
        }
    }
}
