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

## Preparation (done before the final athlete)

What does not depend on the final athlete is in place
([reference set](../../../docs/blender-phase6-references.md)):

- [x] A reference set: nine single-scull photographs on Wikimedia Commons,
  three each at the catch, the finish and the recovery at half slide, of
  men and women of several builds, each with its link, licence, judged
  camera and what it shows. Links, judgements and camera numbers only.
- [x] A measurement, `cargo xtask hero-fit`: it skins the athlete the app
  draws, places the shell, rigger and oars as the replay does, and prints
  the table below over four rower phases, in metres in the rig's space. It
  reads the committed assets and Rust's pose, so it needs no capture.
- [x] A dry run on `main`'s athlete and rig, labelled not acceptance
  (below).

**First step of Phase 6 proper:** once the final athlete has landed (#141's
athlete merged on 2026-12-07; Phase 5.5's final contact is still open),
rerun `cargo xtask hero-fit` on it and set bounds from that run, not from
the dry run. Then, before any fit, compare the replay at each reference's
phase with its photograph, allowing for the judged camera.

### Dry run (2026-12-10, not acceptance)

`main` at e83933b: Phase 5's athlete, the web's rig. The phases are replay
steps 0 (catch), 380 (mid-drive), 760 (finish) and 1380 (half slide) at 30
strokes a minute. A pair is left / right.

| Measure | catch | mid-drive | finish | half slide | Unit |
|---|---|---|---|---|---|
| shoulder breadth, skin | 0.623 | 0.586 | 0.640 | 0.563 | m |
| hip breadth, skin | 0.400 | 0.407 | 0.407 | 0.420 | m |
| cockpit opening at the hips | 0.422 | 0.417 | 0.417 | 0.418 | m |
| hip skin to gunwale, left / right (negative: over the edge) | 0.011 / 0.010 | 0.005 / 0.005 | 0.005 / 0.005 | -0.001 / -0.001 | m |
| gunwale top above the seat | -0.109 | -0.116 | -0.119 | -0.115 | m |
| freeboard at the cockpit | 0.284 | 0.284 | 0.284 | 0.284 | m |
| cockpit beam at the hips | 0.464 | 0.459 | 0.459 | 0.460 | m |
| hull length | 7.800 | 7.800 | 7.800 | 7.800 | m |
| seat width | 0.304 | 0.304 | 0.304 | 0.304 | m |
| seat top above the water | 0.403 | 0.410 | 0.413 | 0.409 | m |
| hips bone to the lowest skin over the seat pad | 0.117 | 0.143 | 0.144 | 0.139 | m |
| seat top above the heel cups | 0.367 | 0.374 | 0.376 | 0.373 | m |
| slide rail spacing, centres | 0.156 | 0.156 | 0.156 | 0.156 | m |
| stretcher width | 0.410 | 0.410 | 0.410 | 0.410 | m |
| feet breadth, skin | 0.359 | 0.361 | 0.361 | 0.359 | m |
| heel cup centre to the nearest foot skin, left / right | 0.098 / 0.098 | 0.091 / 0.091 | 0.090 / 0.090 | 0.081 / 0.081 | m |
| knee spread, joints | 0.466 | 0.193 | 0.193 | 0.246 | m |
| knee skin top above the gunwale | 0.341 | 0.162 | 0.164 | 0.180 | m |
| leg skin to the nearest boat surface (the gunwales) | 0.040 | 0.033 | 0.033 | 0.038 | m |
| leg skin to the oar grips | 0.247 | 0.345 | 0.295 | 0.111 | m |
| oarlock span | 1.760 | 1.760 | 1.760 | 1.760 | m |
| oarlock height above the seat | 0.070 | 0.063 | 0.061 | 0.064 | m |
| oarlock height above the water | 0.473 | 0.473 | 0.473 | 0.473 | m |
| shoulder to grip, left / right | 0.564 / 0.564 | 0.606 / 0.606 | 0.347 / 0.347 | 0.598 / 0.598 | m |
| shoulder to grip over arm length, left / right | 0.906 / 0.906 | 0.972 / 0.972 | 0.557 / 0.557 | 0.960 / 0.960 | |
| handle overlap (positive: the handles cross) | -0.633 | -0.153 | -0.592 | -0.110 | m |
| handle height above the seat | 0.296 | 0.290 | 0.319 | 0.061 | m |
| skin top above the seat | 0.738 | 0.792 | 0.816 | 0.749 | m |
| stature over hull length | 0.241 | 0.241 | 0.241 | 0.241 | |

## Rig decision (owner, 2026-12-08)

**The rig follows real single sculls.** The "oarlock/rig contract unless
separately decided" clause below is decided: Phase 6 may change the span,
gate height, inboard and oar length without stopping to ask, inside these
bounds ([sources](../../../docs/blender-phase6-references.md#rig-bounds);
ADR 0017, decision 5, note of 2026-12-08). rowplay-qt changes first and the
change is ported back to rowplay later; until then it is an intended
divergence from the web, recorded in `docs/source-map.md`.

| Quantity | Bound |
| --- | --- |
| Span | 159–160 cm (British Rowing, single scull, men; Concept2: 157–161 cm) |
| Gate height above the seat | 16–18 cm men, 15–17 cm women (British Rowing) |
| Handle overlap | 12–20 cm (Concept2) |
| Inboard | 88–90 cm (British Rowing) |
| Oar length | 288–290 cm (British Rowing) |

- [x] Set the span, gate height, inboard and oar length inside the bounds,
  keeping the 7.8 m hull and the blade's entry into the water plausible.
  The dry run on `main`'s rig is out of bounds: span 1.760 m, oarlocks 6–7
  cm above the seat, no overlap.
  - Set 2026-12-08 (`row_equipment`; source-map divergence row "Rower rig,
    real single scull"): span 1.60 m, gate height 0.170 m from the seat's
    top to the sleeve's sill, inboard 0.88 m, oar 2.89 m, so the handles
    overlap by 0.16 m. `the_rig_the_shell_draws_follows_real_single_sculls`
    measures all five from the GLB. The hull stays 7.8 m, and
    `rower_oar_roll` holds the blade leaf at the web's height, so the blade
    buries where the web's does.
  - Measured on `main`'s athlete (2026-12-11, `cargo xtask hero-fit`), the
    web's rig and then this one. A pair is left / right.

    | Measure (m) | rig | catch | mid-drive | finish | half slide |
    |---|---|---|---|---|---|
    | oarlock span | web | 1.760 | 1.760 | 1.760 | 1.760 |
    | | real | 1.600 | 1.600 | 1.600 | 1.600 |
    | oarlock height above the seat | web | 0.070 | 0.063 | 0.061 | 0.064 |
    | | real | 0.214 | 0.207 | 0.205 | 0.208 |
    | oarlock height above the water | web | 0.473 | 0.473 | 0.473 | 0.473 |
    | | real | 0.617 | 0.617 | 0.617 | 0.617 |
    | handle overlap (positive: they cross) | web | -0.633 | -0.153 | -0.592 | -0.110 |
    | | real | -0.426 | 0.055 | -0.463 | 0.137 |
    | handle height above the seat | web | 0.296 | 0.290 | 0.319 | 0.061 |
    | | real | 0.535 | 0.528 | 0.561 | 0.277 |
    | shoulder to grip over arm length | web | 0.906 | 0.972 | 0.557 | 0.960 |
    | | real | 0.856 | 0.917 | 0.401 | 0.909 |
    | leg skin to the oar grips | web | 0.247 | 0.345 | 0.295 | 0.111 |
    | | real | 0.281 | 0.491 | 0.456 | 0.288 |

  - The hands close on the drawn grips on this rig as on the web's:
    `rowplay-viewmodel`'s `athlete_body` tests pass unchanged. That is the
    contact law's own check, not a comparison of the two rigs' contact.
  - **Open, for the cockpit fit:** on the same rigid oar the grips ride
    0.22–0.24 m higher than the web's, and the rower's body does not take it:
    - the wrists leave the normal range on 100 of 2,001 steps, to 63.9°
      flexion and 84.2° ulnar deviation (`athlete_checks.rs`, `WRISTS`);
    - the shoulders' skin thins to 16.3 % and folds to 8.8 %, past Phase 5's
      bounds of 14 % and 3.5 % (`athlete_deformation.rs`, a dated exception).

    The seat's top stands 0.408 m above the waterline and about 0.37 m above
    the heels, where a real single's is roughly 0.1 m and 0.17–0.2 m;
    lowering the seat and the athlete toward the water brings the handles
    down. That is the shell's re-evaluation against the final athlete
    ("Correction order and shell constraints"), not the rig.
  - **Open, athlete:** the shoulder's corrective shape was keyed at the
    finish on the web's rig. On this rig the finish reaches 0.578 of it
    (`athlete_deformation.rs`, `KEYS`).

## Numerical acceptance

- [x] Before any oar, oarlock or stretcher fit, record what the web's
  authored athlete renders for the RowErg oar solve. The figures were
  measured on the driven web (a route ADR 0020 closes; the repository
  holds no such fixture) and are quoted where used (refs #163,
  2026-12-02).
- [x] Decide the RowErg arm law (2026-12-02). The port keeps its own: it
  orients the hand from the rendered skeleton's forearm, and the web's law
  (settled-offset origin, structural reach, corrected second pass) is built
  on the web's procedural forearm. The yaw gap, up to 0.0525 rad, is an
  intentional divergence (`docs/source-map.md`, divergence row "Rower oar
  solve, authored athlete").
  `the_posed_rower_oar_yaw_stays_within_its_measured_gap_of_the_web_athlete`
  pins the port's yaw within that gap. The oar, oarlock and stretcher fit
  may proceed against the port's yaw.
  - Since the switch (2026-12-07, ADR 0022) the yaw is the body solver's,
    solved with the athlete's own arm (`the_rower_oar_yaw_is_solved_with_the_arm`);
    the gap above was measured on the old athlete's clip solver. Fit
    against the yaw the app draws.
- [ ] Measure shoulder/hip width versus cockpit opening; thigh/knee clearance;
  seat width; rail spacing; stretcher width; heel-cup placement; rigger span
  relative to torso and arms; gunwale height; cockpit beam; bow/stern
  transition; hand/grip and hand/pole contact; apparent scale.
  - The shell's cockpit (seat, floor, stretcher, heel cups) was measured on
    the old athlete vendored from the web (`ASSET_PROVENANCE.md`), which the
    switch removed. Measure it again on the athlete the app draws.
  - `cargo xtask hero-fit` measures these for the rower, except the
    bow/stern transition, which is the hull's own shape and is judged
    against the photographs, and hand/grip and hand/pole contact, which
    `rowplay-viewmodel`'s `athlete_body` tests hold on the drawn grips.
    Apparent scale is its stature over hull length. The dry run is not
    acceptance; the item stays open until the final athlete's run has
    bounds.
- [ ] **SkiErg pole length (visual).** The pole is 83 % of stature, as FIS
  measures it, built in Phase 5 because the SkiErg pull depends on it
  ([Layer C design, decision 3](../../../docs/blender-phase5-layer-c-design.md#the-decided-law)
  has the figures, the sources and the test). Left for this phase: look at
  the longer pole in the hero views, and fit the drawn pole (grip, strap,
  basket) to it. A redrawn strap moves the solver's length with it.
- [ ] Record values, coordinate spaces, reference basis and justified bounds
  over the relevant replay phases. Re-verify the final rendered-skin contact
  acceptance established in Phase 5, including SkiErg and BikeErg controls.
  Passing collision tests is necessary but not sufficient.

## Real-world visual acceptance

- [ ] Compare the Qt chase camera against real single-scull reference
  photography at catch, finish and recovery at half slide. Use several
  athletes/body types, record source URLs/provenance and account for camera
  perspective rather than tuning anatomy to a single photograph.
  - The reference set and the matched captures are in place (above); the
    comparison itself waits for the final athlete.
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

- [ ] If the shell needs adjustment, retain 7.8 m overall length and grip
  semantics; the rig follows the bounds above (decided 2026-12-08). Do not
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
