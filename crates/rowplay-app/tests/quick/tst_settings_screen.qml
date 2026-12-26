// SPDX-License-Identifier: GPL-3.0-or-later
// The settings screen against the real `Settings`, `Sync`, `Library` and
// `Live` singletons, with their services in memory (tests/quick.rs).
import QtQuick
import QtQuick.Controls
import QtTest
import RowPlay

// The screen is a child of this item: a `TestCase` is not visible, and a
// click on an item that is not visible does nothing.
Item {
    id: root
    width: 800
    height: 1200

    Component {
        id: screenComponent
        SettingsScreen {
            width: root.width
            height: root.height
        }
    }

    SignalSpy {
        id: changedSpy
        target: Settings
        signalName: "settingsChanged"
    }

    TestCase {
        id: testCase
        name: "SettingsScreen"
        when: windowShown

        property var screen: null

        function init() {
            // A QML error in the screen fails the test.
            failOnWarning(/Error/)
            screen = createTemporaryObject(screenComponent, root)
            verify(screen)
            changedSpy.clear()
        }

        function test_quality_picker_shows_the_four_tiers() {
            compare(screen.qualityOptions.length, 4)
            compare(screen.qualityOptions[0], qsTrId("replay.qualityLow"))
            compare(screen.qualityShownIndex, Settings.qualityIndex)
        }

        function test_quality_picker_follows_the_backend() {
            const stored = Settings.qualityIndex
            Settings.setQualityIndex(3)
            compare(changedSpy.count, 1)
            tryCompare(screen, "qualityShownIndex", 3)
            Settings.setQualityIndex(stored)
            compare(screen.qualityShownIndex, stored)
        }

        function test_demo_switch_click_reaches_rust() {
            const demoSwitch = findNamed(screen, Switch, qsTrId("settings.demoMode"))
            verify(demoSwitch, "no demo-mode switch")
            const before = Settings.demoModeEnabled
            mouseClick(demoSwitch)
            compare(changedSpy.count, 1)
            compare(Settings.demoModeEnabled, !before)
            compare(demoSwitch.checked, !before)
            if (Settings.demoModeEnabled)
                compare(screen.syncStatusText, qsTrId("settings.syncDemo"))
            mouseClick(demoSwitch)
            compare(Settings.demoModeEnabled, before)
        }

        // The first item under `item` of `type` with the accessible name
        // `name`.
        function findNamed(item, type, name) {
            for (let i = 0; i < item.children.length; ++i) {
                const child = item.children[i]
                if (child instanceof type && child.Accessible.name === name)
                    return child
                const found = findNamed(child, type, name)
                if (found)
                    return found
            }
            return null
        }

        function test_distance_unit_follows_the_backend() {
            const unitCombo = findNamed(screen, ComboBox, qsTrId("workoutList.sortDistance"))
            verify(unitCombo, "no distance unit picker")
            const stored = Settings.distanceUnitIndex
            Settings.setDistanceUnitIndex(1)
            compare(changedSpy.count, 1)
            compare(unitCombo.currentIndex, 1)
            Settings.setDistanceUnitIndex(stored)
            compare(unitCombo.currentIndex, stored)
        }

        function test_home_timezone_follows_the_backend() {
            const timezoneCombo = findNamed(screen, ComboBox, qsTrId("settings.timezoneLabel"))
            verify(timezoneCombo, "no timezone picker")
            const stored = Settings.homeTimezoneIndex
            Settings.setHomeTimezoneIndex(9)
            compare(changedSpy.count, 1)
            compare(timezoneCombo.homeIndex, 9)
            compare(timezoneCombo.displayText, Settings.timezoneLabels[8])
            Settings.setHomeTimezoneIndex(stored)
            compare(timezoneCombo.homeIndex, stored)
        }

        // The filter keeps New York alone for "york", of the UTC default and
        // every zone; clearing it keeps nothing filtered.
        function test_timezone_filter_keeps_new_york_for_york() {
            compare(Settings.timezoneLabels.length + 1, 48)
            compare(screen.filterTimezones("york"), 1)
            compare(screen.filterTimezones(""), 0)
        }

        function test_no_account_actions_without_a_token() {
            compare(Settings.hasToken, false)
            compare(screen.accountDeleteOffered, false)
            compare(screen.keychainNoticeShown, false)
            compare(screen.tokenNoteText,
                    qsTrId("token.introBefore") + qsTrId("token.introLink")
                    + qsTrId("token.introAfterKeychain"))
            compare(screen.tokenStatusText, "")
        }
    }
}
