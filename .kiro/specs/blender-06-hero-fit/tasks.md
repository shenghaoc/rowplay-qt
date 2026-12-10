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
ADR 0017, decision 5). rowplay-qt changes first and the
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
- [x] Fit the cockpit to a real single's heights (owner decision
  2026-12-08; [bounds](../../../docs/blender-phase6-references.md#cockpit-bounds)):
  the seat's top 0.05 m above the water and 0.155 m above the heel cups,
  the swivel's sill 0.22 m above the water, the gate 0.17 m.
  - `row_equipment::{SEAT_TOP, SEAT_ABOVE_HEELS}`; `shell.py` drops the
    floor, soles and heel cups 0.139 m with the seat and sinks the hull
    0.174 m (freeboard 0.110 m), keeping the 7.8 m length and the lines. The
    shell's cross-sections are unchanged. The keel lies 0.204 m under the
    water, deep for a racing single, and hidden by it. The hull sinks 0.035 m
    further than the floor so that its gunwales clear the hips and thighs.
  - The rig and the cockpit move together: with a real gate height on the
    web's seat, 0.408 m above the waterline, the same rigid oar puts the
    grips 0.22–0.24 m above the web's, which the athlete cannot take.
  - The Phase 5.0 seat/pelvis pin moved: the carriage follows the seat, and
    the hips stand 0.110 m above the pad's top (`ROW_PELVIS_OVER_SEAT`). The
    old relation put them 0.028 m under it, which sat the web's procedural
    body and sank this athlete about 0.15 m into the seat. On `main`'s
    athlete the lowest skin over the pad, the thighs' underside, lies
    0.112–0.137 m under the hips bone, so it presses up to 27 mm into the pad
    and never floats over it.
  - The recovery blade is capped at 0.09 m above the water (Kleshnev's
    measured clearance), and the water leaves the player's and the rival's
    cockpits open, with water laid under the rival's translucent hull
    (`RowingWaterWell.qml`).
  - Before and after (`cargo xtask hero-fit`, 2026-12-11), on `main`'s
    athlete: the web's rig and cockpit, then the real ones. A pair is
    left / right.

    | Measure (m) | rig | catch | mid-drive | finish | half slide |
    |---|---|---|---|---|---|
    | seat top above the water | web | 0.403 | 0.410 | 0.413 | 0.409 |
    | | real | 0.045 | 0.052 | 0.055 | 0.051 |
    | seat top above the heel cups | web | 0.367 | 0.374 | 0.376 | 0.373 |
    | | real | 0.148 | 0.155 | 0.157 | 0.154 |
    | freeboard at the cockpit | web | 0.284 | 0.284 | 0.284 | 0.284 |
    | | real | 0.110 | 0.110 | 0.110 | 0.110 |
    | gunwale top above the seat | web | -0.109 | -0.116 | -0.119 | -0.115 |
    | | real | 0.075 | 0.068 | 0.065 | 0.069 |
    | oarlock span | web | 1.760 | 1.760 | 1.760 | 1.760 |
    | | real | 1.600 | 1.600 | 1.600 | 1.600 |
    | oarlock height above the seat | web | 0.070 | 0.063 | 0.061 | 0.064 |
    | | real | 0.213 | 0.206 | 0.204 | 0.208 |
    | oarlock height above the water | web | 0.473 | 0.473 | 0.473 | 0.473 |
    | | real | 0.259 | 0.259 | 0.259 | 0.259 |
    | handle overlap (positive: they cross) | web | -0.633 | -0.153 | -0.592 | -0.110 |
    | | real | -0.283 | 0.138 | -0.263 | 0.147 |
    | handle height above the seat | web | 0.296 | 0.290 | 0.319 | 0.061 |
    | | real | 0.353 | 0.346 | 0.378 | 0.277 |
    | shoulder to grip over arm length | web | 0.906 | 0.972 | 0.557 | 0.960 |
    | | real | 0.876 | 0.944 | 0.513 | 0.926 |
    | hip skin to gunwale, left (negative: over the edge) | web | 0.011 | 0.005 | 0.005 | -0.001 |
    | | real | -0.009 | -0.002 | -0.002 | -0.012 |
    | knee spread, joints | web | 0.466 | 0.193 | 0.193 | 0.246 |
    | | real | 0.597 | 0.199 | 0.198 | 0.288 |
    | leg skin to the nearest boat surface | web | 0.040 | 0.033 | 0.033 | 0.038 |
    | | real | 0.017 | 0.003 | 0.003 | 0.009 |
    | leg skin to the oar grips | web | 0.247 | 0.345 | 0.295 | 0.111 |
    | | real | 0.138 | 0.206 | 0.154 | 0.109 |

  - The wrists stay inside the normal range at every step (63.0° flexion
    and 45.1° ulnar deviation at most), the skin is inside Phase 5's bounds,
    and the hands close on the drawn grips (`athlete_body`).
  - The water is a shaded `CustomMaterial` with the Phase 3
    PrincipledMaterial's values. Compared on Linux CI (2026-12-08, before the
    rebase onto Phase 5) with the old material on the same tree, every
    differing pixel lay over the player's cockpit
    ([with](https://github.com/shenghaoc/rowplay-qt/actions/runs/47968071249),
    [without](https://github.com/shenghaoc/rowplay-qt/actions/runs/47969471600)).
    The rival's opening, 3,706 px of the frame, read mean RGB 154, 165, 166
    covered, 168, 171, 171 open (grey, the sky under the surface) and 138,
    147, 148 with water under it (native D3D11, 2026-12-08). A covered
    opening cut the rival's shoes off flat: the bottom 0.10 m of each foot
    lies under the water.
  - The sunk hull's tips, one apex vertex each, stand 0.023 m (bow) and
    0.027 m (stern) above the water, 3.6 and 7.6 mm above the largest bob
    (`the_ends_stay_above_the_water`); just inboard they stand 0.032 and
    0.038 m.
  - The Phase 7 effects (#215, #217) are not on `main`. Read from their
    source, none depends on the hull's height or falls inside the cut-out:
    the wake starts 4.15 m astern of the rower, 0.02 m above the water, and
    the spray and mist sit 0.1 m above it, 1.765 m outboard of the pins.
  - **Open:** the shoulders turn past their published internal rotation just
    after the finish, to 83.6° against 70° on 81 of 2,001 steps (none on
    `main`; `athlete_checks.rs`, `SHOULDERS`; #259). The knees open wider at the
    catch (0.597 m between the knee joints, 0.466 before), and the legs pass
    3–17 mm from the boat (33–40 mm before). These are the arm and leg solves
    against the new heights.
  - **Open, athlete:** the shoulder's corrective shape was keyed at the
    finish on the web's rig and seat. The finish now reaches 0.437 of it
    (`athlete_deformation.rs`, `KEYS`; #259); re-keying it is a change to
    the athlete's `.blend`.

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
