# Blender Phase 7 — wake, foam, spray and final water polish

Authority: [ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
restores the athlete to Phase 5 and defines the contact/hero-fit/water sequence;
its decision 6 (owner decision 2026-12-11) has this phase follow Phase 6's
numerical acceptance, which has merged.
[ADR 0020](../../../docs/decisions/0020-venues-vendored-rowplay-code-is-read-not-run.md):
the web's code is read, never run.
[ADR 0016](../../../docs/decisions/0016-authored-overcast-lighting.md) governs
procedural versus modelled Blender source of truth;
[ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs licensing and provenance.

Status: Phase 7.0 (audit and plan), slice 7.1 (the RowErg's wake, catch
spray and drive mist) and slice 7.2 (the SkiErg's snow trail and pole
spray) are complete. On 2026-12-11 the stack was rebased onto `main`'s
accepted hero system and every effect re-verified against it (7.2's last
box and 7.6's first); the wake moved onto the hull's stern. What 7.6
planned beyond that (final acceptance on both themes and all tiers, the
frame time, the blue-hour captures, emit-rate tuning, the SkiErg trail on
the light theme) is #259's "Final check"; hull-side foam is not built. The
audit, the design, the values read from the web's source and the
acceptance criteria are in [design.md](design.md). Phases 5 and 6 are complete and merged, so
the phase runs against the accepted hero system (ADR 0017 decision 6, owner
decision 2026-12-11).

Depends on: Blender Phases 1–6 (complete; the accepted hero system of
[Phase 6](../blender-06-hero-fit/tasks.md) is on `main`) and the replay
contracts ADR 0017 preserves. Phase 6's real-world visual acceptance is
#259's "Final check" and is not waited for.

## Owner direction (2026-12-07)

- **Do less work and use what Qt gives us.** The effects are Qt Quick 3D
  Particles (`QtQuick3D.Particles3D`), declared in QML. No instance tables of
  our own, no C++.
- **Nondeterminism is a feature.** Spray and mist are random, like the web's.
  The same replay time need not give the same picture. Determinism is kept
  only where tests need it: the gate walk fixes the particle `seed`, and the
  fit and contact views run with the effects off.

## The hero system the effects sit on

Phases 5 and 6 are complete: the modelled athlete, the rig and cockpit of a
real single scull, and the hull floating with its load. Every effect is
placed from replay state and from the nodes the scene places: the hull's
stern, the blade leaves, the pole baskets. No effect hard-codes a position
that the hull, the oar or the pole decides. This phase changes no athlete,
pose, grip, shell or oar code or asset, and every effect can be switched
off, so the fit and contact evidence is captured without water over it
(design.md, section 6).

## Each effect's dependency on hull or blade geometry

Slice 7.6 re-verifies the rows marked yes against the accepted hero system.

| Effect | Slice | Depends on | Phase 6 can move it? |
| --- | --- | --- | --- |
| Wake, live and ghost | 7.1 | The stern's position on the rig (half the 7.8 m length plus a clearance), where the emitter sits | No while the length holds; yes if the stern section or the trim changes |
| Catch spray and drive mist, RowErg | 7.1 | The blade node and the blade's tip on it; when the blade is in the water | Yes: the oar angle (reach), and any oar or burial change |
| Snow trail and pole spray, SkiErg | 7.2 | The ski track and the pole-basket node | Not by the shell; yes by Phase 5.4's hand arc and plant |
| Hull-side foam (bow wave, waterline line) | 7.6 | The waterline outline along the whole hull | Yes. Not built before Phase 6 is accepted |

## Rules for every slice

- Rust keeps meaning and timing: catches, side, where the blade is, whether
  it is in the water, and the boat's speed. Qt owns the particles. The
  241-float frame is unchanged.
- Consume authoritative replay motion. Do not invent a speed model or a
  distance model, scroll the world, or compensate for circular-course
  compression. Any change to the course mapping needs its own decision.
- Values come from reading the web's source at the pin `173c6fa`, with
  file:line references (AGENTS.md, "Ports are read, never run"; ADR 0020).
  design.md, section 5, holds them. Tests of what Rust owns re-express the
  web's own tests or use hand-computed values with the arithmetic shown.
  Nothing runs the web's code, and no fixture is recorded from it.
- What still diverges from the web is listed in design.md, section 4, and in
  `docs/source-map.md`. A slice moves its rows to the source map's
  divergence table when it lands, and lists nothing that does not diverge.
- No hand-written C++ and no new binary asset unless the slice records why
  and its provenance.
- Each slice is one pull request with its own validation, captures and
  frame-time evidence against design.md, section 6, and its own updates to
  the roadmap, the source map and this file.

## 7.0 Audit and plan (this change)

- [x] Record the reorder in ADR 0017 and here, with why it is safe, what
  this phase may not rely on, and each effect's geometry dependency.
- [x] Audit what rowplay-qt has, what is tested and what is dead code.
- [x] Trace the web's wake trail, catch spray and drive mist by reading its
  source, with what drives each, its geometry, material, lifetime and
  per-tier budget.
- [x] Find where the port's budget numbers came from. Owner decision
  (2026-12-07): adopt the web's values.
- [x] Design the effects as Qt Quick 3D Particles (owner direction), and
  check `reset()`, `startTime`, positioned bursts and `paused` in a scratch
  scene first.
- [x] Check where the Particles3D module is already installed and packaged.
- [x] Define the acceptance criteria and the slices.

## 7.1 RowErg water: wake, catch spray and drive mist

- [x] Budgets: `quality.rs` and its ceilings hold the web's wake, spray and
  per-catch values, with the test's expected table written from
  `renderer3d.ts` lines 74–134. The tier settings send all three to QML.
  `docs/parity-coverage.md` and the source map are updated.
- [x] Rust signals, with unit tests (`rowplay_viewmodel::replay::water`): a
  catch count from `catch_transitions`, the mist's window, each wake's emit
  rate and life span from the replay speed, the trail to lay after a seek,
  and whether the effects are on. Which side a blade is on is the scene's:
  the emitter sits under the blade leaf.
- [x] `ParticlePool` is removed from `motion.rs`, with its test and its
  re-export. The source map records that `catch_events` stays ported and
  unused by the 3D scene.
- [x] QML: `WaterEffects.qml`, the particle system of design.md, section 4.
  Each particle is allocated once, at the Ultra budget; the tier sets the
  wake's life span and the burst count. Off at Low, for the other sports,
  under reduce motion and with `ROWPLAY_WATER_EFFECTS=off` (documented in
  AGENTS.md). The system exists only while the replay plays and for a
  second after, because Qt redraws the window on every frame while one
  exists; a seek drops it, and the next playing frame makes a new one and
  lays the trail.
- [x] The spray takes the theme's foam (`Replay.foamColor`), tested against
  `renderer.ts:92,118`. The wake is white in both themes, as the web's is
  (`renderer3d.ts:646`).
- [x] The wake reads at chase distance: a peak opacity of 0.45 on Direction
  C's lighter water, the web's V from two emitters a lane, stamped from the
  hull's stern as the scene places it, rising with its bob and not with its
  surge (design.md, section 5, has the measurements in both themes).
- [x] Gate: the seed fixed; the water walk (steps 110–112): one capture on
  the frame the replay pauses on, the paused-idle check and the capture's
  twin; the checks of design.md, section 6. The `water-*` captures have no
  run-to-run bound (AGENTS.md's capture-noise paragraph).
- [x] Packaging: each package script checks that the staged package holds
  the Particles3D plugin and library.
- [x] The source map's divergence table has this slice's rows.
- [x] Dispatch the release workflow on the branch and link the runs (in the
  slice's pull request). The first round's run on the slice's own branch
  passed on all three platforms; after the rebase onto the accepted hero
  system the workflow was dispatched again on the top of the stack,
  `blender/07-water-7.2`, which holds this slice, once its CI passed:
  [Release run 48730557044](https://github.com/shenghaoc/rowplay-qt/actions/runs/48730557044)
  (macOS, Linux and Windows in one run; #217 reads its result). It ran on
  the head before this record line was added, whose tree differs from the
  final one by this line only.
- [x] Baseline and cost: the llvmpipe baseline from CI's Linux walk job and
  the frame time on an Intel UHD 630 with the effects on against off are
  recorded in design.md, section 6.
- [x] The first runs' llvmpipe regression, 2.8 s at the tier cycle, is
  explained and removed (design.md, section 6).
- [x] A paused replay idles (owner decision, 2026-12-07): a second after a
  pause, once the spray in the air has landed, the particle system is
  unloaded, and the foam goes with it while paused. The gate checks that
  the paused replay stops presenting frames.
- Moved to #259 ("Final check", 2026-12-11): the frame time on the
  reference machine itself (five runs) and the Apple M5 check, and the
  blue-hour captures taken natively.

## 7.2 SkiErg snow trail and pole spray

- [x] Tests first, from the SkiErg profile in the web's source: 1.6 m trail
  offset (`renderer3d.ts:2813`), a burst at the catch (`:672`, `:2829`), no
  mist (`:2852`), BikeErg none (`:699-701`). The web's 0.4 m spray offset is
  not used: the emitters sit on the baskets (a divergence, as the rower's).
- [x] Reuse 7.1's system: the trail emitters behind the skier, the burst
  emitters under the pole baskets at the plant. The basket nodes are read,
  not placed; Phase 5.4 owns the hand arc and the plant.
- [x] The gate's water walk goes on to the skier (steps 113 and 114): one
  capture, `water-ski-plant`, on the frame the replay pauses on just after a
  pole plant, in both themes locally.
- [x] The BikeErg has no step in the walk (owner decision, 2026-12-07, with
  the walk's trim): that it has no effect is a Rust unit test.
- [x] Re-verified on the accepted hero system (2026-12-11; Phases 5 and 6
  merged first, this stack rebased onto them): the authored
  `ski-pole.glb` keeps the leaf name `equipment:ski:pole-basket`, which
  `cacheLeaf` caches and the effects read, and the spray emitters sit under
  both baskets at the plant (`gate water walk ski` logs their lane-frame
  positions as `spray at -0.301,0.100,0.242 / 0.301,0.100,0.242`, 0.3 m
  either side of the lane; its trail starts on the lane, `wake at
  -0.000,0.020,-1.600`, the web's 1.6 m, since the skier has no hull). The skier's walk makes a system,
  lays the trail and bursts at the plant (steps 113–114 pass, native full
  walk on an Apple M5, cocoa + Metal). Nothing moved.

There is no slice 7.3, 7.4 or 7.5. Blade puddles are not built (owner
decision, 2026-12-07); they could return after 7.6 with their own decision.

## 7.6 Final water polish and sign-off (after Phase 6 is accepted)

- [x] Re-run every effect's checks and captures against the accepted hero
  system (2026-12-11, the native full walk with phase shots and close-ups
  on an Apple M5, cocoa + Metal, light theme; steps 110–114 and the paused
  idle pass: `0 frames in three ticks` after the pause). What moved, and
  the fix:
  - **Wake.** The emitters sat at the web's lane point, 4.15 m astern,
    whatever the hull did. They now start at the hull's stern as the scene
    places it: `WaterEffects.qml` `sternOnLane` maps the hull Model's
    farthest vertex astern into the lane's frame each frame, so the wake
    follows the floating hull's bob (and anything the asset places the
    hull with); the stroke surge is left out, as the web leaves it out.
    Rust lays the trail from the same offset, `row_equipment::HULL_STERN`
    (3.9 m), which `the_hull_is_the_7_8_m_shell` holds to the drawn hull.
    Evidence, the mid-drive pause: `wake at 0.000,0.030,3.900`, `ghost
    wake at -0.000,0.039,3.900` (the stern 3.9 m astern on the centre
    line, 0.02 m over the water plus each hull's bob, 0.010 and 0.019).
    The gate test holds both, and a rower whose hull Model is missing
    fails the walk (`replay water: no hull` and the inventory's 7 of 7).
  - **Catch spray and drive mist.** The emitters sit under the blade leaves
    as the scene places them, 0.1 m over the water, so the lowered
    oarlocks and the refloated hull moved nothing: `spray at
    -2.487,0.100,0.335 / 2.486,0.100,0.335`. The in-water signal still
    matches: at the pause the mist is on and both blade leaves are under
    the water plane (`gate blades water-row-middrive`: left leaf y
    −0.026 m, right −0.055 m). The blades bury where the web's do
    (`the_real_rig_holds_the_webs_blade_height`) and the mist window is the
    web's, so the two keep step by law; the gate now holds the pair.
  - **Pole spray.** The baskets of the authored `ski-pole.glb` are the
    emitters' nodes (7.2's box above).
  - **The cockpit opening.** The wake's first stamp lies 3.9 m astern and
    the cockpit's span ends 0.99 m astern (`RowingHullSections`); the spray
    leaves the blades 2.49 m outboard against the 0.173 m half-beam, flying
    outward and astern. No particle starts inside the opening.
  - Retuning: none needed; every effect sits on its node.
- [x] Hull-side foam (bow wave, waterline line) is not built in Phase 7;
  tracked in #259 ("Final check").
- Moved to #259 ("Final check", 2026-12-11): raising an emit rate or burst
  count where an effect looks thin, with the frame-time evidence; the
  SkiErg's snow trail on the light theme (the web's white disc, owner
  decision 2026-12-07, barely reads on near-white snow: design.md, section
  5); and the final acceptance in Qt on Linux and natively on macOS, both
  themes, all tiers, with the frame-time evidence.
- [x] Close out the roadmap, the source map, the parity coverage and this
  file with the evidence (2026-12-11; the parity coverage already records
  the budgets' adoption and needed no change).

Rust owns meaning and replay truth; Qt/QML owns the runtime presentation
object graph; Blender + Qt tooling owns authored/renderable assets.
