// SPDX-License-Identifier: GPL-3.0-or-later
// The translation helper. `t(id, vars)` gets the text for a dotted message id
// through qsTrId, and replaces each {name} placeholder. There are no plural
// rules. If qsTrId finds no translation, it returns the id.
pragma Singleton
import QtQuick

QtObject {
    // Access keys (ADR 0019, tracked in #104). macOS has none.
    readonly property bool accessKeys: Qt.platform.os !== "osx" && Qt.platform.os !== "macos"

    /// `t()` with the access key marked: the generated `desktop.mnemonic.<id>`
    /// ("&Dashboard") on Windows and Linux, the plain id on macOS. Use `t(id)`
    /// for `Accessible.name`.
    function m(id, vars) {
        return t(accessKeys ? "desktop.mnemonic." + id : id, vars)
    }

    function t(id, vars) {
        var text = qsTrId(id)
        if (text.length === 0) {
            text = id
        }
        if (!vars) {
            return text
        }
        // The ECMAScript engine of Qt has no replaceAll.
        for (var key in vars) {
            text = text.split("{" + key + "}").join(String(vars[key]))
        }
        return text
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
