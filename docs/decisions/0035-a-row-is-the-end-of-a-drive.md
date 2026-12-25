# ADR 0035 — A row is the end of a drive, and a row holds its strokes

Status: accepted

## Context

The timeline put each logbook row at a catch, and gave each row one cycle
of the stroke. The PM logs a row at the end of a drive, not at a catch
(`docs/rows-and-strokes.md`). A row of several strokes, as a pause or two
rows at one whole second, had the time of one stroke. The surge was 0 at
the catch, thus the hull was on each sample only where rows are catches.

## Decision

In a log of strokes the catch is not on a logged sample, and `g` of ADR
0033 is 0 at the moment of the row, not at the catch. A split still ends at
a catch. ADR 0033 and ADR 0034 state these rules also.

- **The moment of a row** (`stroke_model::row_moment`). A RowErg or SkiErg
  row of a log of strokes ends at the end of the drive of its last stroke:
  its end cycle is the strokes to its end, less 1, and the drive share. A
  BikeErg row ends at the end of a crank turn. A split ends after its
  strokes, at no moment of a stroke.
- **The strokes of a row** (`stroke_model::strokes_in_row`):
  `round((Δt − step) · spm / 60)`, at least 1, with `step` the time
  resolution of the log. The times of a split are those of the logbook:
  they have no step. Rows at one time are one row with a stroke for
  each, as far as the row has the time for them at its rate: the last row
  of a workout at the time of the row before it is a part of a stroke, not
  a stroke. A logged rate that is not the rate of its row is unknown
  (`stroke_model::rate_is_unknown`): a rate above the rates of the sport,
  or one more than twice or less than half of the rates of the rows before
  and after it. The row has the mean of those rates. A row in whose time
  one stroke is faster than the rates of the sport is a sample in a stroke,
  not a stroke. The last row of a log of strokes, where it is shorter than a
  stroke at its longest, ends at the finish in a stroke: it holds that part
  of a stroke, and the athlete crosses the line in the stroke. That stroke
  has the drive share of its rate: the row does not end its drive. The pose,
  the distance of a stroke and the drive share come from
  the row of each stroke (`stroke_row`, `per_stroke`).
- **The surge** is 0 at the moment of the row, thus the hull is on each
  sample of a log of strokes.
- **The standing start** runs to the end of the drive of the second
  stroke. The first stroke has a force of its own: the largest that lets
  the hull meet the second row. The PM counts the spin-up of the flywheel
  in the first drive, and the hull from rest is behind the first row there
  (`Travel::start_miss`). The guard does not count this miss. A workout
  that ends before the end of the second drive is all start (ADR 0034).
- **The HUD** takes the last of the rows at one time, as the scene does
  (`engine::sample_at`). The race gap and the race result find the time at
  a distance on that same line (`engine::time_at_distance`,
  `race_result::time_crossing_target`).

## Consequences

- Each row of the public RowErg log at tenths is one stroke. The logs at
  whole seconds have 1.002 (RowErg) and 0.992 (BikeErg) strokes for each
  row.
- No guard acts on a real log, to its last row and to its logbook finish,
  or on a demo, with all of their rows. The fixture `rower-interval`,
  written by hand with a row for each 0.8 s at 34 spm, has samples in its
  strokes: the two strokes of its start go through two of its first three
  rows, 0.24 m from the third, and the start is marked as guarded. The
  guard that
  made the surge of the demo 2 km smaller, and the clamp of the demo
  BikeErg's start, no longer act. The last row of a demo stops at the
  finish line (`demo.rs`), as a PM ends a workout.
- The validation of ADR 0033, measured again through the replay with the
  centre of mass of the posed body: a hull speed range of 2.44 m/s (Holt
  et al. 2020: 2.27 ± 0.20) and the slowest hull 0.14 s after the catch
  (0.14 ± 0.03). Each is held to one standard deviation.
- One row of the jank RowErg log has 8 s at 76 spm between rows at 20 to
  23 spm. That rate is unknown: the row has 21.5 spm and 3 strokes, where
  the clamp to 60 spm gave it 8 strokes and the surge guard acted.
- The distance from the scene to the HUD is up to 0.66 m on the RowErg
  logs at tenths, and up to half of the speed times 1 s more on the logs at
  whole seconds (1.43 m on the jank RowErg log). At 1:1 (ADR 0030) these
  are also the distances on the screen.
- The phase shots and the water walk of the gate walk have new times: the
  catch of the demo 2 km is 0.97 s before its row.
- A fix to port back to rowplay (`docs/parity-coverage.md`).
