# ADR 0034 — The workout clock and the exact race gap

Status: accepted

## Context

The playback started at the first logged row, and the ghost started at its
own first row. The race gap in seconds was the difference of two elapsed
times from two first strokes.

## Decision

- **The workout clock.** The playback time is the time of the workout, from
  0 s. The line of the HUD starts at (0 s, 0 m) (`engine::logged_line`). A
  last sample at the logbook time and distance ends it where the rows end
  earlier (`engine::workout_line`). The HUD total is the logbook time.
- **The exact race gap.** The gap in seconds is the time since the leader
  was at the current logged distance of the trailer
  (`race_gap::race_gap_seconds`). It is positive when the player leads. The
  two share the workout clock: a trailer that has finished a shorter
  workout stays where it is and the gap grows until the leader finishes. At
  one distance, the gap is the time between the two arrivals there: 0 for
  two athletes that rest there together, and the margin at the finish of
  one target distance.
- **The ghost** is on the shared workout clock, with no offset for a first
  stroke.

## Consequences

- The race gap and the ghost alignment differ from rowplay and
  rowplay-studio. The fixtures `replay-race-gap-parity.json` and
  `replay-race-result-parity.json` hold the new values. This is a fix to
  port back to rowplay.
- The scene distance starts at (0 s, 0 m) with the speed of the first row,
  thus the athlete crosses the start line in motion.
