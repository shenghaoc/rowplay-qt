// SPDX-License-Identifier: GPL-3.0-or-later
// A mock sync through the real `Sync` and `Settings` singletons into a
// SQLite file, then a log out (tests/sqlite_sync.rs). `SqliteFile` reads
// the file through its own connection. The connections are the ones
// `Main.qml` makes.
import QtQuick
import QtTest
import RowPlay
import RowPlayTest

Item {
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
        name: "SyncIntoSqlite"

        function test_sync_writes_the_file_and_log_out_empties_it() {
            failOnWarning(/Error/)
            verify(Settings.syncMockMode, "the sync must use the mock client")
            Settings.setDemoModeEnabled(false)
            compare(SqliteFile.workouts(), 0)
            Sync.start()
            tryCompare(Sync, "isRunning", false, 20000)
            compare(Sync.statusId, "sync.done")
            compare(SqliteFile.workouts(), 17)
            compare(SqliteFile.fullySynced(), true)

            Settings.saveToken("rowplay-test-token")
            Settings.logOut()
            tryCompare(Settings, "signingOut", false, 20000)
            compare(Settings.statusTextId, "settings.deleteDone")
            compare(Settings.hasToken, false)
            compare(SqliteFile.workouts(), 0)
            compare(SqliteFile.fullySynced(), false)
            compare(Library.totalCount, 0)
        }
    }
}
