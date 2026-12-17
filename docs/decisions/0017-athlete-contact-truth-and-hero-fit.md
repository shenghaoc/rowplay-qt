# ADR 0017 — Athlete contact truth and hero fit

Status: accepted.

## Context

A correct joint target does not show that the skinned hand touches the
equipment correctly. If the athlete is judged against an incorrect anchor,
the incorrect layer gets the correction and the boat is fitted two times.
Thus the athlete work has a fixed sequence and a rule for contact.

## Decision

1. **The sequence is fixed.** The seat and pelvis reference comes first,
   then contact, then the athlete, then the hero fit, then the water
   effects. The records are [the athlete](../athlete.md),
   [the hero fit](../hero-fit.md) and
   [the water effects](../water-effects.md).
2. **The athlete has a triangle budget** (ADR 0021). A new athlete is an
   intended visual divergence from the web athlete.
3. **Contact is judged on the rendered skin.** Follow this chain for the
   RowErg, the SkiErg and the BikeErg:
   - the equipment geometry
   - the logical contact target
   - the wrist, hand and digit bones and the helpers
   - the skinned hand mesh
   - the contact that Qt shows
4. **Correct each defect in the layer that owns it.** Do not add a QML
   offset to hide a defect. Examine gaps, penetration, palm seat, finger
   and thumb wrap and wrist alignment against the equipment. The
   tolerances come from the hand scale, the equipment radius, the
   deformation and a visual inspection. They do not come from joint-target
   tolerances.
5. **The hero fit follows the final athlete.** It integrates the athlete,
   the seat, the rails, the stretcher, the cockpit, the riggers, the oars
   or poles and the shell or machine.
   - The acceptance is numerical. Each measured row has a bound and its
     source, or gives the reason why it has none.
   - The rendered-skin contact is measured again. Collision tests are not
     sufficient.
   - The photographic calibration against real single sculls is tracked in
     [#259](https://github.com/shenghaoc/rowplay-qt/issues/259).
6. **Correct the athlete, the contact and the anchors before the shell.**
   The shell is modelled in Blender with its own names and groups. Keep its
   7.8 m length and the grip semantics. Do not make the full hull wider,
   and keep the bow and the stern slender.
7. **The rig and the cockpit follow real single sculls.** The span, the
   gate height, the inboard and the oar length stay in the rig bounds of
   [the hero fit](../hero-fit.md). The seat height above the heel cups
   follows its cockpit bounds. The seat and pelvis reference moves with
   the cockpit. Its height is measured on the final athlete.
   The rig and the posture are fitted together to the published catch and
   finish angles of men's single sculls. A shorter stroke is not a repair
   for a wrist or a shoulder that is out of its range. The left hand goes
   over the right hand, and its oarlock is 10 mm higher. These are intended divergences from the web
   (`docs/source-map.md`).
8. **The water effects use the authoritative replay motion.** They must
   not use an independent speed or distance model, scroll the world or
   compensate for the compression of the circular course.
9. **Keep the contracts unless a contract contains the defect.** The
   contracts are:
   - the replay state and the stroke timing
   - the frame ([ADR 0025](0025-deformation-block-in-the-frame.md))
   - the pose that the replay drives
   - the rig and contact semantics
   - the relation of the hand to the oar and to the pole

   If a contract makes correct rendered contact impossible, stop and
   record an architectural decision with evidence and options. ADR 0022 is
   such a decision. Do not compensate in a different layer.

The architectural boundary is:

- Rust owns the meaning and the replay truth.
- Qt and QML own the object graph of the run-time presentation.
- The Blender and Qt tooling owns the authored assets.

[ADR 0016](0016-authored-overcast-lighting.md) governs the asset sources.
A modelled human uses a reviewed `.blend` and a deterministic export.
[ADR 0002](0002-gpl-3-licence-and-asset-provenance.md) governs the licences
and the provenance. A human source must have its own provenance decision
before it enters the repository.
[ADR 0021](0021-reviewed-cc0-athlete-source.md) is that decision.

## Consequences

- The mathematical parity of the joint targets stays useful. It does not
  replace acceptance on the skin in Qt.
- The boat is fitted one time, after the athlete is final.
- This ADR does not permit a new animation architecture.
