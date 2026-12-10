# Blender Phase 7 — wake, foam, spray and final water polish

Authority: [ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
restores the athlete to Phase 5 and defines the contact/hero-fit/water sequence.
[ADR 0016](../../../docs/decisions/0016-authored-overcast-lighting.md) governs
procedural versus modelled Blender source of truth;
[ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs licensing and provenance.

Status: planned outline; not started. Starts after
[Phase 6 hero fit](../blender-06-hero-fit/tasks.md)'s numerical acceptance
has merged. It does not wait for Phase 6's real-world visual acceptance,
which moved to #259's "Final check". Blender Phases 1–4 remain
complete; this phase finishes water interaction after the athlete/equipment
relationship is settled.

- [ ] Plan wake, foam, spray and final water interaction polish against the
  accepted hero system and Direction C light/blue-hour presentation.
- [ ] Consume authoritative replay motion for any motion-dependent effects.
  Do not invent an independent speed model or distance model, scroll the
  world, or compensate for circular-course compression. Any change to the
  course mapping requires its own decision and replay-data validation.
- [ ] Define the effect budgets and Qt visual/performance acceptance before
  implementation, preserving the completed environment and hero/contact
  acceptance. Water polish must not conceal an unresolved fit/contact defect.
- [ ] Validate same-replay-state behavior and applicable parity, runtime,
  performance, asset provenance and deterministic-build requirements; update
  the roadmap, source map and this outline with the implementation evidence.

Rust owns meaning and replay truth; Qt/QML owns the runtime presentation
object graph; Blender + Qt tooling owns authored/renderable assets. No
implementation, asset generation or visual gate is part of this roadmap PR.
