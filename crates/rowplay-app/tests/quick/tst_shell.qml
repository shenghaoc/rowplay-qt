// SPDX-License-Identifier: GPL-3.0-or-later
// The application window against the real singletons, with the demo library
// in memory (tests/quick.rs).
import QtQuick
import QtTest
import RowPlay

Item {
    id: root

    Component {
        id: windowComponent
        Main {}
    }

    TestCase {
        name: "Shell"
        when: windowShown

        property var shell: null

        function initTestCase() {
            Settings.setDemoModeEnabled(true)
            shell = windowComponent.createObject(root)
            verify(shell, "no window")
        }

        function cleanupTestCase() {
            shell.destroy()
        }

        function init() {
            failOnWarning(/Error/)
        }

        function test_the_dashboard_button_opens_the_dashboard_data() {
            return [
                { tag: "from a workout", screen: 1 },
                { tag: "from settings", screen: 2 },
                { tag: "from the dashboard", screen: 0 }
            ]
        }
        function test_the_dashboard_button_opens_the_dashboard(data) {
            shell.showDashboard()
            if (data.screen > 0)
                Library.selectWorkout(1001)
            if (data.screen === 2)
                shell.showSettings()
            compare(shell.screenIndex, data.screen)
            compare(shell.dashboardButton.checked, data.screen === 0)
            mouseClick(shell.dashboardButton)
            compare(shell.screenIndex, 0)
            compare(Library.selectedWorkoutId, -1)
            compare(shell.dashboardButton.checked, true)
        }
    }
}
