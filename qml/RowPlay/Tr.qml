// SPDX-License-Identifier: GPL-3.0-or-later
// The helpers for access keys and shortcuts. For a text, use `qsTrId`.
pragma Singleton
import QtQuick

QtObject {
    // Access keys (ADR 0019, tracked in #104). macOS has none.
    readonly property bool accessKeys: Qt.platform.os !== "osx" && Qt.platform.os !== "macos"

    /// The text of `id` with its access key: the message
    /// `desktop.mnemonic.<id>` ("&Dashboard") on Windows and Linux, the text
    /// without a key on macOS. Use `qsTrId(id)` for `Accessible.name`.
    function m(id) {
        return qsTrId(accessKeys ? "desktop.mnemonic." + id : id)
    }

    // Returns the key of a shortcut in the platform notation and the UI
    // language, or "" for none. `nativeText` of a Shortcut does not notify a
    // language change. The qsTranslate call connects the caller's binding to
    // the UI language (QQmlEngine::retranslate).
    function keys(shortcut) {
        qsTranslate("QShortcut", "Ctrl")
        return shortcut ? shortcut.nativeText : ""
    }
}
