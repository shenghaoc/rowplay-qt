# Blender Phase 7 — wake, foam and spray: audit and design (Phase 7.0)

Written 2026-12-07 on `blender/07-water`, from rowplay-qt `main` after ADR
0020. Web references are to rowplay at the pin `173c6fa`; Studio's to
`3d406a5` (`docs/source-map.md`). The web's code was read, never run. Nothing
is implemented by this document. The slices built from it, and what remains,
are in the [roadmap](roadmap.md#blender-phase-7-wake-foam-spray-and-final-water-polish-71-and-72-complete-the-rest-in-259)
and in [#259](https://github.com/shenghaoc/rowplay-qt/issues/259). This is the Phase 7.0 record as written, moved here from
the retired spec directory on 2026-12-11; "planned" below means planned on
2026-12-07.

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

**Decided (owner, 2026-12-07): adopt the web's values.** They set each
tier's wake length, droplet pool and burst count (section 4), and are raised
later only if an effect looks thin. Slice 7.1 changes `quality.rs`, its test and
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

**Why particles and not instance tables of our own.** The earlier draft fed
its own instance tables to instanced models. The fast way to do that is a
`QQuick3DInstancing` subclass, and qtbridge 0.4.1 cannot provide one from
Rust: its `Base = …` accepts only the three interfaces the crate ships (list
model, table model, parser status), each backed by a C++ proxy of its own. It
would have needed the repository's first hand-written C++. QML's
`InstanceList` needs none, but costs about 11 µs an entry to rewrite, which
capped a per-stroke table near 85 entries a frame. Qt Quick 3D Particles
needs neither: it is declared in QML, and Qt keeps the per-particle state.

### The effects

- **Wake.** Two `ParticleEmitter3D`s at the stern of each lane, live and
  ghost: one for the stamps that drift to port and one for starboard, each
  emitting every other stamp, so the wake opens in the web's V. They are
  children of the lane node (the placement on the loop and its yaw) and sit
  at the hull's stern as the scene has placed it: each frame the hull
  Model's farthest vertex astern, on its centre line at the waterline, is
  mapped into the lane's frame (`sternOnLane`), so the wake starts where the
  hull is and rises with its bob. The web's stamp point is a fixed 4.15 m
  astern on the lane; the stern is 3.9 m (`row_equipment::HULL_STERN`,
  which `the_hull_is_the_7_8_m_shell` holds to the hull), and Rust lays the
  trail from the same offset. Like the web's point, the emitter does not
  ride the hull's stroke surge: the lane travels slower in the scene than
  the hull surges, so riding it bunched the stamps on the recovery and
  thinned them in the drive. Without a hull the wake starts where Rust
  says, the web's offset on the lane. The particles
  are flat on the water and live in world space, so they stay where they
  were laid while the boat moves on; they spread and fade over their life.
  The emit rate is the lane's speed over the web's stamp spacing: scene
  speed / 0.18 m, where the scene speed is the replay's boat speed through
  the existing course mapping, times the playback rate. The life span is
  set so that about the tier's count are alive at once. The discs are white
  in both themes, as the web's are, and start at an opacity of 0.45
  (section 5).
- **Catch spray.** One emitter at each blade: on the lane node, under the
  middle of the blade leaf, 0.1 m above the water. At each catch Rust
  reports, the emitter bursts the tier's per-side count (`burst()`). The
  droplets start upward, outward and astern with variation, fall under a
  `Gravity3D` of 5.5 m/s², and shrink as they die. Wake and droplets are
  `SpriteParticle3D`s cut from a round sprite that Qt Quick draws, so no
  image file is shipped.
- **Drive mist.** The same emitter, emitting at the web's rate while the
  blade is in the water during the drive.
- **Foam against the hull** (a bow wave, a waterline line) is a term in the
  water material, after Phase 6 is accepted (slice 7.6).
- **Blade puddles** are not built (owner decision, 2026-12-07). The 3D web
  has none. They could return after slice 7.6 with their own decision.

RowErg has all three. SkiErg has the trail as snow and the burst at the pole
baskets, with no mist. BikeErg has none.

The SkiErg (slice 7.2) uses the same system. Its trail starts 1.6 m behind
the skier on the lane, whose -z points astern where the turned row rig's +z
does, so the spray's astern velocity takes the lane's sign. Its burst
emitters sit under the pole baskets as the scene has placed them, and burst
at the catch, which is the pole plant.

**Allocation.** Each particle's `maxAmount` is set once, at the Ultra budget:
52 discs a wake and 112 droplets. The tier sets the wake's life span, and so
how many discs are alive, and the burst count. Qt resets a particle whose
`maxAmount` changes, so a tier change must not change it. The droplet pool is
then no cap of its own. At 1× it needs none: at most 2 × 21 /s × 0.83 s = 35
mist droplets are alive at once, plus one burst of 2 × the per-side count,
whose droplets die within 0.83 s, before the next catch (a stroke rate times
the playback rate under about 72 a minute). That is 49, 51 and 55 droplets
at Medium, High and Ultra, under the web's 64, 80 and 112. Faster playback
brings the catches closer than a droplet's life: at 4× and 30 strokes a
minute one lands every 0.5 s, so two bursts are alive with the mist (75 at
Ultra); at 4× and 60 a minute, every 0.25 s, four, and 91, 99 and 115
droplets at the three tiers, over each pool. Qt then reuses the oldest
living droplets before their life ends (`maxAmount`'s documented
behaviour), which is what a pool is for; the web's fixed pool stops its
mist when it is over 55 % full instead (`:2850-2876`).

### Seek, pause and the switches

- **The system exists only while the replay plays, and for a second
  after.** Qt redraws the window on every frame for as long as a
  `ParticleSystem3D` exists, whether it is stopped, paused or running
  (checked below). So the system is in a `Loader3D` that is active only
  while the effects are drawn and the replay is playing or has just paused.
  A replay that is opened, sought or paused idles as it did before this
  phase.
- **Seek.** A load or a seek drops the system, and its particles with it.
  The next playing frame makes a new one, which lays each wake on the frame
  after, so a moving boat never sits without a trail: one positioned burst
  (`burst(count, duration, position)`) for each stamp behind the stern,
  older stamps with less life left, the positions from Rust.
- **Pause.** Nothing more is emitted, and the particles run on for a second,
  long enough for the spray in the air to land (a droplet lives 0.83 s at
  most). Then the system is unloaded, and the foam goes with it: a paused
  replay shows no wake (owner decision, 2026-12-07). Playing again makes a
  new system, which lays the trail.
- **Off.** At Low, for BikeErg, under reduce motion and with
  `ROWPLAY_WATER_EFFECTS=off` there is no system.

Checked in a scratch scene on Qt 6.11.2 before writing this, by counting the
pixels a capture changes:

- A world-space emitter moving at 0.9 m/s leaves a trail; `reset()` on a
  running system leaves one particle 0.2 s later, and the trail regrows.
- `startTime` does not lay a trail. It was the first choice for the seek. A
  system restarted with `startTime: 4000` put every warm-up particle at the
  emitter's current position: one particle's footprint, not a trail.
- Positioned bursts do lay one: 0.2 s after a reset the capture's changed
  region was as long as the steady trail's (137 px). The position is
  in the emitter's parent's frame, not the scene's, and Qt adds it to the
  emitter's own (`qquick3dparticleemitter.cpp:1005` at v6.11.2).
- Two captures 1.5 s apart on a paused system were identical.
- `loggingData.particlesUsed` is not a live count: it stayed at 20 after the
  reset that cleared the trail.
- A `VectorDirection3D` starts at 100 units a second upward unless its
  `direction` is set. The first wake set only a variation, and every
  particle left the water at once: the capture and its twin with the
  particles hidden did not differ by one wake pixel. An emitter's velocity
  turns with its parent node, so the spray is aimed in the lane's frame.
- After slice 7.1's first CI runs: a still scratch window presented no
  frame in 3 s. With a `ParticleSystem3D` in the scene it presented 432 (a
  144 Hz display), whether the system was stopped, paused or running, with
  no particle alive. The system's update animation "runs always"
  (`qquick3dparticlesystem_p.h:155-157` at v6.11.2). Once a `Loader3D` had
  unloaded the system, the window presented no frame again.
- Read in Qt's source at v6.11.2: a particle whose `maxAmount` changes is
  resized and reset (`qquick3dparticlespriteparticle.cpp:447-455`; the
  property's own documentation says so, `qquick3dparticle.cpp:75`), and
  `setRunning(true)` resets every particle and clears `paused` before it
  starts the animation (`qquick3dparticlesystem.cpp:284-299`).
- A colour table drawn by a Qt Quick item cannot give the web's `√f · f`
  fade. The item's texture is premultiplied, so a white ramp to transparent
  turns the particle grey as it fades: a scratch trail fell as about
  f^2.5 and ended darker than its background. The wake keeps Qt's linear
  fade.

A scratch scene on an Intel UHD 630 held a 144 Hz display's frame with 112
time-driven sprite particles (worst frame 7.6–8.8 ms against 7.9–10.1 ms for
the water alone). The slice measures the real cost in the app.

### What still diverges from the web

| Topic | Web | rowplay-qt (planned) | Why |
| --- | --- | --- | --- |
| Wake trail's length | The newest n stamps, one each 0.18 m of scene travel, whatever the speed (`:763`, `:768-770`) | Particles emitted at speed / 0.18 m a second, each with a life span in seconds chosen so about n are alive | Qt's particles live by time, not by count. At a steady speed the two agree; while the speed changes the trail is a little longer or shorter than n stamps |
| Wake fade | Opacity `√f · f · 0.22` by rank (`:798`) | Qt's linear fade over the particle's life, from 0.45 | Qt fades linearly, and a colour table cannot bend it (above). The peak is higher because Direction C's water is lighter than the web's (section 5). The scale, the white and the alternating drift are the web's |
| Wake after a seek | Empty, then regrows (`:3226-3230`) | Laid again at once with positioned bursts, when the replay next plays | Owner direction: a moving boat never sits without a trail |
| Pause | The wake stays and the spray hangs where it was: nothing advances while paused (`:2724`, `:2828`, `:3225-3229`) | The particles run on for a second and are then unloaded, so a paused replay shows no foam | Qt redraws the window while a particle system exists, and a paused replay must idle (owner decision, 2026-12-07) |
| Spray's start point | The lane placement moved sideways: 2.2 m for the RowErg, 0.4 m for the SkiErg (`:644`, `:672`, `:2830-2839`) | The emitter sits on the blade, or on the pole basket | A fixed offset would put spray beside a blade or a basket that meets the surface elsewhere, and Phases 5.4 and 6 can move both |
| Drive mist | Its own smaller, slower droplets; a 35 % chance per frame and side, so the rate follows the frame rate; stops when the pool is over 55 % full (`:2850-2876`) | The catch burst's emitter and droplets, at 21 a second a side (the web's rate at 60 frames a second); no 55 % rule, since the mist and one burst stay under each tier's pool (Allocation, above) | One emitter for both, as the owner directed |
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

### How bright the wake reads (`renderer3d.ts:646`, `:649`, `:798`)

The web is not run, so its wake's contrast is computed from its colours, not
measured. The trail is white (`:646`) at up to 0.22 (`:798`) over water
whose base colour is `#2f879c` in the light theme and `#104d60` in the dark
(`:649`). Blended in display space, one fresh disc lifts that water from
L\* 52.2 to 62.6 (+10.4) and from 30.1 to 46.2 (+16.1). The lit water on
screen is not exactly its base colour, so these are nominal.

Direction C's water is lighter: L\* 76.9 and 65.5 where the wake lies in
the gate's rival capture. White at 0.22 lifts it by about 5 and 8, which is
why the first wake read faint. A peak of 0.45 gives a fresh disc the web's
lift on the light water (0.45 of the 23.1 L\* up to white is 10.4) and
nearly on the dark (0.45 of 34.5 is 15.5).

Measured in the rival view at mid-drive against the same frame without the
particles (Intel UHD 630, D3D11, Medium), in the 140 × 64 px astern of the
live boat. Before is the first wake: the theme's foam at 0.22, one emitter
a lane with a random drift, riding the surge.

| Theme | | Pixels changed | Lift, mean | Lift, 90th percentile | Lift, greatest | Pixels lifted 5 L\* or more |
| --- | --- | --- | --- | --- | --- | --- |
| Light | Before | 245 | 5.5 | 8.8 | 15.3 | 101 |
| Light | After | 616 | 5.7 | 10.9 | 14.5 | 323 |
| Blue hour | Before | 244 | 7.7 | 12.4 | 21.4 | 205 |
| Blue hour | After | 628 | 9.8 | 18.1 | 23.1 | 456 |

The brightest tenth of the wake now lifts the water about as far as one
fresh disc of the web's does, in both themes, and the wake covers two and a
half times the pixels. The fade stays linear, so the tail is brighter than
the web's `√f · f` would be.

The SkiErg's trail is the same white disc (`:674`) on snow (`:677`:
`#aabfd0` light, `#8fa5b3` dark), which one fresh disc lifts from L\* 76.3
to 81.6 (+5.3) and from 66.5 to 74.1 (+7.6). Direction C's snow is lighter
again: L\* 94.0 in the light theme and 73.9 at blue hour, sampled from a
SkiErg capture without the particles. A peak of 0.30 gives the web's lift
at blue hour (0.30 of 26.1 is 7.8). On the light theme's snow nothing white
can: 6 L\* is all the room there is, and 0.30 gives 1.8. So the snow trail
reads at blue hour and barely in the light theme. It is left as the web has
it (owner decision, 2026-12-07), and slice 7.6 looks at it again.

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

The wake row is how many discs a lane's wake holds: its life span is set for
it. The droplet row is the web's pool, which the mist and one burst stay
under (section 4). The particles themselves are allocated once, at the Ultra
column.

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

The llvmpipe baseline, without the effects (recorded 2026-12-07 from the
`App walk (debug)` job's gate log of the three latest CI runs on `main`, at
`ee6c3ef`, `96bfe94` and `fb84ec8`; the figures are differences of the log's
own timestamps):

| Figure | Three runs | Median | Spread |
| --- | --- | --- | --- |
| Replay entry (step 52 to its first frame) | 2.59, 2.58, 2.55 s | 2.58 s | 0.04 s |
| Steps 52 to 84 (the replay part) | 36.76, 36.51, 36.69 s | 36.69 s | 0.25 s |
| Whole walk | 73.88, 73.65, 73.64 s | 73.65 s | 0.24 s |
| Steps whose first frame took over a second | 52 (2.55–2.59 s) and 55 (1.42–1.47 s) | | |

The water walk adds steps of its own, so a slice reports the replay part
both with and without them.

Slice 7.1's first CI runs were a regression by the rule above. The replay
entry was 2.62 s and no new step took over a second, but the replay steps
outside the water walk took 39.4 and 39.6 s against 36.7 s: about 2.8 s more,
at the tier cycle's steps to Low (62) and to High (63). The High capture's
settle rendered 17 frames in its 15 ticks, where `main` renders 169.

The cause was that the first slice kept a particle system in every replay,
and Qt redraws the window on every frame while one exists (section 4). It
showed in three ways:

- The walk drew frames that `main` never draws. After the step to Low,
  `main` goes straight on to the next step; the slice first rendered the
  scene at Low, which takes a second under llvmpipe (step 62).
- Leaving Low started the system again, and starting a system clears
  `paused`. It then ran beside the gate's paused replay, and the High
  capture's frames took ten times as long (step 63).
- Each tier change gave each particle a new `maxAmount`, which resets it.

So there is a particle system only once the replay has played, it is never
stopped or restarted, and its particles are allocated once.

The same walk on Qt's bundled software OpenGL on Windows (Mesa's llvmpipe:
`QT_OPENGL=software QSG_RHI_BACKEND=opengl` with
`MESA_GL_VERSION_OVERRIDE=4.5COMPAT MESA_GLSL_VERSION_OVERRIDE=450`), one
run each. Step 63 is the change to High and its two captures:

| Build | Replay steps outside the water walk | Step 63 | Frames in the High capture's settle |
| --- | --- | --- | --- |
| `main` | 60.68 s | 21.24 s | 187 |
| As first pushed | 65.73 s | 25.52 s | 15 |
| A system in every replay, never stopped, allocated once | 61.04 s | 21.58 s | 159 |
| A system only once the replay has played | 60.08 s | 21.23 s | 166 |

On CI the third build took 38.1 s for the replay steps outside the water
walk, 1.4 s over the baseline, at the ski tier cycle (57) and the step to
Low (62): the frames `main` never draws. A second run of it took 45.7 s on a
runner whose replay entry took 3.83 s, so one run is not a figure. The
finished slice's CI figures are in its pull request.

Frame time with the effects on against off, slice 7.1, on an Intel UHD 630
(Windows 11, D3D11, Core i7-9750H; the app's bench, `ROWPLAY_REPLAY_BENCH=1`
with `QSG_NO_VSYNC=1`, the rower with a rival, 600 frames a tier, two runs
each way, interleaved on, off, on, off). `renderStats.frameTime`, median /
p95 in ms:

| Tier | On, run 1 | Off, run 1 | On, run 2 | Off, run 2 |
| --- | --- | --- | --- | --- |
| Low (no effects) | 6.01 / 8.76 | 5.94 / 10.31 | 5.97 / 9.19 | 6.01 / 9.05 |
| Medium | 6.52 / 6.97 | 6.86 / 7.14 | 6.99 / 7.34 | 7.13 / 7.44 |
| High | 14.82 / 17.33 | 15.46 / 17.96 | 15.90 / 18.50 | 16.06 / 18.57 |
| Ultra | 19.02 / 20.22 | 19.98 / 20.85 | 20.41 / 21.27 | 20.75 / 21.39 |

Every figure rose from one run to the next whatever the effects, by more
than the effects could account for, and each effects-on run was a little
faster than the effects-off run after it. So the effects' cost is below
what two runs can resolve here, and every p95 is under the governor's
22 ms. This is the same GPU as the reference machine, not that machine
(Mesa, Wayland), and two runs, not five. The Apple M5 check is not done.

### Captures

Chase view, effects on, with new names so no existing capture changes
meaning. One paused frame a sport, where the effect shows (owner decision,
2026-12-07; the first walk took seven captures and 31.7 s on CI):

- `water-row-middrive`: the rower with a rival, in the drive. The rival
  pulls the camera back (`renderer3d.ts:2988`), so both lanes' wakes are in
  frame with the live blades' burst and mist. The plain chase view does not
  show the wake, here or on the web: the RowErg's camera sits 5.4 m back
  and 2.16 m to the side (`:328`, `:2998`), and the wake's head, at the
  stern 3.9 m astern, is under the frame's edge. The walk grabs the frame the replay
  pauses on, since the particles are gone a second later.
- `water-row-middrive-off`: the same paused frame once the system has been
  unloaded, the twin the effects are measured against.
- `water-ski-plant`: the skier, 0.15 s after a pole plant, with the burst
  in the air at both baskets. It has no twin. The snow trail starts behind
  and below this view, as the rower's wake does in the plain chase view.
- The BikeErg has no capture: it has no effect, which is a Rust unit test
  (`water::effects_on`).

CI's walk takes them in the light theme under llvmpipe. The blue-hour set is
taken natively with `ROWPLAY_FORCE_COLOR_SCHEME=dark`.

The particles run on the wall clock, so two runs do not give the same
pixels even with the seed fixed. The `water-*` captures therefore have no
run-to-run bound (CONTRIBUTING.md, "Reading captures"), as the smoke test's
has none. Each one passes the existing grab check, and the mid-drive
capture is compared with its twin: some pixels differ, astern of the boats
and at the blades.

### Gate checks

- **Seed.** The gate walk runs the particle system with `useRandomSeed:
  false` and a fixed `seed`.
- **Budgets.** At each tier of the tier cycle the gate logs the tier's wake
  count, droplet pool and burst count, and the test holds them to the table
  above; Low has none. After the water walk has played, the test holds each
  particle's `maxAmount` to the Ultra column. That
  BikeErg, reduce motion and the switch have none is a Rust unit test
  (`water::effects_on`).
- **No system on an idle replay.** Through the tier cycle, whose replay has
  not played since its load, the gate reports no particle system at any
  tier.
- **A paused replay idles.** After the water walk's pause the walk holds for
  eight ticks without asking for a frame. In the last three no frame is
  presented, and the gate reports no particle system.
- **SkiErg.** The skier's walk makes a new system, lays the trail and bursts
  at its pole plant.
- **Catches.** In the water walk the scene bursts once for each catch Rust
  reported, and lays the trails again after the walk's seek.
- **The stern.** At the mid-drive pause the gate logs where each wake
  starts in its lane's frame, and the test holds both to the hull's stern:
  on the centre line, 3.9 m astern (`HULL_STERN`), 0.02 m over the water
  plus the hull's bob. It also logs the spray emitters' positions, under
  the blades. A rower whose hull Model the scene did not find logs
  `replay water: no hull`, which the forbidden-pattern scan fails on: the
  lane offset is the SkiErg's only, never a silent fallback for the hull.
- **The in-water signal.** At that pause the mist is on, and the frame's
  blade leaves (`gate blades water-row-middrive`) are both under the water
  plane.
- **The twin.** At least 40 pixels of `water-row-middrive` differ from
  `water-row-middrive-off`.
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
