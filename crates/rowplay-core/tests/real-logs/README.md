# Real Concept2 logs

Four public Concept2 logs. The tests of `replay::travel` and
`replay::scene` read them (`docs/rows-and-strokes.md`,
`docs/rests-and-pauses.md`).

They are not fixtures of rowplay-studio, thus they are not in
`tests/fixtures/` (ADR 0020).

Each file is its source, byte for byte, in the format of the source:

- a PM5 result CSV, the stroke export of the Concept2 logbook;
- a TCX file, the export of the logbook to Garmin Training Center.

The tests pin each file by the SHA-256 of its source (`replay::test_logs`).
Thus anyone can check a file against its source. A converted copy would
need a record of the conversion, and a reader of a third format.

`replay::test_logs` reads the two formats, as the monitor logged them:

- **PM5 CSV.** It reads `Time (seconds)`, `Distance (meters)` and
  `Stroke Rate`.
- **TCX.** The time of a row is the time of each `Trackpoint` less the
  `StartTime` of the one `Lap`. A row also has `DistanceMeters` and
  `Cadence`. The logbook time and distance are the `TotalTimeSeconds` and
  `DistanceMeters` of the `Lap`.

The rival import (`replay::rivals`) is not used for this. It moves the
first row to 0 s and joins rows of one time, and the tests measure both.
The test `the_readers_give_the_rows_of_the_sources` holds the count, the
first row and the last row of each file.

The files hold all that their sources hold, and no test reads more than
the columns above:

- The PM5 CSV has a heart-rate column of zeros.
- The two TCX files have the heart rate and the date of the workout that
  their author published under CC0.

No file has a name, an account or a device.

| File | Source | Licence | Rows | SHA-256 (of the source and of the file) |
| --- | --- | --- | --- | --- |
| `rowerg-ergarcade-pm5-base.csv` | [ergarcade/pm5-base](https://github.com/ergarcade/pm5-base) `5d75b774c642fa99aa0bac844436186a7e3f05ea`, `lib/mock-data/concept2-result-44214428.csv`: RowErg, 30 min, times in tenths of a second | MIT, `LICENSE-ergarcade.txt` | 689 | `a317597705370a523124a64141f9b6d456f2c35f1f8b527774c358db5522b26a` |
| `rowerg-jank-workout.tcx` | [jank/workout](https://github.com/jank/workout) `f0378021b95b2804f4e9e91ad501329c5c321d83`, `app/data/raw/concept2-workout-110973407.tcx`: RowErg, times in whole seconds, logbook 3668.9 s and 13554 m | CC0 1.0 | 1290 | `f2d46ddf85e1fba2980ab4dea0a5483da8a92cbcae9495056aadadfc90ff1fb6` |
| `bikeerg-jank-workout.tcx` | The same repository and commit, `app/data/raw/concept2-workout-112660552.tcx`: BikeErg, as above, logbook 2167.7 s and 16256 m | CC0 1.0 | 2993 | `b38cff1eab1cd680dcd8ca5f62e3c8674629a160e5bc1c3a6bab2c00413db86f` |
| `rowerg-ergarcade-c2log-overlay.csv` | [ergarcade/c2log-overlay](https://github.com/ergarcade/c2log-overlay) `5d85f857883ba1ef75b9dd293a3e8aaa31c5294f`, `concept2-result-39098490.csv`: RowErg, three reps that each start at 0 s and 0 m, times in tenths of a second, no rest times | MIT, `LICENSE-ergarcade.txt` (the same text and holder) | 213 | `0351d711afdeaafdb1435b0fe889a8b4513d7408dc83285799dbe2d1d3100bec` |

No SkiErg log with a licence that allows a copy was found. Other public
logs were measured without a copy (`docs/rows-and-strokes.md`).
