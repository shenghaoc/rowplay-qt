// SPDX-License-Identifier: GPL-3.0-or-later
// The application shell (ADR 0013): the split view, the toolbar, the screen routes and the empty state. The
// platform layer is also here: the `StandardKey` shortcuts, the native macOS
// menu bar or the toolbar's menu button, and the sidebar toggle.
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
    // The compact layout is correct down to 480 px, scaled with the text. The
    // height keeps space for the replay scene above its HUD.
    minimumWidth: Math.max(Theme.px(480), toolbarMinimumWidth)
    minimumHeight: 480
    title: "rowplay"

    // Below expanded, the sidebar is in a drawer: a modal overlay at medium,
    // the list's own page at compact.
    readonly property int widthClass: Theme.widthClass(width)
    readonly property bool sidebarInDrawer: widthClass < Theme.widthExpanded
    readonly property bool compactLayout: widthClass === Theme.widthCompact

    // The narrowest toolbar that shows all its controls. It is also the content
    // column's minimum, which stops a dragged sidebar.
    readonly property real toolbarMinimumWidth: 4 * Theme.spacingLarge
                                                + drawerButton.implicitWidth
                                                + sportFilter.implicitWidth
                                                + trailingButtons.implicitWidth

    // 0 = dashboard, 1 = workout detail, 2 = settings, 3 = replay.
    property int screenIndex: 0
    // The platform layer's only branch.
    readonly property bool isMac: Qt.platform.os === "osx" || Qt.platform.os === "macos"
    // At the expanded width class. Below it, the toggle opens and closes the
    // drawer.
    property bool sidebarShown: true
    // The runtime-error gate (`ROWPLAY_SMOKE_GATE=1`).
    readonly property bool gateMode: Settings.gateMode
    property int gateStep: 0
    // The stored replay quality before the gate's language steps set High.
    property int gateQualityBefore: 1

    // `QQmlApplicationEngine` reloads the catalogue when `Qt.uiLanguage`
    // changes. `Qt` is a JS global, thus a `Binding` cannot target it.
    Component.onCompleted: {
        Qt.uiLanguage = Settings.languageCode
        // The scheme pin (`ROWPLAY_FORCE_COLOR_SCHEME`) also sets Qt's colour
        // scheme, thus the system palette follows it on macOS and Windows.
        if (Settings.colorSchemeOverride === "dark") {
            Qt.styleHints.colorScheme = Qt.Dark
        } else if (Settings.colorSchemeOverride === "light") {
            Qt.styleHints.colorScheme = Qt.Light
        }
        // The `Library` selects the demo's default workout before
        // `onSelectionChanged` below connects, thus give it to `Detail` here.
        Detail.selectWorkout(Library.selectedWorkoutId)
        screenIndex = Library.selectedWorkoutId === -1 ? 0 : 1
        placeSidebar()
    }


    // Close the replay before the route changes. If not, the `Library` refuses
    // to open it again.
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

    // `StandardKey.Back`: one level up.
    function goBack() {
        if (screenIndex === 3) {
            Library.closeReplay()
        } else if (screenIndex === 2) {
            toggleSettings()
        } else if (screenIndex === 1) {
            showDashboard()
        }
    }

    // `fromKeyboard`: the list takes the focus when the drawer opens. After a
    // click it does not, thus it shows no focus ring.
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

    // `StandardKey.Find`.
    function focusSearch() {
        if (sidebarInDrawer) {
            sidebarDrawer.open()
        } else {
            sidebarShown = true
        }
        sidebarColumn.focusSearch()
    }

    // One sidebar moves between the split view and the drawer, thus it keeps
    // its search text, date range and scroll position.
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
    // Between medium and compact the drawer changes its form, thus an open
    // drawer closes.
    onCompactLayoutChanged: sidebarDrawer.close()

    // All content is in one QML item, because `ApplicationWindow`'s C++
    // `contentItem` cannot do `grabToImage`. Thus the toolbar is not the
    // window's `header`. The item has the window colour, because an item grab
    // has no window background.
    Rectangle {
        id: shellRoot
        anchors.fill: parent
        color: Theme.windowBackground

        SplitView {
            id: splitView
            anchors.fill: parent

            // The containment mask makes the hairline's drag area wider.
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

            // Below the expanded width class the sidebar is in the drawer
            // (`placeSidebar`).
            SidebarPanel {
                id: sidebarColumn
                visible: root.sidebarInDrawer
                         || (root.sidebarShown && root.screenIndex !== 3)
                inDrawer: root.sidebarInDrawer
                SplitView.preferredWidth: Theme.px(320)
                SplitView.minimumWidth: Theme.px(260)
                SplitView.maximumWidth: Theme.px(480)
                // A workout chosen in the drawer closes the drawer. It also
                // replaces settings, which the drawer covered.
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

            ColumnLayout {
                SplitView.fillWidth: true
                SplitView.minimumWidth: root.toolbarMinimumWidth
                spacing: 0

                ToolBar {
                    id: toolbar
                    Layout.fillWidth: true
                    Layout.preferredHeight: Theme.toolbarHeight

                    readonly property bool replayShown: root.screenIndex === 3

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

                    RowLayout {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: Theme.spacingMedium
                        anchors.rightMargin: Theme.spacingMedium
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.spacingSmall
                        visible: toolbar.replayShown

                        // "Back" (`common.back`), because it returns to the
                        // workout, not the dashboard (tracked in #65).
                        CommandButton {
                            id: closeReplayButton
                            glyph: "chevron.left"
                            text: Tr.t("common.back")
                            shortcutText: Tr.keys(escapeShortcut)
                            onClicked: Library.closeReplay()
                        }
                        Label {
                            Layout.fillWidth: true
                            // The guard prevents the title of a different
                            // workout. The gate walk loads demo workouts
                            // directly into `Replay`.
                            text: Replay.workoutId === Library.selectedWorkoutId
                                  ? Detail.workoutType : ""
                            font: Theme.bodyEmphasized
                            color: Theme.textPrimary
                            elide: Text.ElideRight
                            Accessible.name: text
                        }
                    }

                    // The sport filter, the platform's pop-up button (ADR
                    // 0015). It is centred between the leading and trailing
                    // buttons, and as wide as its widest sport.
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

                            // The application menu of Windows and Linux. Each
                            // item has an access key (`Tr.m`, ADR 0019), which
                            // the open menu takes without Alt.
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

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Theme.ruleWidth
                    color: Theme.separator
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    StackLayout {
                        id: detailColumn
                        anchors.fill: parent
                        currentIndex: root.screenIndex

                        DashboardScreen {}

                        DetailScreen { id: detailScreen }

                        // No dismiss button (ADR 0013): Back, Escape and the
                        // toolbar's settings toggle close it.
                        SettingsScreen { id: settingsScreen }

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
                                    // The ghost's date follows the language and
                                    // time zone.
                                    Replay.refreshStrings()
                                }
                            }
                        }
                    }

                    // The empty state. It replaces only the content area.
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

    // The sidebar's drawer. At medium it is a modal overlay. At compact it is
    // the list's page below the toolbar. There it is not modal and has no close
    // policy, because Qt blocks all window shortcuts outside such a popup
    // (`QQuickShortcutContext`). The drawer button, the sidebar toggle and the
    // Escape shortcut below close it.
    Drawer {
        id: sidebarDrawer
        /// The drawer's target state: true when it starts to open, false when
        /// it starts to close. `visible` stays true during the exit transition.
        property bool shown: false
        onAboutToShow: shown = true
        onAboutToHide: shown = false

        edge: Qt.LeftEdge
        y: root.compactLayout ? Theme.toolbarHeight + Theme.ruleWidth : 0
        width: root.compactLayout ? root.width
                                  : Math.min(sidebarColumn.SplitView.preferredWidth,
                                             root.width - Theme.px(56))
        height: root.height - y
        // No drag from the window's edge, because a drag there is for the
        // window frame. The drawer stays interactive, because Qt 6.11 does not
        // close a non-interactive popup on Escape or on a click outside
        // (docs/qt-bridges-notes.md).
        dragMargin: 0
        // Reduce motion makes the transitions immediate.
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

            // The modal drawer blocks the shell's shortcuts. Thus the sidebar
            // toggle and Find are here also.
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
    // The sidebar fills the drawer. In the split view, `SplitView` sets its
    // size.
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

    // About, with the log folder (tracked in #172).
    Dialog {
        id: aboutDialog
        anchors.centerIn: parent
        width: Math.min(root.width - 2 * Theme.spacingXxxLarge, Theme.px(400))
        title: root.title
        modal: true
        // "Dismiss", with an access key on Windows and Linux (ADR 0019).
        standardButtons: Dialog.Ok
        /// True when no file manager opened the log folder.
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

            // The path is also shown and selectable, for when no file manager
            // opens. Hidden when the app has no log file.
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

    // The native macOS menu bar. The items have menu-item roles, thus Qt puts
    // them in the application menu and sets their titles from its
    // `MAC_APPLICATION_MENU` strings, not from `text`
    // (crates/rowplay-app/src/macos_app_menu.rs). `Qt.labs.platform` has a
    // native menu bar only on macOS, and reports an error on the other
    // platforms.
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

    // The replay-entry trace (`ROWPLAY_REPLAY_TRACE`): log points on the
    // trace's clock (`backend::trace`). Rust traces the press and the load, and
    // ReplayScene.qml traces the scene. Signals from the render thread arrive
    // queued, on the GUI thread.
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
        // After a log out, each singleton with account data returns to the
        // signed-out state. Do not call a slot of `Settings` here (the
        // re-entrancy rule of its signals).
        function onAccountDataCleared() {
            Sync.resetForSignOut()
            Live.resetForSignOut()
            Replay.unload()
            Library.resetForSignOut()
        }
    }
    // The sync worker requests a reload during the sync, thus new rows show
    // before it ends.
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

    // The gate's keyboard: a helper out of this module
    // (tests/qml/GateKeys.qml), loaded only when the gate test names it. Thus
    // the app's QML does not import QtTest.
    Loader {
        id: gateKeys
        active: root.gateMode && Settings.gateKeysUrl !== ""
        source: Settings.gateKeysUrl
    }

    // A fallback for the worker thread's cross-thread events: while a sync
    // runs, a timer also drains the event pump (docs/qt-bridges-notes.md).
    Timer {
        interval: 50
        repeat: true
        running: Sync.isRunning
        onTriggered: Sync.pumpEvents()
    }
    // The same for live-mode polls.
    Timer {
        interval: 50
        repeat: true
        running: Live.polling
        onTriggered: Live.pumpEvents()
    }
    // The same for the log-out worker.
    Timer {
        interval: 50
        repeat: true
        running: Settings.signingOut
        onTriggered: Settings.pumpEvents()
    }
    // The view-model decides when a poll is due. This timer only asks.
    Timer {
        interval: 1000
        repeat: true
        running: Live.enabled
        triggeredOnStart: true
        onTriggered: Live.tick()
    }

    // The keyboard (ADR 0013): `StandardKey` where Qt defines one, thus each OS
    // gets its own chord (docs/qt-bridges-notes.md). A custom chord never
    // replaces the platform's Quit or Close.

    Shortcut {
        id: dashboardShortcut
        sequences: ["Ctrl+1", "Meta+1"]
        onActivated: root.showDashboard()
    }
    Shortcut {
        id: preferencesShortcut
        sequences: [StandardKey.Preferences]
        // On macOS, the application menu's Preferences item owns ⌘,.
        enabled: !root.isMac
        onActivated: root.showSettings()
    }
    // Qt maps Preferences on macOS and KDE only. The other desktops get Ctrl+,.
    Shortcut {
        id: preferencesFallback
        sequence: "Ctrl+,"
        enabled: !root.isMac && preferencesShortcut.nativeText.length === 0
        onActivated: root.showSettings()
    }
    Shortcut {
        id: quitShortcut
        // Linux: Ctrl+Q. macOS: the application menu's Quit item owns ⌘Q.
        // Windows has no Quit chord.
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
        // (Alt+Left, ⌘[ on macOS). Windows also lists Backspace, which the text
        // fields use.
        sequence: StandardKey.Back
        onActivated: root.goBack()
    }
    Shortcut {
        id: sidebarShortcut
        // F9 on Windows and Linux, Ctrl+Cmd+S on macOS (Qt's "Ctrl" is Command
        // and "Meta" is Control there). Off during the replay.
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
                    + encodeURIComponent(closeReplayButton.shortcutText) + " | "
                    + encodeURIComponent(escapeShortcut.nativeText))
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
        const item = root.activeFocusItem
        return item && item.placeholderText !== undefined ? item.placeholderText : ""
    }

    /// True when no control has keyboard focus: the window's root item (parent
    /// null) or the content item has it.
    function gateFocusIsBase(item) {
        return !item || item === root.contentItem || item.parent === null
    }

    /// Puts keyboard focus back where a contract found it, and returns true if
    /// it is there. If no control had focus, the function clears the focus up
    /// the scope chain until the window's root item has it.
    /// `forceActiveFocus()` on the root does nothing while a list view has
    /// focus.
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

        keys.press(Qt.Key_F, Qt.ControlModifier)
        root.gateKey("Ctrl+F focuses the search field", root.gateFocusedField() === search,
                     "focus is on '" + root.gateFocusedField() + "'")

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
        // Tab out of each field commits it, and the range resets the list model
        // from a focus-out handler.
        keys.tab()
        keys.tab()
        root.gateKey("Tab out of both date fields resets the list without aborting",
                     Library.filteredCount === Library.totalCount,
                     "rows " + Library.filteredCount + " of " + Library.totalCount)

        // Ctrl+F opened the modal drawer, which holds the keyboard until Escape
        // closes it.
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

        // Read the platform's chords from the shortcuts. Use the portable text,
        // because Qt translates the native text into the UI language.
        const refresh = keys.chord(refreshShortcut.portableText)
        const back = keys.chord(backShortcut.portableText)
        const sidebarChord = keys.chord(sidebarShortcut.portableText)
        console.log("gate keys: chords: refresh", refresh.text, "| back", back.text, "| sidebar", sidebarChord.text)

        let reloads = 0
        const counted = function() { ++reloads }
        Library.libraryChanged.connect(counted)
        keys.press(refresh.key, refresh.modifiers)
        Library.libraryChanged.disconnect(counted)
        root.gateKey("the Refresh chord reloads the library", reloads >= 1,
                     refresh.text + ": libraryChanged fired " + reloads + " times")

        keys.press(Qt.Key_Escape)
        root.gateKey("Esc leaves the settings", root.screenIndex !== 2, "screen " + root.screenIndex)
        // On macOS the application menu owns the Preferences chord and the
        // shortcut is disabled, thus the walk opens the settings directly.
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
        // The checked speed chip has keyboard focus and uses Space and the
        // arrows. Give the focus to the window, and restore it at the end.
        root.contentItem.forceActiveFocus()

        keys.press(Qt.Key_Space)
        root.gateKey("Space toggles play and pause", Replay.playing !== playing,
                     "playing " + Replay.playing)
        keys.press(Qt.Key_Space)
        root.gateKey("Space toggles it back", Replay.playing === playing, "playing " + Replay.playing)

        // Seek while paused, thus playback adds nothing.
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
        if (!gateKeys.item || !root.active) {
            console.log("gate keys: window not active, access-key contract skipped (" + context + ")")
            return false
        }
        return true
    }

    /// The application menu: the letter of each item triggers it. Then the
    /// shell and the focus return to their initial state.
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
            // Open the menu again for each letter, as in
            // `gateAccessKeysSortMenu`.
            appMenu.close()
            appMenu.open()
            gateKeys.item.press(root.gateAccessKey(item.text))
            item.triggered.disconnect(count)
            // About opens its dialog. Close it here, because the walk opens it
            // in its own steps.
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

    /// The sort menu: the letter of each field sorts by it. Then the sort order
    /// and the focus return.
    function gateAccessKeysSortMenu() {
        if (!root.gateAccessKeysCanRun("the sort menu")) {
            return
        }
        const field = Library.sortFieldIndex
        const ascending = Library.sortAscending
        const count = sidebarColumn.sortMenuItems().length
        for (let i = 0; i < count; ++i) {
            // Open the menu again for each letter. A dialog that ends its exit
            // transition (FluentWinUI3, 167 ms) gives focus back to the window,
            // and the menu loses its letters
            // (`QQuickPopupPrivate::finalizeExitTransition`).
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

    /// An open dialog: Alt shows the access keys of its buttons, and Alt plus
    /// the letter of `button` (named `key`) clicks it.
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

    /// Ends the walk with the platform's Quit chord if there is one and the
    /// window is active. If not, the walk exits directly. If the chord does not
    /// quit in 3 s, the walk exits with 1.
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

    /// Tests the tick guard of `gateTimer` from a step: a tick during a step
    /// must not move the walk.
    function gateCheckTickGuard() {
        const step = root.gateStep
        gateTimer.triggered()
        console.log("gate tick re-entrancy:", root.gateStep === step ? "ok" : "FAILED step " + step + " -> " + root.gateStep)
    }

    // The runtime-error gate: it walks the screens and the six languages, and
    // saves a PNG of each screen when `ROWPLAY_SMOKE_SCREENSHOT_DIR` is set.
    // `grabToImage` renders when its callback runs, thus the walk waits for
    // each grab. The wait has a bound, for platforms that give no frames
    // (offscreen).
    property bool grabPending: false
    property int grabWaits: 0
    // Bench mode: the gate waits while the `ReplayScene` collects 600 frames.
    property bool gateAwaitingBench: false
    function benchRun(label) {
        // The `ReplayScene` is the fourth child of `detailColumn`.
        var replayScene = detailColumn.children[3]
        if (replayScene && replayScene.benchStart) {
            replayScene.benchStart(label)
            root.gateAwaitingBench = true
        }
    }

    // True after a gate step starts a sync. The walk waits until the worker is
    // idle, thus the next step reports final counts.
    property bool gateAwaitingSync: false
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
    // The idle check: the ticks held without a frame request (0 when not
    // holding), and the frame counts at its start and after five ticks.
    property int gateIdleTicks: 0
    property int gateIdleFrom: 0
    property int gateIdleMark: 0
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
    onFrameSwapped: {
        if (!root.gateMode) return
        root.gateRenderedFrames += 1
        if (root.gateFrameMarkStep > 0) {
            console.log("gate frame after step", root.gateFrameMarkStep)
            root.gateFrameMarkStep = 0
        }
        // The water walk pauses and grabs on the frame that gets to its target,
        // not on the next tick.
        if (root.gateAwaitingWater && Replay.playing
                && Replay.progress >= root.gateWaterTarget) {
            Replay.pause()
            console.log("gate water walk" + root.gateWaterTag + ": "
                        + replayScene.gateWaterReport())
            // The mist is on only while the blades are below the water plane.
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
    // The shadow check (`assert_shadows`): the rower's High-tier frame again
    // with the key light's shadow off.
    property bool gateSceneUnshadowed: false
    // The venue draw check: the SkiErg frame again with the instanced draws
    // hidden. An instancing assigned at run time can draw nothing, thus the
    // gate tests the pixels.
    property bool gateSceneUninstanced: false

    // An idle scene renders one frame for each change, and mesh-buffer uploads
    // continue only on rendered frames. Thus this animation requests frames
    // while a replay wait is active. A `FrameAnimation` must request the next
    // frame itself.
    FrameAnimation {
        running: root.gateMode
                 && (root.gateAwaitingReplay || root.gateAwaitingScene
                     || root.gateAwaitingWater || root.gateLodState !== null
                     || root.gateAwaitingEntry)
        onTriggered: root.update()
    }

    // The packaged-launch probe (`ROWPLAY_EXIT_AFTER_FRAMES=N`): the package
    // scripts start the release binary, which has no gate hooks. It renders N
    // frames, which loads each Qt module and plugin of the bundle, and quits.
    // An idle shell renders no frames, thus this animation drives them.
    FrameAnimation {
        running: Settings.exitAfterFrames > 0
        onTriggered: if (currentFrame >= Settings.exitAfterFrames) Qt.quit()
    }

    // A settle needs frames and a minimum time. In llvmpipe the vertex buffers
    // upload during many slow frames, and an early grab renders zero-filled
    // geometry.
    readonly property int gateSceneMinTicks: 15
    readonly property int gateSceneMaxTicks: 60

    // Low, High, Ultra, then Medium. On its first show, each tier walks its
    // venue variant synchronously and logs its inventory.
    function cycleVenueTiers() {
        var tiers = [0, 2, 3, 1]
        for (var i = 0; i < tiers.length; ++i) Replay.setQualityIndex(tiers[i])
    }

    // Logs the budgets of the water particles at the tier.
    function logWaterTier(tier) {
        console.log("gate water tier " + tier + ": " + replayScene.gateWaterReport())
    }

    // Plays the replay to `progress`, then pauses and grabs that frame as
    // `name`. `tag` names the sport in the log.
    function gatePlayWaterTo(progress, name, tag) {
        gateWaterTarget = progress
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
    // Sets up the next state, or restores the scene after the last state.
    function gateLodNext() {
        var next = gateLodStates.length > 0 ? gateLodStates.shift() : null
        gateLodState = next
        replayScene.gateSetCloseup(next ? next.closeup : false)
        replayScene.gateLodDraw(next ? next.athleteFull : false, next ? next.ghostFull : false)
        gateLodTarget = gateRenderedFrames + 3
        gateLodWaits = 0
    }

    // Holds the walk for 8 ticks without a frame request. A paused replay must
    // present no frames after the particle system is unloaded.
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

    // Logs the Replay hint of the detail screen for the gate test.
    function logReplayHint(workoutId) {
        var button = detailScreen.replayButton
        var hint = detailScreen.replayHint
        console.log("gate replay hint " + workoutId + ": shown " + hint.visible
                    + ", enabled " + button.enabled
                    + ", described " + (button.Accessible.description.length > 0
                                        && button.Accessible.description === hint.text)
                    + ", text " + hint.text)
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
            root.update()
            return
        }
        var target = item ? item : shellRoot
        var base = Settings.screenshotDir + "/" + name
        // `ROWPLAY_GATE_GRAB=window` (tracked in #102):
        // `QQuickWindow::grabWindow` reads the window's own buffer. It must
        // have the QtTest helper, and grabs only the shell.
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
            // A PPM twin for the pixel assertions of the gate test. P6 is easy
            // to parse without an image crate.
            result.saveToFile(base + ".ppm")
            root.grabLanded(name, item)
        })
    }

    // Does a check of each saved replay grab (backend/capture_check.rs, tracked
    // in #102). A transparent grab, a flat view or the frame of the sport
    // before logs "gate capture REFUSED", and the walk exits with an error.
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

    // The capture is saved. Take the next twin (close-up, blade camera,
    // unshadowed, uninstanced, forced shapes) or release the walk.
    function grabLanded(name, item) {
        root.gateCheckCapture(name, item)
        if (name === "replay-row" || name === "replay-ghost"
                || /^phase-row-[a-z]+$/.test(name)) {
            console.log("gate blades " + name + ": "
                        + detailColumn.children[3].gateBladeReport())
        }
        if (root.gateSceneCloseup && name.indexOf("-closeup") < 0) {
            root.gateSceneCloseup = false
            replayScene.gateSetCloseup(true)
            root.settleTwin(name + "-closeup")
            return
        }
        if (name.indexOf("-closeup") >= 0) {
            replayScene.gateSetCloseup(false)
        }
        if (root.gateSceneBlades && name.indexOf("-blades") < 0) {
            root.gateSceneBlades = false
            Replay.setBladeCamera(true)
            root.settleTwin(name.replace("-closeup", "") + "-blades")
            return
        }
        if (name.indexOf("-blades") >= 0) {
            Replay.setBladeCamera(false)
        }
        if (root.gateSceneUnshadowed) {
            root.gateSceneUnshadowed = false
            detailColumn.children[3].shadowsSuppressed = true
            root.settleTwin(name + "-unshadowed")
            return
        }
        if (name.indexOf("-unshadowed") >= 0) {
            detailColumn.children[3].shadowsSuppressed = false
        }
        if (root.gateSceneUninstanced) {
            root.gateSceneUninstanced = false
            detailColumn.children[3].venueInstancesSuppressed = true
            root.settleTwin(name + "-uninstanced")
            return
        }
        if (name.indexOf("-uninstanced") >= 0) {
            detailColumn.children[3].venueInstancesSuppressed = false
            // The same frame with the shoulder shapes forced (ADR 0025): Qt
            // must draw the model's last shapes on a primitive after the first.
            Replay.setCorrectiveProbe(true)
            root.settleTwin(name.replace("-uninstanced", "-shapes"))
            return
        }
        if (name.indexOf("-shapes") >= 0) {
            // The screen region of those shapes, for the gate test.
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
            if (root.gateAwaitingReplay || root.gateAwaitingScene
                    || root.gateAwaitingWater) {
                root.update()
            }
            if (root.grabPending) {
                root.grabWaits += 1
                // A replay grab renders the 3D scene again, which takes seconds
                // on a software renderer.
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
                // Do not go to the next step in this tick. The grab renders
                // asynchronously, and the next sport switch must not run before
                // it.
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
            // `gate::next_step` in Rust gives the step sequence of the profile
            // (`ROWPLAY_GATE_PROFILE`): full, quick or captures. -1 ends the
            // walk.
            var finished = root.gateStep
            var next = finished === 0 ? 1 : Settings.gateNextStep(finished)
            if (next < 0) {
                root.gateQuit()
                return
            }
            root.gateStep = next
            // The replay's keys run one time, after the capture of the first
            // replay.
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
                // The keychain notice must agree with the keychain (tracked in
                // #172).
                console.log("gate keychain: available", Settings.keychainAvailable,
                            "notice", settingsScreen.keychainNoticeShown)
                root.grabScreen("settings")
                break
            case 5:
                // The language switches replace the model of the quality
                // control. The picker must continue to show the stored tier.
                // Step 8 restores the value.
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
                // The second half of the shell contract, 1 s after the first. A
                // modal drawer's exit animation still blocks after 200 ms.
                root.gateKeyContractShortcuts()
                Settings.setLanguageIndex(5)   // ja
                break
            case 11:
                root.logGateAppMenu()                      // ja
                Settings.setLanguageIndex(0)               // en
                break
            case 12:
                // English again: qtbase_ja.qm is unloaded with the Japanese
                // catalogue.
                root.logGateAppMenu()
                // The demo default already selects 1001. Also route to the
                // detail screen, because the walk is on the settings screen.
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
                    // A sync on the worker thread with the mock client. The
                    // mock mode syncs without a token, thus cached workouts
                    // exist with no token until step 31.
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
                    // With cached workouts and no token, `Settings` must still
                    // offer to delete them.
                    console.log("gate cached without token:", "token", Settings.hasToken,
                                "delete offered", settingsScreen.accountDeleteOffered)
                    // The mock mode keeps the token in memory, not in the
                    // keychain.
                    Settings.saveToken("rowplay-gate-token")
                    console.log("gate token:", Settings.hasToken)
                    // A second incremental sync of the up-to-date library must
                    // fetch nothing.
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
                    // Full mode downloads all workouts again.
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
                    // Log out during a fourth sync. The walk waits until the
                    // shell is in the signed-out state.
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
            // The date range: typed and committed with Tab, a refused From
            // value, then cleared.
            case 45:
                if (gateKeys.item) {
                    // The second Tab moves the focus into the list. Restore the
                    // focus, thus later captures show no focus ring.
                    const focused = root.activeFocusItem
                    // At large text the sidebar is a modal drawer, and its date
                    // fields exist only while it is open. Open it for the
                    // typing, then close it.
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
                // Pin the requested tier. If not, the governor steps an
                // llvmpipe scene down during the walk, and the venue of a
                // capture depends on the machine's speed.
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
            // Each sport walks its venue at each tier, for the draw inventory.
            // The rower's tiers cycle at steps 62 to 65.
            case 57: root.cycleVenueTiers(); Replay.loadWorkout(1004); break     // bike demo workout
            case 58: root.grabSettledScene("replay-bike"); break
            // The ghost: workout 1002 as the rival of the rower (1001).
            case 59: root.cycleVenueTiers(); Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 60: root.grabSettledScene("replay-ghost"); break
            case 61: {
                // The verdict of the completed race names the rival session by
                // its date and distance. Seek back after, thus the tier
                // captures below keep their frame.
                const progress = Replay.progress
                Replay.seek(1.0)
                console.log("gate verdict:", replayScene.verdictLine)
                Replay.seek(progress)
                Replay.loadGhost(-1)  // dismiss ghost
                break
            }
            // The four quality tiers on the rower scene, for the texture-set
            // counts and the water budgets.
            case 62: Replay.setQualityIndex(0); root.logWaterTier("low"); break  // Low
            // High casts shadows: the grab and its twin for the shadow check.
            case 63: Replay.setQualityIndex(2); root.logWaterTier("high"); root.grabSettledScene("replay-row-high"); break
            case 64: Replay.setQualityIndex(3); root.logWaterTier("ultra"); break  // Ultra
            case 65: Replay.setQualityIndex(1); root.logWaterTier("medium"); break  // back to Medium
            // The water walk (`gate::WATER_STEPS`): the rower and a rival play
            // through a catch into the drive, and the gate grabs the frame
            // where the replay pauses. The particles are random, thus the gate
            // does not compare this capture pixel for pixel.
            case 110:
                Replay.loadGhost(1002)
                Replay.seek(0.4990)
                root.gatePlayWaterTo(0.50091, "water-row-middrive", "")
                break
            case 111: root.gateHoldIdle(); break
            // The same paused frame without the particles.
            case 112: root.grabScreen("water-row-middrive-off"); break
            // The SkiErg: a snow trail and a burst at each pole basket. The
            // replay pauses 0.15 s after the plant.
            case 113: Replay.loadGhost(-1); Replay.loadWorkout(1003); break
            case 114:
                Replay.seek(0.5000)
                root.gatePlayWaterTo(0.50137, "water-ski-plant", " ski")
                break
            // The phase shots (`ROWPLAY_PHASE_SHOTS=1`): captures of the stroke
            // phases of each sport, with the ghost. The fractions are stroke
            // phases in the demo timelines.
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
            case 79: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 80: Replay.seek(0.49937); root.grabSettledScene("phase-bike-catch"); break
            case 81: Replay.seek(0.50001); root.grabSettledScene("phase-bike-middrive"); break
            case 82: Replay.seek(0.49960); root.grabSettledScene("phase-bike-finish"); break
            case 83: Replay.seek(0.50025); root.grabSettledScene("phase-bike-midrecovery"); break
            case 84: Replay.setQualityIndex(1); Replay.loadGhost(-1); Library.closeReplay(); Library.clearSelection(); break
            // Bench mode (`ROWPLAY_REPLAY_BENCH=1`): 600 frames for each sport
            // and tier.
            case 85:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                root.gateAwaitingReplay = true
                break
            // Load the ghost one step before each measurement, thus the
            // geometry is settled at the warm-up.
            //
            // RowErg, four tiers.
            case 86: Replay.loadWorkout(1001); Replay.loadGhost(1002); break
            case 87: Replay.setQualityIndex(0); Replay.play(); root.benchRun("row-low"); break
            case 88: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("row-medium"); break
            case 89: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("row-high"); break
            case 90: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("row-ultra"); break
            // SkiErg, four tiers.
            case 91: Replay.loadWorkout(1003); Replay.loadGhost(1008); break
            case 92: Replay.setQualityIndex(0); Replay.play(); root.benchRun("ski-low"); break
            case 93: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("ski-medium"); break
            case 94: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("ski-high"); break
            case 95: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("ski-ultra"); break
            // BikeErg, four tiers.
            case 96: Replay.loadWorkout(1004); Replay.loadGhost(1016); break
            case 97: Replay.setQualityIndex(0); Replay.play(); root.benchRun("bike-low"); break
            case 98: Replay.seek(0); Replay.setQualityIndex(1); Replay.play(); root.benchRun("bike-medium"); break
            case 99: Replay.seek(0); Replay.setQualityIndex(2); Replay.play(); root.benchRun("bike-high"); break
            case 100: Replay.seek(0); Replay.setQualityIndex(3); Replay.play(); root.benchRun("bike-ultra"); break
            case 101: Replay.setQualityIndex(1); Library.closeReplay(); Library.clearSelection(); break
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
            // The shell's platform layer: the application menu, the sidebar
            // toggle, the About dialog and the sort menu each open one time.
            // After one step, the walk presses its access keys (ADR 0019).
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
                // The gate test makes sure that the log folder is in
                // `ROWPLAY_DATA_DIR`.
                console.log("gate about: log folder", logFolderButton.visible,
                            Settings.logFolderUrl)
                root.gateAccessKeysDialog("About dialog", aboutDialog, aboutCues, "common.dismiss",
                                          aboutDialog.standardButton(Dialog.Ok))
                aboutDialog.close()
                sidebarColumn.showSortMenu(true)
                break
            case 205: root.gateAccessKeysSortMenu(); sidebarColumn.showSortMenu(false); break
            // Settings opened above a replay: the replay closes, Back returns
            // to the workout, and Replay opens again.
            case 206:
                Library.selectWorkout(1001)
                Library.requestReplay(false)
                root.gateReplayWaits = 0
                root.gateAwaitingReplay = true
                break
            case 207: root.showSettings(); break
            case 208:
                // Back as a real key event. Without the helper or an active
                // window, call the handler.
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
                // Escape closes the replay route.
                if (gateKeys.item && root.active && Library.isReplayPresented) {
                    gateKeys.item.press(Qt.Key_Escape)
                    root.gateKey("Esc closes the replay", !Library.isReplayPresented,
                                 "replay still presented")
                }
                Library.closeReplay()
                Library.clearSelection()
                break
            // The logout dialog. It stays open for one more tick, for a screen
            // capture.
            case 210:
                root.showSettings()
                detailColumn.children[2].showLogoutDialog(true)
                console.log("gate: logout dialog open")
                break
            case 211: break
            case 212: {
                // Press Cancel, not Log out, which deletes the cache and the
                // stored token. That can be a developer's real token.
                const settingsScreen = detailColumn.children[2]
                root.gateAccessKeysDialog("logout dialog", settingsScreen.logoutDialog,
                                          settingsScreen.logoutCues, "workoutList.compareCancel",
                                          settingsScreen.logoutDialog.standardButton(Dialog.Cancel))
                settingsScreen.showLogoutDialog(false)
                root.screenIndex = 0
                break
            }
            // The width classes, at widths that scale with the text: medium
            // with its drawer, compact, then the full layout.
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
                root.width = Theme.px(1200)
                break
            // Expanded or wider: a real window cannot always get to the large
            // class (the Windows runner's desktop is approximately 1024 px
            // wide).
            case 229:
                console.log("gate width classes: full",
                            root.widthClass >= Theme.widthExpanded ? "expanded or wider"
                                                                   : root.widthClass,
                            "sidebar", sidebarColumn.parent === drawerHost ? "in the drawer"
                                                                             : "beside the content")
                break
            // Settings: the typed text filters the timezone list.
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
            // The localized gap must fit with the four gauges at the compact
            // width, in each locale.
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
                // Live QML translation without the library reload of
                // `Settings`, which closes the replay route.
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
