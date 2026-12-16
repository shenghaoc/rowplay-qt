# ADR 0032 — The RowErg stroke timing comes from published data

Status: accepted

## Context

The logbook has no drive time. The replay had a drive part of 0.38 of the
stroke, with authored changes for the rate, the power and the duration. The
times of the legs, the trunk, the arms and the blade were authored also.

## Decision

- The drive part follows the stroke rate with the line that Kleshnev
  published (39 % at 20 spm, 54 % at 40 spm). It has no other input
  (`stroke_model::rower_drive_share`).
- `stroke_model::drive_fraction` is the one place that decides the drive
  part. Measured drive and recovery times of the PM5 can go there.
- The legs, the trunk and the arms have their published start, peak speed
  and end in the drive, and the legs and the trunk in the recovery
  (`motion_graph`). No table exists, thus the values come from graphs. The
  speed of the legs and the trunk fits the published curves. The comments
  there name the values that have no source.
- The blade height of the single scull (`row_equipment::rower_blade_height`:
  8 cm clear in the recovery, 11 cm deep in the drive) is the base. The
  blade goes in at the published time: it is at its recovery height at the
  catch, its centre goes through the surface at 10.4 % of the drive and it
  is at its full depth at 16.2 % (`motion_graph::BLADE_ENTRY`). The arms
  go away at the published time also: their speed has its peak at 0.33 of
  the recovery (`ARMS_RETURN`).
- The published exit of the blade (the centre is out at 84.5 % of the
  drive) is the one value that this athlete on this boat does not have.
  The hands go down 8.5 cm to lift the blade, and before the finish they
  are at the trunk: with the published exit the hands go up to 7.7 cm into
  the abdomen, and `cargo xtask hero-fit` counts 216 triangles of a hand
  through the body at the finish. A shorter draw removes them only at a
  finish angle of approximately 36°, which is three standard deviations
  under the published 43.5°. Thus the published finish angle stays, and
  the blade comes out from 0.10 to 0.33 of the recovery, while the hands go
  away (`BLADE_EXIT`). These two values have no source: they are the
  earliest exit at which no triangle of a hand goes through the body. The
  drive mist keeps the published window.
- The feather takes 0.25 s, from the time the centre of the blade leaves
  the water, and the squaring 0.35 s, to the time it goes in again. These
  are the nominal times, at each rate up to 30 spm. At a higher rate the
  blade is in the air for a shorter time, and each of the two takes at most
  one half of that time: the squaring takes 0.31 s at 36 spm and 0.27 s at
  40 spm.
- The oar angles are 62.0° at the catch and 43.5° at the finish (Holt et
  al. 2020). `rig_pose` owns the sweep of the oar: they are its
  `ROW_SWEEP_CATCH` and `ROW_SWEEP_FINISH`.
- The catch of each stroke is on its logged sample.

## Consequences

- The drive is longer than before at each usual rate. The fixed phases of
  the checks moved: the finish is at step 970 of 2,000 and not at 760.
- On the single scull modelled in Blender (`row_equipment`), the oar is
  at 57.57° at the catch and 43.51° at the finish, inside one standard
  deviation of Holt et al. The pins are 18 mm nearer to the stern than
  before (0.267 m from the seat datum, not 0.285 m): with the blade at its
  recovery height at the catch, the hands are 8.5 cm higher and the oar
  reached 55.98° only. Every joint of the RowErg is in its normal
  range: the shoulder's axial rotation is −33.71° to 13.28° against the
  70° limit.
