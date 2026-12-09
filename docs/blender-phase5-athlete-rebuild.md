# Blender Phase 5.4 — the athlete

Status: **authored, posed and drawn; not accepted.** The athlete, its
sources, its contract, its exporter and its pose solver are in the tree and
tested, and the app draws it. Its shoulder weights have been repainted and
measured natively ([Deformation](#deformation)); what weights cannot do is
listed there, and nothing is accepted by being measured. Layer C and the
final contact calibration have not started. ADR 0021's approved Route 3A is
used; Route 4 has not been invoked.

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
repainted and the thighs' reach up the back cut
([Deformation](#deformation); `ASSET_PROVENANCE.md`, the record of
2026-12-08). Four normalized influences at most are exported.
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
`b2ac0ccc809f28f1b0d5df57b0a307a1cd9f5aded00c559111b7f1cab3ae0eaa`).
The source SHA is required explicitly, and an incorrect SHA fails before
the source is opened. Ordinary Cargo builds need only committed outputs.

The contract (schema `rowplay.replay.athlete`, no version) holds only what
the GLB does not say: the 19 bone roles, the 32 helper roles, the hand and
sole constants measured on the source's bones, each digit's flesh measured
on its mesh and the GLB pin, one record per line. `replay::athlete` reads
joints, rest transforms, inverse binds and material parameters from the GLB
and checks the inverse binds against the rest transforms, the roles against
the hierarchy and the constants' ranges. `athlete::verify_export_pair` checks that the GLB and the contract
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
  9.8° to 145.0° (limit 150°), knee 7.6° to 122.0° (limit 135°).
- **BikeErg:** the hip hinge is 25.9° to 31.4°, and the torso stays at
  44.1° to 44.6°, above its 40° bound. Before Layer C step A2 the hinge was
  26.1° to 31.6° and the torso 43.9° to 44.4°: the hood's measured seat
  radius (20.92 mm for the web's 18) puts the channel 2.92 mm further from
  the wrist, the arms reach that much further, and the hinge, sized from
  the reach, leans the trunk less.
- **The arm reach** (shoulder joint to the grip channel centre) is 0.631 m
  on the RowErg, 0.628 m on the SkiErg and 0.630 m on the BikeErg, against
  the web hero's 0.802, 0.808 and 0.807 m. The SkiErg arc scale is 0.777.
  Since Layer C step A2 the channel sits on the seat radius measured on the
  drawn grip; before it the reach was 0.631, 0.628 and 0.629 m and the arc
  scale 0.778 (figures truncated; this record's earlier 0.632, 0.629 and
  0.630 were rounded).
- **RowErg feet:** with the legs straight at step 408 the feet are 20.5 mm
  short of the stretcher (the clip-driven candidate: 92.4 mm). The fit is
  Phase 6's.
- **Stateless:** a step posed after a scrub backwards, or by a fresh
  solver, is bit for bit the step posed in order.

- **The RowErg thumb's** opposition is derived from the athlete's hand
  (`grip::row_thumb_on_the_end_face`, Layer C step B): the web's 17.18°
  carries its knuckle inside the handle's flat end, 40 mm thumb-ward of the
  palm, so the opposition turns from there until the closure's own solve
  puts its pad on the end face: −3.38° left and −3.32° right. Nothing is
  fitted. Both thumbs seat (10/10), and nothing else is posed differently.
- **The SkiErg thumb** (owner decision, 2026-12-03) lies along the pole
  toward the top of the grip. The web opposes it by 1.75 rad, which folds
  it across the fingers toward the tip (on this athlete, cosine −0.914 to
  the top of the grip). The athlete's opposition is derived
  (`grip::ski_thumb_toward_the_grip_top`): the thumb laid along the pole,
  toward the top, then turned toward the pole until the closure's own solve
  puts its pad, held by the thumb's measured flesh, on a shaft of the seat
  radius measured on the drawn grip (15.34 mm): −0.7822 rad left and
  −0.7784 rad right. Nothing is fitted. Since Layer C step A2 the closure
  holds the drawn grip, whose surface ends at its top, 32.99 mm above the
  channel centre; the pad lies past it (79.45 and 79.47 mm from the grip),
  so the thumb is not seated. The closure does not flex it looking for
  that grip: it poses the thumb on the shaft under the palm, a cylinder
  of the seat radius with no end, where it lies straight (stages 0°, 0°
  and 0°), and reports it against the drawn grip. Its cosine to the top
  of the grip is 0.975 and 0.974. Its root is turned 0.28° and 0.29° from
  where `main` holds it (the opposition, derived on the measured seat
  radius), and its other two joints are bit-identical to `main`'s. Its
  seat is an open Layer C item with no step (owner, 2026-12-08): under
  the rule, on a realistic grip, the straight thumb reaches past the top.
  With the
  measured flesh on the web's 16 mm pole, before step A2, the opposition
  was −0.7871 and −0.7837 rad (cosines 0.976 and 0.975) and all five
  digits seated; with the web's 0.9 mm of flesh, before Layer C step A,
  −0.674 and −0.670 rad (cosines 0.947 and 0.946).

## Wrists and forearms

`crates/rowplay-viewmodel/tests/athlete_checks.rs` reads the posed joints
the way a goniometer would, over the same sweep, against the normal range
of motion (flexion 80°, extension 70°, radial deviation 20°, ulnar
deviation 30°). Its `current` module names the athlete; the checks are the
same ones that measured the old athlete, and its figures were the record
until the switch. Worst angles in degrees, truncated, and the steps of
2,001 with either wrist outside the range, since the SkiErg pull follows
the hand ([Layer C](#layer-c) has the figures under the planted tip, with
both poles, and before step A2):

| Sport | | Flexion | Extension | Radial | Ulnar | Steps outside |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| RowErg | the athlete | 51.69 | 0.00 | 16.76 | 24.81 | 0 |
| | the record | 63.91 | 21.35 | 0.00 | 34.97 | 335 |
| SkiErg | the athlete | 12.81 | 0.00 | 27.72 | 52.24 | 792 |
| | the record | 27.21 | 128.09 | 73.37 | 87.24 | 1,687 |
| BikeErg | the athlete | 0.00 | 46.40 | 0.00 | 30.00 | 0 |
| | the record | 0.00 | 54.73 | 0.00 | 31.70 | 2,001 |

The RowErg and BikeErg wrists are now inside the range on every step. The
record's BikeErg athlete is past the ulnar range on every step, as this one
was until Layer C step B turned its elbow toward the hood.

On the SkiErg pole every orientation check passes on every step: the thumb
toward the top of the grip (with the web's opposition this athlete's lay
toward the tip; see the thumb above), the
little finger on the tip side of the fist, the palm toward the shaft and
the shaft leaving the hand on the little finger's side. The forearm's roll
is past its normal range on 1,346 steps, 0 to 418 and 1074 to 2000, since
the pull follows the hand (383 steps under the planted tip with the 83 %
pole, 334 with the 1.37 m pole); the record was 339 steps, 183 to 521.
[Layer C](#layer-c) has the cause.

## Layer B

What the deformed skin does, measured in the athlete's
native captures (Linux, Xvfb and
llvmpipe, light scheme, Medium tier, 2026-12-07). "Record" is the same
athlete posed by the clips it had before ADR 0022, captured natively on
macOS on 2026-12-07 at commit `f909887`. Distances are to the drawn equipment's own
triangles, truncated to 0.1 mm; a distance of zero can be an intersection,
not a wrap. "Inside the cylinder" is the signed distance to the grip's
labelled cylinder, a diagnostic and not a distance to the real mesh.
The table is the closure with the web's flesh, before Layer C step A;
[Layer C](#layer-c) has the figures since.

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

The weights have changed since; [Deformation](#deformation) has the figures
for the athlete as it is now.

## Deformation

Measured in two native captures on one machine
(Windows,
Direct3D 11, light scheme, Medium tier, 2026-12-08), before and after the
weights changed, at the ten phases a deformation is judged at. The regions
are fixed in the rest pose (`audit_athlete.joint_regions`), so the two
compare triangle for triangle. "Compressed" is the share of a region's rest
area whose area fell below half, and "stretched" the share whose largest
principal stretch passed 2×; figures are truncated.

**What was wrong.** Heat-solved weights let each arm follow onto the chest
and back, 0.20 m behind the shoulder joint, and each thigh 0.33 m up the
back. The sports raise the arm 50° to 139° off its rest direction at these
phases. At those angles a small share on a long lever drags the chest and
back into folds, and linear blending of a wide transition loses the
shoulder's volume: 22.3 % of the shoulders' rest area was compressed below
half at the RowErg half-slide, and the shoulders kept as little as 77.4 %
of their surface.

**What changed.** The arm's share at each shoulder is repainted as a
harmonic field fitted over 60 poses from the body solver, and the thigh's
reach up the back is cut (`ASSET_PROVENANCE.md`, the record of 2026-12-08).
Nothing else in the source changed: 3,683 of 24,326 vertices, none of them
on a hand, so [Layer B](#layer-b)'s contact figures stand. The athlete has
48,632 triangles, as before.

| Over the ten phases | Shoulders | Hips | Torso |
| --- | ---: | ---: | ---: |
| Compressed, mean | 14.92 % → 11.09 % | 6.28 % → 6.29 % | 3.35 % → 1.51 % |
| Compressed, worst | 22.31 % → 16.92 % | 14.05 % → 14.73 % | 6.92 % → 2.46 % |
| Stretched, mean | 0.61 % → 3.66 % | 0.40 % → 0.40 % | 2.21 % → 3.95 % |
| Stretched, worst | 1.04 % → 5.83 % | 2.70 % → 2.70 % | 4.95 % → 7.18 % |
| Surface kept, worst | 77.42 % → 88.16 % | 89.41 % → 89.23 % | 94.99 % → 97.41 % |

The elbows (compressed 8.80 % at worst), wrists (9.78 %) and knees (7.58 %)
are unchanged to every digit.

**The upper arms are not better.** By dominant bone their compressed share
at the RowErg mid-drive reads 7.56 % before and 2.57 % after, but over
different triangles: the repaint moved 536 of that label's 4,572 triangles,
the band nearest the shoulder, to the shoulders' and the torso's labels, and
that band holds most of the compression. Over the same triangles, skinned
from both exports at the captures' pose:

| RowErg mid-drive | Compressed | Stretched | Surface kept |
| --- | ---: | ---: | ---: |
| All 4,572 triangles | 7.56 % → 8.10 % | 2.37 % → 9.89 % | 103.71 % → 110.94 % |
| The 4,036 still labelled upper arm | 0.40 % → 2.57 % | 1.48 % → 7.23 % | 109.78 % → 113.70 % |
| The 536 the repaint relabelled | 38.02 % → 31.65 % | 6.14 % → 21.20 % | 77.88 % → 99.17 % |

The band at the shoulder crumples less and stretches more, as the shoulder
region does, and the arm below it pays a little of both. The first
candidate's 6.99 % was measured by dominant bone on another export in
another pose, so it compares with none of these rows.

**What the captures show.**

- The chest, the back and the waist are cleaner in every phase: the folds
  the arm dragged across the pectoral and the shoulder blade are gone, and
  the torso's compressed share fell by more than half.
- The shoulder keeps more of its surface, and pays for it in stretch: the
  band across the armpit and the deltoid stretches past 2× over 3.7 %
  of the region, where before the repaint it crumpled. Narrowing a transition trades
  one for the other. Wider ones, skinned on the captured poses, lose the
  volume again (the surface kept fell to 57 to 69 %).
- The shoulder is still not right. A sixth of its rest area is compressed
  below half at the SkiErg pull, and the armpit folds there in the clay
  view. Weights alone do not fix a ball joint turned 100° and more.
- The hips are as they were. Repainting the hip like the shoulder was
  measured natively and withdrawn: it kept more of the glute's surface
  (89.4 % → 98.4 % at worst) but doubled the compressed share (6.3 % →
  12.1 % on average) and creased the hip at the RowErg finish. The crease
  at the front of a hip flexed past 100° is the next thing weights cannot
  do.
- The lower back stretches more at the RowErg catch (7.2 % of the torso
  past 2×, from 3.2 %), where the thigh does not drag it. It reads as
  skin pulled over a bent back, with no fold.

**Frame time.** 600 frames per sport and tier with the ghost drawn,
Direct3D 11 on the Intel UHD Graphics 630, median frame time in
milliseconds, two runs of each build interleaved. A standard release build
compiles the bench's hook out (`backend::test_env`), so each build is the
release profile with debug assertions on, as the release gate's is: built
at the commit "tools: measure the athlete's deformation at its joints"
(before) and at "fix: Blender Phase 5 - repaint the athlete's shoulder
weights" (after), each binary copied aside and run in a visible window with
vertical sync off.

```sh
cargo build --release --config profile.release.debug-assertions=true -p rowplay-app
ROWPLAY_SMOKE_GATE=1 ROWPLAY_GATE_PROFILE=quick ROWPLAY_REPLAY_BENCH=1 \
  ROWPLAY_SYNC_MOCK=1 ROWPLAY_DATA_DIR=<an empty directory> \
  ROWPLAY_GATE_KEYS_QML=file:///<repo>/crates/rowplay-app/tests/qml/GateKeys.qml \
  QT_QPA_PLATFORM=windows QSG_RHI_BACKEND=d3d11 QSG_NO_VSYNC=1 \
  QT_FORCE_STDERR_LOGGING=1 <the copied rowplay-app.exe> 2> bench.log
```

The walk's bench step logs a `replay bench` line per sport and tier:

| | RowErg High | RowErg Ultra | SkiErg High | SkiErg Ultra | BikeErg High | BikeErg Ultra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 15.59, 16.18 | 20.32, 20.94 | 13.89, 14.09 | 19.43, 19.67 | 11.75, 12.20 | 15.49, 15.88 |
| After | 16.12, 16.30 | 20.79, 21.18 | 14.01, 14.09 | 19.59, 19.68 | 12.34, 12.35 | 15.89, 15.86 |

The runs drift upward in the order they ran (RowErg High: 15.59, 16.12,
16.18, 16.30) and the builds do not separate, as they should not: the mesh,
its vertex format and its four influences are the same. Low and Medium ran
at 5.6 to 7.0 ms in every run, at or near the display's 165 Hz interval,
and do not separate the builds either.

### What weights cannot do

**Pose-driven corrective shapes are proven end to end, and need the frame
to grow.** A spike, kept out of the tree, took two shape keys from the
`.blend` through glTF and balsam into Qt Quick 3D, with their weights
computed in Rust from the elbows' flexion and carried in the frame:

- The exporter writes each shape key as a glTF morph target (position and
  normal) on all eight primitives, and balsam writes one `MorphTarget` per
  primitive and key into the generated component.
- Qt Quick 3D reads only the first *n* entries of `Model.morphTargets`,
  where *n* is the mesh's target count, and entry *i* drives key *i* on
  every primitive. In a probe, entries 0 and 1 moved one elbow each (1,001
  and 1,194 pixels) and entries 2 and 3 moved nothing. `build.rs` would
  bind `weight` on the first *n*.
- In a native capture the driven keys changed the elbow views where the
  elbows flex (2,349 pixels at the RowErg finish, 1,701 at the SkiErg pull)
  and nothing at the knees.
- Two keys added about 198 kB to the GLB. With both driven, the median
  frame time on the same bench was 18.89 and 19.00 ms (RowErg High) against
  18.19 and 18.91 ms without, on a warmer machine than the table above:
  inside the spread.
- The 225 floats are all spoken for (28 header, 19 joints × 7, 64 of
  equipment), so the weights need new slots. That is the frame contract
  growing, which is not this change's to decide. It is proposed in
  [ADR 0023](decisions/0023-frame-grows-for-pose-driven-channels.md), a
  draft. The owner decides it after the SkiErg pull and the clavicle share
  are built, on the compression that remains (2026-12-08).

Until that is decided no corrective is authored. Two would come first: one
per shoulder, driven by the arm's swing, and one per hip, driven by its
flexion.

**A clavicle that takes a share of the arm's swing** would help without
growing the frame: the clavicle is already a frame joint, and the solver
holds it nearly still (0° to 6°), so the ball joint alone takes the whole
swing. Measured on the captured poses with the weights as they are, a share
of one third takes the shoulders' compressed share from 11.09 % to 8.17 %
on average and from 16.92 % to 13.68 % at worst. It is a change to the pose
solver's law (ADR 0022), so it is not made here. The owner accepted it on
2026-12-08, at about one third, as the body's own scapulohumeral rhythm
([Layer C design](blender-phase5-layer-c-design.md#5-the-shoulders-and-hips-f)).
It is built after the SkiErg pull and before any shoulder corrective.

**The SkiErg arm rolls about its own axis between neighbouring steps.**
Found while measuring, and not a matter of weights:

- The hand's grip on the pole asks the forearm for a twist that stays near
  ±180° between steps 353 and 530 of the dense sweep. The wrist keeps 30°
  of it and the forearm takes the rest, half of which the solver gives to
  the humerus (`share_ski_pronation`). Each time the asked twist crosses
  ±180° the forearm's share changes sign: the upper arm turns 143.8° to
  151.0° about its own axis in one step, and the forearm 60.0° to 69.6°,
  at steps 400, 508 and 525 on the right arm and 399, 509 and 524 on the
  left. The joints move a few millimetres there (the wrist 4.1 mm at step
  525), which is why `nothing_jumps_between_steps` passes: it bounds
  positions, not rotations.
- The shoulder is twisted past 90° about the upper arm on 197 to 199 of
  the 2,000 steps (the RowErg's largest is 59.2° and the BikeErg's 26.9°). That twist
  is what folds the SkiErg shoulder at the pull and wrings it at the
  release, and no weight or corrective shape answers a twist that changes
  sign in one step.
- It breaks ADR 0022's first rule (every step a function of the step alone,
  and continuous). It is recorded here as open, and comes before any
  SkiErg corrective shape.
- Its cause is in the pull's pose: the hand circles the shoulder once a
  cycle, so the asked twist winds a full turn and no division of it is
  continuous. That follows from the planted pole tip, the web's law. The
  owner decided on 2026-12-08 that the pull follows the hand's arc and the
  pole follows the hand, so the planted tip goes. Built on 2026-12-09
  ([Layer C](#layer-c), step C): the chord no longer winds, the asked twist
  stays 15.93° from the seam, and no frame joint turns more than 0.60° in
  one step (`no_joint_turns_far_between_steps`, all three sports).

## Layer C

How these are to be closed, with the measurements behind each, is in the
[Layer C design](blender-phase5-layer-c-design.md), which records the
owner's decisions of 2026-12-08. Step A, the digit flesh, step A2, the
grip surfaces measured on the drawn equipment, and of step B the RowErg
thumb's opposition and the BikeErg forearm, and step C, the SkiErg pole's
length and the pull with the rotation-continuity test, are built (below);
nothing else in it is. No SkiErg strap release or hand opening is planned: the hand
stays closed on the pole.

**Step A, the digit flesh (2026-12-08).** The export measures each digit's
flesh on the mesh, at its intermediate and distal joints and its pad, and
writes it to the contract; the closure holds each of the digit's points by
its own station's flesh, 6.97 to 12.90 mm, where it held them by the web's
0.9 mm (9.5 mm under the RowErg thumb). No compression is added or taken.
The fist's channel, the hand targets, the arms' solve, the SkiErg arm
closure's passes and the wrists' figures are unchanged, bit for bit. Native
captures before and after, Xvfb and llvmpipe:

| Before → after | RowErg | SkiErg | BikeErg |
| --- | --- | --- | --- |
| Helpers seated (the gate's count) | 8/10 → 8/10 | 10/10 → 10/10 | 10/10 → 10/10 |
| Digits whose skin is within 2 mm in every sample | 10/10 → 8/10 | 8/10 → 4/10 | 6/10 → 2/10 |
| Fingers inside the cylinder, deepest | 15.1 → 8.5 mm | 15.9 → 15.8 mm | 4.2 mm → 1.7 mm outside |
| Skin off the equipment, worst | none → pinky 5.2 mm | thumbs 26.3 → 30.7 mm; index 5.6 mm, pinky 2.9 mm | ring 7.2 → 11.7 mm, pinky 15.9 → 25.8 mm; index 2.3 mm, middle 2.2 mm |

At the RowErg's and the SkiErg's phases the fingers now touch the drawn
equipment and lie 2 to 5 mm inside the cylinder, where they lay 12 to
15 mm inside. The helper counts did not move, and they still disagree with
the skin's, now the other way: digits the closure seats stand off. The
record traces each gap to something other than flesh, so no compression is
proposed: the BikeErg hood under the ring finger and pinky (step B); the
wrap search's 4 mm band for the BikeErg index and middle; the equipment
moving in the hand between samples for the RowErg pinky at the catch and
the SkiErg index at the release; and the SkiErg thumb's opposition, derived
with the thumb's measured flesh (step B).

**Step A2, the grip surfaces (2026-12-08).** The closure holds each hand
on the surface measured on the drawn equipment, in its own frame, where it
held the web's endless cylinders of 23, 16 and 18 mm
([design](blender-phase5-layer-c-design.md#2b-grip-surfaces-a2)). The
RowErg handle is a cylinder of 22.35 mm (it departs 0.94 mm from it). The
SkiErg grip is a surface of revolution, 6.75 to 17.24 mm, ending at its
drawn top 32.99 mm above the channel centre. The BikeErg hood is its drawn
sections, which are not round about the axis. They are measured from the
GLBs at build time, so a redrawn mesh is re-measured, and a test pins the
figures. The channel centre moved by the seat's change (−0.64, −0.65 and
+2.92 mm), and with it what follows the channel. Against `main`, over the
dense sweep:

| Before → after | RowErg | SkiErg | BikeErg |
| --- | --- | --- | --- |
| Seat radius | 23 → 22.35 mm | 16 → 15.34 mm | 18 → 20.92 mm |
| Helpers seated (the gate's count) | 8/10 → 8/10 | 10/10 → 8/10: the thumbs open | 10/10 → 8/10: the thumbs open |
| Seated fingers, the closure's clearance, worst | 0.00 → 0.00 mm | 0.00 → 0.00 mm | 2.18 → 1.76 mm |
| Hand targets moved, most | none | 0.49 mm | none |
| Joints turned, most | hands 0.35°, upper arms 0.22° | forearms 0.84°, hands 0.47° | hands 1.73°, hips 0.19° (the hinge), legs 0.21° |

The pinned wrist figures move by up to 1.65° (BikeErg extension, 44.10° →
45.75°) and are re-pinned (the list below has them). On the closure's
side, every seated finger is within 1.76 mm of its surface, and each
surface is within 1.17 mm of the drawn triangles where the closure's model
of it lies.

The skin was captured natively afterwards, at `main` and at this step,
over step A's 23 samples (macOS, `cocoa` and Metal). **The acceptance
is not met: the counts and the skin disagree on every sport.**

| Before → after | RowErg | SkiErg | BikeErg |
| --- | --- | --- | --- |
| Digits whose skin is within 2 mm in every sample | 8/10 → 8/10 | 4/10 → 5/10 | 2/10 → 6/10 |
| Digits on which the count and the skin agree, after | 6/10 | 7/10 | 4/10 |
| Skin off the equipment, worst | pinky 5.2 → 4.0 mm | thumbs 30.7 → 30.4 mm; index 5.6 → 2.0 mm, pinky 2.9 → 3.2 mm | ring 11.7 → 2.6 mm, pinky 25.8 → 2.8 mm; index 2.3 → 1.6 mm, middle 2.2 → 1.2 mm |
| They disagree on | both thumbs, both pinkies | the right index, both pinkies | both thumbs, both ring fingers, both pinkies |

The RowErg and BikeErg thumbs are step B's. The others have no step yet,
the SkiErg thumb's seat among them. The BikeErg ring
fingers and pinkies stand 2.4 to 2.8 mm off in every sample: the wrap
search settles them 1.18 to 1.76 mm off inside its 4 mm band, and the skin
is 0.7 to 1.6 mm further off than the closure reports. That is the skin's
deformation, not the measurement: the drawn joints are the solved points
within 0.002 mm, the closure's hood is 0.1 to 0.5 mm further from the end
joints than the drawn triangles, and the posed skin over each flexed end
joint, on the side the hood lies, is 1.8 to 2.5 mm thinner than the rest
flesh the closure holds it by (2.1 to 4.6 mm thinner than the rest mesh in
the same direction). It is recorded, not fitted. The RowErg pinkies (4.0 mm at the catch), the SkiErg pinkies (3.2
and 3.1 mm at the worst ulnar step) and the SkiErg right index (2.04 mm at
the release) leave the grip in one sample each, where the equipment moves
in the hand. In the close-ups the BikeErg fingers wrap the hood and the
RowErg hands are nearly unchanged. The SkiErg thumbs are straight and
point toward the pole's handle end, as on `main`.

The 2 mm acceptance cannot be met at flexed joints with rest-pose flesh:
the posed skin over a flexed end joint is 1.8 to 2.5 mm thinner than the
flesh the closure holds it by. Measuring the flesh on the posed skin is
the candidate later step; it is not done here.

The SkiErg thumb's seat is open. As the step was first built, the closure
flexed the thumb to its limits against the drawn grip (50.87 and 49.97 mm
off) and it folded over the fist, drawn worse than `main`. Seating it on
the grip's top with the closure's flat-end mode was tried and cannot be
done: the top is 32.99 mm above the channel centre and the straight
thumb's first joint is already 36 mm above it; the flat-end mode puts the
tip on the cap's plane 104.1 mm off the axis, bent about 88°; and a search
over the opposition and all three joints finds the nearest seated pose
19.4 mm off the grip, fully folded, and 41.3 mm off with flexion of 20° or
less. The grip is not moved: a real pole grip ends a few centimetres above
the fist. So the thumb is posed as on `main` and reported unseated
([design § 3](blender-phase5-layer-c-design.md#skierg-pointing-up-the-pole-past-the-grips-real-top)).

**Step B, the RowErg thumb (2026-12-09).** The athlete's thumb seats on the
handle's end face by its own opposition, not by moving the hand. The web's
17.18° carries the thumb's knuckle 16.61 mm (left) and 16.57 mm (right)
inside the end at the web's 40 mm anchor, which stays. The opposition is
derived from the hand (`grip::row_thumb_on_the_end_face`): −3.38° and
−3.32°. Both thumbs seat (the gate's count 8/10 → 10/10) with the middle
stage at its 71.61° limit. Against `main`, over the dense sweep, only the
thumbs' six helpers differ, on the RowErg: the hand targets, the oar's yaw,
the arms, the wrists (radial deviation 16.76°, inside its 20° range) and
every finger are bit-identical, so the index finger overhangs the end by
what it did. Its skin is not captured since. Moving the anchor to the
thumb instead was measured and not taken: it moves the hands up to 66.3 mm
and the oar's yaw up to 4.8°, and the index finger then overhangs the end by
17.4 mm
([design § 3](blender-phase5-layer-c-design.md#rowerg-the-thumbs-opposition-from-the-hand)).
The BikeErg thumb is posed as on `main`; its seat is open
([design § 3](blender-phase5-layer-c-design.md#bikeerg-the-thumb-open)).

**Step B, the BikeErg forearm (2026-12-09).** The elbow turns toward the
hood's contact axis until the forearm is within the wrist joint's published
normal range of ulnar deviation (30°, the American Academy of Orthopaedic
Surgeons', as the wrist checks cite it) of square to it
([design § 3](blender-phase5-layer-c-design.md#bikeerg-the-hood-and-the-forearm),
with what moved): the ulnar deviation is 30.00° at most (33.00° with the
fixed pole) and no step is outside the range. The shoulders, wrists, hands,
hand targets, fingers and trunk are unchanged. Swinging on to the forearm's
80° of supination squares it further and was not taken: the wrist then turns
72.8° to 75.0°, where the skin creases, and the rig has no forearm twist
bone to share that turn.

**Step C, the SkiErg pole's length (2026-12-09).** The pole is 83 % of the
athlete's stature, measured as FIS measures it, to the drawn strap's
highest point: 1.557 m, and 1.5646 m from the tip to the hand's channel
centre, where the solver holds it, against the web's 1.37 m
([design § 1](blender-phase5-layer-c-design.md#the-decided-law), decision
3). The scene fits the drawn shaft and basket to it; nothing is
re-authored. The RowErg and the BikeErg are untouched. On the SkiErg, with
the planted-tip law still in place, the longer pole holds the hand further
from its tip, and the arm reaches further round the pole's sphere: the
wrist figures and the forearm's roll move (re-pinned, the list below has
them).

**Step C, the SkiErg pull follows the hand (2026-12-09).** The grip
follows one arc in the chest's frame about the posed shoulder, from 0.02 m
above the eyes with the elbow at 90° to 0.03 m behind the hip joint with
the elbow at 20°, and back up the same arc; the pole hangs from the grip
with its tip straight behind the hand, on the snow
([design, As built](blender-phase5-layer-c-design.md#as-built)). The
planted tip, the reach passes and the floor after the release go. The
RowErg and the BikeErg are bit-identical to the commit before: every joint
local, the 225-float frame and the residuals over the dense sweep.

| SkiErg, dense sweep | Planted tip, 83 % pole | The pull |
| --- | ---: | ---: |
| Chord's net turn a cycle | one turn | 0 |
| Asked twist, largest | crosses ±180° | 164.06° (15.93° margin) |
| Largest joint turn in one step | 151.16° | 0.60° |
| Forearm to pole in contact | from 10.3° | 62.27° to 129.31° |
| Elbow flexion | — | 20.00° to 90.00° |
| Elbow ahead of the head's back, below its top | — | 34.6 mm, 160.3 mm |
| Tip on the snow | planted, steps 0 to 580 | steps 0 to 580, slides 1.133 m back |
| Wrist steps outside the range | 1,790 | 792 |
| Forearm roll, steps past the range | 383 | 1,346 |

Causes:

- **The contact window.** The tip is laid on snow lifted by 0.25 m times
  `pole_flight`, so contact begins where the rig's flight channel returns
  to zero (step 0, the top) and ends at the finish (step 580, cycle 0.29).
  The top's grip is below the pole's length above the snow, so the tip is
  already on the snow when the hand starts down.
- **The slip.** A tip that follows the hand moves back with it: 1.133 m
  straight back over each contact, measured, not tuned.
- **The wrists.** The pole no longer pulls the hand round a fixed point:
  flexion 12.81° (step 585, just after the finish), no extension, radial
  27.72° (step 584), ulnar 52.24° (step 1802, the late recovery). The
  remaining steps outside are the ulnar deviation of the recovery and the
  radial deviation at the finish.
- **The forearm roll, worse.** To meet the near-vertical pole within 135°
  at the top, the elbow is raised above the forearm; the thumb, up the
  pole, then points away from the shoulder, past 180° of supination as
  `athlete_checks.rs` reads it. It no longer winds and no joint flips, but
  it is outside the normal range through the top and the drive. Open, for
  the owner: the decided top (hand above the eyes, elbow at 90°, thumb up
  the pole) and the 45° to 135° forearm-to-pole window together put the
  forearm there.

Each figure here is worse than the old athlete's record. None is accepted
by being recorded; each is pinned in `athlete_checks.rs` so it cannot grow
or move unseen, and each is judged from native captures of the plant, the
release and the worst steps.

- **RowErg radial deviation:** 16.76° against 0.00° (16.76° before step
  A2 as well). It is inside the 20° range.
- **SkiErg ulnar deviation:** 52.24° against 87.24°, past 30° (since the
  pull; 85.70° under the planted tip with the 83 % pole).
- **SkiErg radial deviation:** 27.72° against 73.37°, past 20° (since the
  pull; 85.74° under the planted tip, 85.81° before step A2).
- **SkiErg forearm roll:** the steps past the range run from 0 to 418 and
  from 1074 to 2000, against 183 to 521: 1,346 steps against 339. Under
  the planted tip with the 83 % pole they were 159 to 534 and 1351 to 1357
  (383 steps), and 192 to 525 with the 1.37 m pole. The pull's top raises
  the elbow above the forearm, so the thumb up the pole reads past 180° of
  supination (step C above).

From the native captures ([Layer B](#layer-b)), against the clip-posed
capture and the first candidate:

- **SkiErg thumb skin off the pole:** to 30.4 mm since step A2, straight
  along the pole (30.7 mm since step A, 26.3 mm before it) against
  25.9 mm, at the worst ulnar step (1399; the record's was 1367). The
  thumbs are 13.8 mm (right) and 17.9 mm (left) off at best since step A2
  (14.0 and 18.1 mm since step A, 10.9 and 14.5 mm before it). The `ski`
  panel's rows show it.
- **RowErg mid-drive upper-arm compression:** by dominant bone it was
  7.57 % of the rest area (rounded) against the candidate's 6.99 %. The
  repaint did not improve it: over the same triangles it went from 7.56 %
  to 8.10 % (truncated), and the 2.57 % the label reads now is over fewer
  triangles ([Deformation](#deformation)). Still open.
- Not in the record, so not compared: the thumb inside the grip's
  cylinder, 20.5 mm on the RowErg handle and 14.5 mm on the BikeErg hood
  (17.8 mm before step A).
- Still open after step A: the BikeErg ring finger (11.7 mm) and pinky
  (25.8 mm) off the hood, and its index and middle (2.3 and 2.2 mm); the
  RowErg pinky 5.2 mm off at the catch and the SkiErg index 5.6 mm off at
  the release; the SkiErg pinky 15.8 mm inside the grip's cylinder at the
  release; and the helper counts, which still disagree with the skin's.
  Step A2 put the drawn surfaces under all of them. Its capture: the
  BikeErg ring finger 2.6 mm and pinky 2.8 mm, its index and middle 1.6 and
  1.2 mm; the RowErg pinky 4.0 mm at the catch; the SkiErg index 2.0 mm at
  the release and its pinky still 15.8 mm inside the cylinder there, and
  3.2 mm off at the worst ulnar step; and the helper counts still disagree
  with the skin's.
- The end digits that leave the grip in one sample each, with no step yet:
  the RowErg pinkies, 4.0 mm off at the catch and inside 2 mm in the other
  seven samples; the SkiErg pinkies, 3.2 and 3.1 mm off at the worst ulnar
  step (1399) and inside 2 mm in the other ten. The cause is the same for
  both: one closure is solved per sport and hand, and the equipment moves
  in the hand between samples (the pinky's depth in the grip's cylinder
  runs from 3.8 mm outside it to 3.6 mm inside on the RowErg, and from
  3.6 mm outside to 15.8 mm inside on the SkiErg).
- The BikeErg fingers' skin, 0.7 to 1.6 mm further off the hood than the
  closure reports: the skin drawn in over the flexed end joints, recorded
  under Step A2 and not fitted.

From the deformation captures ([Deformation](#deformation)), open and not
accepted:

- **The shoulders:** 16.92 % of their rest area compressed below half at
  worst (SkiErg pull), and the armpit folds there.
- **The hips:** 14.73 % at worst (RowErg catch), with a crease at the front
  of the flexed hip.
- **The SkiErg arm's roll:** the upper arm turns up to 151.0° and the
  forearm up to 69.6° about their own axes in one step, at three steps of
  the cycle on each arm, and the shoulder is twisted past 90° on 197 to 199
  steps.
