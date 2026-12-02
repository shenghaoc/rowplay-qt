// SPDX-License-Identifier: GPL-3.0-or-later
// Underlines a dialog's access keys while Alt is held (#104, ADR 0019).
//
// The dialog's buttons are the style's, named with `Tr.m` texts; Qt Quick
// Controls strips the `&`, binds Alt+letter and draws the underline. It
// draws it always: the style's IconLabel shows its text through a
// MnemonicLabel whose `mnemonicVisible` starts true and that nothing in Qt
// changes (qtdeclarative 6.11.3). Windows and KDE underline access keys only
// while Alt is held, so this object follows Alt in its dialog and sets that
// one property on each footer button's own label. It replaces nothing the
// style draws, and where a style has no such label nothing changes.
//
// - Alt is read on the dialog's popup item, the parent of its content item.
//   A dialog takes the keyboard, so the window's items behind it see no key,
//   and every key its focused button leaves arrives there. Attaching Keys
//   there leaves the shortcuts alone: an unhandled ShortcutOverride stays
//   unaccepted (QQuickKeysAttached).
// - A zh / ja text keeps its underline. Their form is `取消(&C)`, and with
//   the underline off Qt's label drops the whole "(C)", so the button would
//   change width on Alt; on Windows that "(C)" is always shown.
// - Menus keep the style's underline. An open menu takes its letters
//   without Alt, and Alt closes it (QQuickMenu::keyPressEvent).
// - Off on macOS, where `Tr.m` gives no access keys.
import QtQuick
import QtQuick.Controls

QtObject {
    id: cues

    required property Dialog dialog
    // Alt is down in the open dialog. Reset when it opens and closes and
    // when the application loses the keyboard (Alt+Tab).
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

    /// The dialog's footer buttons (its standard buttons).
    function buttons() {
        const box = dialog.footer
        const found = []
        if (!box || box.count === undefined) {
            return found
        }
        for (let i = 0; i < box.count; ++i) {
            found.push(box.itemAt(i))
        }
        return found
    }

    /// Binds each footer button's underline to Alt; the zh / ja suffix form
    /// keeps it. The binding follows the button's text, which the dialog
    /// sets as it opens.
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
        target: Qt.application
        function onStateChanged() {
            if (Qt.application.state !== Qt.ApplicationActive) {
                cues.altHeld = false
            }
        }
    }
}
