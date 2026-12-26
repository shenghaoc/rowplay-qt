// SPDX-License-Identifier: GPL-3.0-or-later
// The application shell (ADR 0013): the split view, the toolbar, the screen routes and the empty state. The
// platform layer is also here: the `StandardKey` shortcuts, the native macOS
// menu bar or the toolbar's menu button, and the sidebar toggle.
pragma ComponentBehavior: Bound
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

    // `QQmlApplicationEngine` reloads the catalogue when `Qt.uiLanguage`
    // changes. `Qt` is a JS global, thus a `Binding` cannot target it.
    Component.onCompleted: {
        Qt.uiLanguage = Settings.languageCode
        // The scheme pin (`ROWPLAY_FORCE_COLOR_SCHEME`) also sets Qt's colour
        // scheme, thus the system palette follows it on macOS and Windows.
        if (Settings.colorSchemeOverride === "dark") {
            Application.styleHints.colorScheme = Qt.Dark
        } else if (Settings.colorSchemeOverride === "light") {
            Application.styleHints.colorScheme = Qt.Light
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
                        text: qsTrId("dashboard.sectionWorkoutsEyebrow")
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
                        // workout, and `replay.back` of the web names the
                        // dashboard.
                        CommandButton {
                            id: closeReplayButton
                            glyph: "chevron.left"
                            text: qsTrId("common.back")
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
                        model: [qsTrId("dashboard.all")].concat(Library.sportNames)
                        currentIndex: Library.sportFilterIndex
                        onActivated: function(index) {
                            Library.setSportFilter(index)
                        }
                        Accessible.name: qsTrId("workoutList.filtersTitle")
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
                            text: qsTrId("pwa.reload")
                            shortcutText: Tr.keys(refreshShortcut)
                            enabled: !Sync.isRunning
                            onClicked: Library.reload()
                        }

                        CommandButton {
                            glyph: "sliders"
                            text: qsTrId("settings.title")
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
                            text: qsTrId("nav.menuOpen")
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
                                    Accessible.name: qsTrId("nav.dashboard")
                                    onTriggered: root.showDashboard()
                                }
                                MenuItem {
                                    id: searchItem
                                    text: Tr.m("workoutList.search")
                                    Accessible.name: qsTrId("workoutList.search")
                                    enabled: findShortcut.enabled
                                    onTriggered: root.focusSearch()
                                }
                                MenuItem {
                                    id: reloadItem
                                    text: Tr.m("pwa.reload")
                                    Accessible.name: qsTrId("pwa.reload")
                                    enabled: !Sync.isRunning
                                    onTriggered: Library.reload()
                                }
                                MenuSeparator {}
                                MenuItem {
                                    id: settingsItem
                                    text: Tr.m("settings.title")
                                    Accessible.name: qsTrId("settings.title")
                                    onTriggered: root.showSettings()
                                }
                                MenuItem {
                                    id: aboutItem
                                    text: Tr.m("nav.about").arg(root.title)
                                    Accessible.name: qsTrId("nav.about").arg(root.title)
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
                                    text: qsTrId("landing.title1")
                                    font: Theme.pageTitle
                                    color: Theme.textPrimary
                                    wrapMode: Text.WordWrap
                                    horizontalAlignment: Text.AlignHCenter
                                    Accessible.name: text
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: qsTrId("landing.lead")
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
                                    text: qsTrId("landing.exploreDemo")
                                    highlighted: true
                                    Accessible.name: text
                                    onClicked: Settings.setDemoModeEnabled(true)
                                }
                                Button {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: qsTrId("landing.connect")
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

    // About, with the log folder.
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
                text: qsTrId("common.tagline")
                font: Theme.body
                color: Theme.textPrimary
                wrapMode: Text.WordWrap
                Accessible.name: text
            }
            Label {
                Layout.fillWidth: true
                text: qsTrId("settings.appVersion").arg(Settings.appVersion)
                font: Theme.subheadline
                color: Theme.textSecondary
                Accessible.name: text
            }
            Label {
                Layout.fillWidth: true
                text: qsTrId("common.notAffiliated")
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
                    text: qsTrId("about.openLogFolder")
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
                    text: qsTrId("about.logFolderFailed")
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
                    text: qsTrId("settings.title")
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

    // The runtime-error gate (`ROWPLAY_SMOKE_GATE=1`): the walk is in
    // GateHarness.qml. This loader names the file by its URL, not as a type,
    // and only in gate mode, thus a normal start does not load, compile or
    // create it. The walk reaches the shell through `shell` and the items
    // below through `ui`.
    Loader {
        id: gateHarness
        active: Settings.gateMode
        Component.onCompleted: {
            if (!Settings.gateMode) {
                return
            }
            setSource(Qt.resolvedUrl("GateHarness.qml"), {
                shell: root,
                ui: {
                    shellRoot: shellRoot,
                    sidebarColumn: sidebarColumn,
                    closeReplayButton: closeReplayButton,
                    appMenu: appMenu,
                    dashboardItem: dashboardItem,
                    searchItem: searchItem,
                    reloadItem: reloadItem,
                    settingsItem: settingsItem,
                    aboutItem: aboutItem,
                    replayScene: replayScene,
                    settingsScreen: settingsScreen,
                    sidebarDrawer: sidebarDrawer,
                    drawerHost: drawerHost,
                    aboutDialog: aboutDialog,
                    aboutCues: aboutCues,
                    logFolderButton: logFolderButton,
                    preferencesShortcut: preferencesShortcut,
                    preferencesFallback: preferencesFallback,
                    quitShortcut: quitShortcut,
                    refreshShortcut: refreshShortcut,
                    backShortcut: backShortcut,
                    sidebarShortcut: sidebarShortcut,
                    escapeShortcut: escapeShortcut
                }
            })
        }
    }

    // The packaged-launch probe (`ROWPLAY_EXIT_AFTER_FRAMES=N`): the package
    // scripts start the release binary, which has no gate hooks. It renders N
    // frames, which loads each Qt module and plugin of the bundle, and quits.
    // An idle shell renders no frames, thus this animation drives them.
    FrameAnimation {
        running: Settings.exitAfterFrames > 0
        onTriggered: if (currentFrame >= Settings.exitAfterFrames) Qt.quit()
    }
}
