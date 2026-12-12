// SPDX-License-Identifier: GPL-3.0-or-later
//
// The keyboard of the runtime-error gate. QtTest's `TestEvent` sends real key events to the window,
// thus Tab uses the focus chain and a field emits `editingFinished`.
//
// Keep this file out of the RowPlay QML module. The gate loads it by URL (`ROWPLAY_GATE_KEYS_QML`),
// thus the packaging tools do not deploy QtTest.
//
// The file also has the gate's window grab (`ROWPLAY_GATE_GRAB=window`, tracked in #102).

import QtQuick
import QtTest

Item {
    TestEvent {
        id: events
    }

    TestResult {
        id: results
    }

    /// Saves `item`'s part of the window as `<base>.png` and `<base>.ppm` with
    /// `QQuickWindow::grabWindow`. Returns false on failure.
    function grabWindow(item, base) {
        const image = results.grabImage(item)
        if (!image)
            return false
        try {
            image.save(base + ".png")
            image.save(base + ".ppm")
        } catch (error) {
            console.log("gate grabWindow:", error)
            return false
        }
        return true
    }

    /// Types `text` one character at a time into the focused item.
    function type(text) {
        for (let i = 0; i < text.length; ++i)
            events.keyClickChar(text[i], Qt.NoModifier, -1)
    }

    function tab() {
        events.keyClick(Qt.Key_Tab, Qt.NoModifier, -1)
    }

    /// Qt Quick's backward focus chain uses `Key_Backtab`.
    function shiftTab() {
        events.keyClick(Qt.Key_Backtab, Qt.ShiftModifier, -1)
    }

    /// Converts a shortcut's text to {text, key, modifiers}: "Ctrl+Shift+,", "F5", or the macOS
    /// glyphs "⌃⌘S". `key` is 0 for an unknown name. On macOS, Qt's Ctrl is ⌘ and its Meta is ⌃.
    /// Pass `portableText`, because Qt translates `nativeText` into the UI language.
    function chord(text) {
        const glyphs = { "\u2318": Qt.ControlModifier, "\u2303": Qt.MetaModifier, "\u2325": Qt.AltModifier, "\u21e7": Qt.ShiftModifier }
        const words = { "Ctrl": Qt.ControlModifier, "Shift": Qt.ShiftModifier, "Alt": Qt.AltModifier, "Meta": Qt.MetaModifier }
        let modifiers = Qt.NoModifier
        let name = text
        if (text.indexOf("+") < 0 || glyphs[text[0]] !== undefined) {
            let i = 0
            while (i < text.length && glyphs[text[i]] !== undefined) {
                modifiers |= glyphs[text[i]]
                ++i
            }
            name = text.slice(i)
        } else {
            const parts = text.split("+")
            name = parts[parts.length - 1] === "" && parts.length > 1 ? "+" : parts[parts.length - 1]
            for (let i = 0; i < parts.length - 1; ++i)
                if (words[parts[i]] !== undefined)
                    modifiers |= words[parts[i]]
        }
        return { text: text, key: keyCode(name), modifiers: modifiers }
    }

    function keyCode(name) {
        const named = { "Left": Qt.Key_Left, "Right": Qt.Key_Right, "Up": Qt.Key_Up, "Down": Qt.Key_Down,
                        "Esc": Qt.Key_Escape, "Escape": Qt.Key_Escape, "Tab": Qt.Key_Tab, "Space": Qt.Key_Space,
                        "Backspace": Qt.Key_Backspace, "Del": Qt.Key_Delete, "Delete": Qt.Key_Delete,
                        "Return": Qt.Key_Return, "Enter": Qt.Key_Enter, "Home": Qt.Key_Home, "End": Qt.Key_End,
                        "PgUp": Qt.Key_PageUp, "PgDown": Qt.Key_PageDown,
                        // macOS shows these keys as symbols.
                        "\u2190": Qt.Key_Left, "\u2192": Qt.Key_Right, "\u2191": Qt.Key_Up, "\u2193": Qt.Key_Down,
                        "\u238b": Qt.Key_Escape, "\u232b": Qt.Key_Backspace, "\u2326": Qt.Key_Delete,
                        "\u21a9": Qt.Key_Return, "\u2324": Qt.Key_Enter, "\u21e5": Qt.Key_Tab,
                        "\u21de": Qt.Key_PageUp, "\u21df": Qt.Key_PageDown, "\u2196": Qt.Key_Home, "\u2198": Qt.Key_End }
        if (named[name] !== undefined)
            return named[name]
        const f = /^F([0-9]{1,2})$/.exec(name)
        if (f)
            return Qt.Key_F1 + Number(f[1]) - 1
        return name.length === 1 ? name.toUpperCase().charCodeAt(0) : 0
    }

    /// Sends a key with modifiers through the window's key path, `ShortcutOverride` included.
    function press(key, modifiers) {
        events.keyClick(key, modifiers === undefined ? Qt.NoModifier : modifiers, -1)
    }

    // The access keys (ADR 0019). The app's QML names no Alt modifier, thus the gate sends its Alt
    // chords from here.

    /// Holds Alt down, which shows the access keys.
    function holdAlt() {
        events.keyPress(Qt.Key_Alt, Qt.AltModifier, -1)
    }

    function releaseAlt() {
        events.keyRelease(Qt.Key_Alt, Qt.NoModifier, -1)
    }

    function pressAlt(key) {
        events.keyClick(key, Qt.AltModifier, -1)
    }
}
