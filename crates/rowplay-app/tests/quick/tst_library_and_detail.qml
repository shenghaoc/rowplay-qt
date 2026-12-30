// SPDX-License-Identifier: GPL-3.0-or-later
// The sidebar and the detail screen against the real `Library`, `Detail`
// and `Settings` singletons, with the demo library in memory
// (tests/quick.rs). The connections are the ones `Main.qml` makes.
import QtQuick
import QtTest
import RowPlay

Item {
    id: root
    width: 1200
    height: 900

    SidebarPanel {
        id: sidebar
        width: 320
        height: root.height
    }

    DetailScreen {
        id: detail
        x: 320
        width: root.width - 320
        height: root.height
    }

    Connections {
        target: Library
        function onSelectionChanged() { Detail.selectWorkout(Library.selectedWorkoutId) }
        function onLibraryChanged() { Detail.refresh() }
    }
    Connections {
        target: Settings
        function onSettingsChanged() { Library.reload() }
    }

    // Every row of the library, for the checks of one row's day section.
    Instantiator {
        id: rows
        model: Library
        delegate: QtObject {
            required property int workout_id
            required property string section_text
            required property string time_text
        }

        function rowOf(workoutId) {
            for (let i = 0; i < count; ++i) {
                if (objectAt(i).workout_id === workoutId)
                    return objectAt(i)
            }
            return null
        }
    }

    SignalSpy {
        id: detailSpy
        target: Detail
        signalName: "detailChanged"
    }

    TestCase {
        name: "LibraryAndDetail"
        when: windowShown

        function initTestCase() {
            Settings.setDemoModeEnabled(true)
            verify(Library.isDemoLibrary, "no demo library")
            verify(Library.totalCount > 0)
        }

        function init() {
            // A QML error in the sidebar or the detail screen fails the test.
            failOnWarning(/Error/)
            Library.selectWorkout(1001)
            detailSpy.clear()
        }

        function cleanup() {
            Library.setSportFilter(0)
            Library.setSearchText("")
            sidebar.enterDateRange("", "")
            Settings.setDistanceUnitIndex(0)
            Settings.setHomeTimezoneIndex(0)
        }

        function test_sport_filter_and_search_narrow_the_list() {
            const total = Library.filteredCount
            Library.setSportFilter(1)
            const rows = Library.filteredCount
            verify(rows > 0 && rows < total, "rower filter keeps " + rows + " of " + total)
            Library.setSportFilter(0)
            // The search matches the comments: one demo workout says "sprint",
            // and none says "steady".
            Library.setSearchText("Sprint")
            compare(Library.filteredCount, 1)
            Library.setSearchText("steady")
            compare(Library.filteredCount, 0)
            Library.setSearchText("")
            compare(Library.filteredCount, total)
        }

        // A settings change reloads the demo library, which selects the
        // default demo workout (1001, 2000 m) again.
        function test_distance_unit_reaches_the_detail_screen() {
            Settings.setDistanceUnitIndex(1)
            verify(detailSpy.count > 0)
            compare(Library.selectedWorkoutId, 1001)
            compare(Detail.stripJson[0].valueText, "1.24 mi")
            Settings.setDistanceUnitIndex(0)
            compare(Detail.stripJson[0].valueText, "2.00 km")
        }

        // Demo 9001 starts at 23:30 in New York, on 14 January 2024. With
        // Tokyo as the home timezone it falls on 15 January there, and the
        // list files it under that day; the detail header keeps the
        // logbook's own date and time.
        function test_home_timezone_moves_a_late_workout_to_the_next_day() {
            const before = rows.rowOf(9001).section_text
            compare(rows.rowOf(9001).time_text, "11:30\u202fPM")
            Settings.setHomeTimezoneIndex(40)
            compare(Settings.timezoneLabels[39], "(UTC+09:00) Tokyo")
            verify(detailSpy.count > 0)
            const after = rows.rowOf(9001).section_text
            compare(before, "Jan 14, 2024")
            compare(after, "Jan 15, 2024")
            // The row shows its own date, because the heading has another day.
            compare(rows.rowOf(9001).time_text, "Jan 14, 2024 11:30\u202fPM")
            Library.selectWorkout(9001)
            compare(Detail.dateText + " " + Detail.timeText, "Jan 14, 2024 11:30\u202fPM")
        }

        // The numbers, the dates and the times of day have the notation of
        // the UI language (QLocale), also in a paused replay.
        function test_language_sets_the_notation_of_numbers_and_dates() {
            Replay.loadWorkout(1001)
            Replay.seek(0.5)
            const clock = Replay.hudText.split("|")[0]
            verify(/^\d:\d\d\.\d$/.test(clock), clock)
            Settings.setLanguageIndex(2)
            Replay.refreshStrings()
            compare(Detail.stripJson[0].valueText, "2,00 km")
            compare(Replay.hudText.split("|")[0], clock.replace(".", ","))
            compare(Replay.speedLabels[0], "0,5×")
            Library.selectWorkout(9001)
            compare(Detail.dateText + " " + Detail.timeText, "14. Jan. 2024 23:30")
            Settings.setLanguageIndex(0)
            Replay.refreshStrings()
            compare(Replay.hudText.split("|")[0], clock)
        }

        function test_clear_selection_returns_to_the_dashboard() {
            Library.clearSelection()
            compare(Library.selectedWorkoutId, -1)
            compare(Detail.workoutType, "")
        }

        // A refused date tells its mistake at its own field, and the range
        // stays as it was.
        function test_a_refused_date_tells_its_mistake_data() {
            return [
                { tag: "format", text: "27/05/2026", message: "workoutList.dateWrongFormat" },
                { tag: "no such day", text: "2026-02-30", message: "workoutList.dateNotReal" }
            ]
        }
        function test_a_refused_date_tells_its_mistake(data) {
            sidebar.enterDateRange("2026-05-01", "")
            const rows = Library.filteredCount
            sidebar.enterDateRange("2026-05-01", data.text)
            compare(sidebar.dateFromMessage, "")
            // The test engine loads no catalogue, thus the text is the id.
            compare(sidebar.dateToMessage, data.message)
            compare(Library.filteredCount, rows)
            sidebar.enterDateRange("", "")
            compare(sidebar.dateToMessage, "")
        }

        // A workout without per-stroke data says why Replay is
        // disabled, as text and as the button's accessible description; a
        // workout with strokes shows no reason. (A name that ends in "_data"
        // is a data function to Qt Quick Test, not a test.)
        function test_replay_hint_only_without_strokes() {
            Library.selectWorkout(9001)
            compare(Detail.hasStrokeData, false)
            compare(detail.replayHint.visible, true)
            compare(detail.replayButton.enabled, false)
            compare(detail.replayHint.text, qsTrId("replay.noStrokeDataHint"))
            compare(detail.replayButton.Accessible.description, detail.replayHint.text)
            Library.selectWorkout(1005)
            compare(Detail.hasStrokeData, true)
            compare(detail.replayHint.visible, false)
            compare(detail.replayButton.enabled, true)
            compare(detail.replayButton.Accessible.description, "")
        }
    }
}
