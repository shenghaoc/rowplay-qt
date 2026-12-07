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

Status: Phase 7.0 (audit and plan) complete; no effect is implemented. The
audit, the design, the values read from the web's source and the acceptance
criteria are in [design.md](design.md). Phases 5 and 6 are complete and
merged, so the phase runs against the accepted hero system (ADR 0017
decision 6, owner decision 2026-12-11).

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
  (2026-12-07): adopt the web's values, as each tier's particle `maxAmount`.
- [x] Design the effects as Qt Quick 3D Particles (owner direction), and
  check `reset()`, `startTime`, positioned bursts and `paused` in a scratch
  scene first.
- [x] Check where the Particles3D module is already installed and packaged.
- [x] Define the acceptance criteria and the slices.

## 7.1 RowErg water: wake, catch spray and drive mist

- [ ] Budgets: change `quality.rs` and its ceilings to the web's wake, spray
  and per-catch values (design.md, section 5, from `renderer3d.ts:65-138`),
  with the test's expected table written from those lines. Send all three
  to QML in the tier settings. Update the `docs/parity-coverage.md` row and
  item 7, and the source map.
- [ ] Rust signals, with unit tests: a catch count per lane from
  `catch_transitions`, the side, blade-in-water, the drive window for the
  mist, the wake's emit rate and life span from the replay speed, and the
  stamp positions for laying the trail after a seek.
- [ ] Remove `ParticlePool` from `motion.rs`, with its test and its
  re-export. Record in the source map that `catch_events` stays ported and
  unused by the 3D scene.
- [ ] QML: the particle systems of design.md, section 4, on the stern and
  blade nodes, live and ghost, with `maxAmount` from the tier. Off at Low,
  for BikeErg, under reduce motion and with `ROWPLAY_WATER_EFFECTS=off`
  (documented in AGENTS.md beside the other look-only overrides). Paused
  with the replay. On a seek: `reset()`, then lay the trail.
- [ ] Colour from the theme's foam through `RowingStyle`.
- [ ] Gate: the seed fixed; the checks of design.md, section 6; `water-*`
  added to `tools/capture-diff.py`'s skipped names; the `water-row-*`
  captures in both themes. The effects-off evidence views stay within the
  capture bound of the base.
- [ ] Packaging: each package script checks that the staged package holds
  the Particles3D plugin and library; dispatch the release workflow on the
  branch and link the three runs.
- [ ] Baseline and cost: record the llvmpipe baseline from CI's Linux walk
  job in design.md, section 6, and measure the frame time on the reference
  machine, effects on against off. The Apple M5 check is run by whoever has
  the machine.
- [ ] Move this slice's rows to the source map's divergence table.

## 7.2 SkiErg snow trail and pole spray

- [ ] Tests first, from the SkiErg profile in the web's source: 1.6 m trail
  offset (`renderer3d.ts:2813`), 0.4 m spray offset (`:672`), no mist
  (`:2852`), BikeErg none (`:699-701`).
- [ ] Reuse 7.1's systems: the trail emitter behind the skis, the burst
  emitters on the pole baskets at the plant. Read the basket node; Phase 5.4
  owns the hand arc and the plant.
- [ ] SkiErg captures in both themes; `water-bike-middrive` shows BikeErg
  unchanged. Re-verify after Phase 5.4 lands if it lands later.

There is no slice 7.3, 7.4 or 7.5. Blade puddles are not built (owner
decision, 2026-12-07); they could return after 7.6 with their own decision.

## 7.6 Final water polish and sign-off (after Phase 6 is accepted)

- [ ] Re-run every effect's checks and captures against the accepted hero
  system. Retune once what the reshaped hull, the fitted oar or the final
  athlete moved.
- [ ] Decide hull-side foam (bow wave, waterline line) against the accepted
  waterline, as a water-material term, or record that it is not built.
- [ ] Raise a tier's `maxAmount` only where an effect looks thin, with the
  frame-time evidence.
- [ ] Final acceptance in Qt on Linux and natively on macOS, both themes, all
  tiers, with the frame-time evidence. Say what was looked at, and where.
- [ ] Close out the roadmap, the source map, the parity coverage and this
  file with the evidence.

Rust owns meaning and replay truth; Qt/QML owns the runtime presentation
object graph; Blender + Qt tooling owns authored/renderable assets.
