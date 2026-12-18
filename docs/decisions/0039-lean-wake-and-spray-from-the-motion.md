# ADR 0039 — The lean, the wake and the spray come from the motion

Status: accepted

## Context

Three values of the scene did not come from the motion of the athlete:

- The rider on the velodrome had the roll of the banking under the wheels
  (ADR 0029): 45° in a bend at each speed, and 13° on the straights. A
  rider is square to the track at one speed only. The skier had no lean in
  the loop.
- The wake started at the stern of the mean distance, and its rate was that
  of the mean speed (ADR 0033). The hull that the scene draws moves about
  the mean distance in each stroke, thus the wake did not start at the
  stern of that hull.
- A droplet of the catch spray started at an authored velocity
  (0.7, 2.125 and 0.8 m/s, from the web renderer) at each stroke rate and
  each boat speed, and fell at 5.5 m/s².

## Decision

- **The lean is `atan(v² · κ / g)` from the vertical**, toward the centre
  of the turn (`course::lean`, `Course::lean`). `v` is the speed of the
  distance curve (ADR 0031), `κ` is the curvature of the lane on the ground
  plane at the athlete (`Course::curvature`) and `g` is the standard
  gravity, 9.80665 m/s². At this angle the weight and the centripetal
  force have their sum along the line from the ground contact to the centre
  of mass (D. G. Wilson, *Bicycling Science*, 3rd ed., MIT Press, 2004).
  The banking is not in the rule. The rule is for the rider and the skier.
  The shell does not lean: the water holds it level.
- **The curvature** is that of the circle through three points of the lane,
  0.5 m apart on the screen. No source gives this distance: it is short
  against the bends and long against the rounding error.
- **The lane must have no corner for this.** The up direction of a route
  is on a cubic curve between two points (ADR 0030). With a linear blend
  the slope of the banking had a step at each point, and the stayers' line,
  1.65 m up the banking, turned by up to 0.31° there.
- **The wake starts at the stern of the hull as the scene draws it**, with
  the stroke surge, and its rate is one stamp for each 0.18 m of the hull's
  own travel: the hull speed is the speed of the distance curve plus the
  speed of the surge (`Playback::surge`). `water::wake_trail` lays the
  trail of a seek behind that stern, in the frame of the drawn hull: a
  stamp is the stern of a hull on the rig at the mean distance of its
  time, moved by the surge along the direction of the rig. The trail of
  the skier is the same, from the skier with the surge. With reduced motion the scene draws no
  surge, and the wake has none.
- **A droplet of the catch spray starts at the speed of the blade through
  the water at its entry** (`water::blade_entry_speed`). The middle of the
  blade turns about the pin at `ω · L`, and the pin moves with the hull:

  `speed = hypot(v_hull − ω L cos θ, ω L sin θ)`

  - `L` = 1.7435 m, the pin to the middle of the blade leaf of the oar
    model (`row_equipment::BLADE_OFFSET`).
  - `θ` = 53.5° from the line across the boat, the oar angle of the posed
    rower when the centre of the blade goes into the water, at 10.4 % of
    the drive time (Kleshnev 2007, ADR 0032).
  - `ω` = 0.912 rad for one drive at that time, over the time of the drive.
    `θ` and this rate are a record of the posed body, the mean of the two
    oars; `tests/blade_entry.rs` compares them with the solver.
  - `v_hull` is the hull speed of the wake.
- **The droplets fall at the standard gravity.** The direction of the
  start velocity and its variation stay those of the web renderer, as
  parts of the speed.

## Consequences

- At the speeds of the BikeErg, 8 m/s to 11 m/s, the rider leans 16° to
  29° in the bends, on 45° of banking, and is upright on the straights.
  The rider is square to the track at 14.8 m/s. The measuring line has a
  radius of 22.4 m in the bends.
- The lean has no step. Its largest change in 0.1 m at 11 m/s is 0.28° for
  the rider on the measuring line, in the transition. For the ghost on the
  stayers' line it is 0.34°, where the transition starts. The banking of
  the track model has no jump in its second derivative
  (`velodrome_track.py`), and on the model the largest change is 0.13°. The
  curve of the route gives the rest: it goes through one point for each
  metre, and the curvature changes most midway between two points and
  little at a point. Exact points of the model give 0.34° too. With the linear blend of the up direction it would
  be 1.61°.
- A skier at 4 m/s leans 3.1° in the loop. The loop has the scale 0.19
  (ADR 0030): the curvature is that of the screen and the speed is that of
  the log. With the speed of the screen the lean would be 0.1°.
- A rider that stands on the banking is upright, as the rule says. A real
  rider cannot stand there.
- The stamps of the wake have one spacing along the water at each time of
  the stroke. The capture gate compares the start of each wake with the
  stern and the surge of its rig.
- A blade goes in at 2.4 m/s, 3.3 m/s to 3.4 m/s and 4.2 m/s to 4.3 m/s
  for a hull at 3 m/s, 4 m/s and 5 m/s, at 20 spm to 35 spm. The web's
  2.38 m/s is at the low end. The oar turns at 0.78 rad/s, 0.94 rad/s and
  1.02 rad/s at 20 spm, 30 spm and 34.7 spm (`tests/blade_entry.rs`).
- In a turn of the rowing circuit the scene does not turn the hull with
  the surge: the drawn stern is 0.058 m to the side of the lane at a surge
  of 0.48 m, and the trail starts there.
- The hull speed and the time of the drive are those of the frame of the
  burst, not of the time of the entry 10.4 % of the drive later.

## What has no source

- The part of the blade speed that a droplet has. It is 1.
- The direction of the spray and its variation: those of the web renderer.
- The speed of the snow off a pole basket of the SkiErg: the web's
  2.38 m/s.
- The radius of a wake disc, its growth and its 0.6 m of drift to the side
  (`docs/water-effects.md`).
- No published oar angular speed at the entry was compared: the value is
  that of the posed body, whose angles and timing ADR 0032 sources.
