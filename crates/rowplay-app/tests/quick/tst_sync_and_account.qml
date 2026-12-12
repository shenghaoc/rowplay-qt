// SPDX-License-Identifier: GPL-3.0-or-later
// The sync and the account against the real `Settings`, `Sync`, `Library`
// and `Live` singletons, with their services in memory and the mock sync
// client (tests/quick.rs): the sync runs on its worker thread and writes
// to the in-memory cache, and nothing reaches the network or the keychain.
// The connections are the ones `Main.qml` makes.
import QtQuick
import QtTest
import RowPlay

Item {
    id: root
    width: 800
    height: 1200

    SettingsScreen {
        id: screen
        width: root.width
        height: root.height
    }

    Connections {
        target: Settings
        function onSettingsChanged() {
            Sync.refresh()
            Library.reload()
        }
        function onAccountDataCleared() {
            Sync.resetForSignOut()
            Live.resetForSignOut()
            Library.resetForSignOut()
        }
    }
    Connections {
        target: Sync
        function onLibraryRefreshRequested() { Library.reload() }
    }

    TestCase {
        name: "SyncAndAccount"
        when: windowShown

        // A sync of the mock logbook, run on the worker thread to its end.
        function sync(full) {
            if (full)
                Sync.startFull()
            else
                Sync.start()
            tryCompare(Sync, "isRunning", false, 20000)
            Library.reload()
        }

        // The signed-out state: demo data, no token, an empty cache.
        function signOut() {
            Settings.setDemoModeEnabled(true)
            Settings.logOut()
            tryCompare(Settings, "signingOut", false, 20000)
            compare(Sync.isRunning, false)
        }

        function initTestCase() {
            verify(Settings.syncMockMode, "the QML tests must sync with the mock client")
        }

        function init() {
            // A QML error in the settings screen fails the test.
            failOnWarning(/Error/)
            Settings.setDemoModeEnabled(false)
            compare(Library.isDemoLibrary, false)
            compare(Library.totalCount, 0)
        }

        function cleanup() {
            signOut()
        }

        // Issue #188: a sync without a token, as when the keychain lost it,
        // saves every workout, and Settings still offers to delete them.
        function test_first_sync_saves_every_workout() {
            sync(false)
            compare(Sync.statusId, "sync.done")
            compare(Sync.statusAdded, 17)
            compare(Library.totalCount, 17)
            compare(Library.isDemoLibrary, false)
            compare(Settings.hasToken, false)
            compare(screen.accountDeleteOffered, true)
        }

        // An incremental sync over an unchanged library fetches no detail;
        // a full sync ignores the cache.
        function test_resync_skips_and_full_sync_downloads() {
            sync(false)
            sync(false)
            compare(Sync.statusId, "sync.incrementalDone")
            compare(Sync.statusAdded, 0)
            compare(Sync.statusSkipped, 17)
            sync(true)
            compare(Sync.statusId, "sync.done")
            compare(Sync.statusAdded, 17)
            compare(Sync.statusSkipped, 0)
        }

        // Issue #77: a log out during a sync cancels it, empties the cache
        // and its sync checkpoint, and removes the token, without a restart.
        function test_log_out_during_a_sync() {
            sync(false)
            Settings.saveToken("rowplay-test-token")
            compare(Settings.hasToken, true)
            Sync.startFull()
            Settings.setDemoModeEnabled(true)
            Settings.logOut()
            compare(Sync.isRunning, true)
            compare(Sync.canSync, false)
            compare(Settings.signingOut, true)
            tryCompare(Settings, "signingOut", false, 20000)
            tryCompare(Sync, "isRunning", false, 20000)
            compare(Settings.statusTextId, "settings.deleteDone")
            compare(Settings.hasToken, false)
            compare(Library.isDemoLibrary, true)
            compare(Library.totalCount, 17)
            compare(Sync.statusId, "")
            compare(Sync.statusTotal, 0)
            // The cache is empty, and the next sync downloads every workout
            // again: the log out removed the sync checkpoint too.
            Settings.setDemoModeEnabled(false)
            compare(Library.totalCount, 0)
            sync(false)
            compare(Sync.statusId, "sync.done")
            compare(Sync.statusAdded, 17)
        }
    }
}
