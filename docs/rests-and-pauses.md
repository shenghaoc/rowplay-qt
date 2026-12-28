# Rests and pauses

The replay shows the rests of an interval workout and the pauses in a log of
strokes. This document gives the model, the evidence and the measurements.
ADR 0036 records the decision.

## The clock

The logbook gives the work of an interval workout. Its strokes and its time
have no rest in them: `concept2::map_strokes` joins the reps, and the
logbook time is the work time. The rest of each interval is in its split:
`rest_time` and `rest_distance`, or a split of its own with `is_rest`
(`rests::RestClock::of`).

The playback clock is the work time with each rest after its rep
(`rests::RestClock`). Where the monitor starts each rep at 0 s (`raw_t`),
the rest is at the last row of the rep. A rest at or after the end of the
last rep is left out.

In a rest:

- The work clock, the distance, the pace, the gap and the verdict hold
  (`ReplayState::work_time`, `current_frame`). The HUD total is the logbook
  time (`ReplayState::work_finish`).
- The HUD counts the rest down, in whole seconds up
  (`hud::rest_bundle`, `replay.restCountdown`), and does not hide.
- The rival is on the work time of the player. It gets the rests of the
  player, its scene is cut at them, and it rests when the player rests. Its
  own rests are not on the clock. A rival that ends before a rest of the
  player has no part after it.

## The rest distance

The PM gives the rest distance of an interval with a resolution of 1 m: the
PM5 Bluetooth Smart interface definition has "Interval Rest Distance" in
the split data, and CSAFE has `CSAFE_PM_GET_RESTDISTANCE`. Neither document
says what the PM counts there. No other source was found, thus what it
counts is not confirmed. It is not in the work distance of the logbook.

The scene takes a rest distance of more than 0 as the most that the
athlete moves in the rest. A rest distance of 0, or none, puts no limit.

## The scene in parts

The scene of an athlete is a sequence of parts (`scene::Scene`). Each part
is a `Travel` of its rows from rest: a standing start (ADR 0034), the
strokes, and a glide to a stop. A part ends at a rest or at a pause.

- **A rest.** The glide lasts the rest. The athlete goes to the rest pose,
  stops, and comes forward to the catch at the end of the rest, from the
  rest pose through the rest of the recovery at the rate of the last row,
  in half the rest at most. The next rep starts from rest at the end of the
  rest.
- **A pause.** A row of a log of strokes is a pause if it is slower than
  0.8 of the mean speed of the rows on its two sides
  (`scene::PAUSE_SPEED_SHARE`), takes a stroke and a step of the log more
  than its distance needs at that speed, and lasts two strokes and a step
  at least. The glide and the standing start of the next part are in the
  time and the distance of the row: the next part starts one stroke, to the
  moment of the row (ADR 0035), before the end of the row, and the glide
  goes no farther than the distance of the row less a quarter of a stroke.
  The 0.8 and the quarter are choices, not measured values.
- **Rests and pauses together.** A rest at the start of a pause row is one
  glide with the pause. These two join first
  (`scene::join_rests_at_pauses`), before a cut joins another over a row: a
  rest one row before them then joins the rest and the pause, and the pause
  is not lost. A part of fewer than two rows between two cuts is
  one glide with the cuts on its two sides; a pause row before a rest is
  such a part. In one glide of two rests, each rest keeps its rest
  distance: the glide moves no more than the rest distance of a rest in
  the time of that rest (`Gap::limits`), also where the other rest has no
  rest distance.
- **A rest with a rest distance, one row and a pause** are not one glide.
  A glide that keeps the rest distance stops in the rest, and the start in
  the row of the pause cannot make up the row and the glide of the pause
  (a 1,000-case property run found 14 m in 0.4 s). The row is a part of
  its own. A rest at the start of a pause row is one glide with the pause,
  and there the glide has no limit for the rest: the athlete can move the
  rest distance and the glide of the pause in the time of the rest.
- **A part of one row** at the start or at the end of the workout is a
  standing start to its row (ADR 0034) and a glide.

### The glide to a stop

A part's glide starts at the speed of its last row, with the friction and
the drag of its sport (`travel::Resistance`, ADR 0034). The hull of a
RowErg has no friction, thus its drag alone never stops it. The athlete
holds: a constant force more (`Resistance::held`), the least that stops it
in the time of the glide less the way back to the catch, and within the
rest distance or the room of the pause. No source gives the size of this
force (the blades squared in the water, the edges of the skis, the legs on
a fixed gear), thus it is the least that meets the two limits, found by
bisection on the closed forms:

- stop time `atan(v0 / √(a/b)) / √(ab)`
- stop distance `ln(1 + b·v0²/a) / (2b)`

with `a` the friction and `b` the drag for each kilogram. A BikeErg glide
stops at a whole crank turn where it can (`Resistance::stopping_at`), thus
the cranks are at their start position for the next part. Where the rest
distance is less than the distance to a whole turn, the cranks stop in a
turn, and the next part starts with them there (`Scene::pose`).

### The distance of the scene

The glide of a pause is in the logged distance of its row: the next part is
on the logged line. The glide of a rest is not: the rest distance is not in
the work distance. Thus the scene is ahead of the logged distance by the
glides of the rests before it (`Scene::lead`). The SkiErg loop and the
velodrome are closed, and the rowing course is a circuit (ADR 0038). None
has a finish line at the workout distance, thus the lead does not show
there. On the rowing circuit the boat gets to the finish line of the course
and to its turns earlier than the logged distance does, by the lead.
In one glide of a rest with no rest distance, a row and a pause, the part
in the log is the row and at most the room of the pause; the rest is ahead
of the log.

A part's rows are those of the log: their times are on the time step of the
whole log after the start of the part (`stroke_model::Grid`), though the part
starts at a cut off that step. A row that ends a part before a rest is thus
no row to the finish (`docs/rows-and-strokes.md`): its time is a logged
time, up to a step short.

## The surge

ADR 0033 made the amplitude `A` of the surge smaller at the edge of a row
of no speed: a rest edge faded the surge. A part now has no rest in it,
thus `A` is 1 at each node. No real log and no fixture needs the guard
(`Surge::keep_forward`), and no demo does, each with all of its rows:
`the_scene_of_each_log_is_continuous` and the property test
`a_log_with_rests_and_a_pause_is_continuous` show it. The last row of a demo
stops at the finish line (`demo.rs`), as the row to the logbook finish of a
real log does (`docs/rows-and-strokes.md`).

## Measurements

The interval log is a public RowErg log of three reps, each from 0 s and
0 m on the monitor (`crates/rowplay-core/tests/real-logs/`). It has no rest
times, thus the tests give it a rest of 60 s after each rep, the second
with a rest distance of 18 m.

| Rest | Speed at the end of the rep | Glide | Stop after | Largest deceleration |
| --- | --- | --- | --- | --- |
| Interval log, rest 1 (no rest distance) | 4.64 m/s | 59.3 m | 59.2 s | 0.67 m/s² |
| Interval log, rest 2 (18 m) | 4.50 m/s | 18.0 m | 9.8 s | 0.92 m/s² |

The three rests of 90 s of demo 1005, with no rest distance, have glides of
75.2, 79.3 and 73.7 m. The reps end at 5.27, 6.01 and 5.01 m/s: each rep of
the demo ends in a sprint.

Pauses:

- The four public logs have no pause. A looser rule (two strokes in the
  row, no length) found 55 pauses in the BikeErg log at whole seconds,
  rows of 2 s that hold two crank turns, and one in the RowErg log at whole
  seconds: a row of 8 s, at a logged rate of 76 spm between rows at 20 and
  23 spm, that is 2.4 s longer than its distance needs. A rule without the length of two strokes found one
  in the BikeErg log: 3.1 m in 2 s, then 16.2 m in the next 2 s. That is
  the resolution of the log, not a stop, and its glide needed 64 m/s².
- A synthetic pause of 12 s for 20 m in a row of 4.5 m/s: the athlete
  stops in the row and the next part is on the logged line. A pause of
  8 s for 3 m: the athlete holds water and stops within 0.75 m.

The largest change of speed in 1 ms on the logs with no rest, over the
whole scene: 13.7 m/s² (RowErg at tenths), 9.3 m/s² (RowErg at whole
seconds), 4.1 m/s² (BikeErg), and 17.4, 18.0, 4.9 and 7.2 m/s² on the
fixtures `rower-steady`, `rower-interval` (ten rows), `ski-steady` and
`bike-steady`. The check holds each change of speed in a step below
80 m/s². The speed has no step: a step would grow without bound as
the time step goes to 0.

## Validation

- `scene::tests`: the scene of each real log, fixture and demo is
  continuous and meets its samples; each rest is a glide to a stop, within
  the rest distance, with the catch at its end; the clock holds the rests;
  a pause is in its row; a short pause holds water; the property test of
  random logs with rests and a pause.
- `engine::tests`: the figures hold in a rest, the HUD total is the logbook
  time, and the property test of the seek with rests.
- `race::tests::the_rival_rests_when_the_player_rests`.
- `replay::tests::the_hud_counts_down_a_rest` (the application).
- The gate walk: `phase-row-rest`, the RowErg 30 s into the first rest of
  demo 1005.
