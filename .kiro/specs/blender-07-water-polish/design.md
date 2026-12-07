# Blender Phase 7 — wake, foam and spray: audit and design (Phase 7.0)

Written 2026-12-07 on `blender/07-water`, from rowplay-qt `main` after ADR
0020. Web references are to rowplay at the pin `173c6fa`; Studio's to
`3d406a5` (`docs/source-map.md`). The web's code was read, never run. Nothing
is implemented by this document. The task list built from it is in
[tasks.md](tasks.md).

Revised the same day on the owner's direction: the effects are Qt Quick 3D
Particles, declared in QML, and they are random, as the web's are. An earlier
draft made every effect a function of the replay state and built its own
instance tables for that. Both are dropped (section 4).

## 1. What exists in rowplay-qt

The Qt scene draws no wake, foam or spray. The rowing water is one flat
`PrincipledMaterial` plane with the Phase 3 normal map, fixed in the world
(`qml/RowPlay/Replay/RowingWater.qml`).

| Item | Where | Tested | Used at runtime |
| --- | --- | --- | --- |
| Wake, spray and per-catch budgets | `rowplay-core` `replay/quality.rs:77-116` | `budgets_match_the_documented_tiers` (`quality.rs:163`), against Studio's table | `tier.rs:106-107` sends `wakeCap` and `sprayCap` to QML; no QML reads them. The per-catch count is not sent |
| `ParticlePool` (Euler droplet pool) | `replay/motion.rs:172-296` | `particle_pool_spawns_integrates_and_expires` (`motion.rs:693`), a unit re-expression | No consumer: dead code. Slice 7.1 removes it; Qt's particle system does its job |
| `catch_events` (phase crossings) | `replay/motion.rs:144-170` | `catch_events_reports_and_suppresses_correctly` (`motion.rs:684`) | No consumer |
| `catch_transitions` (stroke-index steps) | `replay/stroke_model.rs:688` | `detects_catch_transitions_without_firing_on_seeks` (`stroke_model.rs:882`) | No consumer |
| `theme.foam` (`#ffffff` light, `#bcd3dd` dark) | `replay/theme.rs:48-49,126,153` | None: the palette fixture that pinned it was recorded from a run and went with ADR 0020 | No consumer |
| `blade_water` contact channel | `replay/motion_graph.rs:610-653` | Unit tests in `motion_graph.rs` (`:923-971`) | Live: blade burial, oar feather and the hull-roll damping (`course.rs:183`) |

## 2. What the web draws

All references are `src/lib/replay/renderer3d.ts` unless another file is
named.

### Wake trail (RowErg foam, SkiErg snow)

- **Budget.** `QUALITY.wake` segments per lane: 0 / 20 / 32 / 52
  (`:74,92,110,128`). Built when `wake > 0` and the sport has a
  `trailColor` (`:1220-1227`): RowErg and SkiErg white, BikeErg none
  (`:646,674,701`). One trail for the live lane and one for the ghost.
- **Geometry and material.** Each segment is its own mesh on a shared
  `CircleGeometry(0.44, 10)` (`:1223`), with its own `MeshBasicMaterial`:
  unlit, transparent, no depth write, laid flat at y = 0.02, render order
  −1 (`:741-751`). The colour is the profile's fixed white, not themed.
- **Driver.** Replay distance only. `advanceWake` (`:3226-3230`) takes the
  frame's change in distance: it resets the trail under reduced motion, on
  a backward step or on a jump over 30 m; it adds to it on forward travel;
  a paused frame leaves it alone. The stamp point is the lane placement
  moved back along the course tangent by 4.15 m (RowErg) or 1.6 m
  (`:2813-2819`, ghost `:2931-2937`). Stroke phase and speed play no part,
  and the hull's stroke surge is not applied to the stamp point.
- **Law** (`WakeTrail.update`, `:759-802`). A new stamp is kept when the
  point has moved 0.18 m in the scene (`:763`). With `f = 1 − i/n` for
  the i-th newest of n: opacity `√f · f · 0.22`, scale `0.42 + (1 − f) ·
  0.48`, and a sideways drift of `(1 − f) · 0.6` m alternating port and
  starboard (`:792-800`).
- **Lifetime.** A stamp lives until n newer ones exist: 3.6 / 5.76 /
  9.36 m of scene trail. On the 30 m loop, 0.18 m of scene is 0.955 m of
  course distance (1.102 m on the ghost's 26 m loop).
- **After a seek** the trail is empty and regrows. Where the stamps fall
  depends on the frame rate.

### Catch spray and drive mist

- **Budget.** `sprayParticles` 0 / 64 / 80 / 112 and `sprayPerCatch` 0 /
  7 / 8 / 10 per side (`:79-80,97-98,115-116,133-134`). Live lane only.
- **Geometry and material.** One `InstancedMesh` of
  `IcosahedronGeometry(0.05, 0)` with an unlit `MeshBasicMaterial` in the
  themed foam colour (`:1231-1238`, `:2408`).
- **Catch burst** (`:2829-2849`). Fires while playing when the stroke
  index steps forward by 1 to 3 (`strokeModel.ts:373-382`). For each side,
  `sprayPerCatch` droplets start at the lane placement moved sideways by
  `sprayOffset` (2.2 m RowErg, 0.4 m SkiErg, `:644,672`), with ±0.21 m of
  jitter and y 0.10–0.18 m. Velocity is outward and backward, upward at
  1.35–2.90 m/s, all scaled by `effort = 0.85 + intensity · 0.85`. Life
  0.45–0.83 s; size 0.55–1.70 times effort. Every draw is `Math.random()`.
- **Drive mist** (`:2850-2876`). RowErg only, while the drive progress is
  between 0.08 and 0.78 and the pool is under 55 % full: each frame, each
  side spawns one droplet with a 35 % chance. Life 0.22–0.40 s.
- **Motion.** `ParticlePool.update(dt, 0, −5.5, 0)` (`motion.ts:85-170`)
  steps with the clamped wall-clock interval, which is zero while paused
  (`:2722-2724,2828`). Drawn scale is `size · (0.4 + 0.6 · fade)`
  (`:2878-2885`).
- **Switches.** Reduced motion clears the pool (`:2825-2826`). Governor
  level 3 turns spray off (`:2463-2467`); the wake stays.
- **Random.** The draws are random, the clock is the wall clock, and the
  mist rate follows the frame rate.

### What the web does not draw in 3D

- **Blade puddles.** None. The 2D renderer draws foam discs at the blade
  tips, sized by blade depth (`renderer.ts:1480-1486`), and at the pole
  tips (`renderer.ts:1718-1722`).
- **Hull-side foam or a bow wave.** None.
- The static ripple arcs (`renderer3dEnvironment.ts:1339-1366`) belong to
  the vendored venue, which the Qt rowing scene no longer draws.

The web's own tests of these are in `renderer3d.test.ts:6216-6261`.

## 3. The budgets

| Field | rowplay-qt (and Studio) today | Web at the pin |
| --- | --- | --- |
| Wake segments per lane | 0 / 16 / 28 / 44 | 0 / 20 / 32 / 52 |
| Spray pool | 0 / 40 / 48 / 72 | 0 / 64 / 80 / 112 |
| Droplets per side per catch | 0 / 4 / 4 / 6 | 0 / 7 / 8 / 10 |

**Where the port's numbers came from.** They are the web's own table
before rowplay#171 (`da0dc73`, 2026-07-22). Studio ported that table in
its Phase 8D (`31bbef9`, 2026-07-15), one week earlier, and rowplay-qt
took Studio's. rowplay#171 raised the three fields in the same change that
replaced the per-frame 0.9 m square stamps with the 0.18 m distance-sampled
discs and added the drive mist with its 55 % headroom rule. Studio's later
Phase 11 (`f5068d7`) took the new buoy counts and left wake and spray.
So the port's numbers were never a decision: they are a superseded web
table.

**Decided (owner, 2026-12-07): adopt the web's values.** They become each
tier's particle `maxAmount` (section 4), and are raised later only if an
effect looks thin. Slice 7.1 changes `quality.rs`, its test and
`docs/parity-coverage.md`; this change records the decision only.

- The old budgets belong to an effect the web no longer has. With the
  current law they shorten the trail (2.88 / 5.04 / 7.92 m against 3.6 /
  5.76 / 9.36 m) and leave the mist 22 / 26 / 39 pool slots against 35 /
  44 / 61.
- The web's source wins unless a divergence is recorded, and nothing
  records one.

## 4. The Qt design

**Use what Qt gives us.** Every effect is a `QtQuick3D.Particles3D` system
declared in QML: emitters, particles and affectors. There is no instance
table of our own, no particle code in Rust and no C++.

**Random is right.** Spray and mist are random, as the web's are. The same
replay time need not give the same picture twice. Determinism is kept only
where a test needs it: the gate walk fixes the particle system's `seed`
(`useRandomSeed: false`), and the fit and contact views run with the effects
off (section 6).

**Who owns what.** Rust keeps meaning and timing: a catch has happened, on
which side, where the blade is, whether it is in the water, and how fast the
boat is going. All of that comes from the replay; there is no speed model of
our own. Qt owns everything a particle does after that: when it is emitted,
where it flies, how it fades, and the random draws. The 241-float frame is
unchanged.

### The effects

- **Wake.** One `ParticleEmitter3D` at the stern of each lane's rig, live and
  ghost. Its particles are flat on the water and live in world space, so they
  stay where they were laid while the boat moves on; they spread and fade
  over their life. The emit rate is the lane's speed over the web's stamp
  spacing: scene speed / 0.18 m, where the scene speed is the replay's boat
  speed through the existing course mapping, times the playback rate. The
  life span is set so that about the tier's count are alive at once.
- **Catch spray.** One emitter at each blade tip. At each catch Rust reports,
  the emitter bursts the tier's per-side count (`burst()` or a
  `DynamicBurst3D`). The droplets start upward, outward and backward with
  variation, fall under a `Gravity3D` of 5.5 m/s², and shrink as they die.
  They are a `ModelParticle3D` or a `SpriteParticle3D`; the slice picks by
  look and cost.
- **Drive mist.** The same emitter, emitting at the web's rate while the
  blade is in the water during the drive.
- **Foam against the hull** (a bow wave, a waterline line) is a term in the
  water material, after Phase 6 is accepted (slice 7.6).
- **Blade puddles** are not built (owner decision, 2026-12-07). The 3D web
  has none. They could return after slice 7.6 with their own decision.

RowErg has all three. SkiErg has the trail as snow and the burst at the pole
baskets, with no mist. BikeErg has none.

### Seek, pause and the switches

- **Seek.** `reset()` clears the particles. The wake is then laid again at
  once, so a moving boat never sits without a trail: one positioned burst
  (`burst(count, duration, position)`) for each stamp behind the stern,
  older stamps with less life left, the positions from Rust.
- **Pause.** The system's `paused` follows the replay. Particles freeze and
  resume where they were.
- **Off.** No effect is drawn at Low, for BikeErg, under reduce motion, or
  with `ROWPLAY_WATER_EFFECTS=off`.

Checked in a scratch scene on Qt 6.11.2 before writing this, by counting the
pixels a capture changes:

- A world-space emitter moving at 0.9 m/s leaves a trail; `reset()` on a
  running system leaves one particle 0.2 s later, and the trail regrows.
- `startTime` does not lay a trail. It was the first choice for the seek. A
  system restarted with `startTime: 4000` put every warm-up particle at the
  emitter's current position: one particle's footprint, not a trail.
- Positioned bursts do lay one: 0.2 s after a reset the capture's changed
  region was as long as the steady trail's (137 px). The position is
  relative to the emitter's parent, not to the scene.
- Two captures 1.5 s apart on a paused system were identical.
- `loggingData.particlesUsed` is not a live count: it stayed at 20 after the
  reset that cleared the trail.

A scratch scene on an Intel UHD 630 held a 144 Hz display's frame with 112
time-driven sprite particles (worst frame 7.6–8.8 ms against 7.9–10.1 ms for
the water alone). The slice measures the real cost in the app.

### What still diverges from the web

| Topic | Web | rowplay-qt (planned) | Why |
| --- | --- | --- | --- |
| Wake trail's length | The newest n stamps, one each 0.18 m of scene travel, whatever the speed (`:763`, `:768-770`) | Particles emitted at speed / 0.18 m a second, each with a life span in seconds chosen so about n are alive | Qt's particles live by time, not by count. At a steady speed the two agree; while the speed changes the trail is a little longer or shorter than n stamps |
| Wake fade and spread | Opacity `√f · f · 0.22` and scale `0.42 + (1 − f) · 0.48` by rank; drift alternating port and starboard (`:792-800`) | Qt's fade and end scale over the particle's life; a random sideways drift | Qt's particle properties, set to look like the web's |
| Wake's start | The lane placement moved 4.15 m back along the tangent, ignoring the stroke surge (`:2813-2819`) | The emitter sits at the stern of the rig, so it follows the hull's surge and never lays a particle under the hull | An emitter on the hull is the simplest thing Qt offers, and it keeps the stern's waterline clear |
| Wake after a seek | Empty, then regrows (`:3226-3230`) | Laid again at once with positioned bursts | Owner direction: a moving boat never sits without a trail |
| Spray's start point | The lane placement moved 2.2 m sideways (`:644`, `:2830-2839`) | The emitter sits on the blade, at its tip | A fixed offset would put spray beside a blade that enters the water elsewhere, and Phase 6 can move the blade |
| Drive mist | Its own smaller, slower droplets; a 35 % chance per frame and side, so the rate follows the frame rate; stops when the pool is over 55 % full (`:2850-2876`) | The catch burst's emitter and droplets, at 21 a second a side (the web's rate at 60 frames a second); Qt reuses the oldest particle when the pool is full | One emitter for both, as the owner directed |
| Spray effort | Velocity and size scale with the stroke's intensity, 0.85 to 1.70 (`:2833`) | Not scaled | Less to carry from Rust. Added later if the spray reads flat |

The random draws themselves are not a divergence: the web's are
`Math.random()`, Qt's are its particle system's.

## 5. Values read from the web's source

ADR 0020: the web's code is read, never run. These values set the emitters'
properties, and the tests of what Rust still owns (the budgets, the catch
events, the wake's emit rate) take their expected values from them, with the
arithmetic shown, or re-express the web's own tests
(`renderer3d.test.ts:6216-6261`). No fixture is recorded from the web.

### Budgets (`renderer3d.ts:65-138`)

| Tier | `wake` | `sprayParticles` | `sprayPerCatch` |
| --- | --- | --- | --- |
| low | 0 (`:74`) | 0 (`:79`) | 0 (`:80`) |
| medium | 20 (`:92`) | 64 (`:97`) | 7 (`:98`) |
| high | 32 (`:110`) | 80 (`:115`) | 8 (`:116`) |
| ultra | 52 (`:128`) | 112 (`:133`) | 10 (`:134`) |

### Wake segment law (`renderer3d.ts:792-800`)

For the i-th newest of n stamps: `f = 1 − i/n`; opacity `√f · f · 0.22`;
scale `0.42 + (1 − f) · 0.48`; drift `(1 − f) · 0.6`, positive for even i
and negative for odd i, applied across the direction of travel as
`(x − dz · drift, z + dx · drift)` with `(dx, dz)` the unit step from the
next older stamp (`:782-796`). Worked for n = 20:

| i | f | Opacity | Scale | Drift (m) |
| --- | --- | --- | --- | --- |
| 0 | 1 | 0.22 | 0.42 | 0 |
| 1 | 0.95 | √0.95 · 0.95 · 0.22 = 0.203708 | 0.42 + 0.05 · 0.48 = 0.444 | −0.03 |
| 10 | 0.5 | √0.5 · 0.5 · 0.22 = 0.077782 | 0.42 + 0.5 · 0.48 = 0.66 | +0.30 |
| 19 | 0.05 | √0.05 · 0.05 · 0.22 = 0.002460 | 0.42 + 0.95 · 0.48 = 0.876 | −0.57 |

The disc's radius is 0.44 m (`:1223`) times the scale: 0.185 m at the
head, 0.385 m at i = 19. It lies at y = 0.02 (`:750`).

### Wake stamps (`renderer3d.ts:763`, `:2813-2819`, `:2931-2937`, `:3226-3230`)

- Spacing: 0.18 m in the scene. On the live loop (radius 30 m, 1000 m a
  lap, `:824-825`) the scene travels `2π · 30 / 1000 = 0.188496` m per
  metre of course, so a stamp every `0.18 / 0.188496 = 0.954930` m of
  course. On the ghost loop (radius 26 m, `:826`): `2π · 26 / 1000 =
  0.163363`, so every 1.101842 m.
- Stamp point in the web: the lane placement minus the unit tangent times
  4.15 m (RowErg) or 1.6 m (SkiErg).
- Trail length: `n · 0.18` = 3.6 / 5.76 / 9.36 m.
- Emit rate for the same spacing: scene speed / 0.18. At 4.5 m/s on the
  live loop the scene speed is `4.5 · 0.188496 = 0.848` m/s, so `0.848 /
  0.18 = 4.71` particles a second, and 20 of them are alive with a life
  span of `20 / 4.71 = 4.24` s.
- Web resets: reduced motion, a backward step, a step over 30 m.

### Catch burst (`renderer3d.ts:2829-2849`)

`effort = 0.85 + clamp01(intensity) · 0.85`, so 0.85 to 1.70 (`:2833`).
Sides in the order −1, +1; `sprayPerCatch` droplets a side. Each droplet
takes ten draws `u` in [0, 1), in this order:

| Draw | Value | Range |
| --- | --- | --- |
| 1 | x jitter `(u − 0.5) · 0.42` (`:2837`) | ±0.21 m |
| 2 | y `0.1 + u · 0.08` (`:2838`) | 0.10–0.18 m |
| 3 | z jitter `(u − 0.5) · 0.42` (`:2839`) | ±0.21 m |
| 4, 5 | vx `(rx · side · (0.35 + u₄ · 0.7) − tx · (0.45 + u₅ · 0.7)) · effort` (`:2840-2841`) | outward 0.35–1.05, backward 0.45–1.15, times effort |
| 6 | vy `(1.35 + u · 1.55) · effort` (`:2842`) | 1.35–2.90 m/s times effort |
| 7, 8 | vz, as vx with `rz` and `tz` and its own two draws (`:2843-2844`) | as vx |
| 9 | life `0.45 + u · 0.38` (`:2845`) | 0.45–0.83 s |
| 10 | size `(0.55 + u · 1.15) · effort` (`:2846`) | 0.55–1.70 times effort |

`(rx, rz)` is the outward unit radial at the lane placement and `(tx, tz)`
the unit tangent (`:2831-2832`). Worked, all draws 0.5, intensity 0.5
(effort 1.275), side +1, at a placement with radial (1, 0) and tangent
(0, 1): jitter 0; y 0.14; vx `(0.70 − 0) · 1.275 = 0.8925`; vy `2.125 ·
1.275 = 2.709375`; vz `(0 − 0.80) · 1.275 = −1.02`; life 0.64 s; size
`1.125 · 1.275 = 1.434375`.

### Drive mist (`renderer3d.ts:2850-2876`)

RowErg only; drive progress strictly between 0.08 and 0.78 (`:2854-2855`);
pool under `0.55 · capacity` (`:2856`). Per frame and side, one draw gates
the spawn at 35 % (`:2864`). Then: jitter `(u − 0.5) · 0.25` on x and z;
y 0.08; vx `rx · side · 0.2 − tx · (0.4 + u · 0.4)`; vy `0.35 + u · 0.55`;
vz likewise; life `0.22 + u · 0.18`; size `0.28 + u · 0.35`. No effort
scaling. At 60 frames a second that is 21 droplets a second a side, which
is the rate the Qt emitter uses.

### Flight and drawn size (`motion.ts:85-170`, `renderer3d.ts:2828`, `:2878-2885`)

- Gravity is −5.5 m/s² on y only, stepped on the clamped wall-clock
  interval.
- Drawn scale: `size · (0.4 + 0.6 · fade)`, `fade = remaining life /
  life`. At birth the scale is the size; at death 0.4 of it.
- The mesh is a radius 0.05 m icosahedron (`:1233`), so a droplet of size
  s is `0.1 · s` m across at birth.

## 6. Acceptance criteria

Set before any code. A slice that cannot meet one says so and stops.

### Budgets per tier

Each is a particle's `maxAmount`.

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Wake particles per lane (live and ghost) | 0 | 20 | 32 | 52 |
| Spray and mist droplets (live lane) | 0 | 64 | 80 | 112 |
| Droplets per side per catch | 0 | 7 | 8 | 10 |

BikeErg has none at any tier. Reduce motion has none. The effective tier
decides, so a governor step lowers the budget with it.

### Frame time

Measured as the roadmap's Phase 5c figures were: `renderStats.frameTime`,
`QSG_NO_VSYNC=1`, 600 frames, five runs, a demo workout with a ghost.
Effects on against effects off, same build.

- **Reference machine: the Intel UHD 630.** Medium and Low keep p95 at or
  under the governor's 22 ms in all five runs. The median rises by at most
  0.5 ms at any tier.
- **Second check, looser: Apple M5, Metal.** The median rises by at most
  0.3 ms at Ultra, and the governor does not step in 60 s of play at any
  tier. A miss here is reported and looked at; the reference machine
  decides.
- **Particle update.** Qt's own figure for emitting and animating
  (`loggingData.timeAverage`) stays at or under 0.2 ms a frame on the
  reference machine.
- **CI's llvmpipe: no regression from a recorded baseline, no absolute
  ceiling.** Slice 7.1 records the baseline from three runs of CI's Linux
  walk job without the effects, read from the gate's timing summary: the
  replay entry, the duration of the replay part of the full walk, and the
  list of steps whose first frame took over a second, with each figure's
  spread across the three runs. Each later slice reports the same three
  figures from its own runs beside the baseline. A regression is a median
  beyond the baseline's median by more than the baseline's own spread, or
  a step newly over a second. A regression is explained or removed before
  the slice merges.

Slice 7.1 also measures the effects-off figures on the reference machine
and the M5 and corrects any ceiling above that they show to be wrong.

### Captures

Chase view, both themes, effects on, with new names so no existing capture
changes meaning:

- `water-row-catch`, `water-row-middrive`, `water-row-finish`, light and
  blue hour.
- `water-row-ghost-middrive`: both lanes' trails.
- `water-ski-catch`, `water-ski-middrive`, `water-ski-finish`, both
  themes, from the SkiErg slice.
- `water-bike-middrive`: the same picture as with effects off.
- `water-row-low-middrive`: Low draws none.

The particles run on the wall clock, so two runs do not give the same
pixels even with the seed fixed. `tools/capture-diff.py` therefore skips
`water-*` captures, as it skips the smoke test's. Each one passes the
existing grab check and is compared with its effects-off twin instead: some
pixels differ, and they lie inside the effect's region.

### Gate checks

- **Seed.** The gate walk runs the particle systems with `useRandomSeed:
  false` and a fixed `seed`.
- **Pause.** Two captures a second apart on a paused replay agree within
  the 3D capture bound (250 px, delta 4).
- **Budgets.** At each tier of the tier cycle the gate logs each particle's
  `maxAmount` and holds it to the table above; none at Low, for BikeErg and
  under reduce motion.
- **Catches.** The bursts the scene fired equal the catches Rust reported
  over the walk's playback.
- **Forbidden patterns.** The existing scan covers the particle system's
  errors and warnings.

### Water must not hide a fit or contact defect

These views show a defect that water could cover, so they are taken with
the effects **off** and must stay within the capture bound of the base in
every Phase 7 slice:

- `phase-row-catch-blades`, `phase-row-middrive-blades`,
  `phase-row-finish-blades`: blade burial and left-right symmetry (the
  class of #186). Spray and mist sit exactly there.
- The `phase-row-*` close-ups: hands on the handles, and the seat and
  cockpit edge against the water.
- `phase-row-catch` in the chase view: the stern at the waterline, where
  the trail begins, and the hull's roll.
- `phase-ski-*` and their close-ups: the basket at the plant.
- The step-529 strip.

`ROWPLAY_WATER_EFFECTS=off` is a plain environment read, like the colour
scheme override: it changes nothing but the look. Low draws no effects, so
it is always a clean view. Phase 5.4 and Phase 6 take their evidence with
the effects off.

### Packaging

Checked against the release run of 2026-12-06 on `main`:

- The aqt install has Qt Quick 3D Particles on every platform: it is part
  of the `qtquick3d` module the workflows already install.
- The AppImage already ships it (`libQt6Quick3DParticles.so.6` and the
  `QtQuick3D/Particles3D` QML directory): linuxdeploy copies the whole
  `QtQuick3D` tree.
- The Windows zip and installer do not: `windeployqt` creates an empty
  `qml/QtQuick3D/Particles3D` directory and no `Qt6Quick3DParticles.dll`,
  because no QML imports the module yet.
- macOS is not confirmed either way from the log; `macdeployqt` deploys
  only the imports it finds.

All three scripts find imports by scanning `qml/`, so the first QML file
that imports `QtQuick3D.Particles3D` should bring the module into every
package. Slice 7.1 proves it: each package script checks that the staged
package holds the module's plugin and library, and the release workflow is
dispatched on the branch for all three platforms.
