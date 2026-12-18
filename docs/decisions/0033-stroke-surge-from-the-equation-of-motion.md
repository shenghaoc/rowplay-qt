# ADR 0033 — The surge in a stroke comes from the equation of motion

Status: accepted

## Context

The boat moved ±0.48 m and the skier ±1.45 m about the mean distance in each
stroke. These were authored values in metres on the screen. The scene has a
scale of 0.19, thus the athletes went back on the course in each stroke. The
hull roll came from a phase that each frame moved forward, thus a seek and
playback gave different frames.

## Decision

- The position is `d(t) = d̄(t) + A(t) · g(φ(t))`
  (`rowplay-core::replay::surge`). `d̄` is the curve of ADR 0031.
- `φ` is a monotone cubic curve through the moment of each row (ADR 0035):
  in a log of strokes the end of the drive of each stroke is on its logged
  sample, and the catch is not. The cadence has no jump. The BikeErg uses
  it for the pedals.
- `g` is the periodic solution of the equation of motion, in metres. It is 0
  at the moment of the row: the end of the drive in a log of strokes, and
  the catch in a log of splits. For the RowErg, the blade force and the hull drag move the
  centre of mass, and the body moves the hull about it. For the SkiErg, one
  pole push acts against glide friction and air drag.
- The solutions are a table over the stroke rate and the mean speed, made
  one time for the process. The size of the force is not an input: the
  periodic condition gives it.
- The body of the rower is the posed athlete: the centre of mass is that of
  the segment masses of Winter (2009) on the joints of the posed skeleton
  (`rowplay-viewmodel::replay::body::mass`). `rowplay-core` has it as a
  record of two tables (`replay::rower_centre`), which a test compares with
  the posed body.
- `A` is from 0 to 1. It is 0 at the edge of a rest, and it becomes smaller
  where the surge is faster than the mean speed. The distance never
  decreases.
- The surge has the scale of the course. The chase camera and the HUD stay
  on the mean distance. The wake starts at the stern of the drawn hull, with
  the surge, and has the rate of the hull speed (ADR 0039). The close-up of
  the capture gate aims at the drawn athlete, thus it moves with the surge.
- The pitch of the hull follows the centre of mass of the rower (ADR 0037
  gives it from the float of the hull). The roll is
  gradient noise (the crate `noise`) over the strokes, with the workout
  identifier as its seed.
- The BikeErg has no surge, because the speed ripple of a crank turn is less
  than 1 %.
- Each motion of an athlete is a pure function of the replay time. There is
  one exception: the damping of the chase camera keeps its state between
  frames. It makes the view smooth and does not move an athlete. A seek puts
  the camera at its rig in one frame, in a pause and in playback.
- A workout with splits only gets a full number of strokes for each split,
  thus a catch is on each logged sample there.
- Of the rows at one time the last one stays in the timeline, as in the
  distance curve, thus the phase and the distance of a row are at one time.
- The feather and the squaring have their times on the replay clock
  (`StrokePose::clock`), and the channels of the motion graph have the
  speed and the acceleration of the phase there.

## Consequences

- The RowErg rows at the true scale (ADR 0030), thus the surge has its full
  size on the screen. The SkiErg loop draws it at 0.19 of its size.
- At 34.7 spm and 4.61 m/s the model gives a speed range of 2.44 m/s, with
  the minimum 0.145 s after the catch. Holt et al. 2020 measured
  2.27 ± 0.20 m/s and 0.14 ± 0.03 s, and the test holds each to one
  standard deviation. The centre of mass of the posed body travels 0.69 m
  in a stroke. The time of the minimum is that of a parabola through three
  points of the solution.
- The acceleration of the hull at 35.1 spm and 4.61 m/s, against Holt et
  al. 2021 (PMC8378734, Table 1, men's singles): in the drive the largest
  deceleration is 9.38 m/s² (11.8 ± 1.4) and the largest acceleration
  4.76 m/s² (5.20 ± 0.78). The model has no first peak of its own (2.35 ±
  0.98); a kink of the posed centre of mass at 0.28 of the drive gives a
  local peak of 1.94 m/s². The deepest deceleration of the cycle is
  13.51 m/s², 0.093 s before the catch, when the legs start their drive
  and the body still comes forward. A test records these figures.
- In the recordings of the tests, the drawn athlete is at most 0.69 m from
  the HUD distance on the RowErg (demo workout 1007; 0.61 m in the fixture
  `rower-steady`) and 0.10 m on the SkiErg (demo workout 1015; 0.08 m in
  `ski-steady`), in metres of the workout. These are results for those
  recordings and not limits: where a split slows into a rest, the curve of
  ADR 0031 alone is farther from the HUD distance.
- The preparation of a workout takes approximately 20 µs for each stroke
  (0.1 s for 5,000 strokes), on the thread that loads the workout.
- The roll noise has a size of 0.0301 rad, which gives the measured mean
  range of 1.7° with the blade windows of the single scull.
- `noise` 0.9 brings `rand` 0.8 and its two small crates. The tests use a
  newer `rand`, thus the lock file has two versions.
