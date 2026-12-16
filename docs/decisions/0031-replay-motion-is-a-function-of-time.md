# ADR 0031 — Replay motion is a function of the replay time

Status: accepted

## Context

The logbook gives one row for each stroke: a time in tenths of a second and
a distance in decimetres. The replay drew the straight line between the
rows, thus the speed had a jump at each stroke. The camera then smoothed
that speed from frame to frame, and the picture at a time depended on the
frames before it.

## Decision

- The scene distance and the speed of each athlete are pure functions of
  the replay time. The data for them is prepared when the workout loads. A
  seek to a time gives the same value as playback to that time. Each other
  motion value of the athletes has this as its rule; "Consequences" names
  the one value that does not obey it yet.
- The scene distance is a monotone cubic Hermite curve through the logged
  samples, with the slopes of Steffen (1990)
  (`rowplay-core::replay::monotone_curve`). It goes through each sample, it
  does not go back, and its speed has no jump.
- The samples are cleaned before the fit. Rows that go back go out, and of
  the rows at one time the last one stays. Rows with one distance stay: the
  curve is level in a rest.
- The figures stay on the logged line: the HUD distance, the race gap and
  the race result (`engine::sample_at`). Between two samples, the curve is
  at most one quarter of the distance of the stroke from the straight line
  through the cleaned samples. That line is the line of the figures where
  the cleaning removed no row of the interval. Where it removed one (a
  repeated time, or a distance that goes back), `sample_at` reads the rows
  as logged, and the bound does not apply to that interval.
- The camera lens, the numeric HUD speed and the wake read the speed of the
  curve.

## Consequences

- The roll of the RowErg has a part that reads the free clock of the
  renderer (`course::accents`, `anim_phase`). Playback moves that clock and
  a seek does not, thus this roll is not a function of the replay time.

- The position of the chase camera follows the athlete with a delay, and
  that delay is state between frames. It is the view and not the motion of
  an athlete.
- `sample_at` keeps its binary search, and the curve has its own.
