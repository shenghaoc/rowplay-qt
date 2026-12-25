# ADR 0030 — The replay course is a route at an explicit scale

Status: accepted

## Context

The replay put each athlete on a circle of 30 m and made 1,000 logged
metres one lap of it. The athletes thus moved at 0.19 of their logged
speed, and each module that needed a speed on the screen calculated the
circle again. A venue with a real line (a rowing course, a 250 m
velodrome, a ski loop) has no place in that calculation.

## Decision

- A course is a route, a scale and an offset for each lane
  (`rowplay-viewmodel::replay::{route, course}`).
- A venue supplies its route as points with an up direction. `Route` reads
  the line by arc length and gives a position and a frame: the tangent, the
  normal and up. The normal is to the right of the direction in which the
  line was drawn, and it is in the surface. Thus a lane follows a banking.
  Between two points the up direction is on the same cubic curve as the
  position, thus the slope of a banking has no step at a point and a lane
  at an offset has no corner there.
- The target scale is 1: one metre on the screen for each logged metre. The
  scale is a field of the course and not a result of other constants.
- The length along a curve of the route is an integral with a controlled
  error, thus one metre of arc length is one metre of ground on a sharp
  bend also. `Route::new` refuses a line whose surface has no frame between
  two points (the up directions are a right angle or more apart, or their
  blend is along the line), and `Route::circle` refuses a radius that is
  not a positive number.
- The live lane and the ghost lane are offsets across the route. Two
  athletes with the same distance are on one line across the course. A lane
  on the outside of a bend is longer than the route.
- A closed route goes round. An open route turns back at its ends, and each
  lane keeps its side of the water.
- A sport with no route from its venue keeps the scaled loop of 30 m.
- The RowErg rows the line that the rowing venue exports
  (`assets/replay/authored/rowing-course-line.json`): the 2,000 m
  centreline, with the live boat in lane 2 (−18.75 m) and the ghost in
  lane 1 (−31.25 m). The scale is 1. A workout longer than 2,000 m rows a
  circuit: after the finish the boats turn into a return lane and come
  back to the start (ADR 0038).
- The BikeErg rides the measuring line of the modelled velodrome
  (`velodrome::point`, ADR 0029), one node for each column of the track
  mesh, with the up direction of the banking. This route is a closed cubic
  spline (`Route::spline`): the curvature has no jump at a node, and the
  lean of the riders comes from the curvature (ADR 0039). The rowing
  circuit and the loop are not splines. The circuit has a straight that
  meets a half circle, where the curvature itself has a jump and a spline
  waves. The ghost is on the stayers' line. The scale
  is the length of the route over 250 m, 1 within 0.0001 %.
- The SkiErg keeps the scaled loop.

## Consequences

- A venue changes to the true scale when it exports its line. Only
  `Course::for_sport` changes.
- `Course::gap` is the one distance between the athletes along the course
  as drawn: the shorter way round a closed route or a circuit, and folded
  at the ends of an open one. The camera gates and the BikeErg gate step
  read it.
- The direction of travel on an open route reverses at one point. No sport
  uses an open route: the rowing course is a circuit (ADR 0038).
- The scene reads the x, the z and the yaw of a placement. A venue with
  banking or height must also draw `Placement::y` and `Placement::bank`.
- The chase camera takes its lateral direction from the normal of the route
  (`Placement::nx`, `Placement::nz`), which keeps its side when an open
  route turns back. On the loop the normal is the radial direction.
- On the straight rowing line the pair of boats has the long lens of the
  rower alone (20°). The comparison pullback puts the camera 21 m to 64 m
  behind the pair on a landscape viewport. The camera stays over the water
  that the boats use, 100 m behind the start line and 165 m after the
  finish line (`Course::water_behind`). Where the pullback needs more, as
  on a portrait viewport at the start line, the camera stands at the end
  of the water and the lens opens until the pair is in the picture: to
  31.8° at the most, on a viewport of aspect 0.45.
