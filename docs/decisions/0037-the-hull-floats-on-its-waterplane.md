# ADR 0037 — The hull floats on its waterplane

Status: accepted

## Context

The single scull had a vertical movement and a pitch with authored sizes:
a bob of 0.13 m for each unit of a channel of the legs and the trunk, and a
pitch that the published range sized (0.4°, ADR 0033). An `intensity` of
the stroke, a sum of the watts, the distance and the rate with authored
weights, scaled the bob. The SkiErg had a bob of 0.08 m for each unit of a
rebound channel.

## Decision

- **The hull floats** (`hull_float`). The heave has the stiffness
  `ρ · g · A` and the pitch `ρ · g · I`: `A` is the area of the waterplane
  and `I` its second moment about the transverse axis through the centre
  of flotation (Newman 1977, *Marine Hydrodynamics*, chapter 6). The two,
  the volume under the water, the centre of buoyancy and the centre of
  flotation come from the hull mesh of `rowing-shell.glb`
  (`the_float_constants_are_the_hull_mesh`).
- **The loads** are the weights and the inertial forces: the centre of mass
  of the posed rower (ADR 0033) with its two accelerations in the shell,
  the acceleration of the hull that the equation of motion gives, the
  blade force and the drag. The trim and the float are the means over a
  stroke: the equilibrium at the mean centre of mass.
- **The answer** is that of a mass on a spring with a damper. The mass has
  the water that moves with the hull, from the strip theory with
  `ρ · (π / 2) · b²` for each metre of a section (Newman 1977, chapters 4
  and 7). The damper is the critical one. No damping of a rowing shell is
  published.
- **The authored movements are removed**: the bob of the rower and of the
  skier with their channels, the pitch by the published range, and
  `intensity` with its weights. The amplitude and the fatigue of the
  stroke pose, which nothing read, go with `intensity`.
- **The wake is on the water.** Its start is below the stern at the wake
  height: the heave and the pitch of the hull do not move it.
- The skis are on the snow and the bike is on the track: they have no
  vertical movement.

## Consequences

- The published pitch range is a check and not an input. The model has
  0.51° to 0.55° at 20 to 40 spm, and the published range is 0.3° to 0.5°
  for 13 scullers (Loschner, Smith and Galloway, ISBS, "Intra-stroke boat
  orientation during single sculling"). The equilibrium of the weights
  alone has 0.546°: a rower of 88.8 kg whose centre of mass goes 0.671 m
  along a hull of 7.8 m. At 32 spm the bow moves 3.6 cm, and Sinclair,
  Greene and Smith (ISBS, "The effects of horizontal and vertical forces on
  single scull boat orientation while rowing") measured up to 3.5 cm for
  eleven men at 32 spm. The two papers were read in their abstracts only.
- The damping has no source, and it moves the result: at 30 spm the range
  is 0.67° with 0.3 of the critical damping, 0.53° with the critical
  damping and 0.44° with 1.5 times that
  (`the_damping_moves_the_pitch_range`).
- The heave is 2 to 3 mm in a stroke. The bob was 19 mm.
- The trim is 0.07° with the bow down, and the hull is 1.9 mm below the
  level float of the mesh, because the float of `docs/hero-fit.md` has no
  sculls.
- The natural frequencies are 1.26 Hz in the heave and 1.68 Hz in the
  pitch. The added mass is the limit for a high frequency. At the
  frequency of the strokes it is larger.
- The answer is that of the periodic stroke at the stroke rate of the
  moment, also in a standing start and where the rate changes.
- The tips of the hull stay 2 mm above the water at the least
  (`the_ends_stay_above_the_water`).
