// SPDX-License-Identifier: GPL-3.0-or-later
// The runtime-error gate (`ROWPLAY_SMOKE_GATE=1`, CONTRIBUTING.md "The gate
// walk"). Main.qml loads this file by its URL, and only in gate mode, thus
// a normal start does not read or create it. qmldir does not list the file:
// no other file can name it as a type. The walk reaches the window through
// `shell`, and the items of Main.qml that it examines through `ui` (the ids
// of Main.qml).
// crates/rowplay-app/src/backend/gate.rs gives the order of the steps.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import RowPlay
import RowPlay.Replay

Item {
    id: harness

    // The window of Main.qml, with its own members (`screenIndex`,
    // `showSettings()` ...). `var`, because the type Main would make the two
    // files depend on each other.
    required property var shell
    // The items of Main.qml that the walk drives and examines, by their ids.
    required property var ui

    readonly property bool gateMode: Settings.gateMode
    property int gateStep: 0
    // The stored replay quality before the gate's language steps set High.
    property int gateQualityBefore: 1

    // The gate's keyboard: a helper out of this module
    // (tests/qml/GateKeys.qml), loaded only when the gate test names it. Thus
    // the app's QML does not import QtTest.
    Loader {
        id: gateKeys
        active: harness.gateMode && Settings.gateKeysUrl !== ""
        source: Settings.gateKeysUrl
    }

    // The check of the colour decode of MapMaterial (steps 20 and 21,
    // backend/srgb_probe.rs). It is in front of the shell during the two
    // steps only.
    Loader {
        id: srgbProbe
        active: false
        z: 1000
        sourceComponent: SrgbProbe {
            mapRoot: harness.srgbProbeRoot
            texel: Settings.gateSrgbProbeTexel()
        }
    }
    property string srgbProbeRoot: ""

    /// Probes each `Singleton.member` pair that the QML sources use
    /// (`ROWPLAY_GATE_MEMBER_CHECK`). A property that the qtbridge object does
    /// not register reads as `undefined` with no QML error, thus the gate test
    /// fails on each unresolved member.
    function checkGateMembers() {
        if (Settings.gateMemberCheck.length === 0) {
            return
        }
        var objects = {
            "Library": Library, "Detail": Detail,
            "Settings": Settings, "Sync": Sync, "Live": Live,
            "Replay": Replay
        }
        var pairs = Settings.gateMemberCheck.split(",")
        var missing = []
        for (let i = 0; i < pairs.length; ++i) {
            let pair = pairs[i]
            if (pair.length === 0) {
                continue
            }
            let dot = pair.indexOf(".")
            if (dot < 0) {
                continue
            }
            let object = objects[pair.slice(0, dot)]
            let member = pair.slice(dot + 1)
            if (object === undefined || typeof object[member] === "undefined") {
                missing.push(pair)
            }
        }
        console.log("gate members:", pairs.length - missing.length, "of",
                    pairs.length, "resolved")
        if (missing.length > 0) {
            console.log("gate members unresolved:", missing.join(" "))
        }
    }

    /// Logs the titles of the macOS application menu, with the same
    /// `QCoreApplication::translate` lookups as Qt's Cocoa plugin
    /// (src/macos_app_menu.rs). Thus the lookups test the catalogue chain on
    /// all platforms. The titles are percent-encoded, because Qt on Windows
    /// writes the log in the ANSI code page.
    function logGateAppMenu() {
        const titles = ["About %1", "Preferences...", "Quit %1"].map(
            source => encodeURIComponent(qsTranslate("MAC_APPLICATION_MENU", source)))
        console.log("gate app menu " + Qt.uiLanguage + ": " + titles.join(" | "))
        // Qt's key names also follow the language. A tooltip must show the
        // current name (`Tr.keys`).
        console.log("gate shortcut text " + Qt.uiLanguage + ": "
                    + encodeURIComponent(harness.ui.closeReplayButton.shortcutText) + " | "
                    + encodeURIComponent(harness.ui.escapeShortcut.nativeText))
    }

    /// Logs the accent rule (`Theme.resolveAccent`, ADR 0018) for fixed
    /// palettes and for this platform's palette.
    function logGateAccent() {
        const cases = [
            ["#3d7eff", "#aabbcc"],   // a platform accent is used as is
            ["#308cc6", "#308cc6"],   // Fusion's defaults: no accent
            ["#000000", "#f67400"],   // an unset accent: the highlight
            ["#000000", "#308cc6"],   // unset, and the highlight a default
            ["#308cc6", "#f67400"],   // Fusion's accent, a platform highlight
            ["#00000000", "#f67400"], // a transparent accent is unset: the highlight
            ["#00000000", "#308cc6"]  // ... and with a default highlight too: none
        ]
        for (let i = 0; i < cases.length; ++i) {
            console.log("gate accent case:", cases[i][0], cases[i][1], "->",
                        Theme.resolveAccent(cases[i][0], cases[i][1]))
        }
        console.log("gate accent system:", Theme.systemPalette.accent,
                    Theme.systemPalette.highlight, "->", Theme.systemAccent,
                    "| accentColor", Theme.accentColor)
    }

    /// Logs the colours that our content draws on the system's colours, for
    /// fixed palettes, a sweep of accents and the live tokens: the PB capsule's
    /// label (4.5:1), the focus ring and the scrubber's fill (3:1).
    /// qml_runtime_gate.rs measures the contrast.
    function logGateContrast() {
        // [name, window, window text, button, button text], as `SystemPalette`
        // gives them.
        const palettes = [
            // macOS 27, with the window colours as the button colours.
            ["macos-light", "#ffffff", "#d8000000", "#ffffff", "#d8000000"],
            ["macos-dark", "#1e1e1e", "#d8ffffff", "#1e1e1e", "#d8ffffff"],
            // Breeze Light (ADR 0018), with the window text as the button text.
            ["breeze-light", "#eff0f1", "#232629", "#fcfcfc", "#232629"],
            // The Fusion palette of Qt 6.11 (offscreen, no platform theme).
            ["fusion-light", "#efefef", "#000000", "#efefef", "#000000"],
            ["white", "#ffffff", "#000000", "#ffffff", "#000000"],
            ["black", "#000000", "#ffffff", "#000000", "#ffffff"]
        ]
        // Each colour is logged as drawn (8 bits for each channel).
        const hex = colour => String(Theme.drawn(colour))
        // Named accents, then each 15 degrees of hue at 8 levels of lightness.
        const accents = ["#0a60ff", "#e0383e", "#e8403f", "#0066cc", "#0a84ff",
                         "#308cc6", "#3daee9", "#f67400", "#f89d4c",
                         "#ffffff", "#808080", "#000000"]
        for (let h = 0; h < 24; ++h) {
            for (let l = 0; l < 8; ++l) {
                accents.push(hex(Qt.hsla(h / 24, 0.85, 0.15 + l * 0.1, 1)))
            }
        }
        console.log("gate contrast accents:", accents.join(" "))
        for (let i = 0; i < palettes.length; ++i) {
            const row = palettes[i]
            const window = Theme.over(row[1], "#808080")
            const button = Theme.over(row[3], window)
            for (const high of [false, true]) {
                const p = { window: window, text: Theme.over(row[2], window), button: button,
                            buttonText: Theme.over(row[4], button), highContrast: high }
                const t = Theme.tonesIn(p)
                const head = row[0] + " " + (high ? "high" : "normal")
                const fill = Theme.comparisonOrangeIn(p)
                console.log("gate contrast pb:", head, hex(fill),
                            hex(Theme.textOnIn(fill, p)))
                const rings = []
                const fills = []
                for (let a = 0; a < accents.length; ++a) {
                    rings.push(hex(Theme.focusRingIn(accents[a], p)))
                    fills.push(hex(Theme.scrubberFillIn(accents[a], p)))
                }
                console.log("gate contrast ring:", head, hex(t.window), hex(t.sidebar),
                            hex(t.group), "->", rings.join(" "))
                console.log("gate contrast scrubber:", head, hex(t.track), hex(t.group),
                            "->", fills.join(" "))
            }
        }
        console.log("gate contrast live:", Theme.highContrast ? "high" : "normal",
                    "pb", hex(Theme.comparisonOrange),
                    hex(Theme.textOn(Theme.comparisonOrange)),
                    "ring", hex(Theme.focusRing), hex(Theme.windowBackground),
                    hex(Theme.sidebarBackground), hex(Theme.groupBackground),
                    "scrubber", hex(Theme.scrubberFill), hex(Theme.segmentTrack),
                    hex(Theme.overlayBackground), "accent", hex(Theme.accentColor))
    }

    // The keyboard contract (ADR 0018). The gate's helper sends each chord of
    // the shell as real key events. Each check logs "gate keys: <chord> ok" or
    // "... FAILED <why>" for qml_runtime_gate.rs. Each contract returns the
    // shell to its initial state.
    function gateKey(name, ok, why) {
        console.log("gate keys:", name, ok ? "ok" : "FAILED " + why)
    }

    /// The placeholder of the focused text field, or "".
    function gateFocusedField() {
        const item = harness.shell.activeFocusItem
        // qmllint: the gate's keyboard helper (ROWPLAY_GATE_KEYS_QML) is outside the module and has no type.
        // qmllint disable missing-property
        return item && item.placeholderText !== undefined ? item.placeholderText : ""
        // qmllint enable missing-property
    }

    /// True when no control has keyboard focus: the window's root item (parent
    /// null) or the content item has it.
    function gateFocusIsBase(item) {
        return !item || item === harness.shell.contentItem || item.parent === null
    }

    /// Puts keyboard focus back where a contract found it, and returns true if
    /// it is there. If no control had focus, the function clears the focus up
    /// the scope chain until the window's root item has it.
    /// `forceActiveFocus()` on the root does nothing while a list view has
    /// focus.
    function gateRestoreFocus(target) {
        if (harness.shell.activeFocusItem === target) {
            return true
        }
        if (target && !harness.gateFocusIsBase(target)) {
            target.forceActiveFocus()
            return harness.shell.activeFocusItem === target
        }
        for (let i = 0; i < 12 && harness.shell.activeFocusItem && harness.shell.activeFocusItem.parent !== null; ++i) {
            harness.shell.activeFocusItem.focus = false
        }
        return harness.shell.activeFocusItem === target
    }

    // The shell contract has two halves, in two gate steps, because a modal
    // drawer blocks the shortcuts behind it during its exit animation
    // (measured: 205 ms). The halves share this state.
    property var gateKeyState: ({})

    function gateKeyContractShell() {
        const keys = gateKeys.item
        if (!keys) {
            console.log("gate keys: unavailable")
            return
        }
        // Shortcuts work only in the active window. Xvfb has no window manager
        // and activates no window. Do not activate the window for the test:
        // Fusion then draws each capture with the active selection colours.
        // Thus the contract logs a skip, which qml_runtime_gate.rs accepts on
        // xcb only. Wayland and the offscreen platform must have an active
        // window. On these platforms a skip is a failure.
        if (!harness.shell.active) {
            console.log("gate keys: window not active, shortcut contract skipped")
            harness.gateKeyState = { skipped: true }
            return
        }
        harness.gateKey("the gate window is the active window", true, "")
        const search = qsTrId("workoutList.searchComments")
        const from = qsTrId("workoutList.dateFrom")
        const to = qsTrId("workoutList.dateTo")
        harness.gateKeyState = { focus: harness.shell.activeFocusItem, screen: harness.shell.screenIndex, sidebar: harness.shell.sidebarShown }

        // qmllint disable missing-property
        keys.press(Qt.Key_F, Qt.ControlModifier)
        harness.gateKey("Ctrl+F focuses the search field", harness.gateFocusedField() === search,
                     "focus is on '" + harness.gateFocusedField() + "'")

        let presses = 0
        while (harness.gateFocusedField() !== from && presses < 8) {
            keys.tab()
            ++presses
        }
        harness.gateKey("Tab reaches the From date field", harness.gateFocusedField() === from,
                     "after " + presses + " presses focus is on '" + harness.gateFocusedField() + "'")
        keys.tab()
        harness.gateKey("Tab moves from From to To", harness.gateFocusedField() === to,
                     "focus is on '" + harness.gateFocusedField() + "'")
        keys.shiftTab()
        harness.gateKey("Shift+Tab moves from To back to From", harness.gateFocusedField() === from,
                     "focus is on '" + harness.gateFocusedField() + "'")
        // Tab out of each field commits it, and the range resets the list model
        // from a focus-out handler.
        keys.tab()
        keys.tab()
        harness.gateKey("Tab out of both date fields resets the list without aborting",
                     Library.filteredCount === Library.totalCount,
                     "rows " + Library.filteredCount + " of " + Library.totalCount)

        // Ctrl+F opened the modal drawer, which holds the keyboard until Escape
        // closes it.
        if (harness.shell.sidebarInDrawer) {
            keys.press(Qt.Key_Escape)
            // qmllint enable missing-property
            harness.gateKey("Esc closes the sidebar drawer", !harness.ui.sidebarDrawer.shown, "the drawer is still open")
        }
    }

    function gateKeyContractShortcuts() {
        const keys = gateKeys.item
        if (!keys) {
            return
        }
        const before = harness.gateKeyState
        if (before.skipped) {
            return
        }
        if (harness.shell.sidebarInDrawer) {
            harness.gateKey("the sidebar drawer has finished closing", !harness.ui.sidebarDrawer.visible,
                         "it is still visible: its exit animation blocks the shortcuts behind it")
        }

        // Read the platform's chords from the shortcuts. Use the portable text,
        // because Qt translates the native text into the UI language.
        // qmllint disable missing-property
        const refresh = keys.chord(harness.ui.refreshShortcut.portableText)
        const back = keys.chord(harness.ui.backShortcut.portableText)
        console.log("gate keys: chords: refresh", refresh.text, "| back", back.text)

        let reloads = 0
        const counted = function() { ++reloads }
        Library.libraryChanged.connect(counted)
        keys.press(refresh.key, refresh.modifiers)
        Library.libraryChanged.disconnect(counted)
        harness.gateKey("the Refresh chord reloads the library", reloads >= 1,
                     refresh.text + ": libraryChanged fired " + reloads + " times")

        keys.press(Qt.Key_Escape)
        harness.gateKey("Esc leaves the settings", harness.shell.screenIndex !== 2, "screen " + harness.shell.screenIndex)
        // On macOS the application menu owns the Preferences chord, and some
        // platforms have none. The walk then opens the settings directly.
        const platformChord = harness.ui.preferencesShortcut.enabled && harness.ui.preferencesShortcut.portableText.length > 0
        const chord = platformChord ? keys.chord(harness.ui.preferencesShortcut.portableText) : null
        if (chord) {
            console.log("gate keys: Preferences chord is", chord.text)
            keys.press(chord.key, chord.modifiers)
            harness.gateKey("the Preferences chord opens the settings", harness.shell.screenIndex === 2,
                         chord.text + " left screen " + harness.shell.screenIndex)
        } else {
            console.log("gate keys: no Preferences chord (the application menu owns it, or the platform has none)")
            harness.shell.showSettings()
        }
        keys.press(back.key, back.modifiers)
        harness.gateKey("the Back chord goes back from the settings", harness.shell.screenIndex !== 2,
                     back.text + " left screen " + harness.shell.screenIndex)
        if (before.screen === 2) {
            if (chord)
                keys.press(chord.key, chord.modifiers)
            else
                harness.shell.showSettings()
        }

        // The sidebar has no shortcut: its toolbar button takes the keyboard.
        harness.ui.sidebarButton.forceActiveFocus(Qt.TabFocusReason)
        if (harness.shell.sidebarInDrawer) {
            keys.press(Qt.Key_Space)
            harness.gateKey("the sidebar button opens the sidebar drawer", harness.ui.sidebarDrawer.shown,
                         "the drawer is closed")
            keys.press(Qt.Key_Escape)
            harness.gateKey("Esc closes the sidebar drawer again", !harness.ui.sidebarDrawer.shown, "the drawer is still open")
        } else {
            keys.press(Qt.Key_Space)
            harness.gateKey("the sidebar button hides the sidebar", harness.shell.sidebarShown !== before.sidebar,
                         "sidebarShown " + harness.shell.sidebarShown)
            keys.press(Qt.Key_Space)
            // qmllint enable missing-property
            harness.gateKey("the sidebar button shows the sidebar again", harness.shell.sidebarShown === before.sidebar,
                         "sidebarShown " + harness.shell.sidebarShown)
        }

        harness.gateKey("the shell contract leaves keyboard focus where it found it",
                     harness.gateRestoreFocus(before.focus),
                     "focus is on " + harness.shell.activeFocusItem + ", was " + before.focus)
    }

    function gateKeyContractReplay() {
        const keys = gateKeys.item
        if (!keys || !Replay.hasWorkout || harness.shell.screenIndex !== 3) {
            console.log("gate keys: replay contract unavailable")
            return
        }
        if (!harness.shell.active) {
            console.log("gate keys: window not active, replay shortcut contract skipped")
            return
        }
        const playing = Replay.playing
        const progress = Replay.progress
        const speed = Replay.speedIndex
        const focusBefore = harness.shell.activeFocusItem
        // The checked speed chip has keyboard focus and uses Space and the
        // arrows. Give the focus to the window, and restore it at the end.
        harness.shell.contentItem.forceActiveFocus()

        // qmllint disable missing-property
        keys.press(Qt.Key_Space)
        harness.gateKey("Space toggles play and pause", Replay.playing !== playing,
                     "playing " + Replay.playing)
        keys.press(Qt.Key_Space)
        harness.gateKey("Space toggles it back", Replay.playing === playing, "playing " + Replay.playing)

        // Seek while paused, thus playback adds nothing.
        if (Replay.playing) {
            Replay.pause()
        }
        Replay.seek(0.5)
        const middle = Replay.progress
        keys.press(Qt.Key_Right)
        const after = Replay.progress
        harness.gateKey("Right seeks forward", after > middle, "progress " + middle + " -> " + after)
        keys.press(Qt.Key_Left)
        harness.gateKey("Left seeks back", Replay.progress < after, "progress " + after + " -> " + Replay.progress)

        keys.press(Qt.Key_BracketLeft)
        const slower = Replay.speedIndex
        keys.press(Qt.Key_BracketRight)
        // qmllint enable missing-property
        const faster = Replay.speedIndex
        harness.gateKey("[ slows the replay", slower < speed || speed === 0,
                     "speed " + speed + " -> " + slower)
        harness.gateKey("] speeds it up", faster > slower || slower === Replay.speedLabels.length - 1,
                     "speed " + slower + " -> " + faster)

        Replay.setSpeedIndex(speed)
        Replay.seek(progress)
        if (playing) {
            Replay.play()
        } else {
            Replay.pause()
        }
        harness.gateKey("the replay contract leaves keyboard focus where it found it",
                     harness.gateRestoreFocus(focusBefore),
                     "focus is on " + harness.shell.activeFocusItem + ", was " + focusBefore)
    }

    // The access-key contract (ADR 0019, tracked in #104). Each access key,
    // sent as a real key event, must trigger its control: the letter alone in
    // an open menu, Alt+letter in a dialog. The contract reads the letters from
    // the control texts, and must have the active window.

    /// The focus before the walk opened the menu of a contract.
    property var gateAccessKeyFocus: null

    /// Returns the key of the access key in `text` ("&Account && data" →
    /// Qt.Key_A, "取消(&C)" → Qt.Key_C), or 0.
    function gateAccessKey(text) {
        const match = /&([^&])/.exec(text.split("&&").join(""))
        return match ? match[1].toUpperCase().charCodeAt(0) : 0
    }

    function gateAccessKeysCanRun(context) {
        if (!Tr.accessKeys) {
            console.log("gate keys: access keys are off on this platform (" + context + ")")
            return false
        }
        if (!gateKeys.item || !harness.shell.active) {
            console.log("gate keys: window not active, access-key contract skipped (" + context + ")")
            return false
        }
        return true
    }

    /// The application menu: the letter of each item triggers it. Then the
    /// shell and the focus return to their initial state.
    function gateAccessKeysAppMenu() {
        if (!harness.gateAccessKeysCanRun("the application menu")) {
            return
        }
        const items = [["nav.dashboard", harness.ui.dashboardItem], ["workoutList.search", harness.ui.searchItem],
                       ["pwa.reload", harness.ui.reloadItem], ["settings.title", harness.ui.settingsItem],
                       ["nav.about", harness.ui.aboutItem]]
        for (let i = 0; i < items.length; ++i) {
            const key = items[i][0]
            const item = items[i][1]
            let triggered = 0
            const count = function() { ++triggered }
            item.triggered.connect(count)
            // Open the menu again for each letter, as in
            // `gateAccessKeysSortMenu`.
            harness.ui.appMenu.close()
            harness.ui.appMenu.open()
            // qmllint disable missing-property
            gateKeys.item.press(harness.gateAccessKey(item.text))
            // qmllint enable missing-property
            item.triggered.disconnect(count)
            // About opens its dialog. Close it here, because the walk opens it
            // in its own steps.
            const about = item === harness.ui.aboutItem
            const aboutShown = about && harness.ui.aboutDialog.visible
            if (about) {
                harness.ui.aboutDialog.close()
            }
            harness.gateKey("the application menu access key " + key + " triggers it",
                         triggered === 1 && !harness.ui.appMenu.opened && (!about || aboutShown),
                         "'" + item.text + "' triggered " + triggered + " time(s), menu "
                         + (harness.ui.appMenu.opened ? "open" : "closed")
                         + (about ? ", About " + (aboutShown ? "shown" : "not shown") : ""))
        }
        harness.shell.showDashboard()
        harness.gateKey("the application menu access keys leave keyboard focus where they found it",
                     harness.gateRestoreFocus(harness.gateAccessKeyFocus),
                     "focus is on " + harness.shell.activeFocusItem + ", was " + harness.gateAccessKeyFocus)
    }

    /// The sort menu: the letter of each field sorts by it. Then the sort order
    /// and the focus return.
    function gateAccessKeysSortMenu() {
        if (!harness.gateAccessKeysCanRun("the sort menu")) {
            return
        }
        const field = Library.sortFieldIndex
        const ascending = Library.sortAscending
        const count = harness.ui.sidebarColumn.sortMenuItems().length
        for (let i = 0; i < count; ++i) {
            // Open the menu again for each letter. A dialog that ends its exit
            // transition (FluentWinUI3, 167 ms) gives focus back to the window,
            // and the menu loses its letters
            // (`QQuickPopupPrivate::finalizeExitTransition`).
            harness.ui.sidebarColumn.showSortMenu(false)
            harness.ui.sidebarColumn.showSortMenu(true)
            const item = harness.ui.sidebarColumn.sortMenuItems()[i]
            let triggered = 0
            const countTrigger = function() { ++triggered }
            item.triggered.connect(countTrigger)
            // qmllint disable missing-property
            gateKeys.item.press(harness.gateAccessKey(item.text))
            // qmllint enable missing-property
            item.triggered.disconnect(countTrigger)
            const menuOpen = harness.ui.sidebarColumn.sortMenuOpened()
            harness.gateKey("the sort menu access key " + Library.sortFieldIds[i] + " triggers it",
                         triggered === 1 && !menuOpen && Library.sortFieldIndex === i,
                         "'" + item.text + "' triggered " + triggered + " time(s), menu "
                         + (menuOpen ? "open" : "closed") + ", list sorted by field "
                         + Library.sortFieldIndex)
        }
        if (Library.sortFieldIndex !== field) {
            Library.toggleSort(field)
        }
        if (Library.sortAscending !== ascending) {
            Library.toggleSort(field)
        }
        const focusBack = harness.gateRestoreFocus(harness.gateAccessKeyFocus)
        harness.gateKey("the sort menu access keys leave the sort order and focus as they found them",
                     count === Library.sortFieldIds.length && Library.sortFieldIndex === field
                     && Library.sortAscending === ascending && focusBack,
                     count + " items; field " + Library.sortFieldIndex + " (was " + field + "), ascending "
                     + Library.sortAscending + " (was " + ascending + "), focus back " + focusBack)
    }

    /// An open dialog: Alt plus the letter of `button` (named `key`) clicks it.
    function gateAccessKeysDialog(name, dialog, key, button) {
        if (!harness.gateAccessKeysCanRun(name)) {
            return
        }
        let clicked = 0
        const count = function() { ++clicked }
        button.clicked.connect(count)
        // qmllint disable missing-property
        gateKeys.item.pressAlt(harness.gateAccessKey(button.text))
        // qmllint enable missing-property
        button.clicked.disconnect(count)
        harness.gateKey("the " + name + " access key " + key + " triggers it", clicked === 1 && !dialog.opened,
                     "'" + button.text + "' clicked " + clicked + " time(s), dialog "
                     + (dialog.opened ? "open" : "closed"))
    }

    /// Ends the walk with the platform's Quit chord if there is one and the
    /// window is active. If not, the walk exits directly. If the chord does not
    /// quit in 3 s, the walk exits with 1.
    function gateQuit() {
        gateTimer.running = false
        if (gateKeys.item && harness.shell.active && harness.ui.quitShortcut.enabled && harness.ui.quitShortcut.portableText.length > 0) {
            // qmllint disable missing-property
            const quit = gateKeys.item.chord(harness.ui.quitShortcut.portableText)
            console.log("gate keys: Ctrl+Q sent", quit.text)
            gateKeys.item.press(quit.key, quit.modifiers)
            // qmllint enable missing-property
            gateQuitFallback.start()
        } else {
            console.log("gate keys: no Quit chord (the platform has none, or the window is not active)")
            Qt.exit(0)
        }
    }
    Timer {
        id: gateQuitFallback
        interval: 3000
        onTriggered: {
            console.log("gate keys: Ctrl+Q FAILED to quit")
            Qt.exit(1)
        }
    }

    /// Tests the tick guard of `gateTimer` from a step: a tick during a step
    /// must not move the walk.
    function gateCheckTickGuard() {
        const step = harness.gateStep
        gateTimer.triggered()
        console.log("gate tick re-entrancy:", harness.gateStep === step ? "ok" : "FAILED step " + step + " -> " + harness.gateStep)
    }

    // The runtime-error gate: it walks the screens and the six languages, and
    // saves a PNG of each screen when `ROWPLAY_SMOKE_SCREENSHOT_DIR` is set.
    // `grabToImage` renders when its callback runs, thus the walk waits for
    // each grab. The wait has a bound, for platforms that give no frames
    // (offscreen).
    property bool grabPending: false
    property int grabWaits: 0
    // The replay bench: the gate waits while the `ReplayScene` collects 600 frames.
    property bool gateAwaitingBench: false
    function benchRun(label) {
        if (harness.ui.replayScene.benchStart) {
            if (label === "bike-switch")
                harness.ui.replayScene.benchSwitchStart(label)
            else
                harness.ui.replayScene.benchStart(label)
            harness.gateAwaitingBench = true
        }
    }

    // The entry profile (`ROWPLAY_GATE_PROFILE=entry`): after each Replay
    // press, the walk waits for 8 presented frames, 60 s at most.
    property bool gateAwaitingEntry: false
    property int gateEntryFrom: 0
    property int gateEntryWaits: 0
    property int gateEntryCursor: 0
    readonly property int gateEntryFrames: 8
    // The walk waits until the replay scene is ready. The wait has a bound.
    property bool gateAwaitingReplay: false
    // The water walk: the replay plays to this progress and pauses, and the
    // gate grabs that frame. The particles run for 1 s after a pause.
    property bool gateAwaitingWater: false
    property real gateWaterTarget: 0
    property int gateWaterWaits: 0
    property string gateWaterGrab: ""
    property string gateWaterTag: ""
    // True from the start of a frame to its synchronization, and from there to
    // its swap. A swap that fails gives no signal: the next frame corrects it.
    property bool gateFrameStarted: false
    // The number of frames that started, and its value at the last unload of
    // the particle system.
    property int gateStartedFrames: 0
    property int gateUnloadMark: 0
    property bool gateFrameDrawing: false
    // The idle check: true while the walk holds without a frame request, and
    // the times (ms) of its start, of the unload of the particle system (0
    // before it) and of the last swap.
    property bool gateIdleHolding: false
    property bool gateIdleUnloadedBefore: false
    // True when the system is unloaded and the frames that the scene draws
    // after each pause (`ReplayScene.settle`) are done, and the number of
    // started frames at that time. On a slow renderer the settle ends after the
    // unload.
    property bool gateIdleSettled: false
    property real gateIdleFrom: 0
    property real gateIdleUnloadedAt: 0
    property real gateIdleFrameAt: 0
    property int gateIdleSettledMark: 0
    // The turns of `gateIdleTimer` since the last frame of the settled scene,
    // and the frames that started after 5 turns or more. The last frames of a
    // pause come one directly after the other: Qt asks for the next one in
    // 5 ms. A later frame is a stray. A stop of the process adds no turns,
    // thus it does not make a stray of a correct frame.
    property int gateIdleTurns: 0
    property int gateIdleStrays: 0
    Timer {
        id: gateIdleTimer
        interval: 20
        repeat: true
        running: harness.gateIdleHolding && harness.gateIdleSettled
        onTriggered: {
            if (!harness.gateFrameStarted && !harness.gateFrameDrawing)
                harness.gateIdleTurns += 1
        }
    }
    // The scene is idle after this time without a frame. The walk goes on
    // after the limit if it does not become idle.
    readonly property int gateIdleQuietMs: 900
    readonly property int gateIdleLimitMs: 10000
    property int gateReplayWaits: 0
    // A scene change shows after one or two rendered frames, and `grabToImage`
    // composites the last rendered View3D frame. Thus the walk counts presented
    // frames (`frameSwapped`) after the change before a grab.
    property int gateRenderedFrames: 0
    // The gate step whose first presented frame is not yet logged, for the
    // latencies of the gate test.
    property int gateFrameMarkStep: 0
    // A grab deferred to the next presented frame (`ROWPLAY_GATE_GRAB=swap`).
    property var gateSwapGrab: null
    property bool gateSwapGrabNow: false
    Connections {
        target: harness.shell
        // Qt Quick starts a frame: this comes on the GUI thread, before the
        // scene graph gets the changes.
        function onAfterAnimating() {
            if (!harness.gateMode) return
            harness.gateFrameStarted = true
            harness.gateStartedFrames += 1
            if (harness.gateIdleTurns >= 5)
                harness.gateIdleStrays += 1
            harness.gateIdleTurns = 0
        }
        // This and `frameSwapped` come from the render thread, in order. Thus
        // the swap of a frame can come after the start of the next frame, but
        // not after its synchronization.
        function onAfterSynchronizing() {
            if (!harness.gateMode) return
            harness.gateFrameStarted = false
            harness.gateFrameDrawing = true
        }
        function onFrameSwapped() {
            if (!harness.gateMode) return
            harness.gateFrameDrawing = false
            harness.gateRenderedFrames += 1
            if (harness.gateIdleHolding)
                harness.gateIdleFrameAt = Date.now()
            if (harness.gateFrameMarkStep > 0) {
                console.log("gate frame after step", harness.gateFrameMarkStep)
                harness.gateFrameMarkStep = 0
            }
            // The water walk pauses and grabs on the frame that gets to its target,
            // not on the next tick.
            if (harness.gateAwaitingWater && Replay.playing
                    && Replay.progress >= harness.gateWaterTarget) {
                Replay.pause()
                console.log("gate water walk" + harness.gateWaterTag + ": "
                            + harness.ui.replayScene.gateWaterReport())
                // The mist is on only while the blades are below the water plane.
                console.log("gate blades " + harness.gateWaterGrab + ": "
                            + harness.ui.replayScene.gateBladeReport())
                harness.grabScreen(harness.gateWaterGrab)
            }
            if (harness.gateSwapGrab) {
                let grab = harness.gateSwapGrab
                harness.gateSwapGrab = null
                harness.gateSwapGrabNow = true
                try {
                    harness.grabScreen(grab.name, grab.item)
                } finally {
                    harness.gateSwapGrabNow = false
                }
            }
        }
    }
    // True after a scene change (sport, effective tier, workout or ghost). The
    // capture then uses the full settle, because new geometry uploads during
    // rendered frames.
    property bool gateSceneFresh: true
    readonly property int gateSeenSport: Replay.sportIndex
    readonly property int gateSeenTier: Replay.effectiveQuality
    readonly property int gateSeenWorkout: Replay.workoutId
    readonly property bool gateSeenGhost: Replay.hasGhost
    onGateSeenSportChanged: gateSceneFresh = true
    onGateSeenTierChanged: gateSceneFresh = true
    onGateSeenWorkoutChanged: gateSceneFresh = true
    onGateSeenGhostChanged: gateSceneFresh = true
    property bool gateAwaitingScene: false
    property int gateSceneFramesTarget: 0
    property int gateSceneWaits: 0
    property int gateSceneTicks: 0
    // `gateSceneMinTicks` after a scene change, if not, 1 tick.
    property int gateSceneTicksNeeded: 0
    property string gateSceneGrabName: ""
    // `ROWPLAY_PHASE_CLOSEUPS`: a second grab of each phase shot through the
    // close-up camera.
    property bool gateSceneCloseup: false
    // And for the rower a third grab through the blade camera, which shows the
    // roll of the blades.
    property bool gateSceneBlades: false
    // The shadow check (`assert_shadows`): the frame of each sport at High
    // and at Ultra, again with the key light's shadow off.
    property bool gateSceneUnshadowed: false
    // The tier to restore after the pairs of the SkiErg or the bike.
    property int gateShadowRestore: 1
    // The progress of the bike's shadow pairs (`gateShadowPairs`).
    readonly property real gateBikeShadowProgress: 0.002
    // Grabs the High pair of the sport. Its Ultra pair follows in
    // `grabLanded`. Only the full walk has the shadow check.
    function gateShadowPairs(sport) {
        if (Settings.gateProfile !== "full" || Settings.screenshotDir.length === 0)
            return
        gateShadowRestore = Replay.qualityIndex
        // The bike starts below the finish gantry, where the shadow of the
        // deck hides the shadow of the rider. Thus its pairs are some
        // seconds into the ride, on the open track.
        if (sport === "bike")
            Replay.seek(harness.gateBikeShadowProgress)
        Replay.setQualityIndex(2)
        harness.grabSettledScene("replay-" + sport + "-high")
    }
    // The venue draw check: the SkiErg frame again with the instanced draws
    // hidden (`venueGroups` of the generated variant). A group with its table
    // can still draw nothing, thus the gate tests the pixels.
    property bool gateSceneUninstanced: false

    // An idle scene renders one frame for each change, and mesh-buffer uploads
    // continue only on rendered frames. Thus this animation requests frames
    // while a replay wait is active. A `FrameAnimation` must request the next
    // frame itself.
    FrameAnimation {
        running: harness.gateMode
                 && (harness.gateAwaitingReplay || harness.gateAwaitingScene
                     || harness.gateAwaitingWater || harness.gateLodState !== null
                     || harness.gateAwaitingEntry)
        onTriggered: harness.shell.update()
    }

    // A settle needs frames and a minimum time. In llvmpipe the vertex buffers
    // upload during many slow frames, and an early grab renders zero-filled
    // geometry.
    readonly property int gateSceneMinTicks: 15
    readonly property int gateSceneMaxTicks: 60

    // Low, High, Ultra, then Medium. On its first show, the scene checks the
    // venue variant of each tier synchronously and logs its inventory.
    function cycleVenueTiers() {
        var tiers = [0, 2, 3, 1]
        for (let i = 0; i < tiers.length; ++i) Replay.setQualityIndex(tiers[i])
    }

    // A scheme change on the rower, then a load of the bike. Neither has a
    // venue, and the SkiErg materials must have the new scheme. It starts on
    // the walked SkiErg and ends on the bike in the scheme of before.
    function gateVenueSchemeChange() {
        Replay.loadWorkout(1001)
        Replay.setSchemeDark(!Theme.dark)
        Replay.loadWorkout(1004)
        Replay.loadWorkout(1003)
        console.log("gate venue scheme:", harness.ui.replayScene.gateVenueSchemeReport())
        Replay.setSchemeDark(Theme.dark)
        Replay.loadWorkout(1004)
    }

    // Logs the budgets of the water particles at the tier.
    function logWaterTier(tier) {
        console.log("gate water tier " + tier + ": " + harness.ui.replayScene.gateWaterReport())
    }

    // Seeks to a replay time in seconds. A stroke phase is at the same time
    // whatever the length of the workout.
    function seekTo(seconds) {
        Replay.seek(seconds / Replay.durationSeconds)
    }

    // Plays the replay to `progress`, then pauses and grabs that frame as
    // `name`. `tag` names the sport in the log.
    function gatePlayWaterTo(seconds, name, tag) {
        gateWaterTarget = seconds / Replay.durationSeconds
        gateWaterGrab = name
        gateWaterTag = tag
        gateWaterWaits = 0
        gateAwaitingWater = true
        Replay.play()
    }

    // The levels of detail of the athlete. On one paused frame, log what
    // each view draws as the scene sets it up, and with one athlete at full
    // detail. The gate test compares the lines. The walk holds until each
    // state is done.
    property var gateLodStates: []
    property var gateLodState: null
    property int gateLodTarget: 0
    property int gateLodWaits: 0
    function gateLodProbe(sport) {
        if (!harness.ui.replayScene.quick3dFunctional)
            return
        var states = []
        function state(name, athleteFull, ghostFull, closeup) {
            states.push({ "name": sport + "-" + name, "athleteFull": athleteFull,
                          "ghostFull": ghostFull, "closeup": closeup })
        }
        state("chase", false, false, false)
        state("chase-athlete-full", true, false, false)
        if (Replay.hasGhost)
            state("chase-ghost-full", false, true, false)
        state("closeup", false, false, true)
        state("closeup-athlete-full", true, false, true)
        gateLodStates = states
        gateLodNext()
    }
    // Sets up the next state, or restores the scene after the last state.
    function gateLodNext() {
        var last = gateLodState
        var next = gateLodStates.length > 0 ? gateLodStates.shift() : null
        gateLodState = next
        harness.ui.replayScene.gateSetCloseup(next ? next.closeup : false)
        harness.ui.replayScene.gateLodDraw(next ? next.athleteFull : false, next ? next.ghostFull : false)
        gateLodTarget = gateRenderedFrames + 3
        gateLodWaits = 0
        // The SkiErg's shadow pairs follow its probe.
        if (!next && last && last.name.indexOf("ski-") === 0)
            harness.gateShadowPairs("ski")
    }

    // Holds the walk without a frame request until the scene is idle. A paused
    // replay must draw no frames after the particle system is unloaded and the
    // scene has settled. Thus the count of the frames starts there and not at a
    // tick: on a slow renderer the last frames come late.
    function gateHoldIdle() {
        gateIdleHolding = true
        gateIdleFrom = Date.now()
        gateIdleFrameAt = gateIdleFrom
        gateIdleUnloadedBefore = !gateWaterLive
        gateIdleUnloadedAt = gateWaterLive ? 0 : gateIdleFrom
        gateIdleTurns = 0
        gateIdleStrays = 0
        gateIdleSettled = !gateSceneBusy
        gateIdleSettledMark = gateStartedFrames
    }
    readonly property bool gateWaterLive: harness.ui.replayScene.gateWaterLive
    readonly property bool gateSceneBusy: gateWaterLive || harness.ui.replayScene.settleFrames > 0
    // Only the first end counts: the frames of a new settle are too many.
    onGateSceneBusyChanged: {
        if (gateIdleHolding && !gateIdleSettled && !gateSceneBusy) {
            gateIdleSettled = true
            gateIdleSettledMark = gateStartedFrames
        }
    }
    onGateWaterLiveChanged: {
        if (!gateWaterLive)
            gateUnloadMark = gateStartedFrames
        if (gateIdleHolding && !gateWaterLive) {
            gateIdleUnloadedAt = Date.now()
            gateIdleFrameAt = gateIdleUnloadedAt
        }
    }

    function grabSettledScene(name) {
        if (Settings.screenshotDir.length === 0) {
            return
        }
        var fresh = gateSceneFresh
        gateSceneFresh = false
        gateAwaitingScene = true
        gateSceneFramesTarget = gateRenderedFrames + 3
        gateSceneWaits = 0
        gateSceneTicks = 0
        gateSceneTicksNeeded = fresh ? gateSceneMinTicks : 1
        gateSceneGrabName = name
        gateSceneCloseup = Settings.phaseCloseups && name.indexOf("phase-") === 0
        gateSceneBlades = Settings.phaseCloseups && name.indexOf("phase-row-") === 0
        gateSceneUnshadowed = /^replay-(row|ski|bike)-(high|ultra)$/.test(name)
        gateSceneUninstanced = name === "replay-ski"
        console.log("gate scene: settling", name, "from",
                    gateRenderedFrames, "frames",
                    fresh ? "(scene changed)" : "(same scene)")
    }

    // A twin of the last grab: the same seek with a different camera, light or
    // set of draws. Settles again, then `grabScreen` runs for `twinName`.
    function settleTwin(twinName) {
        grabPending = false
        gateAwaitingScene = true
        gateSceneFramesTarget = gateRenderedFrames + 3
        gateSceneWaits = 0
        gateSceneTicks = 0
        gateSceneTicksNeeded = 1
        gateSceneGrabName = twinName
        console.log("gate scene: settling", gateSceneGrabName,
                    "from", gateRenderedFrames, "frames")
    }

    // Grabs the shell, or `item`. A popup is in the window's overlay, out of
    // the shell.
    function grabScreen(name, item) {
        if (Settings.screenshotDir.length === 0) {
            return
        }
        grabPending = true
        grabWaits = 0
        // `ROWPLAY_GATE_GRAB=swap` (tracked in #102): grab from the next
        // `frameSwapped`.
        if (Settings.gateGrabOnSwap && !gateSwapGrabNow) {
            gateSwapGrab = { "name": name, "item": item }
            harness.shell.update()
            return
        }
        var target = item ? item : harness.ui.shellRoot
        var base = Settings.screenshotDir + "/" + name
        // `ROWPLAY_GATE_GRAB=window` (tracked in #102):
        // `QQuickWindow::grabWindow` reads the window's own buffer. It must
        // have the QtTest helper, and grabs only the shell.
        if (Settings.gateGrabWindow && !item && gateKeys.item) {
            console.log("gate screenshot",
                        // qmllint disable missing-property
                        gateKeys.item.grabWindow(harness.ui.shellRoot, base) ? "saved" : "FAILED",
                        // qmllint enable missing-property
                        base + ".png")
            harness.grabLanded(name, item)
            return
        }
        target.grabToImage(function(result) {
            var path = base + ".png"
            console.log("gate screenshot",
                        result.saveToFile(path) ? "saved" : "FAILED", path)
            // A PPM twin for the pixel assertions of the gate test. P6 is easy
            // to parse without an image crate.
            harness.grabLanded(name, item, result.saveToFile(base + ".ppm"))
        })
    }

    // Does a check of each saved replay grab (backend/capture_check.rs, tracked
    // in #102). A transparent grab, a flat view or the frame of the sport
    // before logs "gate capture REFUSED", and the walk exits with an error.
    function gateCheckCapture(name, item) {
        var scene = harness.ui.replayScene
        if (item || harness.shell.screenIndex !== 3 || !scene.visible)
            return
        var view = scene.mapToItem(harness.ui.shellRoot, 0, 0, scene.width, scene.height)
        console.log("gate capture", Settings.gateCheckCapture(
                        name, Replay.sportIndex, scene.quick3dFunctional,
                        view.x / harness.ui.shellRoot.width, view.y / harness.ui.shellRoot.height,
                        view.width / harness.ui.shellRoot.width, view.height / harness.ui.shellRoot.height))
    }

    // The capture is saved. Take the next twin (close-up, blade camera,
    // athlete shadow off, uninstanced, forced shapes) or release the walk.
    // `ppmSaved` is false when the PPM twin of the grab was not written.
    function grabLanded(name, item, ppmSaved) {
        harness.gateCheckCapture(name, item)
        if (name === "srgb-probe") {
            // The software path of Qt Quick and the Null backend draw no
            // Quick 3D.
            const drawn = [GraphicsInfo.OpenGL, GraphicsInfo.Direct3D11, GraphicsInfo.Direct3D12,
                           GraphicsInfo.Vulkan, GraphicsInfo.Metal].indexOf(GraphicsInfo.api) >= 0
            // Without the new PPM, the check would read the file of an
            // earlier walk.
            console.log("gate srgb probe: " + (ppmSaved
                        ? Settings.gateCheckSrgbProbe(name, drawn)
                        : "FAILED: the grab was not saved as " + name + ".ppm"))
            srgbProbe.active = false
        }
        if (name === "replay-row" || name === "replay-ghost"
                || /^phase-row-[a-z]+$/.test(name)) {
            console.log("gate blades " + name + ": "
                        + harness.ui.replayScene.gateBladeReport())
        }
        if (harness.gateSceneCloseup && name.indexOf("-closeup") < 0) {
            harness.gateSceneCloseup = false
            harness.ui.replayScene.gateSetCloseup(true)
            harness.settleTwin(name + "-closeup")
            return
        }
        if (name.indexOf("-closeup") >= 0) {
            harness.ui.replayScene.gateSetCloseup(false)
        }
        if (harness.gateSceneBlades && name.indexOf("-blades") < 0) {
            harness.gateSceneBlades = false
            Replay.setBladeCamera(true)
            harness.settleTwin(name.replace("-closeup", "") + "-blades")
            return
        }
        if (name.indexOf("-blades") >= 0) {
            Replay.setBladeCamera(false)
        }
        if (harness.gateSceneUnshadowed) {
            harness.gateSceneUnshadowed = false
            harness.ui.replayScene.athleteShadowSuppressed = true
            harness.settleTwin(name + "-athlete-unshadowed")
            return
        }
        if (name.indexOf("-athlete-unshadowed") >= 0) {
            harness.ui.replayScene.athleteShadowSuppressed = false
            // The SkiErg and the bike: the Ultra pair, then the tier of
            // before. The rower has its pairs in the tier steps.
            let pair = /^replay-(ski|bike)-(high|ultra)-athlete-unshadowed$/.exec(name)
            if (pair && pair[2] === "high") {
                harness.grabPending = false
                Replay.setQualityIndex(3)
                harness.grabSettledScene("replay-" + pair[1] + "-ultra")
                return
            }
            if (pair) {
                Replay.setQualityIndex(harness.gateShadowRestore)
                if (pair[1] === "bike")
                    Replay.seek(0)
            }
        }
        if (harness.gateSceneUninstanced) {
            harness.gateSceneUninstanced = false
            harness.ui.replayScene.venueInstancesSuppressed = true
            harness.settleTwin(name + "-uninstanced")
            return
        }
        if (name.indexOf("-uninstanced") >= 0) {
            harness.ui.replayScene.venueInstancesSuppressed = false
            // The same frame with the shoulder shapes forced (ADR 0025): Qt
            // must draw the model's last shapes on a primitive after the first.
            Replay.setCorrectiveProbe(true)
            harness.settleTwin(name.replace("-uninstanced", "-shapes"))
            return
        }
        if (name.indexOf("-shapes") >= 0) {
            // The screen region of those shapes, for the gate test.
            console.log("gate shapes region " + name + ": "
                        + harness.ui.replayScene.gateShapeRegion(harness.ui.shellRoot))
            Replay.setCorrectiveProbe(false)
        }
        if (name === "replay-row") {
            // The shapes forced again on the rower at the chase camera,
            // which is smaller on screen than the skier and draws a coarser
            // level. The frame with the rival is not used: at 1:1 the camera
            // frames two lanes 12.5 m apart (ADR 0030), and the rower there
            // is too small for the check.
            Replay.setCorrectiveProbe(true)
            harness.settleTwin(name + "-shapes")
            return
        }
        harness.grabPending = false
        // The athlete's levels of detail: on the SkiErg frame the shapes
        // were just forced on, and on the rower's frame with its rival.
        if (name === "replay-ski-shapes")
            harness.gateLodProbe("ski")
        if (name === "replay-ghost")
            harness.gateLodProbe("row")
        if (name === "replay-bike")
            harness.gateShadowPairs("bike")
    }

    Timer {
        id: gateTimer
        interval: 300
        repeat: true
        running: harness.gateMode
        // Drop a tick that arrives while a step runs. The key contracts send
        // events through QtTest, which processes events, and the timer can
        // become due during a contract.
        property bool ticking: false
        onTriggered: {
            if (ticking) {
                return
            }
            ticking = true
            try {
                tick()
            } finally {
                ticking = false
            }
        }
        // One step of the walk.
        function tick() {
            if (harness.gateAwaitingReplay || harness.gateAwaitingScene
                    || harness.gateAwaitingWater) {
                harness.shell.update()
            }
            if (harness.grabPending) {
                harness.grabWaits += 1
                // A replay grab renders the 3D scene again, which takes seconds
                // on a software renderer.
                if (harness.grabWaits < 40) {
                    return
                }
                console.log("gate screenshot: grab timed out, continuing")
                harness.grabPending = false
                harness.gateSwapGrab = null
            }
            if (harness.gateLodState !== null) {
                harness.ui.replayScene.gateRedraw()
                harness.shell.update()
                harness.gateLodWaits += 1
                if (harness.gateRenderedFrames < harness.gateLodTarget
                        && harness.gateLodWaits < harness.gateSceneMaxTicks)
                    return
                if (harness.gateRenderedFrames < harness.gateLodTarget) {
                    // No frame of this state was drawn: the counts are an
                    // earlier frame's. Report it and the states not reached
                    // as failed (the gate test rejects them) and restore
                    // the scene.
                    console.log("gate lod " + harness.gateLodState.name
                                + ": failed, no frame within "
                                + harness.gateSceneMaxTicks + " ticks")
                    for (let i = 0; i < harness.gateLodStates.length; ++i)
                        console.log("gate lod " + harness.gateLodStates[i].name
                                    + ": failed, not measured after an earlier timeout")
                    harness.gateLodStates = []
                    harness.gateLodNext()
                    return
                }
                console.log("gate lod " + harness.gateLodState.name + ": "
                            + harness.ui.replayScene.gateDrawnVertices())
                harness.gateLodNext()
                return
            }
            if (harness.gateAwaitingBench) {
                if (!harness.ui.replayScene.benchCollecting) {
                    harness.gateAwaitingBench = false
                } else {
                    return  // still collecting
                }
            }
            if (harness.gateAwaitingEntry) {
                if (harness.gateRenderedFrames - harness.gateEntryFrom >= harness.gateEntryFrames) {
                    harness.gateAwaitingEntry = false
                } else {
                    harness.gateEntryWaits += 1
                    if (harness.gateEntryWaits < 200) {
                        return
                    }
                    console.log("gate entry: frames timed out, continuing")
                    harness.gateAwaitingEntry = false
                }
            }
            if (harness.gateAwaitingWater) {
                harness.gateWaterWaits += 1
                if (Replay.playing && harness.gateWaterWaits < 200) {
                    return
                }
                if (Replay.playing) {
                    console.log("gate water: the replay never reached its target")
                    Replay.pause()
                }
                harness.gateAwaitingWater = false
                console.log("gate water: played to " + Replay.progress.toFixed(5)
                            + " in " + harness.gateWaterWaits + " ticks")
            }
            if (harness.gateIdleHolding) {
                const now = Date.now()
                const unloaded = harness.gateIdleUnloadedAt > 0
                const idle = harness.gateIdleSettled && !harness.gateFrameStarted && !harness.gateFrameDrawing
                           && now - harness.gateIdleFrameAt >= harness.gateIdleQuietMs
                if (!idle && now - harness.gateIdleFrom < harness.gateIdleLimitMs) {
                    return
                }
                harness.gateIdleHolding = false
                harness.gateIdleTurns = 0
                const when = harness.gateIdleUnloadedBefore ? "unloaded before the hold"
                           : unloaded ? "unloaded after " + (harness.gateIdleUnloadedAt - harness.gateIdleFrom) + " ms"
                           : "not unloaded"
                console.log("gate water idle: " + (idle ? "idle" : "not idle") + ", " + when
                            + ", frames since the unload "
                            + (harness.gateStartedFrames - harness.gateUnloadMark)
                            + ", since the settle "
                            + (harness.gateStartedFrames - harness.gateIdleSettledMark)
                            + ", strays " + harness.gateIdleStrays
                            + "; " + harness.ui.replayScene.gateWaterReport())
            }
            if (harness.gateAwaitingReplay) {
                if (Replay.loadState === "ready") {
                    harness.gateAwaitingReplay = false
                } else if (Replay.loadState === "error") {
                    console.log("gate replay error:", Replay.errorText)
                    harness.gateAwaitingReplay = false
                } else {
                    harness.gateReplayWaits += 1
                    if (harness.gateReplayWaits < 60) {
                        return
                    }
                    console.log("gate replay: load timed out, continuing")
                    harness.gateAwaitingReplay = false
                }
            }
            if (harness.gateAwaitingScene) {
                // Do not go to the next step in this tick. The grab renders
                // asynchronously, and the next sport switch must not run before
                // it.
                harness.gateSceneTicks += 1
                // The BikeErg hall has its light only when the hall probe has
                // its cube (`ReplayScene.lightingReady`).
                let lit = harness.ui.replayScene.lightingReady
                if (harness.gateRenderedFrames >= harness.gateSceneFramesTarget
                        && harness.gateSceneTicks >= harness.gateSceneTicksNeeded && lit) {
                    harness.gateAwaitingScene = false
                    console.log("gate scene: settled", harness.gateSceneGrabName,
                                "after", harness.gateSceneTicks, "ticks,",
                                harness.gateRenderedFrames, "frames")
                    harness.grabScreen(harness.gateSceneGrabName)
                    return
                }
                harness.gateSceneWaits += 1
                if (harness.gateSceneWaits < harness.gateSceneMaxTicks) {
                    return
                }
                console.log("gate scene: frames never settled"
                            + (lit ? "" : " (the hall probe has no cube)") + ", grabbing anyway")
                harness.gateAwaitingScene = false
                harness.grabScreen(harness.gateSceneGrabName)
                return
            }
            // `gate::next_step` in Rust gives the step sequence of the profile
            // (`ROWPLAY_GATE_PROFILE`). -1 ends the walk.
            var finished = harness.gateStep
            var next = finished === 0 ? 1 : Settings.gateNextStep(finished)
            if (next < 0) {
                harness.gateQuit()
                return
            }
            harness.gateStep = next
            // The replay's keys run one time, after the capture of the first
            // replay.
            if (finished === 54) harness.gateKeyContractReplay()
            if (harness.gateStep === 1) {
                console.log("gate profile:", Settings.gateProfile)
                console.log("gate grab path:", (!Settings.gateGrabWindow ? "grabToImage"
                            : gateKeys.item ? "grabWindow"
                            : "grabToImage (grabWindow needs the QtTest helper, ROWPLAY_GATE_KEYS_QML)")
                            + (Settings.gateGrabOnSwap ? ", from the next frameSwapped"
                                                        : ", from the gate timer"))
            }
            console.log("gate step", harness.gateStep)
            harness.gateFrameMarkStep = harness.gateStep
            switch (harness.gateStep) {
            case 1:
                if (Settings.gateBenchError.length > 0) {
                    console.log("gate bench:", Settings.gateBenchError)
                    gateTimer.running = false
                    Qt.exit(1)
                    break
                }
                if (Settings.gateProfile === "bench") {
                    console.log("replay bench cases:", Settings.gateBenchCases.join(","))
                    console.log("replay bench hidden:", Settings.replayHidden.join(",") || "none")
                    console.log("replay bench shadows:", Settings.benchShadowsText || "of the tier")
                }
                harness.shell.screenIndex = 0
                console.log("gate i18n en:", qsTrId("nav.dashboard"), "|",
                            qsTrId("workoutList.matching", Library.filteredCount),
                            "| uiLanguage:", Qt.uiLanguage)
                console.log("gate i18n plural:", qsTrId("liveMode.warning", 1), "|",
                            qsTrId("liveMode.warning", 2))
                // The gate test finds these lines in the log file.
                console.warn("gate log: a warning")
                console.log("gate log: a console.log line")
                harness.logGateAppMenu()
                harness.checkGateMembers()
                harness.logGateAccent()
                harness.logGateContrast()
                break
            case 2:
                harness.gateCheckTickGuard()
                harness.grabScreen("dashboard")
                break
            case 3: harness.shell.showSettings(); break
            case 4:
                // The keychain notice and the token note must agree with the
                // keychain.
                console.log("gate keychain: available", Settings.keychainAvailable,
                            "notice", harness.ui.settingsScreen.keychainNoticeShown,
                            "note", harness.ui.settingsScreen.tokenNoteText.endsWith(qsTrId(
                                Settings.keychainAvailable ? "token.introAfterKeychain"
                                                           : "token.introAfterNoKeychain")))
                harness.grabScreen("settings")
                break
            case 5:
                // The language switches replace the model of the quality
                // control. The picker must continue to show the stored tier.
                // Step 8 restores the value.
                harness.gateQualityBefore = Settings.qualityIndex
                Settings.setQualityIndex(2)
                Settings.setLanguageIndex(1)   // zh
                break
            case 6:
                console.log("gate i18n zh:", qsTrId("nav.dashboard"))
                harness.logGateAppMenu()
                harness.gateKeyContractShell()
                break
            case 7: Settings.setLanguageIndex(2); break   // de
            case 8:
                console.log("gate i18n quality de:", harness.ui.settingsScreen.qualityOptions.join("|"))
                console.log("gate i18n quality selection:", harness.ui.settingsScreen.qualityShownIndex,
                            "stored", Settings.qualityIndex)
                Settings.setQualityIndex(harness.gateQualityBefore)
                harness.logGateAppMenu()                      // de
                Settings.setLanguageIndex(3)               // es
                break
            case 9:
                harness.logGateAppMenu()                      // es
                Settings.setLanguageIndex(4)               // fr
                break
            case 10:
                harness.logGateAppMenu()                      // fr
                // The second half of the shell contract, 1 s after the first. A
                // modal drawer's exit animation still blocks after 200 ms.
                harness.gateKeyContractShortcuts()
                Settings.setLanguageIndex(5)   // ja
                break
            case 11:
                harness.logGateAppMenu()                      // ja
                Settings.setLanguageIndex(0)               // en
                break
            case 12:
                // English again: qtbase_ja.qm is unloaded with the Japanese
                // catalogue.
                harness.logGateAppMenu()
                // The demo default already selects 1001. Also route to the
                // detail screen, because the walk is on the settings screen.
                Library.selectWorkout(1003)
                harness.shell.screenIndex = 1
                break
            case 13: harness.grabScreen("detail"); break
            case 20:
                // The check compares a grab: a walk that saves none (no
                // ROWPLAY_SMOKE_SCREENSHOT_DIR) leaves it out.
                if (Settings.screenshotDir.length === 0)
                    break
                harness.srgbProbeRoot = Settings.gateSrgbProbeMaps()
                if (harness.srgbProbeRoot === "")
                    console.log("gate srgb probe: FAILED: no maps")
                srgbProbe.active = harness.srgbProbeRoot !== ""
                break
            case 21:
                if (srgbProbe.item)
                    harness.grabScreen("srgb-probe", srgbProbe.item)
                break
            case 22: Library.clearSelection(); harness.shell.showSettings(); break
            case 23: harness.shell.screenIndex = 0; break
            case 44: Library.toggleSort(3); break        // pace ascending
            // The date range: typed and committed with Tab, then cleared at
            // step 47.
            case 45:
                if (gateKeys.item) {
                    // The second Tab moves the focus into the list. Restore the
                    // focus, thus later captures show no focus ring.
                    const focused = harness.shell.activeFocusItem
                    // At large text the sidebar is a modal drawer, and its date
                    // fields exist only while it is open. Open it for the
                    // typing, then close it.
                    const openedDrawer = harness.shell.sidebarInDrawer && !harness.ui.sidebarDrawer.shown
                    if (openedDrawer)
                        harness.ui.sidebarDrawer.open()
                    console.log("gate date range via Tab:",
                                harness.ui.sidebarColumn.typeDateRange(gateKeys.item,
                                                            "2026-05-20", "2026-05-31"))
                    if (openedDrawer)
                        harness.ui.sidebarDrawer.close()
                    if (focused)
                        focused.forceActiveFocus()
                    else
                        harness.shell.contentItem.forceActiveFocus()
                } else {
                    console.log("gate date range via Tab: keys unavailable")
                    harness.ui.sidebarColumn.enterDateRange("2026-05-20", "2026-05-31")
                }
                break
            case 47: harness.ui.sidebarColumn.enterDateRange("", ""); break
            case 48: Library.toggleSort(0); Library.selectWorkout(9001); break
            case 49: harness.grabScreen("detail-nostrokes"); break
            case 50: Library.selectWorkout(1005); break
            case 51: harness.grabScreen("detail-full"); break
            case 52:                                 // route push + rower
                // Pin the requested tier. If not, the governor steps an
                // llvmpipe scene down during the walk, and the venue of a
                // capture depends on the machine's speed.
                Replay.setGovernorAuto(false)
                Library.requestReplay(false)
                harness.gateAwaitingReplay = true
                break
            case 53: Replay.loadWorkout(1001); break     // rower demo workout
            case 54:
                console.log("gate speed focus:", harness.ui.replayScene.gateSpeedFocusTracksSelection())
                harness.grabSettledScene("replay-row")
                break
            case 55: Replay.loadWorkout(1003); break     // skierg demo workout
            case 56: harness.grabSettledScene("replay-ski"); break
            // The SkiErg walks its venue at each tier, for the draw inventory.
            // The bike has no venue: its cycle only shows each tier.
            case 57: harness.cycleVenueTiers(); harness.gateVenueSchemeChange(); break // to the bike
            case 58:
                console.log("gate reflections bike: " + harness.ui.replayScene.gateReflectionReport())
                harness.grabSettledScene("replay-bike")
                break
            // The ghost: workout 1002 as the rival of the rower (1001).
            case 59:
                // First the velodrome ghost framing, from the lap gaps of
                // the demo race (1004 against 1016). The bike is still up.
                Replay.loadGhost(1016)
                console.log("gate velodrome camera:", Replay.gateVelodromeCamera())
                Replay.loadGhost(-1)
                harness.cycleVenueTiers(); Replay.loadWorkout(1001); Replay.loadGhost(1002)
                break
            case 60: harness.grabSettledScene("replay-ghost"); break
            case 61: {
                // The verdict of the completed race names the rival session by
                // its date and distance. Seek back after, thus the tier
                // captures below keep their frame.
                const progress = Replay.progress
                Replay.seek(1.0)
                console.log("gate verdict:", harness.ui.replayScene.verdictLine)
                Replay.seek(progress)
                Replay.loadGhost(-1)  // dismiss ghost
                break
            }
            // The four quality tiers on the rower scene, for the texture-set
            // counts and the water budgets.
            case 62: Replay.setQualityIndex(0); harness.logWaterTier("low"); break  // Low
            // High and Ultra cast shadows: the grab and its twin for the
            // shadow check.
            case 63: Replay.setQualityIndex(2); harness.logWaterTier("high"); harness.grabSettledScene("replay-row-high"); break
            case 64: Replay.setQualityIndex(3); harness.logWaterTier("ultra"); harness.grabSettledScene("replay-row-ultra"); break
            case 65: Replay.setQualityIndex(1); harness.logWaterTier("medium"); break  // back to Medium
            // The water walk (`gate::WATER_STEPS`): the rower and a rival play
            // through a catch into the drive, and the gate grabs the frame
            // where the replay pauses. The particles are random, thus the gate
            // does not compare this capture pixel for pixel.
            case 110:
                Replay.loadGhost(1002)
                harness.seekTo(207.067)
                harness.gatePlayWaterTo(207.913, "water-row-middrive", "")
                break
            case 111: harness.gateHoldIdle(); break
            // The same paused frame without the particles.
            case 112: harness.grabScreen("water-row-middrive-off"); break
            // The SkiErg: a snow trail and a burst at each pole basket. The
            // replay pauses 0.15 s after the plant.
            case 113: Replay.loadGhost(-1); Replay.loadWorkout(1003); break
            case 114:
                harness.seekTo(116.654)
                harness.gatePlayWaterTo(116.956, "water-ski-plant", " ski")
                break
            // The phase shots (`ROWPLAY_PHASE_SHOTS=1`): captures of the stroke
            // phases of each sport, with the ghost. The seconds are stroke
            // phases in the demo timelines, where a RowErg or SkiErg row ends
            // at the end of a drive (the phase-shot finish).
            case 66:
                break
            case 67: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 68: harness.seekTo(207.438); harness.grabSettledScene("phase-row-catch"); break
            case 69: harness.seekTo(207.913); harness.grabSettledScene("phase-row-middrive"); break
            case 70: harness.seekTo(208.400); harness.grabSettledScene("phase-row-finish"); break
            case 71: harness.seekTo(208.938); harness.grabSettledScene("phase-row-midrecovery"); break
            case 72: Replay.loadWorkout(1003); Replay.loadGhost(1008); break
            case 73: harness.seekTo(116.806); harness.grabSettledScene("phase-ski-catch"); break
            case 74: harness.seekTo(117.005); harness.grabSettledScene("phase-ski-middrive"); break
            case 75: harness.seekTo(117.200); harness.grabSettledScene("phase-ski-finish"); break
            case 76: harness.seekTo(117.716); harness.grabSettledScene("phase-ski-midrecovery"); break
            // The standing start at 0 s and the finish glide 3 s after the
            // last row (ADR 0034). The BikeErg and the RowErg follow the bike
            // phase shots (103 to 107), then a rest (108, 109).
            case 77: harness.seekTo(0); harness.grabSettledScene("phase-ski-start"); break
            case 78: harness.seekTo(Replay.durationSeconds - 3); harness.grabSettledScene("phase-ski-glide"); break
            case 79: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 80: harness.seekTo(732.903); harness.grabSettledScene("phase-bike-catch"); break
            case 81: harness.seekTo(733.079); harness.grabSettledScene("phase-bike-middrive"); break
            case 82: harness.seekTo(733.255); harness.grabSettledScene("phase-bike-finish"); break
            case 83: harness.seekTo(733.431); harness.grabSettledScene("phase-bike-midrecovery"); break
            case 103: harness.seekTo(0); harness.grabSettledScene("phase-bike-start"); break
            case 104: harness.seekTo(Replay.durationSeconds - 3); harness.grabSettledScene("phase-bike-glide"); break
            case 105: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 106: harness.seekTo(0); harness.grabSettledScene("phase-row-start"); break
            case 107: harness.seekTo(Replay.durationSeconds - 3); harness.grabSettledScene("phase-row-glide"); break
            // The first rest of the intervals (336.3 s of work, 90 s of rest),
            // 30 s in: the athlete at rest, the boat in its glide, the HUD
            // counting down (`docs/rests-and-pauses.md`).
            case 108: Replay.loadWorkout(1005); Replay.loadGhost(1001); break
            case 109: harness.seekTo(366.3); harness.grabSettledScene("phase-row-rest"); break
            case 84: Replay.setQualityIndex(1); Replay.loadGhost(-1); Library.closeReplay(); Library.clearSelection(); break
            // The bench profile: 600 frames for each case. `gate::BENCH_CASES`
            // gives the step of each case.
            case 85:
                // A governor step would change the tier under measurement.
                Replay.setGovernorAuto(false)
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                harness.gateAwaitingReplay = true
                break
            // Load the ghost one step before each measurement, thus the
            // geometry is settled at the warm-up.
            //
            // RowErg, four tiers.
            case 86: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 87: Replay.setQualityIndex(0); Replay.play(); harness.benchRun("row-low"); break
            case 88: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); harness.benchRun("row-medium"); break
            case 89: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); harness.benchRun("row-high"); break
            case 90: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); harness.benchRun("row-ultra"); break
            // SkiErg, four tiers.
            case 91: Replay.loadWorkout(1003); Replay.loadGhost(1008); break
            case 92: Replay.setQualityIndex(0); Replay.play(); harness.benchRun("ski-low"); break
            case 93: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); harness.benchRun("ski-medium"); break
            case 94: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); harness.benchRun("ski-high"); break
            case 95: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); harness.benchRun("ski-ultra"); break
            // BikeErg, four tiers.
            case 96: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 97: Replay.setQualityIndex(0); Replay.play(); harness.benchRun("bike-low"); break
            case 98: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); harness.benchRun("bike-medium"); break
            case 99: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); harness.benchRun("bike-high"); break
            case 100: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); harness.benchRun("bike-ultra"); break
            // The BikeErg at Ultra through two switches of the colour scheme.
            case 101: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); harness.benchRun("bike-switch"); break
            case 102: Replay.setQualityIndex(1); Library.closeReplay(); Library.clearSelection(); break
            // The entry profile: select a workout, press Replay, wait for the
            // first frames of the route, then close it. Step 302 goes back to
            // 299 while `Settings.gateEntryWorkouts` has more workouts.
            case 300:
                // If `ROWPLAY_GATE_ENTRY` names no sport, there is no workout
                // to open.
                if (Settings.gateEntryWorkouts.length === 0) {
                    console.log("gate entry: ROWPLAY_GATE_ENTRY names no workout (row, ski, bike)")
                    gateTimer.running = false
                    Qt.exit(1)
                    break
                }
                Library.selectWorkout(Settings.gateEntryWorkouts[harness.gateEntryCursor])
                break
            case 301:
                harness.gateEntryFrom = harness.gateRenderedFrames
                harness.gateEntryWaits = 0
                Library.requestReplay(false)
                harness.gateAwaitingEntry = true
                break
            case 302:
                Library.closeReplay()
                harness.gateEntryCursor += 1
                if (harness.gateEntryCursor < Settings.gateEntryWorkouts.length)
                    harness.gateStep = 299
                break
            // The shell's platform layer: the application menu, the sidebar
            // toggle, the About dialog and the sort menu each open one time.
            // After one step, the walk presses its access keys (ADR 0019).
            case 200:
                harness.shell.screenIndex = 0
                harness.gateAccessKeyFocus = harness.shell.activeFocusItem
                harness.ui.appMenu.open()
                break
            case 201: harness.gateAccessKeysAppMenu(); harness.ui.appMenu.close(); harness.shell.toggleSidebar(); break
            case 202: harness.grabScreen("sidebar-hidden"); break
            case 203:
                harness.shell.toggleSidebar()
                harness.gateAccessKeyFocus = harness.shell.activeFocusItem
                harness.ui.aboutDialog.open()
                break
            case 204:
                // The gate test makes sure that the log folder is in
                // `ROWPLAY_DATA_DIR`.
                console.log("gate about: log folder", harness.ui.logFolderButton.visible,
                            Settings.logFolderUrl)
                harness.gateAccessKeysDialog("About dialog", harness.ui.aboutDialog, "common.dismiss",
                                          harness.ui.dismissButton)
                harness.ui.aboutDialog.close()
                harness.ui.sidebarColumn.showSortMenu(true)
                break
            case 205: harness.gateAccessKeysSortMenu(); harness.ui.sidebarColumn.showSortMenu(false); break
            // Settings opened above a replay: the replay closes, Back returns
            // to the workout, and Replay opens again.
            case 206:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                harness.gateReplayWaits = 0
                harness.gateAwaitingReplay = true
                break
            case 207: harness.shell.showSettings(); break
            case 208:
                // Back as a real key event. Without the helper or an active
                // window, call the handler.
                if (gateKeys.item && harness.shell.active) {
                    // qmllint disable missing-property
                    const back = gateKeys.item.chord(harness.ui.backShortcut.portableText)
                    gateKeys.item.press(back.key, back.modifiers)
                    // qmllint enable missing-property
                } else {
                    harness.shell.goBack()
                }
                console.log("gate settings over the replay: screen", harness.shell.screenIndex,
                            Library.isReplayPresented ? "presented" : "closed")
                Library.requestReplay(false)
                console.log("gate replay reopened: screen", harness.shell.screenIndex,
                            "block", Library.replayBlockReason)
                harness.gateReplayWaits = 0
                harness.gateAwaitingReplay = true
                break
            case 209:
                // Escape closes the replay route.
                if (gateKeys.item && harness.shell.active && Library.isReplayPresented) {
                    // qmllint disable missing-property
                    gateKeys.item.press(Qt.Key_Escape)
                    // qmllint enable missing-property
                    harness.gateKey("Esc closes the replay", !Library.isReplayPresented,
                                 "replay still presented")
                }
                Library.closeReplay()
                Library.clearSelection()
                break
            // The logout dialog. It stays open for one more tick, for a screen
            // capture.
            case 210:
                harness.shell.showSettings()
                harness.ui.settingsScreen.showLogoutDialog(true)
                console.log("gate: logout dialog open")
                break
            case 211: break
            case 212: {
                // Press Cancel, not Log out, which deletes the cache and the
                // stored token. That can be a developer's real token.
                harness.gateAccessKeysDialog("logout dialog", harness.ui.settingsScreen.logoutDialog,
                                          "workoutList.compareCancel",
                                          harness.ui.settingsScreen.logoutCancelButton)
                harness.ui.settingsScreen.showLogoutDialog(false)
                harness.shell.screenIndex = 0
                break
            }
            // The width classes, at widths that scale with the text: medium
            // with its drawer, compact, then the full layout.
            case 213: harness.shell.width = Theme.px(720); break
            case 214: harness.grabScreen("dashboard-medium"); break
            case 215: harness.shell.toggleSidebar(); break
            case 216: harness.grabScreen("drawer-medium", harness.ui.sidebarDrawer.contentItem.parent); break
            case 217:
                harness.ui.sidebarColumn.choose(1005)
                console.log("gate width classes: medium", harness.shell.widthClass,
                            "drawer", harness.ui.sidebarDrawer.opened ? "open" : "closed",
                            "screen", harness.shell.screenIndex)
                break
            case 218: harness.shell.width = Theme.px(480); break
            case 219: harness.grabScreen("detail-compact"); break
            case 220: harness.shell.toggleSidebar(); break
            case 221: harness.grabScreen("sidebar-compact", harness.ui.sidebarDrawer.contentItem.parent); break
            case 222: harness.shell.showSettings(); break
            case 223: harness.grabScreen("settings-compact"); break
            case 224: harness.shell.showDashboard(); break
            case 225: harness.grabScreen("dashboard-compact"); break
            case 226:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                harness.gateReplayWaits = 0
                harness.gateAwaitingReplay = true
                break
            case 227: harness.grabScreen("replay-compact"); break
            case 228:
                console.log("gate width classes: compact", harness.shell.widthClass,
                            "drawer", harness.ui.sidebarDrawer.opened ? "open" : "closed",
                            "screen", harness.shell.screenIndex)
                Library.closeReplay()
                Library.clearSelection()
                harness.shell.width = Theme.px(1200)
                break
            // Expanded or wider: a real window cannot always get to the large
            // class (the Windows runner's desktop is approximately 1024 px
            // wide).
            case 229:
                console.log("gate width classes: full",
                            harness.shell.widthClass >= Theme.widthExpanded ? "expanded or wider"
                                                                   : harness.shell.widthClass,
                            "sidebar", harness.ui.sidebarColumn.parent === harness.ui.drawerHost ? "in the drawer"
                                                                             : "beside the content")
                harness.shell.screenIndex = 0
                if (!Settings.gateQuick) Library.selectWorkout(1004)
                break
            // The localized gap must fit with the four gauges at the compact
            // width, in each locale.
            case 232:
                Library.requestReplay(false)
                harness.gateAwaitingReplay = true
                harness.shell.width = Theme.px(480)
                break
            case 233:
                Replay.loadWorkout(1004)
                Replay.loadGhost(1016)
                Replay.seek(0.5) // four gauges and a longer real gap (shorter rival)
                break
            case 234: case 236: case 238: case 240: case 242: case 244:
                // Live QML translation without the library reload of
                // `Settings`, which closes the replay route.
                Qt.uiLanguage = ["en", "zh", "de", "es", "fr", "ja"][(harness.gateStep - 234) / 2]
                break
            case 235: case 237: case 239: case 241: case 243: case 245:
                console.log("gate compact gap:", Qt.uiLanguage, "fits",
                            harness.ui.replayScene.gateGapLayoutFits())
                harness.grabSettledScene("replay-gap-compact-" + Qt.uiLanguage)
                break
            case 246:
                Qt.uiLanguage = Settings.languageCode
                Library.closeReplay()
                harness.shell.width = 1200
                break
            default:
                harness.gateQuit()
            }
        }
    }
}
