# ADR 0038 — The rowing course is a circuit, and the camera lags along the lane

Status: accepted

## Context

The rowing route was the open line of 2,000 m (ADR 0030). At its end an
open route reflects: the boat of a longer workout turned 180° in one frame
and rowed back up its own lane.

The chase camera had its lag in the scene: each frame it moved a part of the
way to a target on the tangent behind the athlete. In a bend that target is
outside the bend and the way to it is a chord of the bend.

## Decision

- **A route can be a circuit** (`Continuation::Circuit`): the last point
  joins the point `join`, and the route goes round from there. The points
  before `join` are the way in, which the route covers one time. Behind its
  first point the route is straight.
- **The rowing course is a circuit for each boat.** The venue has a return
  lane: the 15 m of traffic water at the right of lane 6, "for the crews
  that go to the start" (Appendix R4 of the World Rowing rules).
  `rowing-course-line.json` gives it (`circuit`, see
  `tools/blender/rowing-venue.md`):
  - the return lane is the middle of the traffic water, 46.25 m from the
    centreline;
  - a turn is a half circle between the race lane and the return lane, thus
    its radius is half of their separation: 32.5 m for the live boat in
    lane 2 and 38.75 m for the ghost in lane 1;
  - the centre of the turn after the finish is at 2,008 m. No rule gives
    it: it is in the window that the turning buoys of the venue leave
    (2,002.7 m to 2,012.9 m);
  - the turn before the start reaches the start line and no farther,
    because the fingers of the start bridge are behind the line. The start
    line is thus on the way in, and a lap starts at the end of that turn.
- **Each boat has its own route**, and one logged metre is one metre of the
  water on it. A lap is 4,155.2 m for the live boat and 4,182.0 m for the
  ghost.
- **`Course::gap`** on the circuit is along the route of the live boat:
  the ghost is put at the nearest point of that route to it
  (`Course::ghost_on_live_route`), level with it on a straight and on the
  same radius in a turn, and the gap is the shorter way round a lap. It is
  not the distance between the boats on the water: in the turn after the
  finish a ghost stopped on the line is 80 m behind a live boat at 2,080 m
  along the route and nearer than that across the water. The camera frames
  the pair only while this gap is inside the rowing hysteresis (12 m to
  engage, 18 m to release) and follows the athlete alone otherwise.
- **The lag of the chase camera is along the lane and across it**
  (`camera::chase_on`). The state of the camera has its place as a logged
  distance and an offset. The damping is that of ADR 0031, on these two
  numbers and on the height. `camera::chase` is the same camera on a
  straight line, and on a straight the two are equal.
- **The pair of the SkiErg is framed on a straight line.** The SkiErg has
  no gate, and the ghost can be on the far side of the loop, a chord of
  56 m away. The camera stands back from the midpoint of that chord along
  the tangent at the live athlete, not along the lane, and moves back
  until the two athletes are in 0.9 of the width of the picture. Its lag is
  in the frame of the live athlete.
- **A seek** that takes the aim more than 100 m from the athlete along the
  lane starts the camera again at the athlete.
- **The lens of the rowing camera opens in a turn.** There the camera is
  on the turn behind the boat and sees a shell from the side. The lens
  opens until the ends of the shell of the live boat, and those of the
  ghost while the camera frames it, are in 0.95 of the picture, to 42° at
  the most. On a straight the lens does not change.

## Consequences

- The boat has no jump of its direction after the finish. The finish glide
  of ADR 0034 goes on in the race lane: the turn starts 8 m after the line.
- The return lane has room for one boat, thus the two boats are in one file
  there. The turn of the ghost is 19.6 m longer than that of the live boat.
  At the same logged distance the ghost is that much behind in the return
  lane, and a ghost that leads by that much is drawn in the live boat.
- The ghost needs 26.8 m more for a lap. After some laps two boats at the
  same logged distance are not at the same place.
- The turn before the start crosses the lines of buoys of lanes 3 to 6. The
  boat does not go back to the start bridge: after the turn it is in its
  lane at 32.5 m.
- Behind a rider in a bend of the velodrome the camera stays 1.4 m inside
  the measuring line within 1 cm, at each playback rate. With the lag in
  the scene it was 0.67 m off that place at the speed of the log and 0.63 m
  at four times the speed (11 m/s): the rate of the damping increases with
  the speed of the playback, thus the higher rate was not worse.
- The camera is on the route behind the athlete, thus it is over the water
  on the whole circuit. The one end of the water is behind the start line
  (`Course::water_behind`).
- The widest lens of the pair is 37.8°, on a viewport of aspect 0.45 in the
  turn after the finish.
- The joints of a straight and a turn are not exact: the route is a curve
  through points at each degree of the turn, within 1 mm of the half circle
  and 0.3° of its direction. The curvature has a step there. A boat does
  not turn like that; no source gives the way into a turn.
