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

        // The first Switch under `item` with the accessible name `name`.
        function findSwitch(item, name) {
            for (let i = 0; i < item.children.length; ++i) {
                const child = item.children[i]
                if (child instanceof Switch && child.Accessible.name === name)
                    return child
                const found = findSwitch(child, name)
                if (found)
                    return found
            }
            return null
        }

        function test_quality_picker_shows_the_four_tiers() {
            compare(screen.qualityOptions.length, 4)
            compare(screen.qualityOptions[0], Tr.t("replay.qualityLow"))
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
            const demoSwitch = findSwitch(screen, Tr.t("settings.demoMode"))
            verify(demoSwitch, "no demo-mode switch")
            const before = Settings.demoModeEnabled
            mouseClick(demoSwitch)
            compare(changedSpy.count, 1)
            compare(Settings.demoModeEnabled, !before)
            compare(demoSwitch.checked, !before)
            if (Settings.demoModeEnabled)
                compare(screen.syncStatusText, Tr.t("settings.syncDemo"))
            mouseClick(demoSwitch)
            compare(Settings.demoModeEnabled, before)
        }

        function test_no_account_actions_without_a_token() {
            compare(Settings.hasToken, false)
            compare(screen.accountDeleteOffered, false)
            compare(screen.keychainNoticeShown, false)
            compare(screen.tokenStatusText, "")
        }
    }
}
