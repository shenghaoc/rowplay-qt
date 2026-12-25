# Rows and strokes

A Concept2 log of strokes has one row for each stroke. This document gives
the evidence for the moment of a stroke at which the monitor (PM) logs a
row, and for the count of strokes in a row. ADR 0035 records the decision.

## The moment of a row

A row is the end of a drive, not a catch.

- **The PM interface.** The stroke state of the PM goes through "Waiting
  for wheel to reach min. speed", "Waiting for wheel to accelerate",
  "Driving", "Dwelling after drive" and "Recovery". The note under it says:
  "Catch would be the transition from recovery to driving. End-of-stroke
  would be the transition from driving to dwelling after drive" (Concept2
  PM Communication Interface Definition, Advanced, Preliminary, p. 9). The
  PM5 Bluetooth Smart interface definition (rev 0.19) has the same states
  (`OBJ_STROKESTATE_T`). The CSAFE definition (rev 0.27) counts strokes
  with a "Drive Counter".
- **The first row.** A row at the catch would end the first row a full
  stroke after the start. A row at the end of the drive ends it one drive
  after the start. In the public logs at tenths of a second below, the
  first row ends 0.4 to 0.8 s after the start. Logs that record the drive time of each stroke
  give a first drive of 0.78 s (median of 6 workouts) and a steady drive
  of 0.68 s (median of 4267 strokes, 10th to 90th percentile 0.54 to
  0.75 s). A stroke at 22 to 40 spm takes 1.5 to 2.7 s.
- **The distance of the first row.** The first row covers 0.19 to 0.36 of
  the distance of a steady stroke: the distance of one drive from rest,
  with the spin-up of the flywheel.

| Log | First row | First row as a part of a stroke |
| --- | --- | --- |
| ergarcade pm5-base, RowErg | 0.7 s, 2.4 m | 0.26 of the time, 0.22 of the distance |
| ergarcade c2log-overlay, RowErg, 3 reps | 0.8, 0.4 and 0.5 s; 2.4, 1.5 and 1.3 m | 0.24 to 0.49 of the time, 0.19 to 0.36 of the distance |
| jank workout, RowErg, 3 logs | 0 to 1 s (whole seconds); 2.7 to 3.5 m | 0.25 to 0.35 of the distance |

Thus a row is at the end of the drive of its stroke. On the BikeErg a row
is one crank turn (below). The PM gives no crank angle for it, thus a row
is at the end of a turn.

## Strokes in a row

The strokes of a row are `round(Δt · spm / 60)`, at least 1
(`stroke_model::strokes_in_row`). On a log at whole seconds a row can be up
to 1 s shorter than its logged time, thus the count takes `Δt − 1 s`; at
tenths it takes `Δt − 0.1 s`. Rows at the same time, which a log at whole
seconds has, are one row with the strokes of each.

**A rate that is not the rate of its row is unknown**
(`stroke_model::rate_is_unknown`). The jank RowErg log has a row of 8 s at
76 spm and 2.8 m/s, at 223 s, between rows at 20 to 23 spm: 10 strokes in
8 s at that speed, which no rower takes. A rate is unknown if it is above
the rates of the sport (60 spm on the RowErg and the SkiErg, 130 rpm on
the BikeErg), or if it is more than twice or less than half of the rates
of the rows before and after it, where those two agree within 25 %. The
row then has the mean of those two rates: the row at 223 s has 21.5 spm
and 3 strokes. No source gives the limits or the factors. The limits are
those of rowplay-studio, and the samples of Kleshnev (RBN 2012/05, Figure
1) are from 16 to 46 spm.

**A row that is too short for a stroke is a sample.** If one stroke in
the time of a row is faster than the rates of the sport, the row is not a
stroke: it holds the part of a stroke of its time at its rate, and the next
row that completes a stroke ends at the moment of that stroke. No real log
has such a row. The fixture `rower-interval`, written by hand, has a row
for each 0.8 s at 34 spm (75 strokes for each minute as one stroke for each
row): each second row is a sample, and the athlete rows at 37.5 spm.

**The row to the finish is a part of a stroke.** A workout of a set
distance or time ends where the flywheel gets there, in a stroke. The log
of strokes ends with the last stroke before the finish, and the logbook
gives the finish: the 500 m reps of the ergarcade interval log end at
493.2 m, and the line of the application ends at the logbook time and
distance (`engine::workout_line`). A last row that is shorter than a
stroke at its rate holds the part of a stroke that its time gives, and the
athlete crosses the line in the stroke. Its longest time is its logged
time and a step of the log, or its logged time where it ends at the exact
logbook time. On the two TCX logs, which give their logbook figures, the
row to the finish is 2 strokes (RowErg, 6.9 s for 18.6 m) and 0.70 of a
crank turn (BikeErg, 0.7 s for 2.5 m), and the scene meets the finish with
no guard of the start (`the_scene_meets_the_logbook_finish`). The demos
end at the finish line also: their last row is 0.5 to 2.3 s, because the
generator joins a shorter one to the stroke before it (`demo.rs`).

| Log | Logged rows | Strokes | Strokes for each row |
| --- | --- | --- | --- |
| ergarcade pm5-base, RowErg, tenths | 689 | 689 | 1.000 |
| jank workout 110973407, RowErg, whole seconds | 1290 | 1292 | 1.002 |
| jank workout 112660552, BikeErg, whole seconds | 2993 | 2970 | 0.992 |

Each row of the pm5-base log is one stroke. On the two jank logs a few
rows of a pause hold more (`a_log_of_strokes_has_one_stroke_for_each_row`).

**A BikeErg row is one crank turn.** On five BikeErg logs of jank workout,
the rows over the crank turns (`Σ Δt · rpm / 60`) are 0.93, 0.96, 1.00,
1.00 and 1.00. The distance of a row over `speed · 60 / rpm` has a median
of 1.00. A third of the rows are at the time of the row before them: the
TCX times are whole seconds.

## The start and the first row

The standing start (ADR 0034) runs from rest to the end of the drive of the
second stroke, where the surge takes over and is 0. The first stroke has a
force of its own.

**What the miss measures.** `Travel::start_miss` is the logged distance of
the first row less the position of the drawn hull at the time of the first
row. From the end of the start, the end of the second drive, the hull is on
each row: the start is sized to meet the second row there.

**What causes it.** The PM gives the distance of the flywheel, not of a
hull. In the first drive the flywheel spins up from rest to the speed of
the drive, thus the first row reports about the speed of the next rows, or
more:

| Log | First row | Speed of the first row | Speed of the second row |
| --- | --- | --- | --- |
| ergarcade pm5-base, RowErg, tenths | 0.7 s, 2.4 m | 3.43 m/s | 3.31 m/s |
| jank workout, RowErg, whole seconds | 1 s, 2.7 m | 2.70 m/s | 3.43 m/s |
| jank workout, BikeErg, whole seconds | 1 s, 4.5 m | 4.50 m/s | 2.80 m/s |

A hull from rest that has the mean speed of the next rows over its first
drive must end that drive at about twice that speed. It would then pass the
second row with no push in the second stroke. Thus the force of the first
stroke is the largest that the second row allows, and the hull is behind
the first row:

| Log | Behind the first row | Share of the first row | The hull gets there |
| --- | --- | --- | --- |
| ergarcade pm5-base, RowErg | 1.01 m | 42 % | 0.23 s later |
| jank workout, RowErg | 0.61 m | 23 % | 0.14 s later |
| jank workout, BikeErg | 2.46 m | 55 % | 0.60 s later |
| Fixtures and demos | 0.91 to 3.90 m | 23 to 34 % | 0.12 to 0.62 s later |

**What bounds it.**
- The miss is less than the first row: the hull starts on the start line
  and never goes back.
- The hull gets to the first row before the second row, because it is on
  the second row at its time.
- The miss is 0 from the end of the start.
- On a log at whole seconds the time of the first row is known only to
  1 s.

**The BikeErg.** The BikeErg has no surge, and the miss is not one: it is
the start of a rider and bike of 97.2 kg from rest (`surge::ATHLETE_MASS`,
`TRACK_BIKE_MASS`, `WHEEL_INERTIA_MASS`), against a flywheel. The BikeErg
log reports 4.5 m in its first second, 4.5 m/s, and 2.8 m/s over the next
two seconds. The hull is at 2.04 m and 4.08 m/s at 1 s. It is at 4.5 m
0.61 s later, inside the resolution of the log. Of the three logs, only the
RowErg log at tenths resolves the miss in time: 0.23 s, more than its
0.1 s step, thus there the miss is the spin-up of the flywheel.

The demos log their first row a full stroke after the start (roadmap).

## The figures of the stroke

The surge is 0 at the end of the drive (`surge::Surge`), thus the hull is
on each logged row. The validation of ADR 0033, measured again with rows at
the end of the drive, through the timeline, the mean curve and the surge of
a log at 34.7 spm and 4.61 m/s
(`a_log_of_rows_has_the_measured_hull_speed`):

| | Holt et al. 2020 | The model |
| --- | --- | --- |
| Hull speed range | 2.27 ± 0.20 m/s | 2.44 m/s |
| Slowest hull after the catch | 0.14 ± 0.03 s | 0.14 s |

The model takes the movement of the rower from the centre of mass of the
posed body (ADR 0033), and the test holds each number to one standard
deviation. No guard acts on a real log (`a_real_log_needs_no_guard`).

The distance from the drawn athlete to the HUD, from the end of the start
to the finish (`the_scene_stays_near_the_figures`):

| Logs | Largest distance |
| --- | --- |
| RowErg fixtures and demos | 0.21 to 0.68 m |
| SkiErg fixture and demos | 0.23 to 0.33 m |
| BikeErg fixture and demos | 0.14 to 0.55 m |
| ergarcade pm5-base, RowErg, tenths | 0.63 m |
| jank workout, RowErg, whole seconds | 1.43 m |
| jank workout, BikeErg, whole seconds | 2.27 m |

The RowErg and the BikeErg are at one metre on the screen for each logged
metre (ADR 0030), thus these are also distances on the screen.

A log at whole seconds puts a row up to 1 s from its moment, and the HUD is
a straight line between the rows: there the distance is up to half of the
speed times that second. The HUD takes the last of the rows at one time, as
the scene does, thus it has no jump there (`engine::sample_at`).

## Logs measured, not copied

`crates/rowplay-core/tests/real-logs/README.md` lists the three logs in the
repository, with their sources and licences. Each is its source, byte for
byte: a PM5 result CSV or a TCX file. Other public logs were
measured and not copied, because their licence does not allow a copy or
they have none: Painsled exports with the drive time of each stroke, and
a SkiErg marathon. No SkiErg log with a licence that allows a
copy was found. The owner's own logs are not in the repository, and their
figures are not in this document.
