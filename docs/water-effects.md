# Water effects

This document describes the rowing water and the effects on it: the wake,
the catch spray and the drive mist of the RowErg, and the snow trail and
pole spray of the SkiErg. The BikeErg has no effects.

| Part | File |
| --- | --- |
| Water surface | `qml/RowPlay/Replay/RowingWater.qml`, `rowing-water.frag` |
| Water under the cockpit of the rival | `qml/RowPlay/Replay/RowingWaterWell.qml` |
| Particles | `qml/RowPlay/Replay/WaterEffects.qml` |
| Values from Rust | `crates/rowplay-viewmodel/src/replay/water.rs` |
| Budgets for each tier | `crates/rowplay-geometry/src/quality.rs` |

Sources: [source-map.md](source-map.md).

## Division of work

Rust supplies meaning and timing, and all of it comes from the replay:

- A catch occurred.
- The blades are in the water in the drive.
- The speed of each lane in the scene.
- A seek or a load occurred.
- The positions of the trail behind the stern.

Qt Quick 3D Particles does all other work. Qt owns the emit time, the
flight, the fade and the random values of each particle. The repository has
no particle code in Rust or C++, and no instance table for the effects.

The effects are random. Only the gate walk uses a fixed seed.

## Water surface

`RowingWater.qml` draws one flat plane of 6000 m, fixed in the world. The
boat moves across it. The texture does not scroll, and no speed term
exists.

- The normal map is `water-normal.png`, one 8 m tile, repeated 750 times.
  `the_water_tile_matches_the_scene` in `asset_hashes.rs` holds the tile
  size to the generator.
- The body colour is `RowingStyle.water` (`#33464a`).
- From the Medium tier up, the surface adds a mirror image of the scene. A
  second view draws the scene from a camera mirrored in the water plane, at
  half size. Fresnel's law divides the light between the body colour and
  the mirror image (ADR 0016).
- At the Low tier there is no mirror image. Qt shades the surface as a
  `PrincipledMaterial`, with a smaller normal strength.
- The shader discards the surface in the cockpit opening of each hull. The
  cockpit floor is below the waterline, and the water must not cover the
  feet. The opening follows the section law of the hull
  (`RowingHullSections`), in the frame of the hull.
- The hull of the rival is translucent. `RowingWaterWell.qml` puts a small
  water plane below its keel, to close the view through its opening.

The particles are on a content layer that the mirror view does not draw.
Thus the mirror image does not show them.

## Budgets

`RenderQuality::budgets` gives the budgets. `Replay.tierSettings` sends
them to QML as `wakeCap`, `sprayCap` and `sprayPerCatch`.

| | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Wake particles for each lane (live and ghost) | 0 | 20 | 32 | 52 |
| Droplet pool (live lane) | 0 | 64 | 80 | 112 |
| Droplets for each side at each catch | 0 | 7 | 8 | 10 |

The effective tier applies. If the quality governor lowers the tier, the
budgets go down with it.

Qt allocates each particle type one time, at the Ultra values: 52 discs for
each wake and 112 droplets. The tier sets the life span of the wake and the
burst count. Do not bind `maxAmount` to the tier, because Qt resets a
particle type when its `maxAmount` changes.

The droplet pool is not a limit that the scene applies. At a playback rate
of 1, the mist and one burst stay below the pool of each tier. At high
playback rates the bursts overlap, and Qt uses the oldest droplets again
before their life ends.

## Conditions for the effects

`water::effects_on` and the `allowed` property of `WaterEffects.qml` turn
the effects off in these conditions:

- The sport is the BikeErg.
- The tier is Low.
- Reduce motion is on.
- The environment has `ROWPLAY_WATER_EFFECTS=off`.

`ROWPLAY_WATER_EFFECTS=off` changes only the look. Use it for fit captures
and contact captures, where spray can hide a defect at the blade, the
basket or the waterline.

## Water bundle

Rust writes `Replay.waterFrame` one time for each frame. It is an array of
ten floats, separate from the pose frame. `Replay.waterLayout` gives the
offsets by name, from `water::layout_json`.

| Name | Content |
| --- | --- |
| `enabled` | 1 when the effects are on |
| `catchCount` | Count of catches on the live lane |
| `mist` | 1 while the drive mist is on |
| `wakeRate`, `ghostWakeRate` | Wake particles for each second |
| `wakeLifeMs`, `ghostWakeLifeMs` | Life span of a wake particle |
| `seekSerial` | A counter that increases at each seek and load |
| `emitterZ` | Position of the wake emitter on the rig, along z |
| `spraySpeed` | Mean start speed of a droplet of the spray (m/s) |

The layout also carries constants: `wakeHeight` (0.02 m), `stampSpacing`
(0.18 m), `mistRate` (21), `wakeMax` (52), `sprayMax` (112), `gravity`
(9.80665 m/s²) and the direction of the spray and its variation
(`sprayDirection`, `sprayVariation`).

Rust also supplies `Replay.wakeTrail` and `Replay.ghostWakeTrail` from
`water::wake_trail`. Each is a list of `[x, z]` positions in the frame of
the lane, nearest the stern first. It has one position for each wake
particle of the tier.

### Wake rate and life span

- The hull speed is the slope of the distance curve
  (`Playback::position`), which has no jump at a stroke, plus the speed of
  the stroke surge (`Playback::surge`, ADR 0039). With reduced motion the
  surge is not drawn and has no part in it.
- Scene speed = hull speed x playback rate x the scale of the lane
  (`Course::lane_scale`, ADR 0030). On the rowing course the scale is 1
  for both lanes; on the SkiErg loop it is 0.188 for the live lane and
  0.163 for the ghost lane.
- Rate = scene speed / 0.18. This gives one particle for each 0.18 m of
  travel in the scene.
- Life span = budget / rate. Thus the number of live particles is
  approximately the budget of the tier.
- The maximum life span is 20 s (`WAKE_LIFE_MAX_MS`). A lane that does not
  move emits nothing.

Qt particles live for a time, not for a count. At a constant speed the wake
has the budget of the tier. While the speed changes, the wake is a small
quantity longer or shorter.

## Particle system

`WaterEffects.qml` holds one `ParticleSystem3D` in a `Loader3D`. The
emitters are children of the lane nodes. A lane node carries only the
position on the course and the yaw. Thus the velocities are in the frame of
the lane, and the particles stay level. The particles are in world space: a
wake particle stays where the emitter put it.

All particles are `SpriteParticle3D` types with a round sprite that Qt
Quick draws. The application ships no image file for them.

### Wake

- Each lane has two emitters at the stern, one for port and one for
  starboard. Each emits half of the rate. The port emitter is 0.18 m
  farther astern, so the stamps alternate and the wake opens in a V.
- A disc lies flat on the water, 0.02 m above it. Its radius is 0.44 m
  times a scale that goes from 0.42 to 0.90 during its life.
- A disc moves 0.6 m to its side during its life.
- The discs are white in the two themes. The start opacity is 0.45 for the
  RowErg and 0.30 for the SkiErg. The fade is linear during the life.
- Set the `direction` of each `VectorDirection3D`. The default of Qt is 100
  units for each second upward.

The RowErg wake starts at the stern of the hull as the scene draws it.
`sternOnLane` maps the farthest point astern of the hull model, on its
centre line at the waterline, into the frame of the lane. The start point
is on the water, `wakeHeight` above it: the heave and the pitch of the hull
(ADR 0037) do not move it up or down. It follows the stroke surge, and the
rate of the wake is that of the hull speed: the speed of the distance curve
plus the speed of the surge (ADR 0039). Thus the stamps have one spacing
along the water. The stern is 3.9 m astern of the rig
(`row_equipment::HULL_STERN`). The web renderer uses a fixed point 4.15 m
astern on the lane.

If the hull model has no bounds, the wake starts at `emitterZ` on the rig,
and the scene logs `replay water: no hull node`. The gate walk fails on
that line. Where Qt Quick 3D does not draw, the scene does not do the hull
lookup.

The SkiErg has no hull. Its trail starts at `emitterZ`, 1.6 m behind the
skier as the scene draws it, with the surge. On the lane of the SkiErg, -z points astern. On the lane of the
RowErg, +z points astern.

### Catch spray and drive mist

- One emitter is at each blade of the live lane, or at each pole basket.
  It is below the middle of the blade leaf or basket, 0.1 m above the
  surface.
- When `catchCount` increases, each emitter bursts `sprayPerCatch`
  droplets. For the SkiErg, the catch is the pole plant.
- While `mist` is 1, each emitter also emits 21 droplets for each second.
  Rust sets `mist` for the RowErg only, while the replay plays and the
  drive progress is between 0.104 and 0.845: the centre of the blade is
  in the water in real sculling (`motion_graph::BLADE_CENTRE_WET`). The
  drawn blade is in the water for longer (ADR 0032).
- The start speed of a droplet is `spraySpeed`. For the RowErg it is the
  speed of the middle of the blade through the water at its entry
  (`water::blade_entry_speed`, ADR 0039): 2.4 m/s to 4.3 m/s for a hull at
  3 m/s to 5 m/s. For the SkiErg it is the web's 2.38 m/s.
- The direction is that of the web renderer: 0.295 outward, 0.894 upward
  and 0.337 astern. The variation for each axis is 0.147, 0.326 and 0.147
  of the speed.
- A `Gravity3D` affector pulls the droplets down at the standard gravity,
  9.80665 m/s².
- A droplet lives 0.45 s to 0.83 s. Its radius is 0.04 m times a scale of
  0.55 to 1.65, and it shrinks to a scale of 0.44.
- A `TrailEmitter3D` follows each droplet. It puts 75 discs for each
  second at the position of the droplet. A disc does not move. Its radius
  is 0.035 m and its opacity is 50 %. In 80 ms it shrinks to 0.3 times its
  radius and fades out. Thus each droplet draws a short streak behind it.
  The trail has 6 discs for each droplet at most (`sprayMax` × 6).
- The droplets use the foam colour of the theme (`Replay.foamColor`).

## Play, pause and seek

Qt draws the window again on each frame while a `ParticleSystem3D` exists,
if it runs or not. A paused replay must not draw frames. Thus the system
exists only while the replay plays with the effects on, and for 1 s after a
pause.

- **Play.** The scene makes a new system. On its second frame, the system
  puts down the trail of each lane: one positioned burst for each position
  in `wakeTrail`. An older stamp gets a shorter life, a larger scale and a
  larger offset to its side. Thus a boat that moves always has a wake. The
  trail stops at the start line.
- **Pause.** The emitters stop. The particles continue for 1 s, which is
  sufficient for the spray in the air to land. Then the loader unloads the
  system. A paused replay shows no wake and no spray.
- **Seek or load.** `seekSerial` increases, and the scene unloads the
  system immediately. The next play makes a new system.

## Gate walk

In gate mode (`Settings.gateMode`), the particle system sets
`useRandomSeed` to false and `seed` to 7. In other runs the seed is random.

The particles use the wall clock. Thus two runs give different pixels, also
with the fixed seed, and the `water-*` captures have no run-to-run bound.

The water walk makes these captures:

| Capture | Content |
| --- | --- |
| `water-row-middrive` | The rower with a rival, paused in the drive |
| `water-row-middrive-off` | The same frame after the system unloads |
| `water-ski-plant` | The skier immediately after a pole plant |

`gateReport` in `WaterEffects.qml` writes one line for the gate.
`qml_runtime_gate.rs` does these checks on the lines and the captures:

- In the tier cycle, each tier reports the budgets of the table above, and
  no particle system exists, because that replay did not play.
- In the water walk, the scene bursts at a catch and puts down the trails
  after the seek.
- The seed is `fixed 7`, and the allocation is `52/52/112`.
- Each wake starts on the centre line, 3.9 m astern, 0.02 m above the
  water (`wakeHeight`).
- At the pause in the drive, the mist is on and the two blade leaves are
  below the water plane.
- After the pause, the particle system unloads, and the application becomes
  idle. Since the unload, at least one frame starts: it removes the
  particles, and it shows that the count operates. Since the settle, two
  frames start at most, and then none for 0.9 s after the swap of the last
  one. The settle ends when the system is unloaded and the 6 frames that the
  scene draws after each pause are done. Zero frames since the settle are
  correct: the unload can come before the last of the 6 frames, and Qt asks
  for one more frame only while vsync operates. Thus the bound of two frames
  can miss one stray frame, and the check also fails on each frame that
  starts after the settled scene was quiet. The start of the count is not a
  fixed time, because the frames come late on a slow renderer.
- The SkiErg walk makes a new system, puts down the trail and bursts at the
  pole plant. Its trail starts 1.6 m behind the skier, 0.02 m above the
  snow.
- A minimum of 40 pixels of `water-row-middrive` are different from
  `water-row-middrive-off`. This check runs only if Quick 3D operates and
  `QSG_RHI_BACKEND` and `ROWPLAY_SMOKE_SCREENSHOT_DIR` are set. The
  default offscreen walk does not do it.
- The log does not contain `replay water: no hull`.

## Differences from the web renderer

| Topic | Web renderer | This application | Reason |
| --- | --- | --- | --- |
| Wake length | The newest n stamps | Particles with a life span for approximately n | Qt particles live for a time |
| Wake fade | Opacity `√f · f · 0.22` by rank | Linear fade from 0.45, or 0.30 on snow | Qt fades linearly. The water and the snow are lighter than those of the web, so the peak is higher |
| Wake start | 4.15 m astern on the lane | The stern of the hull, 3.9 m | The wake must start at the hull |
| Wake after a seek | Empty, then it grows | Put down immediately at the next play | A boat that moves must have a wake |
| Pause | The wake and the spray stay | The system unloads after 1 s | A paused replay must not draw frames |
| Spray start | A fixed offset from the lane | The blade or the pole basket | The spray must start where the blade or basket touches the surface |
| Drive mist | Smaller droplets, 35 % chance for each frame and side, stops at 55 % of the pool | The burst emitter, 21 droplets for each second and side | One emitter does the two tasks, and the rate does not change with the frame rate |
| Spray effort | Velocity and size increase with the stroke intensity | No effort term | Rust carries fewer values |

## Open work

The final check of the replay is tracked in
[#259](https://github.com/shenghaoc/rowplay-qt/issues/259). These items are
open for the water effects:

- Acceptance of the look in the two themes and at all tiers.
- Blue-hour captures of the water walk. CI makes the captures in the light
  theme only.
- Frame time with the effects on and off. Measure five runs on the
  reference machine (Intel UHD 630). Measure also on the Apple M5. The
  limits are: p95 at or below 22 ms at Low and Medium, a median rise of
  0.5 ms maximum, and a particle update of 0.2 ms maximum.
- Adjustment of the emit rates.
- The SkiErg trail in the light theme. The snow is almost white, so a white
  disc of 0.30 opacity is almost not visible.
- Foam against the hull (a bow wave and a waterline band). It is not built.
  The design is a term in the water material.
- Blade puddles. They are not built, and the web 3D renderer has none.
- A spray effort term from the stroke intensity. Add it only if the spray
  looks flat.
