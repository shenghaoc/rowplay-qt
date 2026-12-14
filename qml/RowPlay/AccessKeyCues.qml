// SPDX-License-Identifier: GPL-3.0-or-later
// Underlines a dialog's access keys only while Alt is down, as Windows and KDE
// do (ADR 0019, tracked in #104).
//
// The style's `MnemonicLabel` keeps `mnemonicVisible` true (qtdeclarative
// 6.11.3). This object sets that property on each footer button's label. A
// style without such a label stays as it is.
//
// - Alt is read on the popup item, the content item's parent, because an open
//   dialog takes the keyboard. `Keys` there does not accept a
//   `ShortcutOverride`.
// - A zh or ja text (`取消(&C)`) keeps its underline. Without it, Qt removes
//   "(C)" and the button width changes.
// - Menus keep the style's underline: an open menu takes letters without Alt.
// - Off on macOS, where `Tr.m` gives no access keys.
import QtQuick
import QtQuick.Controls

QtObject {
    id: cues

    required property Dialog dialog
    // True while Alt is down. It becomes false when the dialog opens or closes
    // and when the application loses the keyboard.
    property bool altHeld: false

    /// The style's MnemonicLabel inside `control`'s content item, or null.
    function label(control) {
        const content = control ? control.contentItem : null
        if (!content) {
            return null
        }
        if (content.mnemonicVisible !== undefined) {
            return content
        }
        const children = content.children
        for (let i = 0; i < children.length; ++i) {
            if (children[i].mnemonicVisible !== undefined) {
                return children[i]
            }
        }
        return null
    }

    function buttons() {
        const box = dialog.footer as DialogButtonBox
        const found = []
        if (!box || box.count === undefined) {
            return found
        }
        for (let i = 0; i < box.count; ++i) {
            found.push(box.itemAt(i))
        }
        return found
    }

    /// Binds each footer button's underline to Alt. The binding follows the
    /// button's text, which the dialog sets when it opens.
    function cueButtons() {
        const list = buttons()
        for (let i = 0; i < list.length; ++i) {
            const button = list[i]
            const text = label(button)
            if (text) {
                text.mnemonicVisible = Qt.binding(function() {
                    return cues.altHeld || /\(&[^&]\)/.test(button.text)
                })
            }
        }
    }

    readonly property Connections altKey: Connections {
        target: Tr.accessKeys && cues.dialog.contentItem && cues.dialog.contentItem.parent
                ? cues.dialog.contentItem.parent.Keys : null
        function onPressed(event) {
            if (event.key === Qt.Key_Alt) {
                cues.altHeld = true
            }
        }
        function onReleased(event) {
            if (event.key === Qt.Key_Alt) {
                cues.altHeld = false
            }
        }
    }

    readonly property Connections lifecycle: Connections {
        target: Tr.accessKeys ? cues.dialog : null
        function onAboutToShow() {
            cues.altHeld = false
            cues.cueButtons()
        }
        function onClosed() {
            cues.altHeld = false
        }
    }

    readonly property Connections application: Connections {
        target: Application
        function onStateChanged() {
            if (Application.state !== Qt.ApplicationActive) {
                cues.altHeld = false
            }
        }
    }
}
