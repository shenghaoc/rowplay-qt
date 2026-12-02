# Blender Phase 6 — hero-fit integration

Authority: [ADR 0017](../../../docs/decisions/0017-athlete-contact-truth-and-hero-fit.md)
restores the athlete to Phase 5 and defines the contact/hero-fit/water sequence.
[ADR 0016](../../../docs/decisions/0016-authored-overcast-lighting.md) governs
procedural versus modelled Blender source of truth;
[ADR 0002](../../../docs/decisions/0002-gpl-3-licence-and-asset-provenance.md)
governs licensing and provenance.

Status: planned; not started. Begins only after the
[Phase 5](../blender-05-athlete-contact/tasks.md) athlete is chosen and
implemented, including the corrected seat/pelvis reference and final hand
contact calibration. The boat is fitted once, around that final athlete.

Make the complete hero system coherent:

```text
athlete ↔ seat ↔ rails ↔ stretcher ↔ cockpit ↔ riggers
        ↔ oars / poles ↔ shell / machine
```

## Numerical acceptance

- [ ] Measure shoulder/hip width versus cockpit opening; thigh/knee clearance;
  seat width; rail spacing; stretcher width; heel-cup placement; rigger span
  relative to torso and arms; gunwale height; cockpit beam; bow/stern
  transition; hand/grip and hand/pole contact; apparent scale.
- [ ] Record values, coordinate spaces, reference basis and justified bounds
  over the relevant replay phases. Re-verify the final rendered-skin contact
  acceptance established in Phase 5, including SkiErg and BikeErg controls.
  Passing collision tests is necessary but not sufficient.

## Carried over from Phase 5 (ADR 0020, measured 2026-12-02)

Phase 5 adapts the SkiErg hand arc and the BikeErg trunk to the athlete's
reach. It leaves the RowErg alone. These are Phase 6's:

- [ ] **Stretcher fit.** With the legs straight (steps 400 to 1400 of
  2000), the athlete's feet miss the stretcher by **92.4 mm**. The web
  reference rig's feet miss by 31.2 mm there. Moving the foot targets
  92.5 mm toward the seat closed the athlete's feet in a skeleton prototype;
  nothing is applied. Decide
  the fit from the athlete's measured leg (thigh 474.1 mm, shin 427.4 mm),
  as ADR 0020 requires: derive it, do not tune it.
- [ ] **Oar fit.** The oar yaw is solved to meet the athlete's arm reach,
  so the athlete's yaw differs from the old athlete's in the port by up to
  19.6° (15.2° on average):
  the catch is about 20° shorter and the handle up to 259 mm nearer the
  body; the finish agrees.
- [ ] **Hands on the handle.** Against the real handle the athlete's
  hands miss by up to **26.4 mm** (step 1731 of 2000). The figure was read
  against the web's moved target before 2026-12-02, as 4.5 mm.
- [ ] **Wrist on the oar handle.** The athlete's RowErg wrist is past the
  AAOS radial range (20°) on 179 of 2001 steps near the finish, by up to
  16.3° (**36.3°** at step 731). The handle cannot turn in the hand, so
  the oar's angle sets it. The web reference rig is outside the range on
  335 steps (ulnar 35.0°). Measured by
  `wrists_against_the_normal_range_over_the_dense_sweep`; captured as
  `row-radial` in the third macOS capture. Fit it with the oar, not with a
  wrist offset.
- [ ] **Fixture first.** No fixture records the web hero athlete's oar yaw.
  The old athlete's yaw in the port differs from
  `replay-rig-phase-parity.json`, which records the web's procedural rig, by
  up to 21.7°
  ([#163](https://github.com/shenghaoc/rowplay-qt/issues/163)). Write the
  web-derived hero-athlete fixture before any oar, oarlock or stretcher
  change.
- [ ] **SkiErg pole length (visual).** The pole is the web's 1.37 m, 73 %
  of the athlete's 1.876 m stature (rest mesh). The classic fitting rule
  is about 83 % of stature, which gives 1.557 m. Sources, from search
  summaries only, not read in full: Decathlon's classic pole sizing guide,
  and the FIS 83 % cap as summarised from Frontiers 2021 (PMC8100048).
  Read a primary source before citing them. The length stays 1.37 m in
  Phase 5 (owner decision, 2026-12-03); a longer pole makes the plant's
  roll worse. Look at it in the hero views.
- [ ] **SkiErg plant roll (known limit).** The plant passes the wrist
  ranges with the forearm at about 80° supination (−79.7°, at the edge of
  the range). `main`'s athlete has the same limit. Accepted in Phase 5
  (owner decision, 2026-12-03); recorded, not fixed.
- [ ] **Cockpit refit.** The rowing shell's cockpit
  (`assets/replay/authored/rowing-shell.glb`) was fitted in Blender Phase 2
  to the old athlete, and it is unchanged. Refit it to the athlete here.

## Real-world visual acceptance

- [ ] Compare the Qt chase camera against real single-scull reference
  photography at catch, finish and recovery at half slide. Use several
  athletes/body types, record source URLs/provenance and account for camera
  perspective rather than tuning anatomy to a single photograph.
- [ ] Treat photographs as calibration evidence only: do not vendor them as
  runtime assets, trace copyrighted silhouettes, reproduce branding, clone
  one athlete or model one manufacturer's shell exactly.
- [ ] Answer with measured and visual evidence: **Does the athlete/equipment
  relationship plausibly read as a real single scull?** Retain ordinary replay
  views alongside close-ups and numerical checks; establish hero-system
  visual acceptance in Qt, not just a Blender render or collision pass.

## Correction order and shell constraints

1. Correct remaining athlete geometry/contact/pose-anchor issues in their
   owning layer, with Phase 5's architectural decision boundary respected.
2. Re-evaluate the Phase 2 shell against the final athlete.
3. Modify the shell only if a real mismatch remains.

- [ ] If the shell needs adjustment, retain 7.8 m overall length, the
  oarlock/rig contract unless separately decided, and grip semantics. Do not
  uniformly widen the complete hull: reshape the mid-body/cockpit sections
  while preserving bow/stern slenderness. Record the actual mismatch first.
- [ ] Recheck the complete athlete/seat/rails/stretcher/cockpit/riggers/
  equipment relationship after any change, especially hand/grip and hand/pole
  contact. Preserve replay state, timing and frame truth.
- [ ] Record numerical tables, real-photo provenance, same-state Qt captures,
  visual acceptance, applicable local/runtime checks and updated project
  records. Carry any unresolved finding explicitly; do not hide it in water
  effects.

Exit: the final hero system passes both numerical and real-world visual
acceptance, with Phase 5 contact acceptance re-verified. Wake, foam, spray and
final water polish start only afterward in [Phase 7](../blender-07-water-polish/tasks.md).
