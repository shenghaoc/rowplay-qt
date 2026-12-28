# ADR 0036 — Rests and pauses: a clock with the rests, and a scene in parts

Status: accepted

## Context

The logbook gives the work of an interval workout, with the rest of each
interval in its split. The playback had no rests: the reps followed each
other, and a rest edge faded the surge (ADR 0033). A pause in a log of
strokes was a slow row in one curve, and the surge there needed the fade.

## Decision

- **The clock** is the work time with each rest after its rep
  (`rests::RestClock`). The figures, the race gap and the verdict are on
  the work time, which holds in a rest. The HUD total is the logbook time,
  and the HUD counts each rest down.
- **The rival** is on the work time of the player: it gets the rests of the
  player and rests with the player. Its own rests are not on the clock.
- **The scene is in parts** (`scene::Scene`). A part ends at a rest or at a
  pause, and each part is a `Travel` from rest (ADR 0034): a standing start,
  the strokes and a glide to a stop. In a rest the athlete holds the rest
  pose and comes forward to the catch at its end. A pause is a glide and a
  standing start in the time and the distance of its row.
- **The hold.** The glide of a part stops within its time and within the
  rest distance or the room of the pause, with the least constant force
  more than the friction of the sport that does so. No source gives the
  size of this force.
- **The rest distance** of the logbook, where it is more than 0, is the
  most that the athlete moves in a rest, also where one glide is that of
  two rests. A row between such a rest and a pause is a part of its own.
  The one exception is a rest at the start of the row of a pause: the
  glide is that of the rest and of the pause, and the athlete can move
  the rest distance and the glide of the pause in the time of the rest.
  That rest and the pause join first, before a cut joins another over a
  row. The rule is thus the same where another rest is one row before
  them: they stay one pause, and the row is a part of its own if that
  other rest has a rest distance.
  What the PM counts there is not confirmed.
- **A rest is after its rep.** Where the monitor starts each rep at 0 s,
  the rest after the work split `n` is at the end of the rep `n` in the
  rows. A rep with no rest moves no rest of a later rep.
- **Rows with a rest in them.** A detail from the cache of an earlier
  version has the time of a rest split in its rows from the splits. The
  replay makes such rows again from the splits (`rests::work_rows`).
- **The surge** has `A` = 1 at each node. The fade at a rest edge is
  removed; `Surge::keep_forward` stays as a guard only.

## Consequences

- No real log, no fixture and no demo needs the guard, each with all of
  its rows: the last row of a demo stops at the finish line (ADR 0035).
- The scene is ahead of the logged distance by the glides of the rests
  (`Scene::lead`): 59.3 m in a rest of 60 s with no rest distance at the
  end of a rep at 4.64 m/s.
- The four public logs have no pause by the rule of `docs/rests-and-pauses.md`.
- The gate walk has a shot of a rest (`phase-row-rest`).
- The rests are not in the web application or in rowplay Studio
  (`docs/parity-coverage.md`).
