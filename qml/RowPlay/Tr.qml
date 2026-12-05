// SPDX-License-Identifier: GPL-3.0-or-later
// ID-based translation helper.
//
// `t(id, vars)` resolves the web app's dotted message ids ("dashboard.title")
// through qsTrId — the .qm bundles in :/qt/qml/RowPlay/i18n/ are generated
// from the web locales with those ids (tools/convert-locales.mjs) — and
// interpolates {name} placeholders exactly like the web's `interpolate`
// (src/lib/i18n.ts): a replaceAll per variable with String(value).
//
// The web has no plural rules, so there are no numerus forms. qsTrId returns
// the id itself when no translation is found (verified on Qt 6.11.2), so
// missing translations stay visible; the empty-string guard is a belt for
// older engines.
pragma Singleton
import QtQuick

QtObject {
    // Access keys (#104, ADR 0019): Windows and Linux mark one letter of a
    // control's text for Alt; macOS has none (Qt turns them off there too).
    readonly property bool accessKeys: Qt.platform.os !== "osx" && Qt.platform.os !== "macos"

    /// `t()` with the access key marked, for the controls of an access-key
    /// context (each is listed in crates/rowplay-viewmodel/tests/i18n_parity.rs):
    /// the generated `desktop.mnemonic.<id>` ("&Dashboard", "仪表板(&D)") on
    /// Windows and Linux, the plain id on macOS. The stock control strips the
    /// `&` for display and binds the letter itself: Alt+letter on a button,
    /// the bare letter in an open menu. `Accessible.name` takes `t(id)`.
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
        // The web uses replaceAll; Qt's ECMAScript engine does not provide it
        // yet, so split/join gives the identical substitution semantics.
        for (var key in vars) {
            text = text.split("{" + key + "}").join(String(vars[key]))
        }
        return text
    }

    // A shortcut's key in the platform's notation and the UI language
    // ("Ctrl+R", "Strg+R", "⌘R"), or "" for none. Qt translates key names in
    // its "QShortcut" context (qtbase_<lang>.qm, #80), but a Shortcut's
    // `nativeText` does not notify a language change. The lookup below is
    // one QKeySequence makes for that text; like t()'s, it ties the calling
    // binding to the UI language, so the engine re-evaluates the binding
    // after every switch (QQmlEngine::retranslate).
    function keys(shortcut) {
        qsTranslate("QShortcut", "Ctrl")
        return shortcut ? shortcut.nativeText : ""
    }
}
