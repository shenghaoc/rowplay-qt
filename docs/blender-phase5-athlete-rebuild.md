# Blender Phase 5.4 — the athlete

Status: **authored, posed and drawn; not accepted.** The athlete, its
sources, its contract, its exporter and its pose solver are in the tree and
tested, and the app draws it. Layer C and the final contact calibration
have not started. ADR 0021's approved Route 3A is used; Route 4 has not been
invoked.

In this document "the athlete" is the modelled one. "The old athlete" is
the copy of the web's hero athlete that the app drew before it, removed at
the switch (ADR 0022); git history is its archive.

## Authoritative source

`assets/replay/authored/rowplay-athlete.blend` is the modelled source
(SHA-256 `5cbcf99724675ec847f5b465a5117e33b29580b78f08afd61b9231e5164a3041`).
Its objects are `rowplayAthlete` and `rowplay-athlete-root`, saved in the
rest pose with no action.
`ASSET_PROVENANCE.md` holds the record of its identity, with every hash in
full.
`sources/rowplay-human-base-male-v1.4.1.blend` preserves the exact reviewed
CC0 snapshot. ASSET_PROVENANCE.md and MANIFEST.json pin both; the anatomical
base remains CC0, with MIT RowPlay modifications. Export/validation tooling
is GPL-3.0-or-later. No human regeneration script is retained.

Bounded one-off Blender editing was explicitly authorized by the owner.
The source anatomy received a uniform scale of 1.1064884850315604, to 1.87 m
before hair. The modelling operations reduced head/feet density, kept hand
loops, cut deliberate jersey/shorts/cuff regions, shaped a short integrated
scalp, and fitted closed shoes from the base's foot dimensions. Eye iris
colour is albedo; no vertex lighting or downloaded maps are used.

The saved mesh has 48,632 triangles against the 60,000 target and 75,000
hard ceiling. The initial allocation is hands 10,992; arms 9,608; torso
7,236; legs 11,392; feet/shoes 1,058; head/neck 6,984; eyes 596; hair 766.
Full height is 1.875918525 m including hair. Shoulder joint breadth is
0.440382419 m. The exporter prints these with the other source
measurements; the joint centres and bone lengths are the GLB's rest pose.
These counts alone do not establish quality.

New anatomical bone centres, helper pivots and skin weights are stored in
the .blend. The weights are heat-solved, with the shoulders' transition
repainted and the thighs' reach up the back cut (`ASSET_PROVENANCE.md`,
the record of 2026-12-08). Four normalized influences at most are exported.
The source distribution is 7,357 vertices with one influence, 9,010 with
two, 5,200 with three, and 2,759 with four (30.243% single-influence).
It is a diagnostic, not a quality target. All 19 semantic and 32 helper
hierarchies survive. Each joint is named `athlete` and then its part
(`athleteHips`, `athleteLeftThumbProximal`), without the version prefix
the web athlete's names carry. Final palm/flesh/closure calibration is pending.

## Export

`tools/blender/export_athlete.py` validates the saved source and exports
eight material primitives in Blender 5.3.0, in the rest pose and with no
animation: the body is posed in Rust (ADR 0022). It creates no artistic
geometry. The repeat export is byte-identical for both GLB and contract.
The outputs are `rowplay-athlete.glb` (1,982,032 bytes, SHA-256
`d870be45f844d4f02a4dae6a466bd35b3a28a04094d6940e2d18d78d6b5fe36a`) and
`rowplay-athlete.contract.json` (67 lines, SHA-256
`ab783925eb6b64e232c800f2ae39686a113b96c4d7409a00f17aeca257375899`).
The source SHA is required explicitly, and an incorrect SHA fails before
the source is opened. Ordinary Cargo builds need only committed outputs.

The contract (schema `rowplay.replay.athlete`, no version) holds only what
the GLB does not say: the 19 bone roles, the 32 helper roles, the hand and
sole constants measured on the source's bones and the GLB pin, one record
per line. `replay::athlete` reads joints, rest transforms, inverse binds and
material parameters from the GLB and checks the inverse binds against the
rest transforms, the roles against the hierarchy and the constants'
ranges. `athlete::verify_export_pair` checks that the GLB and the contract
come from one export (the pin's length and SHA-256).

Earlier drafts of this stack exported the web's three cycle clips, carried
over to the new rest bases, with a contract that repeated the skeleton and
held per-vertex hand masks (8,007 lines). Both are gone; the capture tools
derive the hand masks from the source when they need them.

## Posing

`replay::body` poses the athlete from the step's rig pose alone, with no
clips (ADR 0022). Over the dense sweep (2,001 steps of a 30 spm stroke per
sport, `crates/rowplay-viewmodel/tests/athlete_body.rs`):

| Sport | Hands off their grips, worst | Wrist step | Grip step | Shoulder step |
| --- | ---: | ---: | ---: | ---: |
| RowErg | 0.0000 mm | 11.06 mm (step 724) | 11.29 mm (step 724) | 1.94 mm |
| SkiErg | 0.0100 mm | 11.20 mm (step 531) | 11.24 mm (step 534) | 0.62 mm |
| BikeErg | 0.0000 mm | 0.00 mm | 0.00 mm | 0.26 mm |

The bar is under 0.5 mm for the hands and under 28 mm a step. The RowErg
and BikeErg solves close exactly; the SkiErg closure stops 0.01 mm outside
its reach interval, in four to eight passes. A RowErg hand alternates
orientation and solve at most 27 times before the two agree.

- **Elbows and knees** stay inside their normal range on every step: elbow
  9.8° to 145.1° (limit 150°), knee 7.6° to 122.1° (limit 135°).
- **BikeErg:** the hip hinge is 26.2° to 31.7°, and the torso stays at
  43.9° to 44.5°, above its 40° bound.
- **The arm reach** (shoulder joint to the grip channel centre) is 0.632 m
  on the RowErg, 0.629 m on the SkiErg and 0.630 m on the BikeErg, against
  the web hero's 0.802, 0.808 and 0.807 m. The SkiErg arc scale is 0.778.
- **RowErg feet:** with the legs straight at step 408 the feet are 20.5 mm
  short of the stretcher (the clip-driven candidate: 92.4 mm). The fit is
  Phase 6's.
- **Stateless:** a step posed after a scrub backwards, or by a fresh
  solver, is bit for bit the step posed in order.

- **The SkiErg thumb** (owner decision, 2026-12-03) lies along the pole
  toward the top of the grip. The web opposes it by 1.75 rad, which folds
  it across the fingers toward the tip (on this athlete, cosine −0.914 to
  the top of the grip). The athlete's opposition is derived
  (`grip::ski_thumb_toward_the_grip_top`): the thumb laid along the pole,
  toward the top, then turned toward the pole until the closure's own solve
  puts its pad on the surface, −0.674 rad left and −0.670 rad right. The
  thumb's cosine to the top of the grip is then 0.947 and 0.946, and all
  five digits seat. Nothing is fitted.

## Wrists and forearms

`crates/rowplay-viewmodel/tests/athlete_checks.rs` reads the posed joints
the way a goniometer would, over the same sweep, against the normal range
of motion (flexion 80°, extension 70°, radial deviation 20°, ulnar
deviation 30°). Its `current` module names the athlete; the checks are the
same ones that measured the old athlete, and its figures were the record
until the switch. Worst angles in degrees, and the steps of 2,001 with
either wrist outside the range:

| Sport | | Flexion | Extension | Radial | Ulnar | Steps outside |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| RowErg | the athlete | 51.40 | 0.00 | 16.77 | 24.82 | 0 |
| | the record | 63.91 | 21.35 | 0.00 | 34.97 | 335 |
| SkiErg | the athlete | 53.91 | 127.17 | 85.82 | 79.74 | 1,634 |
| | the record | 27.21 | 128.09 | 73.37 | 87.24 | 1,687 |
| BikeErg | the athlete | 0.00 | 44.11 | 0.00 | 32.95 | 2,001 |
| | the record | 0.00 | 54.73 | 0.00 | 31.70 | 2,001 |

The RowErg wrist is now inside the range on every step. On the BikeErg both
athletes are past the ulnar range on every step: the hood's frame sets it.

On the SkiErg pole every orientation check passes on every step: the thumb
toward the top of the grip (with the web's opposition this athlete's lay
toward the tip; see the thumb above), the
little finger on the tip side of the fist, the palm toward the shaft and
the shaft leaving the hand on the little finger's side. The forearm's roll
is past its normal range on 334 steps, 192 to 525; the record was 339
steps, 183 to 521.

## Layer B

What the deformed skin does, measured in the athlete's
[native captures](evidence/blender054/README.md) (Linux, Xvfb and
llvmpipe, light scheme, Medium tier, 2026-12-07; `skin.csv` and
`deformation.csv` there). "Record" is the same athlete posed by the
removed clips, captured natively on macOS on 2026-12-07 and recorded in
the previous version of this stack (commit `f909887`,
`docs/evidence/blender054-macos/`). Distances are to the drawn equipment's own
triangles, truncated to 0.1 mm; a distance of zero can be an intersection,
not a wrap. "Inside the cylinder" is the signed distance to the grip's
labelled cylinder, a diagnostic and not a distance to the real mesh.

| | RowErg, 8 samples | SkiErg, 11 | BikeErg, 4 |
| --- | --- | --- | --- |
| Helpers seated (the gate's count) | 8/10 | 10/10 | 10/10 |
| Digits whose skin is within 2 mm of the equipment | 10/10 | 8/10 | 6/10 |
| Palm skin | touches | touches | touches |
| Palm landmark to the equipment | 0.4 to 0.5 mm (record 0.3 to 7.5) | 0.2 to 1.4 mm (record 0.0 to 1.4) | 2.0 mm (record 2.0) |
| Skin off the equipment | none | both thumbs, 10.9 to 26.3 mm (record 11.0 to 25.9) | ring finger 7.2 mm, pinky 15.9 mm, both hands (record the same) |
| Fingers inside the cylinder, deepest | 15.1 mm (record 22.7) | 15.9 mm (record 15.9) | 4.2 mm (record 4.2) |
| Thumb inside the cylinder, deepest | 20.5 mm | off the pole | 17.8 mm |

The record gave no thumb figure inside the cylinder. The SkiErg thumb
lies along the pole toward the top of the grip, as decided, and its skin
does not reach the pole: 10.9 to 11.3 mm on the right hand and 14.5 to
15.3 mm on the left through the phases, growing to 24.5 and 26.3 mm at the
worst ulnar step (1399). The RowErg thumbs stay open (8/10) and their skin
still touches the handle. The helper count is the solver's and reads no
skin; the table is what the skin does.

Every fingertip helper lies within 0.4 mm of its own skin. The
native and CPU-skinned hand silhouettes agree (minimum IoU 0.9875 against
the tools' floor of 0.97), and the eight material roles hold their source
values in every capture.

Deformation in those captures, with the heat-solved weights, as the share
of a region's rest area compressed below half (the regions are the
historical dominant-bone labels, so a change of weights moves their
boundaries). The largest per region: shoulders 14.4 % (BikeErg top), upper
arms 9.0 % (SkiErg plant), pelvis 8.6 % (BikeErg quarter), palms 8.2 % and
digits 7.2 % (BikeErg), thighs 6.2 %, torso 3.9 %, forearms 3.3 %; as the
share of rest area whose largest principal (linear) stretch exceeds 2×, the
upper arms 8.9 % (SkiErg pull) and every other region under 4 %. Against
the first native candidate (Linux, 2026-09-27, the web's unadapted pose;
its figures as recorded at the same commit):

| Region, sample | Candidate | Heat-solved weights |
| --- | ---: | ---: |
| Shoulders, SkiErg recovery | 1.86 % | 1.53 % |
| Upper arms, SkiErg recovery | 4.50 % | 3.89 % |
| Shoulders, SkiErg pull | 11.99 % | 11.67 % |
| Upper arms, RowErg mid-drive | 6.99 % | 7.57 % |

The weights have changed since (`ASSET_PROVENANCE.md`, the record of
2026-12-08), and none of these figures has been measured on the repainted
athlete.

## Layer C

Each figure here is worse than the old athlete's record. None is accepted
by being recorded; each is pinned in `athlete_checks.rs` so it cannot grow
or move unseen, and each is judged from native captures of the plant, the
release and the worst steps.

- **RowErg radial deviation:** 16.77° against 0.00°. It is inside the 20°
  range.
- **SkiErg flexion:** 53.91° against 27.21°. It is inside the 80° range.
- **SkiErg radial deviation:** 85.82° against 73.37°, both far past 20°.
- **BikeErg ulnar deviation:** 32.95° against 31.70°, both past 30°.
- **SkiErg forearm roll:** the steps past the range end at 525 against 521
  and start at 192 against 183. There are fewer of them (334 against 339),
  so it is a shift, not growth; it is listed so the captures check it.

From the native captures ([Layer B](#layer-b)), against the clip-posed
capture and the first candidate:

- **SkiErg thumb skin off the pole:** to 26.3 mm against 25.9 mm, at the
  worst ulnar step (1399; the record's was 1367). The thumbs are 10.9 mm
  (right) and 14.5 mm (left) off at best. The `ski` panel's rows show it.
- **RowErg mid-drive upper-arm compression:** 7.57 % of the rest area
  against the candidate's 6.99 %, with the heat-solved weights; not
  measured since the repaint.
- Not in the record, so not compared: the thumb inside the grip's
  cylinder, 20.5 mm on the RowErg handle and 17.8 mm on the BikeErg hood.
- Unchanged and still open: the BikeErg ring finger (7.2 mm) and pinky
  (15.9 mm) off the hood, and fingers 15.9 mm inside the SkiErg grip's
  cylinder.
