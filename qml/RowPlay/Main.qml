// SPDX-License-Identifier: GPL-3.0-or-later
// The application shell — a port of rowplay-studio's ContentView:
// a split view (sidebar column min 260 / ideal 320, detail area), the sport
// filter and reload toolbar, the dashboard/detail navigation state and the
// "Ready When You Are" empty state. The window title comes from Studio's app
// scene; its 1000x680 minimum gave way to the width classes below.
//
// Design system (ADR 0013): the sidebar runs the full window height and can
// be hidden (it always is during the immersive replay), and below the expanded
// width class it becomes a drawer; the toolbar sits over the content column
// with icon-only buttons and the sport filter as a segmented control, and
// shows only the way back and the workout's title during the replay; the
// empty state replaces only the content area. The platform layer lives here too:
// StandardKey shortcuts, the native macOS menu bar (menu-item roles, so Qt
// writes the titles) or the toolbar's menu button on Windows and Linux,
// and the sidebar toggle.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt.labs.platform as Platform
import RowPlay
import RowPlay.Replay

ApplicationWindow {
    id: root

    visible: true
    width: 1200
    height: 800
    // The compact layout, checked down to 480 px (scaled with the text,
    // like the breakpoints), or more where the toolbar needs it (very large
    // text). The height leaves the replay scene room above its HUD.
    minimumWidth: Math.max(Theme.px(480), toolbarMinimumWidth)
    minimumHeight: 480
    title: "rowplay"

    // The width class (Theme.widthClass). Expanded and up keep the sidebar
    // beside the content. Below it the sidebar moves into a drawer: at
    // medium a modal one over the content, at compact the list's own page
    // under the toolbar, so the window shows one column at a time.
    readonly property int widthClass: Theme.widthClass(width)
    readonly property bool sidebarInDrawer: widthClass < Theme.widthExpanded
    readonly property bool compactLayout: widthClass === Theme.widthCompact

    // The narrowest toolbar that keeps everything reachable: its four gaps,
    // the drawer button, the sport filter in its compact form and the
    // trailing buttons. The content column never gets less, so a dragged
    // sidebar stops there instead of squeezing the filter to nothing.
    readonly property real toolbarMinimumWidth: 4 * Theme.spacingLarge
                                                + drawerButton.implicitWidth
                                                + sportFilter.implicitWidth
                                                + trailingButtons.implicitWidth

    // Detail column routing: 0 = dashboard, 1 = workout detail, 2 = settings,
    // 3 = the replay route.
    property int screenIndex: 0
    // The platform layer's only branch: macOS has the native menu bar and
    // its own sidebar-toggle chord.
    readonly property bool isMac: Qt.platform.os === "osx" || Qt.platform.os === "macos"
    // The sidebar toggle (F9 / Ctrl+Cmd+S) at the expanded width class;
    // SplitView keeps the column's width while it is hidden. Below it the
    // toggle opens and closes the drawer instead.
    property bool sidebarShown: true
    // The runtime-error gate walks every screen and exercises the language
    // switch (driven from Rust by ROWPLAY_SMOKE_GATE=1).
    readonly property bool gateMode: Settings.gateMode
    property int gateStep: 0
    // The stored replay quality before the gate's language steps set High.
    property int gateQualityBefore: 1
    // Temporary step-529 strip (demo 1003, close-up camera, steps 520–540).
    property int step529Cursor: 520

    // Live retranslation: QQmlApplicationEngine reloads
    // :/qt/qml/RowPlay/i18n/qml_<lang>.qm whenever Qt.uiLanguage changes.
    // `Qt` is a JS global, not a QObject, so a Binding element cannot target
    // it — assign imperatively at startup and on every settings change.
    Component.onCompleted: {
        Qt.uiLanguage = Settings.languageCode
        // The scheme pin (ROWPLAY_FORCE_COLOR_SCHEME) also asks Qt for that
        // scheme, so the system palette, which high contrast draws in,
        // follows it where the platform honours the request (macOS,
        // Windows).
        if (Settings.colorSchemeOverride === "dark") {
            Qt.styleHints.colorScheme = Qt.Dark
        } else if (Settings.colorSchemeOverride === "light") {
            Qt.styleHints.colorScheme = Qt.Light
        }
        // The demo library starts with its default workout selected (Studio's
        // SceneStorage initial value); route to the detail screen if so. The
        // Library made that selection while it was constructed, before the
        // onSelectionChanged wiring below existed, so hand it to Detail here —
        // otherwise the first launch showed an empty detail pane.
        Detail.selectWorkout(Library.selectedWorkoutId)
        screenIndex = Library.selectedWorkoutId === -1 ? 0 : 1
        placeSidebar()
    }

    // Each platform's own Qt Quick Controls style and system palette (ADR
    // 0015): no style is forced and no palette role is set, so stock
    // controls draw as the platform draws them. The text size is the
    // system font's (Qt.application.font; Theme derives its scale from it).

    // Leaving the replay route by another path closes the replay first, so
    // the Library's presentation flag never outlives the route: settings
    // opened over a replay would otherwise return to the workout with the
    // replay still presented, and Replay would refuse to open again.
    function showDashboard() {
        if (Library.isReplayPresented) {
            Library.closeReplay()
        }
        Library.clearSelection()
        screenIndex = 0
        sidebarDrawer.close()
    }

    function showSettings() {
        if (Library.isReplayPresented) {
            Library.closeReplay()
        }
        screenIndex = 2
        sidebarDrawer.close()
    }

    function toggleSettings() {
        if (screenIndex === 2) {
            screenIndex = Library.selectedWorkoutId === -1 ? 0 : 1
            sidebarDrawer.close()
        } else {
            showSettings()
        }
    }

    // StandardKey.Back: one level up — the replay to its workout, settings
    // to the workout or the dashboard (a replay was closed on the way in),
    // a workout to the dashboard.
    function goBack() {
        if (screenIndex === 3) {
            Library.closeReplay()
        } else if (screenIndex === 2) {
            toggleSettings()
        } else if (screenIndex === 1) {
            showDashboard()
        }
    }

    // `fromKeyboard`: the list takes the keyboard as the drawer opens (the
    // sidebar toggle, or the drawer button pressed from the keyboard). A
    // click leaves the focus with the drawer itself, so it paints no focus
    // ring on the list.
    function toggleSidebar(fromKeyboard) {
        if (screenIndex === 3) {
            return
        }
        if (!sidebarInDrawer) {
            sidebarShown = !sidebarShown
        } else if (sidebarDrawer.shown) {
            sidebarDrawer.close()
        } else {
            sidebarDrawer.open()
            if (fromKeyboard) {
                sidebarColumn.focusList()
            }
        }
    }

    // StandardKey.Find: bring the sidebar back if it was hidden (or open
    // its drawer) and focus its search field.
    function focusSearch() {
        if (sidebarInDrawer) {
            sidebarDrawer.open()
        } else {
            sidebarShown = true
        }
        sidebarColumn.focusSearch()
    }

    // The one sidebar moves between the split view (expanded) and the drawer,
    // so its search text, date range and scroll position go with it. The
    // drawer closes first when the window widens past the breakpoint.
    function placeSidebar() {
        if (sidebarInDrawer) {
            if (sidebarColumn.parent !== drawerHost) {
                splitView.takeItem(0)
                sidebarColumn.parent = drawerHost
            }
        } else if (sidebarColumn.parent === drawerHost) {
            sidebarDrawer.close()
            splitView.insertItem(0, sidebarColumn)
        }
    }
    onSidebarInDrawerChanged: placeSidebar()
    // Between medium and compact the drawer changes its form (a modal
    // overlay or the list's page); an open one closes rather than morph.
    onCompactLayoutChanged: sidebarDrawer.close()

    // Everything lives inside one QML-created item: ApplicationWindow's
    // C++ contentItem cannot grabToImage ("item has no QML engine"), and the
    // gate screenshots need a grabbable root. The toolbar is therefore part
    // of the content, not the window `header`. It is painted in the window
    // colour because an item grab has no window background under it: on an
    // unpainted root, translucent pixels were stored translucent — alpha in
    // the PNG, the bare colour in the PPM the tests read — instead of what
    // the screen shows.
    Rectangle {
        id: shellRoot
        anchors.fill: parent
        color: Theme.windowBackground

        SplitView {
            id: splitView
            anchors.fill: parent

            // A hairline divider with a wider invisible drag area: the
            // containment mask enlarges a handle's hit region without
            // changing its look.
            handle: Rectangle {
                id: splitHandle
                implicitWidth: Theme.ruleWidth
                implicitHeight: Theme.ruleWidth
                color: Theme.separator
                containmentMask: Item {
                    x: (splitHandle.width - width) / 2
                    width: Theme.px(9)
                    height: splitHandle.height
                }
            }

            // Sidebar column (Studio: min 260, ideal 320), full height;
            // hidden during the replay, and SplitView restores its width.
            // Below the expanded width class it lives in the drawer
            // (placeSidebar) and shows whenever the drawer does.
            SidebarPanel {
                id: sidebarColumn
                visible: root.sidebarInDrawer
                         || (root.sidebarShown && root.screenIndex !== 3)
                inDrawer: root.sidebarInDrawer
                SplitView.preferredWidth: Theme.px(320)
                SplitView.minimumWidth: Theme.px(260)
                SplitView.maximumWidth: Theme.px(480)
                // A workout chosen in the drawer is shown: the drawer
                // closes, and the workout replaces settings too, which the
                // drawer covered (beside the sidebar, settings stays).
                onWorkoutChosen: {
                    if (!root.sidebarInDrawer) {
                        return
                    }
                    sidebarDrawer.close()
                    if (root.screenIndex === 2 && Library.selectedWorkoutId !== -1) {
                        root.screenIndex = 1
                    }
                }
            }

            // Content column: the toolbar over the routed screens.
            ColumnLayout {
                SplitView.fillWidth: true
                SplitView.minimumWidth: root.toolbarMinimumWidth
                spacing: 0

                ToolBar {
                    id: toolbar
                    Layout.fillWidth: true
                    Layout.preferredHeight: Theme.toolbarHeight

                    readonly property bool replayShown: root.screenIndex === 3

                    // Leading, below the expanded width class: the drawer with
                    // the workout list (named like the web's workouts
                    // section). Checked while the list shows.
                    CommandButton {
                        id: drawerButton
                        visible: root.sidebarInDrawer && !toolbar.replayShown
                        anchors.left: parent.left
                        anchors.leftMargin: Theme.spacingMedium
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: "sidebar.left"
                        text: Tr.t("dashboard.sectionWorkoutsEyebrow")
                        shortcutText: Tr.keys(sidebarShortcut)
                        checkable: true
                        checked: sidebarDrawer.shown
                        onClicked: root.toggleSidebar(visualFocus)
                    }

                    // Leading, during the replay only: the way back and the
                    // workout's title.
                    RowLayout {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: Theme.spacingMedium
                        anchors.rightMargin: Theme.spacingMedium
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.spacingSmall
                        visible: toolbar.replayShown

                        // Named "Back" (the desktop supplement's
                        // `common.back`, #65): it returns to the workout,
                        // where the web's "Back to dashboard" would name
                        // the wrong place. The label is its tooltip and
                        // accessible name too (CommandButton).
                        CommandButton {
                            id: closeReplayButton
                            glyph: "chevron.left"
                            text: Tr.t("common.back")
                            shortcutText: Tr.keys(escapeShortcut)
                            onClicked: Library.closeReplay()
                        }
                        Label {
                            Layout.fillWidth: true
                            // The route always opens on the selected workout;
                            // the guard keeps a replay loaded any other way
                            // (the gate walk loads demo workouts straight into
                            // Replay) from showing another workout's title.
                            text: Replay.workoutId === Library.selectedWorkoutId
                                  ? Detail.workoutType : ""
                            font: Theme.bodyEmphasized
                            color: Theme.textPrimary
                            elide: Text.ElideRight
                            Accessible.name: text
                        }
                    }

                    // Principal: the sport filter, a pop-up button (ADR 0015:
                    // a filter changed now and then, one tab stop, the
                    // platform's own pop-up), bound to the Library so a
                    // filter set from anywhere, the gate walk included, shows
                    // here. Centred, but never under the leading or trailing
                    // buttons; as wide as its widest sport, so choosing one
                    // does not move it.
                    ComboBox {
                        id: sportFilter
                        readonly property real leadingEdge: drawerButton.visible
                                                            ? drawerButton.x + drawerButton.width
                                                              + Theme.spacingLarge
                                                            : Theme.spacingLarge
                        visible: !toolbar.replayShown
                        anchors.verticalCenter: parent.verticalCenter
                        implicitContentWidthPolicy: ComboBox.WidestText
                        x: Math.max(leadingEdge,
                                    Math.min(Math.round((parent.width - width) / 2),
                                             trailingButtons.x - Theme.spacingLarge - width))
                        model: [Tr.t("dashboard.all")].concat(Library.sportNames)
                        currentIndex: Library.sportFilterIndex
                        onActivated: function(index) {
                            Library.setSportFilter(index)
                        }
                        Accessible.name: Tr.t("workoutList.filtersTitle")
                    }

                    // Trailing: reload, the settings toggle and, on Windows
                    // and Linux, the application menu (not during the replay).
                    RowLayout {
                        id: trailingButtons
                        visible: !toolbar.replayShown
                        anchors.right: parent.right
                        anchors.rightMargin: Theme.spacingMedium
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.spacingXSmall

                        CommandButton {
                            glyph: "arrow.clockwise"
                            text: Tr.t("pwa.reload")
                            shortcutText: Tr.keys(refreshShortcut)
                            enabled: !Sync.isRunning
                            onClicked: Library.reload()
                        }

                        CommandButton {
                            glyph: "sliders"
                            text: Tr.t("settings.title")
                            shortcutText: Tr.keys(preferencesShortcut.nativeText.length > 0
                                                  ? preferencesShortcut : preferencesFallback)
                            checkable: true
                            checked: root.screenIndex === 2
                            onClicked: root.toggleSettings()
                        }

                        CommandButton {
                            id: menuButton
                            visible: !root.isMac
                            glyph: "line.3.horizontal"
                            text: Tr.t("nav.menuOpen")
                            onClicked: appMenu.open()

                            // The Windows / Linux application menu: the
                            // shell's commands (macOS gets the native menu
                            // bar instead). The style's menu items show no
                            // shortcut; the toolbar's tooltips name them.
                            // Each item has an access key (Tr.m, ADR 0019):
                            // the open menu takes the bare letter.
                            Menu {
                                id: appMenu
                                x: menuButton.width - width
                                y: menuButton.height + Theme.spacingXSmall

                                MenuItem {
                                    id: dashboardItem
                                    text: Tr.m("nav.dashboard")
                                    Accessible.name: Tr.t("nav.dashboard")
                                    onTriggered: root.showDashboard()
                                }
                                MenuItem {
                                    id: searchItem
                                    text: Tr.m("workoutList.search")
                                    Accessible.name: Tr.t("workoutList.search")
                                    enabled: findShortcut.enabled
                                    onTriggered: root.focusSearch()
                                }
                                MenuItem {
                                    id: reloadItem
                                    text: Tr.m("pwa.reload")
                                    Accessible.name: Tr.t("pwa.reload")
                                    enabled: !Sync.isRunning
                                    onTriggered: Library.reload()
                                }
                                MenuSeparator {}
                                MenuItem {
                                    id: settingsItem
                                    text: Tr.m("settings.title")
                                    Accessible.name: Tr.t("settings.title")
                                    onTriggered: root.showSettings()
                                }
                                // The About dialog, with the log folder
                                // (issue #172); macOS has it in the
                                // application menu.
                                MenuItem {
                                    id: aboutItem
                                    text: Tr.m("nav.about", { app: root.title })
                                    Accessible.name: Tr.t("nav.about", { app: root.title })
                                    onTriggered: aboutDialog.open()
                                }
                            }
                        }
                    }
                }

                // The rule between the toolbar and the content (2 px under
                // high contrast): layout, drawn beside the style's toolbar.
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Theme.ruleWidth
                    color: Theme.separator
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    // Detail column: dashboard | workout detail | settings |
                    // replay route (Phase 5 renders the route itself).
                    StackLayout {
                        id: detailColumn
                        anchors.fill: parent
                        currentIndex: root.screenIndex

                        DashboardScreen {}

                        DetailScreen { id: detailScreen }

                        // No dismiss button (ADR 0013): back navigation,
                        // Escape and the toolbar's settings toggle close it.
                        SettingsScreen { id: settingsScreen }

                        // Replay route (Phase 5b): the 3D scene with the chase
                        // camera, athlete posing and transport controls.
                        ReplayScene {
                            id: replayScene
                            Component.onCompleted: {
                                Replay.setSchemeDark(Theme.dark)
                                Replay.setReduceMotion(Settings.reduceReplayMotion)
                                Replay.setQualityIndex(Settings.qualityIndex)
                            }
                            Connections {
                                target: Theme
                                function onDarkChanged() {
                                    Replay.setSchemeDark(Theme.dark)
                                }
                            }
                            Connections {
                                target: Settings
                                function onSettingsChanged() {
                                    Replay.setReduceMotion(Settings.reduceReplayMotion)
                                    Replay.setQualityIndex(Settings.qualityIndex)
                                    // The ghost's date follows the
                                    // language and time zone (#79).
                                    Replay.refreshStrings()
                                }
                            }
                        }
                    }

                    // Studio's empty state (library empty and demo mode off)
                    // replaces the content area, like Studio's detail column.
                    Rectangle {
                        anchors.fill: parent
                        visible: Library.isEmpty && !Settings.demoModeEnabled
                                 && root.screenIndex !== 2
                        color: Theme.windowBackground

                        ColumnLayout {
                            anchors.centerIn: parent
                            width: Math.min(parent.width - 2 * Theme.spacingXxxLarge,
                                            Theme.px(440))
                            spacing: Theme.spacingXxxLarge

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: Theme.spacingLarge

                                Icon {
                                    Layout.alignment: Qt.AlignHCenter
                                    name: "sport.rower"
                                    size: Theme.px(48)
                                    color: Theme.metricDuration
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: Tr.t("landing.title1")
                                    font: Theme.pageTitle
                                    color: Theme.textPrimary
                                    wrapMode: Text.WordWrap
                                    horizontalAlignment: Text.AlignHCenter
                                    Accessible.name: text
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: Tr.t("landing.lead")
                                    font: Theme.body
                                    color: Theme.textSecondary
                                    wrapMode: Text.WordWrap
                                    horizontalAlignment: Text.AlignHCenter
                                    Accessible.name: text
                                }
                            }

                            ColumnLayout {
                                Layout.alignment: Qt.AlignHCenter
                                spacing: Theme.spacingMedium

                                // The view's one prominent action.
                                Button {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: Tr.t("landing.exploreDemo")
                                    highlighted: true
                                    Accessible.name: text
                                    onClicked: Settings.setDemoModeEnabled(true)
                                }
                                Button {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: Tr.t("landing.connect")
                                    Accessible.name: text
                                    onClicked: root.showSettings()
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The sidebar's drawer below the expanded width class. At medium it is a
    // modal overlay beside a strip of the dimmed content: a click on the
    // strip, Escape or the sidebar toggle closes it. At compact it is the
    // list's page: under the toolbar, the window's full width, and neither
    // modal nor closed by Escape itself, because Qt blocks every window
    // shortcut outside a popup that is either (QQuickShortcutContext): the
    // toolbar and the shell's shortcuts stay live, the drawer button and
    // the sidebar toggle close the page, and so do Escape (the shortcut
    // below), settings and the menu's commands on their way.
    Drawer {
        id: sidebarDrawer
        /// Where the drawer is going: set as it starts to open, cleared as
        /// it starts to close. `visible` stays true through the closing
        /// slide, so a toggle button bound to it showed a closing drawer as
        /// open.
        property bool shown: false
        onAboutToShow: shown = true
        onAboutToHide: shown = false

        edge: Qt.LeftEdge
        y: root.compactLayout ? Theme.toolbarHeight + Theme.ruleWidth : 0
        width: root.compactLayout ? root.width
                                  : Math.min(sidebarColumn.SplitView.preferredWidth,
                                             root.width - Theme.px(56))
        height: root.height - y
        // Never opened by a drag from the window's edge: on a desktop a drag
        // there is aimed at the window frame. The drawer stays interactive
        // (a swipe can close it), because Qt 6.11 closes a non-interactive
        // popup neither on Escape nor on a click outside
        // (docs/qt-bridges-notes.md).
        dragMargin: 0
        // It slides in and out on the motion tokens, so it appears and
        // leaves at once under the reduce-motion preference.
        enter: Transition {
            NumberAnimation {
                duration: Theme.durationMedium
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.easingEmphasized
            }
        }
        exit: Transition {
            NumberAnimation {
                duration: Theme.durationMedium
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.easingStandard
            }
        }
        modal: !root.compactLayout
        focus: true
        closePolicy: root.compactLayout ? Popup.NoAutoClose
                                        : Popup.CloseOnEscape | Popup.CloseOnPressOutside

        contentItem: Item {
            id: drawerHost

            // The modal drawer blocks the shell's shortcuts, so the two that
            // concern the sidebar work inside it too: the toggle closes it
            // and Find focuses its search field.
            Shortcut {
                sequence: root.isMac ? "Meta+Ctrl+S" : "F9"
                enabled: sidebarDrawer.modal && sidebarDrawer.shown
                onActivated: sidebarDrawer.close()
            }
            Shortcut {
                sequences: [StandardKey.Find]
                enabled: sidebarDrawer.modal && sidebarDrawer.shown
                onActivated: sidebarColumn.focusSearch()
            }
        }
    }
    // The sidebar fills the drawer while it is there; back in the split
    // view, SplitView sizes it again.
    Binding {
        target: sidebarColumn
        property: "width"
        value: drawerHost.width
        when: sidebarColumn.parent === drawerHost
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: sidebarColumn
        property: "height"
        value: drawerHost.height
        when: sidebarColumn.parent === drawerHost
        restoreMode: Binding.RestoreNone
    }

    // About: the product name, tagline, version and the not-affiliated
    // note, then the log folder (issue #172). Opened from the native
    // application menu's About item on macOS and from the application
    // menu's last item on Windows and Linux (which also show the version on
    // the settings page).
    Dialog {
        id: aboutDialog
        anchors.centerIn: parent
        width: Math.min(root.width - 2 * Theme.spacingXxxLarge, Theme.px(400))
        title: root.title
        modal: true
        // The platform's button, named with the web's word ("Dismiss"), with
        // an access key on Windows and Linux (ADR 0019).
        standardButtons: Dialog.Ok
        /// The last "Open log folder" found no file manager to answer.
        property bool logFolderFailed: false
        onAboutToShow: {
            standardButton(Dialog.Ok).text = Tr.m("common.dismiss")
            logFolderFailed = false
        }

        AccessKeyCues {
            id: aboutCues
            dialog: aboutDialog
        }

        ColumnLayout {
            width: parent.width
            spacing: Theme.spacingSmall

            Label {
                Layout.fillWidth: true
                text: Tr.t("common.tagline")
                font: Theme.body
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
            Label {
                Layout.fillWidth: true
                text: Tr.t("settings.appVersion", { version: Settings.appVersion })
                font: Theme.subheadline
                color: Theme.textSecondary
                Accessible.name: text
            }
            Label {
                Layout.fillWidth: true
                text: Tr.t("common.notAffiliated")
                font: Theme.subheadline
                color: Theme.textSecondary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }

            // The log folder: what a bug report attaches. Its path is shown
            // as well, selectable, for when no file manager answers or the
            // path is wanted in a report. Absent when the app keeps no log
            // file (no folder could be created).
            ColumnLayout {
                Layout.fillWidth: true
                Layout.topMargin: Theme.spacingSmall
                visible: Settings.logFolderUrl.length > 0
                spacing: Theme.spacingXSmall

                Button {
                    id: logFolderButton
                    text: Tr.t("about.openLogFolder")
                    Accessible.name: text
                    Accessible.description: Settings.logFolderPath
                    onClicked: aboutDialog.logFolderFailed =
                               !Qt.openUrlExternally(Settings.logFolderUrl)
                }
                TextEdit {
                    id: logFolderPath
                    Layout.fillWidth: true
                    text: Settings.logFolderPath
                    textFormat: TextEdit.PlainText
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAnywhere
                    font: Theme.subheadline
                    color: Theme.textSecondary
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
                Label {
                    Layout.fillWidth: true
                    visible: aboutDialog.logFolderFailed
                    text: Tr.t("about.logFolderFailed")
                    font: Theme.subheadline
                    color: Theme.alertRed
                    wrapMode: Text.WordWrap
                    Accessible.name: text
                }
            }
        }
    }

    // The native macOS menu bar. Its About, Preferences and Quit items carry
    // menu-item roles, so Qt places them in the application menu with its
    // key equivalents (⌘, and ⌘Q) and titles them itself, ignoring `text`:
    // Qt's MAC_APPLICATION_MENU strings, translated by the UI language's
    // catalogue ("About rowplay", "Settings…", "Quit rowplay" in English;
    // "Über rowplay", "Einstellungen …", "rowplay beenden" in German). The
    // catalogue supplies the Settings title in the platform's wording and
    // takes the rest from Qt's qtbase_<lang>.qm (#80,
    // crates/rowplay-app/src/macos_app_menu.rs). A live language switch
    // retitles Settings at once, its text changing with the language; Qt
    // retitles About, Quit and its own items when the window next gains
    // focus. A menu whose items all move there is hidden. Created only on
    // macOS: elsewhere Qt.labs.platform has no native menu bar and reports
    // an error.
    Instantiator {
        active: root.isMac
        delegate: Platform.MenuBar {
            window: root

            Platform.Menu {
                title: root.title

                Platform.MenuItem {
                    role: Platform.MenuItem.AboutRole
                    text: root.title
                    onTriggered: aboutDialog.open()
                }
                Platform.MenuItem {
                    role: Platform.MenuItem.PreferencesRole
                    text: Tr.t("settings.title")
                    onTriggered: root.showSettings()
                }
                Platform.MenuItem {
                    role: Platform.MenuItem.QuitRole
                    text: root.title
                    onTriggered: Qt.quit()
                }
            }
        }
    }

    // Singleton wiring: the Library owns the selection, Detail mirrors it,
    // Settings changes invalidate both, and Sync refreshes its policy.
    Connections {
        target: Library
        function onSelectionChanged() {
            Detail.selectWorkout(Library.selectedWorkoutId)
            if (root.screenIndex !== 2 && !Library.isReplayPresented) {
                root.screenIndex = Library.selectedWorkoutId === -1 ? 0 : 1
            }
        }
        function onLibraryChanged() {
            Detail.refresh()
        }
        // Replay route: load the workout and switch the stack index.
        function onIsReplayPresentedChanged() {
            if (Library.isReplayPresented) {
                root.trace("route.push")
                sidebarDrawer.close()
                root.screenIndex = 3
                root.trace("route.shown")
                Replay.loadWorkout(Library.selectedWorkoutId)
                root.trace("route.loaded")
            } else if (root.screenIndex === 3) {
                root.screenIndex = Library.selectedWorkoutId === -1 ? 0 : 1
                root.trace("route.closed")
            }
        }
    }

    // ---- Replay-entry trace (ROWPLAY_REPLAY_TRACE, issue #67) ----
    // Log points only, on the trace's clock (backend::trace): the route
    // switch above, and the window and scene-graph events that a re-created
    // window shows (a hide and show, the scene graph invalidated and
    // initialised again), which the review's AT-SPI drive suggested on the
    // Replay press. The press and the load are traced in Rust, the scene's
    // own steps and first frames in ReplayScene.qml. Signals the render
    // thread emits reach these handlers queued, on the GUI thread.
    function trace(event, detail) {
        if (Settings.replayTrace)
            Settings.trace(event, detail === undefined ? "" : detail)
    }
    onVisibleChanged: trace("window.visible", "value=" + visible)
    onVisibilityChanged: (visibility) => trace("window.visibility", "value=" + visibility)
    onScreenChanged: trace("window.screen")
    onSceneGraphInitialized: trace("window.scenegraph-initialized")
    onSceneGraphInvalidated: trace("window.scenegraph-invalidated")
    onSceneGraphError: (error, message) => trace("window.scenegraph-error", "error=" + error)
    Connections {
        target: Settings
        function onSettingsChanged() {
            Qt.uiLanguage = Settings.languageCode
            Sync.refresh()
            Library.reload()
        }
        // A log out emptied the cache (issue #77): every singleton that
        // held the account's data returns to the signed-out state, without
        // a restart. Settings itself already has; this handler calls none
        // of its slots (its signals' re-entrancy rule).
        function onAccountDataCleared() {
            Sync.resetForSignOut()
            Live.resetForSignOut()
            Replay.unload()
            Library.resetForSignOut()
        }
    }
    // The sync worker writes to the cache on its own thread; every few
    // details (and on completion) it asks the shell to re-read the library so
    // new rows appear while the sync runs instead of after it.
    Connections {
        target: Sync
        function onLibraryRefreshRequested() {
            Library.reload()
        }
    }
    Connections {
        target: Live
        function onLibraryRefreshRequested() {
            Library.reload()
        }
    }

    // The gate's keyboard (issue #143): QtTest key events from a helper
    // outside this module (tests/qml/GateKeys.qml), loaded only when the
    // gate test names it, so the app's own QML never imports QtTest.
    Loader {
        id: gateKeys
        active: root.gateMode && Settings.gateKeysUrl !== ""
        source: Settings.gateKeysUrl
    }

    // Safety-net poll for the worker thread's cross-thread pokes: while a
    // sync runs, drain the event pump from a timer too (qt-bridges-notes).
    Timer {
        interval: 50
        repeat: true
        running: Sync.isRunning
        onTriggered: Sync.pumpEvents()
    }
    // Same pattern for live-mode polls.
    Timer {
        interval: 50
        repeat: true
        running: Live.polling
        onTriggered: Live.pumpEvents()
    }
    // And for the log out's worker.
    Timer {
        interval: 50
        repeat: true
        running: Settings.signingOut
        onTriggered: Settings.pumpEvents()
    }
    // Live cadence: the view-model decides when a poll is due; this timer
    // only asks. Runs while enabled so polls continue with Settings closed.
    Timer {
        interval: 1000
        repeat: true
        running: Live.enabled
        triggeredOnStart: true
        onTriggered: Live.tick()
    }

    // Keyboard — the platform layer (ADR 0013): QKeySequence.StandardKey
    // wherever Qt defines one, so each OS gets its own chord (Qt's table:
    // docs/qt-bridges-notes.md); a custom chord only where none exists, and
    // none over the platform's Quit or Close. The replay route keeps its
    // own keys (ReplayScene.qml).

    // Studio: Cmd+1 shows the dashboard.
    Shortcut {
        id: dashboardShortcut
        sequences: ["Ctrl+1", "Meta+1"]
        onActivated: root.showDashboard()
    }
    Shortcut {
        id: preferencesShortcut
        sequences: [StandardKey.Preferences]
        // On macOS the application menu's Preferences… item owns ⌘,.
        enabled: !root.isMac
        onActivated: root.showSettings()
    }
    // Qt maps Preferences on macOS and KDE only; Windows and the other Linux
    // desktops get the common Ctrl+, where the platform has no chord.
    Shortcut {
        id: preferencesFallback
        sequence: "Ctrl+,"
        enabled: !root.isMac && preferencesShortcut.nativeText.length === 0
        onActivated: root.showSettings()
    }
    Shortcut {
        id: quitShortcut
        // Linux: Ctrl+Q. macOS: the application menu's Quit item owns ⌘Q.
        // Windows has no Quit chord (the window's Alt+F4 closes the app).
        sequences: [StandardKey.Quit]
        enabled: !root.isMac
        context: Qt.ApplicationShortcut
        onActivated: Qt.quit()
    }
    Shortcut {
        sequences: [StandardKey.Close]
        onActivated: root.close()
    }
    Shortcut {
        id: findShortcut
        sequences: [StandardKey.Find]
        enabled: root.screenIndex !== 3
        onActivated: root.focusSearch()
    }
    Shortcut {
        id: refreshShortcut
        sequences: [StandardKey.Refresh]
        enabled: !Sync.isRunning
        onActivated: Library.reload()
    }
    Shortcut {
        id: backShortcut
        // `sequence`, not `sequences`: only the platform's primary chord
        // (Alt+Left; ⌘[ on macOS). Windows also lists Backspace, which
        // belongs to the text fields.
        sequence: StandardKey.Back
        onActivated: root.goBack()
    }
    Shortcut {
        id: sidebarShortcut
        // The sidebar toggle: F9 on Windows and Linux, Ctrl+Cmd+S on macOS
        // (Qt's "Ctrl" is Command there and "Meta" is Control). Off during
        // the replay.
        sequence: root.isMac ? "Meta+Ctrl+S" : "F9"
        enabled: root.screenIndex !== 3
        onActivated: root.toggleSidebar(true)
    }
    Shortcut {
        id: escapeShortcut
        sequence: "Escape"
        onActivated: {
            if (sidebarDrawer.visible) {
                sidebarDrawer.close()
            } else if (root.screenIndex === 3) {
                Library.closeReplay()
            } else if (root.screenIndex === 2) {
                root.toggleSettings()
            } else {
                Library.clearSelection()
            }
        }
    }

    /// Probes every `Singleton.member` pair the QML sources reference (the
    /// list is scanned from `qml/` by the gate test and handed over as
    /// `ROWPLAY_GATE_MEMBER_CHECK`). A property that is not registered on the
    /// qtbridge object reads as `undefined` with no QML error or binding
    /// warning — the exact hole that let `Sync.progressText` ship — so an
    /// unresolved member is reported loudly for the test to fail on.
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
        for (var i = 0; i < pairs.length; ++i) {
            var pair = pairs[i]
            if (pair.length === 0) {
                continue
            }
            var dot = pair.indexOf(".")
            if (dot < 0) {
                continue
            }
            var object = objects[pair.slice(0, dot)]
            var member = pair.slice(dot + 1)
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

    /// The accent rule (Theme.resolveAccent, ADR 0018) over fixed palettes,
    /// so every platform checks every branch, and then what this platform's
    /// own palette resolves to. The test asserts both; it never names a
    /// desktop, only Qt's palette defaults.
    // The macOS application menu's titles (#80): Qt's Cocoa plugin titles
    // the About, Preferences and Quit items itself, with exactly these
    // QCoreApplication::translate lookups, so asking for them here checks
    // the catalogue chain on every platform: qml_<lang>.qm's own
    // "Preferences..." title, Qt's qtbase_<lang>.qm loaded as its
    // dependency, and both reloaded by the live language switch. Gate-only
    // probes of Qt's strings, never user-visible text (src/macos_app_menu.rs).
    // Percent-encoded: Qt on Windows writes the log in the ANSI code page,
    // which mangles "…" and CJK, so the gate decodes the titles itself.
    function logGateAppMenu() {
        const titles = ["About %1", "Preferences...", "Quit %1"].map(
            source => encodeURIComponent(qsTranslate("MAC_APPLICATION_MENU", source)))
        console.log("gate app menu " + Qt.uiLanguage + ": " + titles.join(" | "))
        // Qt's key names follow too ("Échap" in French): a tooltip's must
        // read what the shortcut says now, not at start-up (Tr.keys).
        console.log("gate shortcut text " + Qt.uiLanguage + ": "
                    + encodeURIComponent(closeReplayButton.shortcutText) + " | "
                    + encodeURIComponent(escapeShortcut.nativeText))
    }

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

    /// What our own content draws on the system's colours (#76). Text on the
    /// accent is the style's, in the platform's pairs (ADR 0015); ours is
    /// the PB capsule's label on the comparison orange (4.5:1) and the
    /// accent's two marks, the focus ring on every text surface and the
    /// scrubber's fill on its track and the HUD (3:1). Theme's pure
    /// derivations run over fixed palettes, each normal and under high
    /// contrast, and a sweep of accents; then the live tokens. Each line
    /// lists the colours drawn and the surfaces they are drawn on, and
    /// qml_runtime_gate.rs measures them with its own arithmetic.
    function logGateContrast() {
        // [name, window, window text, button, button text], as SystemPalette
        // reports them; composited the way Theme composites the live ones.
        const palettes = [
            // macOS 27 (spec ui-native-styles, design.md); its button colours
            // are not recorded, so the window's stand in.
            ["macos-light", "#ffffff", "#d8000000", "#ffffff", "#d8000000"],
            ["macos-dark", "#1e1e1e", "#d8ffffff", "#1e1e1e", "#d8ffffff"],
            // Breeze Light under Plasma (ADR 0018); its button text is not
            // recorded, so the window text stands in.
            ["breeze-light", "#eff0f1", "#232629", "#fcfcfc", "#232629"],
            // Qt 6.11's own Fusion palette (offscreen, no platform theme).
            ["fusion-light", "#efefef", "#000000", "#efefef", "#000000"],
            // The extremes a contrast theme or a black scheme reaches.
            ["white", "#ffffff", "#000000", "#ffffff", "#000000"],
            ["black", "#000000", "#ffffff", "#000000", "#ffffff"]
        ]
        // Every colour is logged as drawn (8 bits a channel), so the test
        // measures what the screen shows.
        const hex = colour => String(Theme.drawn(colour))
        // #76's table, the brand blues, Fusion's default, Breeze's
        // highlight, the KDE harness's loud accent and what Plasma made of
        // it, the extremes; then every 15 degrees of hue at eight levels of
        // lightness.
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

    // The keyboard contract (issue #143, ADR 0018): every chord the shell
    // documents, sent to the window as real key events by the gate's
    // helper (tests/qml/GateKeys.qml), never by calling the handler. Each
    // check logs one line, "gate keys: <chord> ok" or "... FAILED <why>",
    // and qml_runtime_gate.rs asserts them all. Every contract returns the
    // shell to the state it found, so the captures that follow are the ones
    // they always were.
    function gateKey(name, ok, why) {
        console.log("gate keys:", name, ok ? "ok" : "FAILED " + why)
    }

    /// The placeholder of the focused text field ("" for any other item):
    /// the search field and the two date fields have distinct ones.
    function gateFocusedField() {
        const item = root.activeFocusItem
        return item && item.placeholderText !== undefined ? item.placeholderText : ""
    }

    /// Whether nothing inside the window has keyboard focus: the window's invisible root item
    /// (parent null) or the application window's content item hold it, and no control does.
    function gateFocusIsBase(item) {
        return !item || item === root.contentItem || item.parent === null
    }

    /// Puts keyboard focus back where a contract found it, and says whether it is there.
    /// Measured in the real window: forceActiveFocus() on the invisible root does nothing while a
    /// Tab-reached list view holds focus (the list then painted its selected row as focused in
    /// every later capture), and giving the content item focus lands on a different item from the
    /// one the walk started with, which changes how the walk's later steps (step 45's own restore)
    /// behave. So when nothing but the base held focus before, the focus a contract took is
    /// cleared up its scope chain until the invisible root (the item with no parent) has it
    /// again, exactly as at the start; a control is restored itself.
    function gateRestoreFocus(target) {
        if (root.activeFocusItem === target) {
            return true
        }
        if (target && !root.gateFocusIsBase(target)) {
            target.forceActiveFocus()
            return root.activeFocusItem === target
        }
        for (let i = 0; i < 12 && root.activeFocusItem && root.activeFocusItem.parent !== null; ++i) {
            root.activeFocusItem.focus = false
        }
        return root.activeFocusItem === target
    }

    // The shell contract runs in two halves, in two gate steps (6 and 10), because a modal drawer
    // stays visible through its exit animation and keeps the shortcuts behind it quiet until that
    // is over (measured: still visible 205 ms after Escape): a person cannot press a key in the
    // same instant Escape closed it, and neither can a synchronous function. What the halves share:
    property var gateKeyState: ({})

    function gateKeyContractShell() {
        const keys = gateKeys.item
        if (!keys) {
            console.log("gate keys: unavailable")
            return
        }
        // Shortcuts fire only in the active window. A display with no window manager (Xvfb, the
        // generic CI path) never activates one, and activating it just for the test would change
        // how Fusion draws every capture (inactive selection colours), so the contract says it was
        // skipped, and qml_runtime_gate.rs accepts that on xcb only. Wayland and the offscreen
        // platform must have an active window: there a skip is a failure.
        if (!root.active) {
            console.log("gate keys: window not active, shortcut contract skipped")
            root.gateKeyState = { skipped: true }
            return
        }
        root.gateKey("the gate window is the active window", true, "")
        const search = Tr.t("workoutList.searchComments")
        const from = Tr.t("workoutList.dateFrom")
        const to = Tr.t("workoutList.dateTo")
        root.gateKeyState = { focus: root.activeFocusItem, screen: root.screenIndex, sidebar: root.sidebarShown }

        // Ctrl+F: the search field takes the keyboard.
        keys.press(Qt.Key_F, Qt.ControlModifier)
        root.gateKey("Ctrl+F focuses the search field", root.gateFocusedField() === search,
                     "focus is on '" + root.gateFocusedField() + "'")

        // Tab walks the sidebar's chain to the From field, on to To, and
        // Shift+Tab walks back one.
        let presses = 0
        while (root.gateFocusedField() !== from && presses < 8) {
            keys.tab()
            ++presses
        }
        root.gateKey("Tab reaches the From date field", root.gateFocusedField() === from,
                     "after " + presses + " presses focus is on '" + root.gateFocusedField() + "'")
        keys.tab()
        root.gateKey("Tab moves from From to To", root.gateFocusedField() === to,
                     "focus is on '" + root.gateFocusedField() + "'")
        keys.shiftTab()
        root.gateKey("Shift+Tab moves from To back to From", root.gateFocusedField() === from,
                     "focus is on '" + root.gateFocusedField() + "'")
        // Leaving both fields by Tab commits each: the range resets the
        // list model from inside a focus-out handler, the path issue #143
        // aborted release builds on.
        keys.tab()
        keys.tab()
        root.gateKey("Tab out of both date fields resets the list without aborting",
                     Library.filteredCount === Library.totalCount,
                     "rows " + Library.filteredCount + " of " + Library.totalCount)

        // At the compact and medium widths (a large window at large text is one) the sidebar is
        // a modal drawer, and Ctrl+F opened it: it holds the keyboard until Escape closes it.
        if (root.sidebarInDrawer) {
            keys.press(Qt.Key_Escape)
            root.gateKey("Esc closes the sidebar drawer", !sidebarDrawer.shown, "the drawer is still open")
        }
    }

    function gateKeyContractShortcuts() {
        const keys = gateKeys.item
        if (!keys) {
            return
        }
        const before = root.gateKeyState
        if (before.skipped) {
            return
        }
        if (root.sidebarInDrawer) {
            root.gateKey("the sidebar drawer has finished closing", !sidebarDrawer.visible,
                         "it is still visible: its exit animation blocks the shortcuts behind it")
        }

        // The platform's own chords, read from the shortcuts (F5, F9 and Alt+Left on Linux and
        // Windows; ⌘R, ⌃⌘S and ⌘[ on macOS), never assumed. Their portable text: Qt translates
        // the native one into the UI language (#80; "Alt+Gauche" in French, the walk's language
        // here).
        const refresh = keys.chord(refreshShortcut.portableText)
        const back = keys.chord(backShortcut.portableText)
        const sidebarChord = keys.chord(sidebarShortcut.portableText)
        console.log("gate keys: chords: refresh", refresh.text, "| back", back.text, "| sidebar", sidebarChord.text)

        // The Refresh chord reloads the library once (libraryChanged fires).
        let reloads = 0
        const counted = function() { ++reloads }
        Library.libraryChanged.connect(counted)
        keys.press(refresh.key, refresh.modifiers)
        Library.libraryChanged.disconnect(counted)
        root.gateKey("the Refresh chord reloads the library", reloads >= 1,
                     refresh.text + ": libraryChanged fired " + reloads + " times")

        // Settings: Escape leaves, the platform's Preferences chord opens, Alt+Left goes back,
        // and the chord returns to where the walk was.
        keys.press(Qt.Key_Escape)
        root.gateKey("Esc leaves the settings", root.screenIndex !== 2, "screen " + root.screenIndex)
        // The Preferences chord: Qt maps one on macOS and KDE (Ctrl+Shift+, under Plasma);
        // Ctrl+, is only the fallback where the platform has none. On macOS the application
        // menu owns it and the shortcut is disabled: the walk says so and opens the settings
        // directly.
        const platformChord = preferencesShortcut.enabled && preferencesShortcut.portableText.length > 0
        const menuOwned = !platformChord && !preferencesFallback.enabled
        const chord = menuOwned ? null : keys.chord(platformChord ? preferencesShortcut.portableText
                                                                  : preferencesFallback.portableText)
        if (chord) {
            console.log("gate keys: Preferences chord is", chord.text)
            keys.press(chord.key, chord.modifiers)
            root.gateKey("the Preferences chord opens the settings", root.screenIndex === 2,
                         chord.text + " left screen " + root.screenIndex)
        } else {
            console.log("gate keys: the Preferences chord belongs to the application menu on this platform")
            root.showSettings()
        }
        keys.press(back.key, back.modifiers)
        root.gateKey("the Back chord goes back from the settings", root.screenIndex !== 2,
                     back.text + " left screen " + root.screenIndex)
        if (before.screen === 2) {
            if (chord)
                keys.press(chord.key, chord.modifiers)
            else
                root.showSettings()
        }

        // The sidebar chord hides the sidebar and brings it back; in a drawer it opens it, and
        // Escape closes it.
        if (root.sidebarInDrawer) {
            keys.press(sidebarChord.key, sidebarChord.modifiers)
            root.gateKey("the sidebar chord opens the sidebar drawer", sidebarDrawer.shown,
                         sidebarChord.text + ": the drawer is closed")
            keys.press(Qt.Key_Escape)
            root.gateKey("Esc closes the sidebar drawer again", !sidebarDrawer.shown, "the drawer is still open")
        } else {
            keys.press(sidebarChord.key, sidebarChord.modifiers)
            root.gateKey("the sidebar chord hides the sidebar", root.sidebarShown !== before.sidebar,
                         sidebarChord.text + ": sidebarShown " + root.sidebarShown)
            keys.press(sidebarChord.key, sidebarChord.modifiers)
            root.gateKey("the sidebar chord shows the sidebar again", root.sidebarShown === before.sidebar,
                         sidebarChord.text + ": sidebarShown " + root.sidebarShown)
        }

        root.gateKey("the shell contract leaves keyboard focus where it found it",
                     root.gateRestoreFocus(before.focus),
                     "focus is on " + root.activeFocusItem + ", was " + before.focus)
    }

    function gateKeyContractReplay() {
        const keys = gateKeys.item
        if (!keys || !Replay.hasWorkout || root.screenIndex !== 3) {
            console.log("gate keys: replay contract unavailable")
            return
        }
        if (!root.active) {
            console.log("gate keys: window not active, replay shortcut contract skipped")
            return
        }
        const playing = Replay.playing
        const progress = Replay.progress
        const speed = Replay.speedIndex
        const focusBefore = root.activeFocusItem
        // The checked speed chip owns keyboard focus and consumes Space and
        // the arrows (a button's own keys); the transport shortcuts are for
        // when focus is elsewhere, as it is for a person who clicked the
        // scene. Give the window the focus, and hand it back at the end.
        root.contentItem.forceActiveFocus()

        keys.press(Qt.Key_Space)
        root.gateKey("Space toggles play and pause", Replay.playing !== playing,
                     "playing " + Replay.playing)
        keys.press(Qt.Key_Space)
        root.gateKey("Space toggles it back", Replay.playing === playing, "playing " + Replay.playing)

        // Seeking is measured while paused, so playback adds nothing.
        if (Replay.playing) {
            Replay.pause()
        }
        Replay.seek(0.5)
        const middle = Replay.progress
        keys.press(Qt.Key_Right)
        const after = Replay.progress
        root.gateKey("Right seeks forward", after > middle, "progress " + middle + " -> " + after)
        keys.press(Qt.Key_Left)
        root.gateKey("Left seeks back", Replay.progress < after, "progress " + after + " -> " + Replay.progress)

        keys.press(Qt.Key_BracketLeft)
        const slower = Replay.speedIndex
        keys.press(Qt.Key_BracketRight)
        const faster = Replay.speedIndex
        root.gateKey("[ slows the replay", slower < speed || speed === 0,
                     "speed " + speed + " -> " + slower)
        root.gateKey("] speeds it up", faster > slower || slower === Replay.speedLabels.length - 1,
                     "speed " + slower + " -> " + faster)

        // The replay is as the walk left it.
        Replay.setSpeedIndex(speed)
        Replay.seek(progress)
        if (playing) {
            Replay.play()
        } else {
            Replay.pause()
        }
        root.gateKey("the replay contract leaves keyboard focus where it found it",
                     root.gateRestoreFocus(focusBefore),
                     "focus is on " + root.activeFocusItem + ", was " + focusBefore)
    }

    // ---- The access-key contract (#104, ADR 0019) ----
    // Every access key of the shell's menus and dialogs, sent as a real key event, triggers its
    // control: the bare letter in an open menu, Alt+letter in a dialog, where holding Alt also
    // shows the underline. The letters are read from the controls' texts, as Qt reads them, so the
    // contract runs in any language; the letters themselves live in the catalogues (ADR 0019). Like the
    // shortcut contract it needs the active window (a dialog's keys are shortcuts), and it says
    // why it did not run: macOS has no access keys.

    /// Focus before the walk opened the menu a contract presses keys in.
    property var gateAccessKeyFocus: null

    /// The key of `text`'s access key ("&Account && data" → Qt.Key_A, "取消(&C)" → Qt.Key_C), or 0.
    function gateAccessKey(text) {
        const match = /&([^&])/.exec(text.split("&&").join(""))
        return match ? match[1].toUpperCase().charCodeAt(0) : 0
    }

    function gateAccessKeysCanRun(context) {
        if (!Tr.accessKeys) {
            console.log("gate keys: access keys are off on this platform (" + context + ")")
            return false
        }
        if (!gateKeys.item || !root.active) {
            console.log("gate keys: window not active, access-key contract skipped (" + context + ")")
            return false
        }
        return true
    }

    /// The application menu (open since the step before): each item's bare letter triggers it.
    /// Then the shell is put back: the dashboard, and focus where the walk had it.
    function gateAccessKeysAppMenu() {
        if (!root.gateAccessKeysCanRun("the application menu")) {
            return
        }
        const items = [["nav.dashboard", dashboardItem], ["workoutList.search", searchItem],
                       ["pwa.reload", reloadItem], ["settings.title", settingsItem],
                       ["nav.about", aboutItem]]
        for (let i = 0; i < items.length; ++i) {
            const key = items[i][0]
            const item = items[i][1]
            let triggered = 0
            const count = function() { ++triggered }
            item.triggered.connect(count)
            // Opened afresh for each letter, as the sort menu is (gateAccessKeysSortMenu).
            appMenu.close()
            appMenu.open()
            gateKeys.item.press(root.gateAccessKey(item.text))
            item.triggered.disconnect(count)
            // About opens its dialog, which is closed again here: the walk opens it itself
            // for its own checks (steps 203 and 204).
            const about = item === aboutItem
            const aboutShown = about && aboutDialog.visible
            if (about) {
                aboutDialog.close()
            }
            root.gateKey("the application menu access key " + key + " triggers it",
                         triggered === 1 && !appMenu.opened && (!about || aboutShown),
                         "'" + item.text + "' triggered " + triggered + " time(s), menu "
                         + (appMenu.opened ? "open" : "closed")
                         + (about ? ", About " + (aboutShown ? "shown" : "not shown") : ""))
        }
        root.showDashboard()
        root.gateKey("the application menu access keys leave keyboard focus where they found it",
                     root.gateRestoreFocus(root.gateAccessKeyFocus),
                     "focus is on " + root.activeFocusItem + ", was " + root.gateAccessKeyFocus)
    }

    /// The sort menu (open since the step before): each field's bare letter sorts by it. The
    /// walk's sort order and focus are put back afterwards.
    function gateAccessKeysSortMenu() {
        if (!root.gateAccessKeysCanRun("the sort menu")) {
            return
        }
        const field = Library.sortFieldIndex
        const ascending = Library.sortAscending
        const count = sidebarColumn.sortMenuItems().length
        for (let i = 0; i < count; ++i) {
            // Opened afresh for each letter, as a person would. The menu the step before opened
            // can have lost its focus: it opened while About was still closing, and a dialog that
            // ends an exit transition (FluentWinUI3's, 167 ms) gives focus back to the window
            // (QQuickPopupPrivate::finalizeExitTransition), so its letters went nowhere.
            sidebarColumn.showSortMenu(false)
            sidebarColumn.showSortMenu(true)
            const item = sidebarColumn.sortMenuItems()[i]
            let triggered = 0
            const countTrigger = function() { ++triggered }
            item.triggered.connect(countTrigger)
            gateKeys.item.press(root.gateAccessKey(item.text))
            item.triggered.disconnect(countTrigger)
            const menuOpen = sidebarColumn.sortMenuOpened()
            root.gateKey("the sort menu access key " + Library.sortFieldIds[i] + " triggers it",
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
        const focusBack = root.gateRestoreFocus(root.gateAccessKeyFocus)
        root.gateKey("the sort menu access keys leave the sort order and focus as they found them",
                     count === Library.sortFieldIds.length && Library.sortFieldIndex === field
                     && Library.sortAscending === ascending && focusBack,
                     count + " items; field " + Library.sortFieldIndex + " (was " + field + "), ascending "
                     + Library.sortAscending + " (was " + ascending + "), focus back " + focusBack)
    }

    /// An open dialog: holding Alt underlines its buttons' access keys, releasing Alt hides them
    /// again (a zh / ja text keeps its "(X)" underlined, AccessKeyCues.qml), and Alt plus the
    /// letter of `button` (named `key`) clicks it.
    function gateAccessKeysDialog(name, dialog, cues, key, button) {
        if (!root.gateAccessKeysCanRun(name)) {
            return
        }
        const buttons = cues.buttons()
        const labels = buttons.map(function(b) { return cues.label(b) })
        const state = function() {
            return labels.map(function(l) { return l ? String(l.mnemonicVisible) : "no label" }).join(",")
        }
        const atRest = function() {
            return labels.every(function(l, i) {
                return l !== null && l.mnemonicVisible === /\(&[^&]\)/.test(buttons[i].text)
            })
        }
        root.gateKey("the " + name + "'s access keys rest hidden", buttons.length > 0 && atRest(),
                     buttons.length + " buttons, underlines " + state())
        gateKeys.item.holdAlt()
        root.gateKey("Alt shows the " + name + "'s access keys",
                     cues.altHeld && labels.every(function(l) { return l !== null && l.mnemonicVisible }),
                     "Alt held " + cues.altHeld + ", underlines " + state())
        gateKeys.item.releaseAlt()
        root.gateKey("releasing Alt hides the " + name + "'s access keys again", !cues.altHeld && atRest(),
                     "Alt held " + cues.altHeld + ", underlines " + state())
        let clicked = 0
        const count = function() { ++clicked }
        button.clicked.connect(count)
        gateKeys.item.pressAlt(root.gateAccessKey(button.text))
        button.clicked.disconnect(count)
        root.gateKey("the " + name + " access key " + key + " triggers it", clicked === 1 && !dialog.opened,
                     "'" + button.text + "' clicked " + clicked + " time(s), dialog "
                     + (dialog.opened ? "open" : "closed"))
    }

    /// The walk's exit is a person's Ctrl+Q where the platform has that
    /// chord (Linux under a desktop or Xvfb's generic theme) and an active window. The offscreen
    /// platform and Windows define no Quit chord and macOS gives it to the
    /// application menu, so the walk exits directly there and says so. If
    /// the chord does not quit within three seconds the walk reports it and
    /// exits non-zero.
    function gateQuit() {
        gateTimer.running = false
        if (gateKeys.item && root.active && quitShortcut.enabled && quitShortcut.portableText.length > 0) {
            const quit = gateKeys.item.chord(quitShortcut.portableText)
            console.log("gate keys: Ctrl+Q sent", quit.text)
            gateKeys.item.press(quit.key, quit.modifiers)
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

    /// The tick guard (gateTimer): a tick that fires while a step is running does nothing. Called from inside a
    /// step, it fires one by hand and checks that the walk did not move.
    function gateCheckTickGuard() {
        const step = root.gateStep
        gateTimer.triggered()
        console.log("gate tick re-entrancy:", root.gateStep === step ? "ok" : "FAILED step " + step + " -> " + root.gateStep)
    }

    // CI runtime-error gate: walk the screens, flip through all six
    // languages (live retranslation), grab per-screen PNGs when
    // ROWPLAY_SMOKE_SCREENSHOT_DIR is set, and exit. Any QML TypeError /
    // ReferenceError / binding loop on stderr fails the gate test.
    // grabToImage renders when its callback runs, so the walk must not
    // advance until the grab landed — otherwise the PNG captures a later
    // state (observed on Wayland, where frames arrive lazily). The bailout
    // keeps platforms that never produce frames (offscreen) moving.
    property bool grabPending: false
    property int grabWaits: 0
    // Set when a gate step starts a sync; the walk then holds until the
    // worker is genuinely idle, so the following step reports real counts
    // instead of a mid-run snapshot (the full re-sync is the slowest).
    // Bench mode: the gate holds while the ReplayScene collects 600 frames.
    property bool gateAwaitingBench: false
    function benchRun(label) {
        // Find the ReplayScene component (it's the 4th child of detailColumn)
        var replayScene = detailColumn.children[3]
        if (replayScene && replayScene.benchStart) {
            replayScene.benchStart(label)
            root.gateAwaitingBench = true
        }
    }

    property bool gateAwaitingSync: false
    // The entry profile (ROWPLAY_GATE_PROFILE=entry, issue #67): after each
    // Replay press the walk holds until eight frames have been presented
    // since the press (the trace logs the first eight), bounded at 60 s so a
    // software renderer's long first frame fits.
    property bool gateAwaitingEntry: false
    property int gateEntryFrom: 0
    property int gateEntryWaits: 0
    property int gateEntryCursor: 0
    readonly property int gateEntryFrames: 8
    // Set while the replay scene applies its rules; the walk holds until the
    // scene reports ready (bounded, so a broken pack cannot hang the gate —
    // the error is logged and the pixel assertion fails instead).
    property bool gateAwaitingReplay: false
    // The water walk (Blender Phase 7): the replay plays until it reaches
    // this progress, then pauses, and that frame is grabbed at once: the
    // particles run on for a second after a pause and are then unloaded.
    property bool gateAwaitingWater: false
    property real gateWaterTarget: 0
    property int gateWaterWaits: 0
    property string gateWaterGrab: ""
    property string gateWaterTag: ""
    // The idle check: ticks held without asking for a frame (0 when not
    // holding), and the frame counts at its start and five ticks in.
    property int gateIdleTicks: 0
    property int gateIdleFrom: 0
    property int gateIdleMark: 0
    property int gateReplayWaits: 0
    // A sport switch (or a finished load) changes materials, template
    // visibility and the rebuilt procedural sky texture, and those land over
    // one or two *rendered frames*, not instantly. grabToImage composites
    // the last rendered View3D frame, so grabbing on the next 300 ms tick
    // can still capture the previous state — observed under llvmpipe and
    // under load as a row-palette ski frame and a half-uploaded hull. The
    // walk holds until two frames have rendered since the scene change.
    // Counted on presented frames (`frameSwapped`), not animation ticks.
    property int gateRenderedFrames: 0
    // The gate step whose first presented frame is still to be logged; the
    // test turns "gate step N" / "gate frame after step N" into latencies
    // (replay entry is step 52's).
    property int gateFrameMarkStep: 0
    // A grab deferred to the next presented frame (ROWPLAY_GATE_GRAB=swap).
    property var gateSwapGrab: null
    property bool gateSwapGrabNow: false
    onFrameSwapped: {
        if (!root.gateMode) return
        root.gateRenderedFrames += 1
        if (root.gateFrameMarkStep > 0) {
            console.log("gate frame after step", root.gateFrameMarkStep)
            root.gateFrameMarkStep = 0
        }
        // The water walk pauses on the frame that reaches its target, not
        // on the walk's next tick, and grabs it there.
        if (root.gateAwaitingWater && Replay.playing
                && Replay.progress >= root.gateWaterTarget) {
            Replay.pause()
            console.log("gate water walk" + root.gateWaterTag + ": "
                        + replayScene.gateWaterReport())
            // The blade leaves on this frame, for the in-water check: the
            // mist is on only while the blades are under the water plane.
            console.log("gate blades " + root.gateWaterGrab + ": "
                        + replayScene.gateBladeReport())
            root.grabScreen(root.gateWaterGrab)
        }
        if (root.gateSwapGrab) {
            var grab = root.gateSwapGrab
            root.gateSwapGrab = null
            root.gateSwapGrabNow = true
            try {
                root.grabScreen(grab.name, grab.item)
            } finally {
                root.gateSwapGrabNow = false
            }
        }
    }
    // A capture right after the scene changed (sport, effective tier,
    // workout or ghost) keeps the full settle below: new geometry uploads
    // over rendered frames. A seek or a camera swap in an unchanged scene
    // only needs frames rendered after it.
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
    // gateSceneMinTicks after a scene change, one tick otherwise.
    property int gateSceneTicksNeeded: 0
    property string gateSceneGrabName: ""
    // ROWPLAY_PHASE_CLOSEUPS: after a phase grab settles and saves, take a
    // second grab of the same seek through the close-up camera (the
    // torso-and-hands framing the wrist/posture judgement needs).
    property bool gateSceneCloseup: false
    // With the close-ups on, a rower phase shot takes a third grab through
    // the blade lens (Replay.setBladeCamera): both blades, so their roll
    // reads, squared through the drive and feathered in the recovery (#129).
    property bool gateSceneBlades: false
    // The shadow check's twin (tests/common, assert_shadows): after the
    // rower's High-tier grab, the same frame again with the key light's
    // shadow off. Only High and Ultra cast shadows.
    property bool gateSceneUnshadowed: false
    // The venue draw check's twin (#121): after the SkiErg grab, the same
    // frame again with the venue's instanced draws hidden. An instancing
    // assigned at run time can sit intact in the object graph and draw
    // nothing, so the gate holds the pixels, not only the inventory.
    property bool gateSceneUninstanced: false

    // An idle scene renders exactly one frame per change, so a "+N frames"
    // settle target is unreachable and mesh-buffer uploads (which only
    // progress on rendered frames) stall mid-geometry. Driving frames for
    // as long as a replay hold is active advances both. A FrameAnimation
    // only fires on frames something else caused, so it must request the
    // next one itself: until 2026-09-24 the replay scene re-dirtied itself
    // every few frames (a diagnostics-driven rule walk) and that kept these
    // frames coming; without it a paused scene renders once and every
    // settle ran out its tick bound. The gate timer kicks the first frame.
    FrameAnimation {
        running: root.gateMode
                 && (root.gateAwaitingReplay || root.gateAwaitingScene
                     || root.gateAwaitingWater || root.gateLodState !== null
                     || root.gateAwaitingEntry)
        onTriggered: root.update()
    }

    // Packaged-launch probe (ROWPLAY_EXIT_AFTER_FRAMES=N, Phase 9): the
    // release bundle has no gate hooks (they are compiled out), so the
    // package scripts start the deployed binary, let the shell render N
    // frames — every Qt framework, QML module and platform plugin the
    // bundle must carry is loaded by then — and require a clean exit. An
    // idle shell renders no frames at all, hence the driver.
    FrameAnimation {
        running: Settings.exitAfterFrames > 0
        onTriggered: if (currentFrame >= Settings.exitAfterFrames) Qt.quit()
    }

    // The release needs frames AND a minimum wall time: under llvmpipe the
    // big rig pack's vertex buffers upload over several slow frames, and a
    // grab before they land renders zero-filled geometry as a crumpled ball
    // around the origin (observed on the row hull while the athlete, whose
    // buffers had landed, rendered fine).
    readonly property int gateSceneMinTicks: 15
    readonly property int gateSceneMaxTicks: 60

    // Low, High, Ultra, then Medium again: every tier change walks that
    // tier's venue variant on first show, synchronously, and logs its
    // inventory.
    function cycleVenueTiers() {
        var tiers = [0, 2, 3, 1]
        for (var i = 0; i < tiers.length; ++i) Replay.setQualityIndex(tiers[i])
    }

    // The water particles' budgets at the tier just set (the gate test
    // holds them to the tier table).
    function logWaterTier(tier) {
        console.log("gate water tier " + tier + ": " + replayScene.gateWaterReport())
    }

    // The water walk: play the replay on to `progress`, then pause and
    // grab that frame as `name` (the walk's timer holds until it is saved).
    // `tag` names the sport in the report's line.
    function gatePlayWaterTo(progress, name, tag) {
        gateWaterTarget = progress
        gateWaterGrab = name
        gateWaterTag = tag
        gateWaterWaits = 0
        gateAwaitingWater = true
        Replay.play()
    }

    // The athlete's levels of detail: on one paused frame, log what each
    // view draws as the scene sets the athletes up and with one of them at
    // full detail (the gate test compares the lines). The walk holds until
    // the states are done.
    property var gateLodStates: []
    property var gateLodState: null
    property int gateLodTarget: 0
    property int gateLodWaits: 0
    function gateLodProbe(sport) {
        if (!replayScene.quick3dFunctional)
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
    // Set up the next state, or restore the scene after the last one.
    function gateLodNext() {
        var next = gateLodStates.length > 0 ? gateLodStates.shift() : null
        gateLodState = next
        replayScene.gateSetCloseup(next ? next.closeup : false)
        replayScene.gateLodDraw(next ? next.athleteFull : false, next ? next.ghostFull : false)
        gateLodTarget = gateRenderedFrames + 3
        gateLodWaits = 0
    }

    // The idle check: hold the walk for eight ticks without asking for a
    // frame. A second after the pause the particle system is gone, and a
    // paused replay then presents nothing.
    function gateHoldIdle() {
        gateIdleTicks = 1
        gateIdleFrom = gateRenderedFrames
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
        gateSceneUnshadowed = name === "replay-row-high"
        gateSceneUninstanced = name === "replay-ski"
        console.log("gate scene: settling", name, "from",
                    gateRenderedFrames, "frames",
                    fresh ? "(scene changed)" : "(same scene)")
    }

    // The detail's Replay reason (#64): whether it shows, whether the button
    // is enabled, and whether the button's accessible description is the
    // reason's text. The gate test reads these lines.
    function logReplayHint(workoutId) {
        var button = detailScreen.replayButton
        var hint = detailScreen.replayHint
        console.log("gate replay hint " + workoutId + ": shown " + hint.visible
                    + ", enabled " + button.enabled
                    + ", described " + (button.Accessible.description.length > 0
                                        && button.Accessible.description === hint.text)
                    + ", text " + hint.text)
    }

    // A twin of the grab just saved (same seek, another lens, light or set
    // of draws): settle again so the change has rendered, then re-enter
    // grabScreen for `twinName`. gateAwaitingScene holds the walk;
    // grabPending releases so the settle branch is reachable on the next
    // ticks.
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

    // Grabs the shell, or `item` (a popup, which lives in the window's
    // overlay, outside the shell).
    function grabScreen(name, item) {
        if (Settings.screenshotDir.length === 0) {
            return
        }
        grabPending = true
        grabWaits = 0
        // ROWPLAY_GATE_GRAB=swap (issue #102): issue the grab from the next
        // presented frame's frameSwapped instead of the gate timer's tick.
        if (Settings.gateGrabOnSwap && !gateSwapGrabNow) {
            gateSwapGrab = { "name": name, "item": item }
            root.update()
            return
        }
        var target = item ? item : shellRoot
        var base = Settings.screenshotDir + "/" + name
        // ROWPLAY_GATE_GRAB=window (issue #102): QQuickWindow::grabWindow
        // renders a frame into the window's own buffer and reads it back,
        // where grabToImage renders the shell again into an offscreen layer.
        // It needs the QtTest helper and grabs the shell only.
        if (Settings.gateGrabWindow && !item && gateKeys.item) {
            console.log("gate screenshot",
                        gateKeys.item.grabWindow(shellRoot, base) ? "saved" : "FAILED",
                        base + ".png")
            root.grabLanded(name, item)
            return
        }
        target.grabToImage(function(result) {
            var path = base + ".png"
            console.log("gate screenshot",
                        result.saveToFile(path) ? "saved" : "FAILED", path)
            // A PPM twin (same callback, same pixels) feeds the gate test's
            // pixel-diversity assertions — uncompressed P6 is trivial to
            // parse without an image crate.
            result.saveToFile(base + ".ppm")
            root.grabLanded(name, item)
        })
    }

    // Issue #102: every replay grab is checked once its files are saved
    // (backend/capture_check.rs). A fully transparent grab, a flat replay
    // view or the previous sport's frame is logged as "gate capture
    // REFUSED" with its likely cause, and the walk exits non-zero at its
    // end. Popups and the 2D screens are not checked.
    function gateCheckCapture(name, item) {
        var scene = detailColumn.children[3]
        if (item || root.screenIndex !== 3 || !scene || !scene.visible)
            return
        var view = scene.mapToItem(shellRoot, 0, 0, scene.width, scene.height)
        console.log("gate capture", Settings.gateCheckCapture(
                        name, Replay.sportIndex, scene.quick3dFunctional,
                        view.x / shellRoot.width, view.y / shellRoot.height,
                        view.width / shellRoot.width, view.height / shellRoot.height))
    }

    // A capture's files are saved: check it, log the rower's blades, then
    // take the twin it asks for (close-up, blade lens, unshadowed,
    // uninstanced, forced shapes) or release the walk.
    function grabLanded(name, item) {
        root.gateCheckCapture(name, item)
        // The rower's blades as rendered in this grab (#129; the gate test
        // checks the roll and, at the phase shots, its state).
        if (name === "replay-row" || name === "replay-ghost"
                || /^phase-row-[a-z]+$/.test(name)) {
            console.log("gate blades " + name + ": "
                        + detailColumn.children[3].gateBladeReport())
        }
        if (root.gateSceneCloseup && name.indexOf("-closeup") < 0) {
            // Same seek, close-up camera.
            root.gateSceneCloseup = false
            replayScene.gateSetCloseup(true)
            root.settleTwin(name + "-closeup")
            return
        }
        if (name.indexOf("-closeup") >= 0) {
            replayScene.gateSetCloseup(false)
        }
        if (root.gateSceneBlades && name.indexOf("-blades") < 0) {
            // Same seek, blade lens.
            root.gateSceneBlades = false
            Replay.setBladeCamera(true)
            root.settleTwin(name.replace("-closeup", "") + "-blades")
            return
        }
        if (name.indexOf("-blades") >= 0) {
            Replay.setBladeCamera(false)
        }
        if (root.gateSceneUnshadowed) {
            // Same frame, the key light's shadow off.
            root.gateSceneUnshadowed = false
            detailColumn.children[3].shadowsSuppressed = true
            root.settleTwin(name + "-unshadowed")
            return
        }
        if (name.indexOf("-unshadowed") >= 0) {
            detailColumn.children[3].shadowsSuppressed = false
        }
        if (root.gateSceneUninstanced) {
            // Same frame, the venue's instanced draws hidden.
            root.gateSceneUninstanced = false
            detailColumn.children[3].venueInstancesSuppressed = true
            root.settleTwin(name + "-uninstanced")
            return
        }
        if (name.indexOf("-uninstanced") >= 0) {
            detailColumn.children[3].venueInstancesSuppressed = false
            // Same frame, the shoulder shapes forced (ADR 0025): Qt must
            // draw the model's last shapes on a primitive past the first.
            Replay.setCorrectiveProbe(true)
            root.settleTwin(name.replace("-uninstanced", "-shapes"))
            return
        }
        if (name.indexOf("-shapes") >= 0) {
            // Where those shapes are on screen, for the gate test.
            console.log("gate shapes region " + name + ": "
                        + detailColumn.children[3].gateShapeRegion(shellRoot))
            Replay.setCorrectiveProbe(false)
        }
        if (name === "replay-ghost") {
            // The shapes forced again on the rower, which is smaller on
            // screen than the skier and draws a coarser level.
            Replay.setCorrectiveProbe(true)
            root.settleTwin(name + "-shapes")
            return
        }
        root.grabPending = false
        // The athlete's levels of detail, on the frames the shapes were
        // just forced on: the SkiErg's, and the rower's with its rival.
        if (name === "replay-ski-shapes")
            root.gateLodProbe("ski")
        if (name === "replay-ghost-shapes")
            root.gateLodProbe("row")
    }

    Timer {
        id: gateTimer
        interval: 300
        repeat: true
        running: root.gateMode
        // A tick that arrives while another is still running is dropped. The key contracts send real key events
        // through QtTest, which process events, and on a slow machine the timer comes due meanwhile: the next step
        // then ran in the middle of a contract (macOS CI: step 7 switched the language to German while step 6's
        // Ctrl+F check still expected the Chinese placeholder). The walk's steps are strictly sequential.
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
        // One step of the walk. The body is the timer's own handler, unchanged.
        function tick() {
            if (root.gateAwaitingReplay || root.gateAwaitingScene
                    || root.gateAwaitingWater) {
                root.update()
            }
            if (root.grabPending) {
                root.grabWaits += 1
                // A replay grab re-renders the 3D scene into the grab layer;
                // on a slow software renderer that pass takes seconds.
                if (root.grabWaits < 40) {
                    return
                }
                console.log("gate screenshot: grab timed out, continuing")
                root.grabPending = false
                root.gateSwapGrab = null
            }
            if (root.gateLodState !== null) {
                replayScene.gateRedraw()
                root.update()
                root.gateLodWaits += 1
                if (root.gateRenderedFrames < root.gateLodTarget
                        && root.gateLodWaits < root.gateSceneMaxTicks)
                    return
                if (root.gateRenderedFrames < root.gateLodTarget) {
                    // No frame of this state was drawn: the counts are an
                    // earlier frame's. Report it and the states not reached
                    // as failed (the gate test rejects them) and restore
                    // the scene.
                    console.log("gate lod " + root.gateLodState.name
                                + ": failed, no frame within "
                                + root.gateSceneMaxTicks + " ticks")
                    for (var i = 0; i < root.gateLodStates.length; ++i)
                        console.log("gate lod " + root.gateLodStates[i].name
                                    + ": failed, not measured after an earlier timeout")
                    root.gateLodStates = []
                    root.gateLodNext()
                    return
                }
                console.log("gate lod " + root.gateLodState.name + ": "
                            + replayScene.gateDrawnVertices())
                root.gateLodNext()
                return
            }
            if (root.gateAwaitingSync) {
                if (Sync.isRunning || Settings.signingOut) {
                    return
                }
                root.gateAwaitingSync = false
            }
            if (root.gateAwaitingBench) {
                var rs = detailColumn.children[3]
                if (rs && !rs.benchCollecting) {
                    root.gateAwaitingBench = false
                } else {
                    return  // still collecting
                }
            }
            if (root.gateAwaitingEntry) {
                if (root.gateRenderedFrames - root.gateEntryFrom >= root.gateEntryFrames) {
                    root.gateAwaitingEntry = false
                } else {
                    root.gateEntryWaits += 1
                    if (root.gateEntryWaits < 200) {
                        return
                    }
                    console.log("gate entry: frames timed out, continuing")
                    root.gateAwaitingEntry = false
                }
            }
            if (root.gateAwaitingWater) {
                root.gateWaterWaits += 1
                if (Replay.playing && root.gateWaterWaits < 200) {
                    return
                }
                if (Replay.playing) {
                    console.log("gate water: the replay never reached its target")
                    Replay.pause()
                }
                root.gateAwaitingWater = false
                console.log("gate water: played to " + Replay.progress.toFixed(5)
                            + " in " + root.gateWaterWaits + " ticks")
            }
            if (root.gateIdleTicks > 0) {
                root.gateIdleTicks += 1
                if (root.gateIdleTicks === 6) {
                    root.gateIdleMark = root.gateRenderedFrames
                }
                if (root.gateIdleTicks < 9) {
                    return
                }
                root.gateIdleTicks = 0
                console.log("gate water idle: "
                            + (root.gateRenderedFrames - root.gateIdleMark)
                            + " frames in three ticks, "
                            + (root.gateIdleMark - root.gateIdleFrom)
                            + " in the five before; " + replayScene.gateWaterReport())
            }
            if (root.gateAwaitingReplay) {
                if (Replay.loadState === "ready") {
                    root.gateAwaitingReplay = false
                } else if (Replay.loadState === "error") {
                    console.log("gate replay error:", Replay.errorText)
                    root.gateAwaitingReplay = false
                } else {
                    root.gateReplayWaits += 1
                    if (root.gateReplayWaits < 60) {
                        return
                    }
                    console.log("gate replay: load timed out, continuing")
                    root.gateAwaitingReplay = false
                }
            }
            if (root.gateAwaitingScene) {
                // Release and grab, but do NOT advance the step this tick:
                // grabScreen's callback renders asynchronously, and the next
                // sport switch must not run before it has — otherwise each
                // capture shows the following sport's palette. The
                // grabPending hold above paces the walk from here.
                root.gateSceneTicks += 1
                if (root.gateRenderedFrames >= root.gateSceneFramesTarget
                        && root.gateSceneTicks >= root.gateSceneTicksNeeded) {
                    root.gateAwaitingScene = false
                    console.log("gate scene: settled", root.gateSceneGrabName,
                                "after", root.gateSceneTicks, "ticks,",
                                root.gateRenderedFrames, "frames")
                    root.grabScreen(root.gateSceneGrabName)
                    return
                }
                root.gateSceneWaits += 1
                if (root.gateSceneWaits < root.gateSceneMaxTicks) {
                    return
                }
                console.log("gate scene: frames never settled, grabbing anyway")
                root.gateAwaitingScene = false
                root.grabScreen(root.gateSceneGrabName)
                return
            }
            // The profile's sequence (ROWPLAY_GATE_PROFILE) is Rust's
            // gate::next_step: full, quick (shell, languages, member check,
            // syncs, the first replay load, then the closing steps from 200
            // on) or captures (start-up, the rower, the phase shots and the
            // strip). -1 ends the walk.
            var finished = root.gateStep
            var next = finished === 0 ? 1 : Settings.gateNextStep(finished)
            if (next < 0) {
                root.gateQuit()
                return
            }
            root.gateStep = next
            // The replay's keys run once, after the first replay's capture
            // (step 54), in the profiles that take it.
            if (finished === 54) root.gateKeyContractReplay()
            if (root.gateStep === 1) {
                console.log("gate profile:", Settings.gateProfile)
                console.log("gate grab path:", (!Settings.gateGrabWindow ? "grabToImage"
                            : gateKeys.item ? "grabWindow"
                            : "grabToImage (grabWindow needs the QtTest helper, ROWPLAY_GATE_KEYS_QML)")
                            + (Settings.gateGrabOnSwap ? ", from the next frameSwapped"
                                                        : ", from the gate timer"))
            }
            console.log("gate step", root.gateStep)
            root.gateFrameMarkStep = root.gateStep
            switch (root.gateStep) {
            case 1:
                root.screenIndex = 0
                console.log("gate i18n en:", Tr.t("nav.dashboard"), "|",
                            Tr.t("workoutList.matching",
                                 { n: Library.filteredCount }),
                            "| uiLanguage:", Qt.uiLanguage)
                root.logGateAppMenu()
                root.checkGateMembers()
                root.logGateAccent()
                root.logGateContrast()
                break
            case 2:
                root.gateCheckTickGuard()
                root.grabScreen("dashboard")
                break
            case 3: root.showSettings(); break
            case 4:
                // The token row's keychain notice follows the keychain
                // (issue #172); the gate test checks the two agree.
                console.log("gate keychain: available", Settings.keychainAvailable,
                            "notice", settingsScreen.keychainNoticeShown)
                root.grabScreen("settings")
                break
            case 5:
                // High before the language switches below, which replace the
                // quality control's translated model: the picker must keep
                // showing the stored tier (#78 review). Restored at step 8.
                root.gateQualityBefore = Settings.qualityIndex
                Settings.setQualityIndex(2)
                Settings.setLanguageIndex(1)   // zh
                break
            case 6:
                console.log("gate i18n zh:", Tr.t("nav.dashboard"))
                root.logGateAppMenu()
                root.gateKeyContractShell()
                break
            case 7: Settings.setLanguageIndex(2); break   // de
            case 8:
                // The quality tiers are worded by the web's keys (#78).
                console.log("gate i18n quality de:", settingsScreen.qualityOptions.join("|"))
                console.log("gate i18n quality selection:", settingsScreen.qualityShownIndex,
                            "stored", Settings.qualityIndex)
                Settings.setQualityIndex(root.gateQualityBefore)
                root.logGateAppMenu()                      // de
                Settings.setLanguageIndex(3)               // es
                break
            case 9:
                root.logGateAppMenu()                      // es
                Settings.setLanguageIndex(4)               // fr
                break
            case 10:
                root.logGateAppMenu()                      // fr
                // The shell contract's second half: a second after the first, when a modal
                // drawer's exit animation is over (200 ms is not enough: it still blocks).
                root.gateKeyContractShortcuts()
                Settings.setLanguageIndex(5)   // ja
                break
            case 11:
                root.logGateAppMenu()                      // ja
                Settings.setLanguageIndex(0)               // en
                break
            case 12:
                // Back in English: qtbase_ja.qm left with the Japanese catalogue.
                root.logGateAppMenu()
                // 1001 is already selected at startup (demo default); pick a
                // different workout so the selection actually changes. The
                // walk is still on the settings screen here, so route to the
                // detail screen too — otherwise the "detail" capture at step
                // 13 shows settings.
                Library.selectWorkout(1003)
                root.screenIndex = 1
                break
            case 13: root.grabScreen("detail"); break
            case 14: Library.setSportFilter(1); break
            case 15: Library.setSearchText("steady"); break
            case 16: Library.setSearchText(""); Library.setSportFilter(0); break
            case 17: Settings.setDistanceUnitIndex(1); break
            case 18: Settings.setDistanceUnitIndex(0); break
            case 19: Settings.setHomeTimezoneIndex(9); break
            case 20: Settings.setHomeTimezoneIndex(0); break
            case 21: Library.clearSelection(); break
            case 22: root.showSettings(); break
            case 23: root.screenIndex = 0; break
            case 24:
                if (Settings.syncMockMode) {
                    // End-to-end worker-thread sync against the deterministic
                    // mock client: demo mode off, start, wait, verify. The
                    // mock mode syncs without a token, so the first sync
                    // leaves cached workouts and no token (issue #188); the
                    // token comes at step 31.
                    Settings.setDemoModeEnabled(false)
                    Sync.refresh()
                }
                break
            case 25:
                if (Settings.syncMockMode) {
                    root.gateAwaitingSync = true
                    Sync.start()          // incremental
                }
                break
            case 26: case 27: case 28: case 29: case 30:
                break   // unreachable while a sync runs
            case 31:
                if (Settings.syncMockMode) {
                    Library.reload()
                    console.log("gate sync:", Sync.statusId,
                                "added", Sync.statusAdded,
                                "skipped", Sync.statusSkipped,
                                "total", Sync.statusTotal,
                                "library", Library.totalCount,
                                Library.isDemoLibrary ? "demo" : "cache")
                    // Cached workouts and no token, as after a keychain that
                    // lost the token (issue #188): Settings still offers to
                    // delete them.
                    console.log("gate cached without token:", "token", Settings.hasToken,
                                "delete offered", settingsScreen.accountDeleteOffered)
                    // The token is for the log out at step 43 to remove; the
                    // mock mode keeps it in memory, never in the keychain.
                    Settings.saveToken("rowplay-gate-token")
                    console.log("gate token:", Settings.hasToken)
                    // Second pass over the now-caught-up library: an
                    // incremental sync must fetch nothing.
                    root.gateAwaitingSync = true
                    Sync.start()
                }
                break
            case 32: case 33: case 34: case 35: case 36: case 37:
                break   // unreachable while a sync runs
            case 38:
                if (Settings.syncMockMode) {
                    Library.reload()
                    console.log("gate resync:", Sync.statusId,
                                "added", Sync.statusAdded,
                                "skipped", Sync.statusSkipped,
                                "library", Library.totalCount)
                    // Full mode re-downloads everything.
                    root.gateAwaitingSync = true
                    Sync.startFull()
                }
                break
            case 39: case 40: case 41: case 42:
                break   // unreachable while a sync runs
            case 43:
                if (Settings.syncMockMode) {
                    Library.reload()
                    console.log("gate full:", Sync.statusId,
                                "added", Sync.statusAdded,
                                "skipped", Sync.statusSkipped,
                                "library", Library.totalCount)
                    // Log out in the middle of a fourth sync (issue #77): the
                    // sync is cancelled, then the cache emptied, then the
                    // token removed; the walk holds until the shell is back
                    // in the signed-out state.
                    Sync.startFull()
                    Settings.setDemoModeEnabled(true)
                    Settings.logOut()
                    console.log("gate logout begins:",
                                "sync", Sync.isRunning ? "running" : "idle",
                                "canSync", Sync.canSync,
                                "signingOut", Settings.signingOut)
                    root.gateAwaitingSync = true
                }
                break
            case 44:
                if (Settings.syncMockMode) {
                    console.log("gate logout:", Settings.statusTextId,
                                "token", Settings.hasToken,
                                "library", Library.totalCount,
                                Library.isDemoLibrary ? "demo" : "cache",
                                "sync", Sync.isRunning ? "running" : "idle",
                                "status", JSON.stringify(Sync.statusId),
                                "total", Sync.statusTotal)
                }
                Library.toggleSort(3)                    // pace ascending
                break
            // The date range through the sidebar's fields: a range typed
            // and committed with Tab (real key events, issue #143), a
            // refused From (marked on that field alone), then cleared.
            case 45:
                if (gateKeys.item) {
                    // The second Tab carries the focus on into the list;
                    // give it back so later captures show no focus ring.
                    const focused = root.activeFocusItem
                    // At large text the sidebar is a modal drawer, and its date fields are
                    // there only while it is open: open it for the typing, close it after.
                    const openedDrawer = root.sidebarInDrawer && !sidebarDrawer.shown
                    if (openedDrawer)
                        sidebarDrawer.open()
                    console.log("gate date range via Tab:",
                                sidebarColumn.typeDateRange(gateKeys.item,
                                                            "2026-05-20", "2026-05-31"))
                    if (openedDrawer)
                        sidebarDrawer.close()
                    if (focused)
                        focused.forceActiveFocus()
                    else
                        root.contentItem.forceActiveFocus()
                } else {
                    console.log("gate date range via Tab: keys unavailable")
                    sidebarColumn.enterDateRange("2026-05-20", "2026-05-31")
                }
                break
            case 46:
                sidebarColumn.enterDateRange("nope", "")
                console.log("gate date range: from",
                            sidebarColumn.dateFromInvalid ? "refused" : "accepted",
                            "to", sidebarColumn.dateToInvalid ? "refused" : "accepted")
                break
            case 47: sidebarColumn.enterDateRange("", ""); break
            case 48: Library.toggleSort(0); Library.selectWorkout(9001); break
            case 49:
                root.logReplayHint(9001)
                root.grabScreen("detail-nostrokes")
                break
            case 50: Library.selectWorkout(1005); break
            case 51:
                root.logReplayHint(1005)
                root.grabScreen("detail-full")
                break
            case 52:                                 // route push + rower
                // Pin the requested tier: the governor otherwise steps an
                // llvmpipe scene down mid-walk, so which venue a capture
                // shows would depend on the machine's speed.
                Replay.setGovernorAuto(false)
                Library.requestReplay(false)
                root.gateAwaitingReplay = true
                break
            case 53: Replay.loadWorkout(1001); break     // rower demo workout
            case 54:
                console.log("gate speed focus:", detailColumn.children[3].gateSpeedFocusTracksSelection())
                root.grabSettledScene("replay-row")
                break
            case 55: Replay.loadWorkout(1003); break     // skierg demo workout
            case 56: root.grabSettledScene("replay-ski"); break
            // Each sport walks its venue at every tier (#121): the draw
            // inventory is checked per variant. The rower's tiers cycle at
            // 62-65; SkiErg's and BikeErg's here, synchronously, before the
            // next load, ending on Medium.
            case 57: root.cycleVenueTiers(); Replay.loadWorkout(1004); break     // bike demo workout
            case 58: root.grabSettledScene("replay-bike"); break
            // Ghost: load workout 1002 as rival alongside the rower (1001).
            case 59: root.cycleVenueTiers(); Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 60: root.grabSettledScene("replay-ghost"); break
            case 61: {
                // The finished race's verdict names the rival session by its
                // date and distance (#79). Seek back before dismissing, so
                // the tier captures below frame the rower where they did.
                const progress = Replay.progress
                Replay.seek(1.0)
                console.log("gate verdict:", replayScene.verdictLine)
                Replay.seek(progress)
                Replay.loadGhost(-1)  // dismiss ghost
                break
            }
            // Tier cycling: exercise all four quality tiers on the rower scene
            // so the gate can assert texture set counts per tier.
            // Each tier also logs the water particles' budgets (Blender
            // Phase 7): the tier settings reach the scene with the call.
            case 62: Replay.setQualityIndex(0); root.logWaterTier("low"); break  // Low
            // High casts shadows: the shadow check's pair (the grab and its
            // twin with the key light's shadow off).
            case 63: Replay.setQualityIndex(2); root.logWaterTier("high"); root.grabSettledScene("replay-row-high"); break
            case 64: Replay.setQualityIndex(3); root.logWaterTier("ultra"); break  // Ultra
            case 65: Replay.setQualityIndex(1); root.logWaterTier("medium"); break  // back to Medium
            // The water walk (Blender Phase 7, gate::WATER_STEPS): the rower
            // and a rival play through a catch into the drive, so both
            // wakes are laid and the blades burst and mist, and the frame
            // the replay pauses on is grabbed. The fractions are the phase
            // shots' (steps 68 and 69). The particles are random on the
            // wall clock, so this capture is not compared pixel for pixel.
            case 110:
                Replay.loadGhost(1002)
                Replay.seek(0.4990)
                root.gatePlayWaterTo(0.50091, "water-row-middrive", "")
                break
            // A second after the pause the particle system is unloaded, and
            // the paused replay presents no more frames.
            case 111: root.gateHoldIdle(); break
            // The same paused frame without the particles: the twin the gate
            // test measures the effects against.
            case 112: root.grabScreen("water-row-middrive-off"); break
            // The SkiErg: a snow trail behind the skier and a burst at each
            // pole basket at the plant, with no mist. The plant is the
            // phase shots' catch (step 73); the replay pauses 0.15 s after
            // it, with the burst in the air.
            case 113: Replay.loadGhost(-1); Replay.loadWorkout(1003); break
            case 114:
                Replay.seek(0.5000)
                root.gatePlayWaterTo(0.50137, "water-ski-plant", " ski")
                break
            // Phase shots (ROWPLAY_PHASE_SHOTS=1): stroke-phase captures
            // per sport with the ghost loaded — the T8 visual baseline.
            // Fractions below are deterministic mid-workout stroke phases
            // computed from the demo timelines (see the phase-scan notes in
            // the Phase 7 tasks); each seek-then-settle lands the same
            // frame on every run.
            // Reached only with ROWPLAY_PHASE_SHOTS (gate::next_step).
            case 66:
                break
            case 67: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 68: Replay.seek(0.49995); root.grabSettledScene("phase-row-catch"); break
            case 69: Replay.seek(0.50091); root.grabSettledScene("phase-row-middrive"); break
            case 70: Replay.seek(0.50187); root.grabSettledScene("phase-row-finish"); break
            case 71: Replay.seek(0.50343); root.grabSettledScene("phase-row-midrecovery"); break
            case 72: Replay.loadWorkout(1003); Replay.loadGhost(1008); break
            case 73: Replay.seek(0.50073); root.grabSettledScene("phase-ski-catch"); break
            case 74: Replay.seek(0.50201); root.grabSettledScene("phase-ski-middrive"); break
            case 75: Replay.seek(0.49710); root.grabSettledScene("phase-ski-finish"); break
            case 76: Replay.seek(0.50500); root.grabSettledScene("phase-ski-midrecovery"); break
            // Temporary step-529 strip: Replay.loadWorkout(1003)
            // "1000m SkiErg" 2026-05-21. Do not Library.selectWorkout —
            // that leaves the 3D replay for the detail-chart screen.
            // Dismiss the SkiErg ghost from case 72. Close-up camera
            // (SkiErg: surged chest, stand-off from the aim, CLOSEUP_DISTANCE
            // 2.4 m — the tightest framing the app has). Pose via
            // Replay.setGuardCycleStep so frame `stepN` is guard step N
            // (fallback 30 spm, metres = N·3) — the strip must show the
            // guard's own sample, and live 1003 (41 spm / drive_frac 0.46)
            // puts the same cycle_frac's discontinuity at step 522.
            case 77:
                Replay.loadGhost(-1)
                Replay.loadWorkout(1003)
                replayScene.gateSetCloseup(true)
                root.step529Cursor = 520
                break
            case 78:
                if (root.step529Cursor > 540) {
                    Replay.setGuardCycleStep(-1)
                    replayScene.gateSetCloseup(false)
                    break
                }
                Replay.setGuardCycleStep(root.step529Cursor)
                root.grabSettledScene("step" + root.step529Cursor)
                root.step529Cursor += 1
                root.gateStep = 77
                break
            case 79: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 80: Replay.seek(0.49937); root.grabSettledScene("phase-bike-catch"); break
            case 81: Replay.seek(0.50001); root.grabSettledScene("phase-bike-middrive"); break
            case 82: Replay.seek(0.49960); root.grabSettledScene("phase-bike-finish"); break
            case 83: Replay.seek(0.50025); root.grabSettledScene("phase-bike-midrecovery"); break
            case 84: Replay.setQualityIndex(1); Replay.loadGhost(-1); Library.closeReplay(); Library.clearSelection(); break
            // Bench mode (ROWPLAY_REPLAY_BENCH=1): measure 600 frames per
            // sport × tier on hardware GL. Runs after the normal gate.
            // Reached only with ROWPLAY_REPLAY_BENCH (gate::next_step).
            case 85:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                root.gateAwaitingReplay = true
                break
            // Bench with ghost: load the ghost one step before each sport's
            // measurement so the doubled geometry is settled by the time the
            // 60-frame warmup starts.
            // RowErg × 4 tiers
            case 86: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 87: Replay.setQualityIndex(0); Replay.play(); root.benchRun("row-low"); break
            case 88: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("row-medium"); break
            case 89: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("row-high"); break
            case 90: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("row-ultra"); break
            // SkiErg × 4 tiers
            case 91: Replay.loadWorkout(1003); Replay.loadGhost(1008); break
            case 92: Replay.setQualityIndex(0); Replay.play(); root.benchRun("ski-low"); break
            case 93: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("ski-medium"); break
            case 94: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("ski-high"); break
            case 95: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("ski-ultra"); break
            // BikeErg × 4 tiers
            case 96: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 97: Replay.setQualityIndex(0); Replay.play(); root.benchRun("bike-low"); break
            case 98: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("bike-medium"); break
            case 99: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("bike-high"); break
            case 100: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("bike-ultra"); break
            case 101: Replay.setQualityIndex(1); Library.closeReplay(); Library.clearSelection(); break
            // The entry profile (issue #67): select a workout, press Replay
            // and hold for the route's first frames, close it; 302 goes back
            // to 299 (then 300) while Settings.gateEntryWorkouts has more.
            case 300:
                // ROWPLAY_GATE_ENTRY naming no sport leaves nothing to open,
                // and selecting `undefined` would time the wrong workout.
                if (Settings.gateEntryWorkouts.length === 0) {
                    console.log("gate entry: ROWPLAY_GATE_ENTRY names no workout (row, ski, bike)")
                    gateTimer.running = false
                    Qt.exit(1)
                    break
                }
                Library.selectWorkout(Settings.gateEntryWorkouts[root.gateEntryCursor])
                break
            case 301:
                root.gateEntryFrom = root.gateRenderedFrames
                root.gateEntryWaits = 0
                Library.requestReplay(false)
                root.gateAwaitingEntry = true
                break
            case 302:
                Library.closeReplay()
                root.gateEntryCursor += 1
                if (root.gateEntryCursor < Settings.gateEntryWorkouts.length)
                    root.gateStep = 299
                break
            // The shell's platform layer (ADR 0013), after the main walk:
            // the application menu, the sidebar toggle, the About dialog and
            // the sort menu are opened once each for the runtime-error scan,
            // and each one's access keys are pressed once it has been open
            // for a step (ADR 0019).
            case 200:
                root.screenIndex = 0
                root.gateAccessKeyFocus = root.activeFocusItem
                appMenu.open()
                break
            case 201: root.gateAccessKeysAppMenu(); appMenu.close(); root.toggleSidebar(); break
            case 202: root.grabScreen("sidebar-hidden"); break
            case 203:
                root.toggleSidebar()
                root.gateAccessKeyFocus = root.activeFocusItem
                aboutDialog.open()
                break
            case 204:
                // The log folder the About dialog opens (issue #172): the
                // gate test checks it is ROWPLAY_DATA_DIR's.
                console.log("gate about: log folder", logFolderButton.visible,
                            Settings.logFolderUrl)
                root.gateAccessKeysDialog("About dialog", aboutDialog, aboutCues, "common.dismiss",
                                          aboutDialog.standardButton(Dialog.Ok))
                aboutDialog.close()
                sidebarColumn.showSortMenu(true)
                break
            case 205: root.gateAccessKeysSortMenu(); sidebarColumn.showSortMenu(false); break
            // Settings opened over a replay: the replay closes on the way
            // in, Back returns to the workout, and Replay opens again (the
            // gate test asserts both lines).
            case 206:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                root.gateReplayWaits = 0
                root.gateAwaitingReplay = true
                break
            case 207: root.showSettings(); break
            case 208:
                // Back is Alt+Left (StandardKey.Back on Linux and Windows),
                // sent as a real key event; the handler is called only where
                // the helper is unavailable or the window is not active (no
                // window manager: shortcuts do not fire).
                if (gateKeys.item && root.active) {
                    const back = gateKeys.item.chord(backShortcut.portableText)
                    gateKeys.item.press(back.key, back.modifiers)
                } else {
                    root.goBack()
                }
                console.log("gate settings over the replay: screen", root.screenIndex,
                            Library.isReplayPresented ? "presented" : "closed")
                Library.requestReplay(false)
                console.log("gate replay reopened: screen", root.screenIndex,
                            "block", Library.replayBlockReason)
                root.gateReplayWaits = 0
                root.gateAwaitingReplay = true
                break
            case 209:
                // Escape closes the replay route (a real key event).
                if (gateKeys.item && root.active && Library.isReplayPresented) {
                    gateKeys.item.press(Qt.Key_Escape)
                    root.gateKey("Esc closes the replay", !Library.isReplayPresented,
                                 "replay still presented")
                }
                Library.closeReplay()
                Library.clearSelection()
                break
            // The logout dialog (demo mode never shows the button); held
            // open for one extra tick so a screen capture can see it.
            case 210:
                root.showSettings()
                detailColumn.children[2].showLogoutDialog(true)
                console.log("gate: logout dialog open")
                break
            case 211: break
            case 212: {
                // Cancel is pressed, never Log out: that deletes the cached workouts and replay
                // data and then the stored token (issue #77), which can be the OS keychain's real
                // one where the gate runs on a developer's machine.
                const settingsScreen = detailColumn.children[2]
                root.gateAccessKeysDialog("logout dialog", settingsScreen.logoutDialog,
                                          settingsScreen.logoutCues, "workoutList.compareCancel",
                                          settingsScreen.logoutDialog.standardButton(Dialog.Cancel))
                settingsScreen.showLogoutDialog(false)
                root.screenIndex = 0
                break
            }
            // The width classes (Theme.widthClass), at widths that scale
            // with the text like the breakpoints: a medium window with its
            // drawer, which a chosen workout closes, then the compact one
            // (the list's page, settings, the dashboard and the replay HUD
            // in two rows), then the full layout again.
            case 213: root.width = Theme.px(720); break
            case 214: root.grabScreen("dashboard-medium"); break
            case 215: root.toggleSidebar(); break
            case 216: root.grabScreen("drawer-medium", sidebarDrawer.contentItem.parent); break
            case 217:
                sidebarColumn.choose(1005)
                console.log("gate width classes: medium", root.widthClass,
                            "drawer", sidebarDrawer.opened ? "open" : "closed",
                            "screen", root.screenIndex)
                break
            case 218: root.width = Theme.px(480); break
            case 219: root.grabScreen("detail-compact"); break
            case 220: root.toggleSidebar(); break
            case 221: root.grabScreen("sidebar-compact", sidebarDrawer.contentItem.parent); break
            case 222: root.showSettings(); break
            case 223: root.grabScreen("settings-compact"); break
            case 224: root.showDashboard(); break
            case 225: root.grabScreen("dashboard-compact"); break
            case 226:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                root.gateReplayWaits = 0
                root.gateAwaitingReplay = true
                break
            case 227: root.grabScreen("replay-compact"); break
            case 228:
                console.log("gate width classes: compact", root.widthClass,
                            "drawer", sidebarDrawer.opened ? "open" : "closed",
                            "screen", root.screenIndex)
                Library.closeReplay()
                Library.clearSelection()
                // Full width, scaled like the breakpoints: large where the
                // screen allows (step 229 checks expanded or wider).
                root.width = Theme.px(1200)
                break
            // Expanded or wider, not "large": a real window cannot always
            // reach the large class (the Windows runner's desktop is about
            // 1024 px wide), and the sidebar sits beside the content from
            // expanded up.
            case 229:
                console.log("gate width classes: full",
                            root.widthClass >= Theme.widthExpanded ? "expanded or wider"
                                                                   : root.widthClass,
                            "sidebar", sidebarColumn.parent === drawerHost ? "in the drawer"
                                                                             : "beside the content")
                break
            // Settings: the timezone list filtered as typed.
            case 230:
                root.showSettings()
                console.log("gate timezone filter: york keeps",
                            detailColumn.children[2].filterTimezones("york"),
                            "of", Settings.timezoneLabels.length + 1)
                break
            case 231:
                detailColumn.children[2].filterTimezones("")
                root.screenIndex = 0
                if (!Settings.gateQuick) Library.selectWorkout(1004)
                break
            // The localized gap must fit together with all four gauges at the
            // compact width. Check every locale after live retranslation.
            case 232:
                Library.requestReplay(false)
                root.gateAwaitingReplay = true
                root.width = Theme.px(480)
                break
            case 233:
                Replay.loadWorkout(1004)
                Replay.loadGhost(1016)
                Replay.seek(0.5) // four gauges and a longer real gap (shorter rival)
                break
            case 234: case 236: case 238: case 240: case 242: case 244:
                // Exercise live QML translation without Settings' library
                // reload, which closes the replay route.
                Qt.uiLanguage = ["en", "zh", "de", "es", "fr", "ja"][(root.gateStep - 234) / 2]
                break
            case 235: case 237: case 239: case 241: case 243: case 245:
                console.log("gate compact gap:", Qt.uiLanguage, "fits",
                            detailColumn.children[3].gateGapLayoutFits())
                root.grabSettledScene("replay-gap-compact-" + Qt.uiLanguage)
                break
            case 246:
                Qt.uiLanguage = Settings.languageCode
                Library.closeReplay()
                root.width = 1200
                break
            default:
                root.gateQuit()
            }
        }
    }
}
