# The grip surfaces, before and after (2026-12-08)

Layer C step A2 ([design](../../blender-phase5-layer-c-design.md#2b-grip-surfaces-a2)):
the grip closure holds each hand on the surface measured on the drawn
equipment, in its own frame, instead of the web's endless cylinders of
23 mm (RowErg), 16 mm (SkiErg) and 18 mm (BikeErg). No compression is added
or taken, and the digit flesh and the seat's flesh are step A's.

Before is `main` at "feat: Blender Phase 5 - hold the digits by their
measured flesh". After is this change's code. Both were measured in one
container on one day: Ubuntu 24.04, Qt 6.11.3, Xvfb with Mesa 25.2.8
llvmpipe (`xcb`, OpenGL). **The gate's captures are llvmpipe ones.**

The skin record ([The skin](#the-skin)) and the native walk were taken
afterwards on another machine, natively: macOS on Apple silicon, Qt
6.11.2, `cocoa` and Metal, light scheme, Medium tier, with that machine's
installed Blender for the hand masks. They were taken again on
2026-12-09, after the review's fixes. Before is `main`. After is the pull
request's second commit, "feat: Blender Phase 5 - hold the grips by the
surfaces measured on the drawn equipment", the commit `after/`'s manifest
names. It was captured at a commit with the same tree, the SkiErg thumb's
fix before it was folded into the second commit, and the manifest names
the second commit, which holds that tree. This record is the third
commit, on top of it, and adds nothing but documents, so `verify_capture`
(`athlete_evidence.py`) accepts both manifests at it. Every table the
record holds is byte-identical to the one taken before the review's
fixes; only the manifests changed (their commit and the binary's hash).

Holding the grips by the measured surfaces first drew the SkiErg thumb
folded over the fist: the *folded-thumb stage*, an earlier form of the
second commit before the thumb's fix was folded into it. The second
commit poses the thumb along the pole as `main` does
([The SkiErg thumb](#the-skierg-thumb)). The skin was captured at both
before the review's fixes: every figure here but the SkiErg thumbs' is
the same at the two within 0.002 mm, and the SkiErg thumbs' are given
for both. The fixes move nothing the capture sees: the solved pose the
`contact_probe` example prints at the second commit is byte-identical to
the one before them, and the SkiErg plant's close-up, captured again at
`main`, the folded-thumb stage and the second commit, is pixel-identical
to the earlier captures where the crop below is cut.

## What is here

| File | What it holds |
| --- | --- |
| `closure.csv` | The closure's own report per sport, hand and digit, before and after: its clearance from the surface it holds (mm, truncated; negative inside) and whether it seats the digit |
| `targets.csv` | Over the dense sweep, the most any hand target moved and the most the RowErg oar's yaw changed |
| `joints.csv` | Over the dense sweep, each frame joint that turned or moved, and the most it did, in its parent's frame; the digit helpers are the closure's and are not listed |
| `captures.csv` | `tools/capture-diff.py` for every capture of the full gate walk with the phase shots and close-ups, `main` against the folded-thumb stage, and that stage against itself (llvmpipe) |
| `captures-native.csv` | The same table for the native walks, `main` against the second commit and the second commit against itself (macOS, `cocoa` and Metal) |
| `before/` | The skin record at `main`: `skin.csv`, `silhouettes.csv` and `manifest.json` |
| `after/` | The skin record at this change, whole: the panels, `skin.csv`, `silhouettes.csv`, `deformation.csv`, `joints.csv` and `manifest.json`, as in [step A's](../layer-c-digit-flesh/README.md) |
| `ski-plant-left-hand.jpg` | The left hand at the SkiErg plant, cut from the three native captures: `main`, the folded-thumb stage, the second commit |

The closure's figures come from `cargo run -p rowplay-viewmodel --example
contact_probe` (its `--dense` form for the sweep), run on both commits; the
surfaces' from `--example grip_surfaces`. The raw dumps, about 130 MB a
sweep, are not kept.

## The surfaces

Truncated. The `grip_surfaces` example prints them, and
`the_measured_grips_are_pinned` holds them.

| | RowErg handle | SkiErg grip | BikeErg hood |
| --- | --- | --- | --- |
| Shape | a cylinder | a surface of revolution, 115 stations | the drawn sections, 131 stations |
| Round about the closure's axis | within 0.09 mm at every station | within 1.17 mm at every station | no: the axis lies outside the drawn hood at 54 of 131 stations, and where it is inside, an outline departs up to 56.24 mm from round |
| Radius | 21.41 to 23.30 mm | 6.75 to 17.24 mm | — |
| Held length, from the channel centre | −280.00 to 39.99 mm | −80.63 to 32.99 mm | −84.03 to 45.09 mm |
| Seat radius (web's) | 22.35 mm (23) | 15.34 mm (16) | 20.92 mm (18) |
| The model against the drawn triangles | within 0.93 mm | within 1.17 mm | within 0.14 mm |

## What moved

The channel centre moved by the seat radius's change: −0.64, −0.65 and
+2.92 mm. Over the dense sweep, nothing moved that does not follow it:

- **Hand targets**: none on the RowErg and the BikeErg, which close on the
  rig's contacts. Up to 0.49 mm on the SkiErg (step 512), whose grips the
  pole and arm closure places from the posed shoulders.
- **Joints**: only the arms and hands on the RowErg and the SkiErg; on the
  BikeErg also the hips (0.19°) and the legs (upper 0.21°, lower 0.04°,
  feet 0.03°). The BikeErg hip hinge is sized from the arms' reach, which
  includes the wrist-to-channel distance: over the sweep it goes from
  26.17°–31.68° to 25.98°–31.49°, and the torso from 43.94°–44.45° to
  44.12°–44.64°. The pelvis, spine, chest, clavicles, neck and head do
  not move on any sport (`joints.csv`).
- **The arm reach** (shoulder joint to channel centre): 631.94 → 631.61,
  628.57 → 628.28 and 629.49 → 630.89 mm; the SkiErg arc scale
  0.7781 → 0.7777.
- **The RowErg oar's yaw**, solved with the arm: up to 0.0014 rad.
- **The pinned wrist figures** (`athlete_checks.rs`): RowErg flexion
  51.40° → 51.69°; every SkiErg figure within 0.24°; BikeErg extension
  44.10° → 45.75° and ulnar deviation 32.95° → 33.00°.
- **The closure** (`closure.csv`): it seats the four fingers of each hand
  on every sport, and no thumb. The gate's count goes from 8/10, 10/10 and
  10/10 to 8/10 on every sport. The seated fingers' clearances are 0.00 mm
  on the RowErg and the SkiErg, as before, and −0.35 to 1.76 mm on the
  BikeErg (−0.36 to 2.18 mm before). The BikeErg thumb, hooked under the
  hood toward the pinky, meets no hood there, so the closure flexes it to
  its limits (13.32 and 12.79 mm off). The RowErg thumbs are 16.61 and
  16.57 mm past the handle's end stop, as before. Those two are step B.
  The SkiErg thumb's pad lies past the drawn grip's top, 79.45 and
  79.47 mm from the grip: the closure poses it straight on the shaft
  under the palm and reports it against the drawn grip
  ([The SkiErg thumb](#the-skierg-thumb)).

## The gate's captures

The llvmpipe walks below are of the folded-thumb stage. The native walk
of the second commit is [after them](#the-native-walk).

The full walk with the phase shots and close-ups, run three times: once at
`main`, then twice at this change (`captures.csv`).

**3D: every capture differs between `main` and this change, and only on
the athletes, at the hands, the arms, the held equipment and, on the
BikeErg, the trunk and legs.** Differences beyond a delta of 4 lie in
tight clusters on the hands and along the arms' outlines, and, on the
RowErg, in short runs along the oar's shaft (its yaw). On the BikeErg they
also outline the head and the torso and touch a knee and a foot: the whole
trunk turns with the hip hinge. Elsewhere in each frame, 26 to 86 pixels
differ by 1 to 3, along the replay controls at the bottom of the frame,
which is run-to-run noise. Crops of the largest clusters of every 3D
capture were looked at. The two walks at this change agree within the 3D
noise bound on all 63 3D captures, so the difference is the change's.

**2D: no screen is changed by this change, but eight are beyond the bound
in one comparison or the other.** `main` against this change puts six
beyond it: `dashboard`, `detail`, `detail-compact`, `detail-full`,
`detail-nostrokes` and `settings` (488 to 916 px, delta 3 to 5). The
same code twice puts seven beyond it: `dashboard`, `detail`,
`detail-full`, `detail-nostrokes`, `drawer-medium`, `settings` and
`sidebar-compact` (435 to 951 px, delta 3 to 5). Between 73 % and 92 % of the 16-pixel tiles that
differ against `main` are next to tiles that differ between the two
identical runs. That is this container's run-to-run noise, as it was for
step A.

**Looked at, not measured:** the hands in the close-ups of all three
sports, before and after.

- RowErg: the fingers close a little further, about 2° at the middle
  joints (the handle is 0.65 mm thinner), and the thumbs still stand at
  the handle's end.
- SkiErg: the thumbs, which stood straight up above the grip, fold over
  the top of the hand.
- BikeErg: the fingers wrap the hood, where they hung open below it.

That is the folded-thumb stage. The second commit poses the SkiErg
thumb as `main` does. The native captures were looked at again with the skin record
([The hands, looked at](#the-hands-looked-at)).

### The native walk

The full walk with the phase shots and close-ups, natively (macOS,
`cocoa` and Metal, the window frontmost and the screen awake), at the
second commit and at `main` (`captures-native.csv`). Each is a `cargo
test` run that passed, with no capture refused. `main_to_branch` is
`main` against the second commit, walked one after the other.
`branch_twice` is two other walks of the second commit, one after the
other.

- **The same code twice:** all 75 captures are within the bound, every
  difference at a delta of 1 (at most 298 px on a screen and 79 px on a
  3D capture). No pixel of a 3D capture differs by more than 4.
- **2D, `main` against the change:** no screen is changed. Three of the
  12 are beyond the bound, `dashboard`, `settings` and `sidebar-hidden`
  (459 to 541 px), and every difference is at a delta of 1: this
  machine's dithering. `main` walked twice put `sidebar-hidden` beyond it
  too (433 px, delta 1). The bounds were measured under Xvfb and
  llvmpipe, and macOS has none of its own.
- **3D, `main` against the change:** all 63 captures differ, as they
  must (83 to 32,710 px beyond a delta of 4). A mask of the pixels beyond
  a delta of 4 was drawn over every one of the 63 and looked at: they lie
  on the athletes, at the hands and arms, on the held poles and oars, and
  on the BikeErg along the trunk's and legs' outlines, as in the llvmpipe
  comparison. Where they fall in the lowest quarter of a frame, the band
  of the replay controls, they are the hand and the pole above and beside
  the controls' panel (checked on the three captures with the most there:
  `phase-ski-finish-closeup`, `step540` and `step538`).
- **The scrubber's handle is the pointer's, not the change's.** The first
  two walks of the second commit drew the replay scrubber's handle in
  `replay-compact`, and `main`'s walk did not. The handle is drawn only
  while the scrubber is hovered, pressed or focused (`AppSlider.qml`),
  the walks' steps and logs are the same, and no QML differs between the
  two trees. A third walk of the second commit, after `main`'s, drew no
  handle: the mouse pointer rested over the scrubber in the first two.
  So `main_to_branch` compares that third walk with `main`'s, and
  `branch_twice` the first two.

## The skin

Step A's skin measurement, repeated: the deformed skin against the drawn
equipment's own triangles, at the same 23 samples, with the same tools
(`capture_athlete.py`, `athlete_masks.py`, `athlete_skin.py --contacts`,
`athlete_record.py`). Three captures on one machine, one day: `main`
(`before/`), the folded-thumb stage, then the second commit (`after/`).
They were taken again at the three after the review's fixes, and every
table came out byte-identical. It is measurement, not acceptance.

The instruments hold. The native and CPU-skinned hand silhouettes agree
in all three (minimum IoU 0.9939 at `main`, 0.9952 at the folded-thumb
stage and 0.9951 at the second commit, against the tools' floor of 0.97). `before/skin.csv` is `main`'s skin, which step A recorded
under Xvfb and llvmpipe as its `after/`: 92 of its cells differ from that
record, by at most 0.002 mm, and no figure in step A's tables moves.

### The acceptance does not hold

The acceptance is that, on all three sports, a digit the closure seats
has its skin within 2 mm of the drawn equipment in every sample, and that
a digit not seated does not. **It fails on every sport, and not only at
the thumbs.**

| | RowErg, 8 samples | SkiErg, 11 | BikeErg, 4 |
| --- | --- | --- | --- |
| Helpers seated (the gate's count), before → after | 8/10 → 8/10 | 10/10 → 8/10 | 10/10 → 8/10 |
| Digits whose skin is within 2 mm in every sample | 8/10 → 8/10 | 4/10 → 5/10 | 2/10 → 6/10 |
| Digits on which the count and the skin agree, after | 6/10 | 7/10 | 4/10 |
| They disagree on | both thumbs, both pinkies | the right index, both pinkies | both thumbs, both ring fingers, both pinkies |

The helper count and the skin count are equal on the RowErg (8 and 8), but
not over the same digits: the skin's eight include the thumbs and leave out
the pinkies.

Per digit, before → after. Distances are to the drawn equipment's
triangles; "inside" is the signed distance to the grip's labelled
cylinder, a diagnostic. Truncated to 0.1 mm, worst over the samples and
both hands; "within 2 mm" counts the samples, both hands.

| RowErg | Off, worst | Inside, deepest | Within 2 mm | Seated, after | Agree |
| --- | --- | --- | --- | --- | --- |
| Thumb | 0.0 → 0.0 | 20.5 → 20.8 | 16/16 → 16/16 | no | no |
| Index | 0.0 → 0.0 | 8.5 → 8.9 | 16/16 → 16/16 | yes | yes |
| Middle | 0.0 → 0.0 | 4.9 → 5.4 | 16/16 → 16/16 | yes | yes |
| Ring | 0.0 → 0.0 | 3.2 → 3.9 | 16/16 → 16/16 | yes | yes |
| Pinky | 5.2 → 4.0 | 2.9 → 3.6 | 12/16 → 14/16 | yes | no |

| SkiErg | Off, worst | Inside, deepest | Within 2 mm | Seated, after | Agree |
| --- | --- | --- | --- | --- | --- |
| Thumb | 30.7 → 30.4 | −12.3 → −12.2 | 0/22 → 0/22 | no | yes |
| Index | 5.6 → 2.0 | 6.1 → 8.6 | 20/22 → 21/22 | yes | left yes, right no |
| Middle | 0.0 → 0.0 | 5.5 → 5.9 | 22/22 → 22/22 | yes | yes |
| Ring | 0.0 → 0.0 | 9.5 → 9.3 | 22/22 → 22/22 | yes | yes |
| Pinky | 2.9 → 3.2 | 15.8 → 15.8 | 20/22 → 20/22 | yes | no |

| BikeErg | Off, worst | Inside, deepest | Within 2 mm | Seated, after | Agree |
| --- | --- | --- | --- | --- | --- |
| Thumb | 0.0 → 0.0 | 14.5 → 17.8 | 8/8 → 8/8 | no | no |
| Index | 2.3 → 1.6 | −2.7 → 4.1 | 0/8 → 8/8 | yes | yes |
| Middle | 2.2 → 1.2 | −2.3 → 0.2 | 0/8 → 8/8 | yes | yes |
| Ring | 11.7 → 2.6 | −1.7 → 5.7 | 0/8 → 0/8 | yes | no |
| Pinky | 25.8 → 2.8 | −9.2 → 13.5 | 0/8 → 0/8 | yes | no |

The palm landmark is 0.1 to 0.2 mm from the RowErg handle (0.4 to 0.5
before), 0.0 to 0.8 mm from the SkiErg grip (0.2 to 1.4) and 0.0 mm from
the BikeErg hood (2.0).

### Each digit that disagrees, and why

**The thumbs, as expected (step B).**

- **RowErg, both:** the skin touches the handle in all 16 samples and
  lies up to 20.8 mm inside its cylinder, while the closure reports the
  pad 16.61 and 16.57 mm past the handle's end stop and does not seat it.
  The thumb starts inside the handle's end: the anchor from the hand is
  B's.
- **BikeErg, both:** the skin touches the hood in all 8 samples and lies
  up to 17.8 mm inside the labelled cylinder, while the closure, which
  holds the thumb by its pad alone, reports the pad 13.32 and 12.79 mm
  off the hood and flexes the thumb to its limits. The thumb held along
  its joints is B's.
**The SkiErg thumbs agree, and their seat is open.** They are not
seated, and their skin is off the grip in every sample: 17.9 to 30.4 mm
on the left and 13.8 to 28.3 mm on the right (18.1 to 30.7 mm and 14.0
to 28.5 mm at `main`; each sample within 0.35 mm of `main`'s). See
[The SkiErg thumb](#the-skierg-thumb).

**The BikeErg ring fingers and pinkies: the closure seats them, and their
skin stands 2.4 to 2.8 mm off the hood in every sample.** The same in all
four samples, so it is not the hood moving in the hand. Two parts, both
measured:

- The wrap search accepts any pose inside its 4 mm contact band, and it
  settles with these digits 1.76 and 1.73 mm (ring) and 1.18 and 1.27 mm
  (pinky) off the hood by its own report (`closure.csv`).
- The skin is 0.7 to 1.6 mm further off than the closure reports, on
  every BikeErg finger: index 0.88 and 0.77 mm reported against 1.6 mm of
  skin, middle −0.29 and −0.35 against 1.2, ring 1.76 and 1.73 against
  2.6, pinky 1.18 and 1.27 against 2.8 and 2.4. The index and middle stay
  inside 2 mm with it and the ring finger and pinky do not.

That remainder is the skin's deformation, traced on this capture and not
fitted:

- **The frame.** The capture's finger joints, taken into the hand's
  frame, are the closure's solved points within 0.002 mm, on every
  BikeErg finger of both hands. The pose that is drawn is the pose that
  was solved.
- **The surface.** At each finger's end joint, the station the wrap holds
  it by, the closure's hood is 0.1 to 0.5 mm further from the joint than
  the drawn hood's triangles (index 8.79 against 8.64 mm, middle 7.23
  against 6.91, ring 8.93 against 8.71, pinky 8.23 against 7.72, the left
  hand). The sections' sampling errs the other way: it would put the skin
  nearer than reported, not further.
- **The flesh.** The hood lies on the far side of that joint from the
  curl: along the bone's +Z (0.92 to 1.00 of the direction), where the
  flesh was measured along −Z, the side the finger closes toward. In the
  rest pose the two sides differ little: 6.97 to 8.02 mm along −Z (the
  contract's flesh) and 6.96 to 9.83 mm toward where the hood lies. In
  the pose the skin toward the hood is 4.51 to 5.84 mm from the joint:
  2.1 to 4.6 mm thinner than the same mesh at rest in the same direction
  of the bone, and 1.8 to 2.5 mm thinner than the flesh the closure holds
  the joint by. The joint is flexed, and linear blend skinning draws the
  skin over a flexed joint in toward it.
- The four samples give the same figures: the hands' pose on the hood
  does not change between them.

So the measurement and its frame are this change's and are right; the closure
holds a flexed joint by its rest flesh, and the posed skin over that
joint is thinner. The hood lies on that side of the end joints on `main`
too (index and middle, the fingers that reach it there). Nothing is
changed for it here. How: the capture's joints against the closure's
points and clearances printed for the same hand; a ray from each joint
toward the nearest point of the drawn hood, through the digit's own
posed faces; and the same ray, in the bone's own frame, through the
rest mesh.

**The 2 mm acceptance cannot be met at flexed joints with rest-pose
flesh.** The thinning alone, 1.8 to 2.5 mm, is the size of the
acceptance. Measuring the flesh on the posed skin is the candidate later
step. It is not done here.

Before this change they stood 11.7 and 25.8 mm off, so the drawn hood's
surface closed most of the gap, as intended.

**The digits at the hand's ends, where the equipment moves in the hand.**
One closure is solved per sport and hand, and the same digit's depth in
the grip's labelled cylinder differs from sample to sample:

- **RowErg pinkies:** 4.0 mm off at the catch (5.2 before), and inside
  2 mm in the other seven samples (1.7 mm at the worst ulnar step, which
  was 2.8). Their depth in the cylinder runs from 3.8 mm outside it at the
  catch to 3.6 mm inside it at the worst flexion step.
- **SkiErg pinkies:** 3.2 and 3.1 mm off at the worst ulnar step (1399;
  2.9 and 2.8 before) and inside 2 mm in the other ten samples. Their
  depth runs from 3.6 mm outside the cylinder there to 15.8 mm inside it
  at the release.
- **SkiErg right index:** 2.04 mm off at the release, where the left is
  1.97 mm off, so the left agrees and the right does not, by 0.07 mm.
  Before, both were 5.6 mm off there. Its depth runs from 0.7 mm inside
  the cylinder at the release to 8.6 mm at the worst flexion step.

That motion is seen in the cylinder diagnostic and is still not measured
directly. No step of the design owns it yet.

**No compression is proposed**, as in step A: none of these gaps comes
from flesh standing proud of a grip.

### The hands, looked at

The native close-ups of both hands at every sample, `main` beside this
change (the panels in `after/`; not measured).

- **SkiErg: the thumbs are straight and point toward the pole's handle
  end, as on `main`.** They stand above the grip's top, and their pads
  are not on the grip. At the folded-thumb stage each thumb was bent at
  its joints and its tip hooked forward and down over the index finger's
  side of the fist, in every sample that shows the thumb; the second
  commit corrects it (`ski-plant-left-hand.jpg`: `main`, the folded-thumb
  stage, the second commit).
- **BikeErg: the fingers wrap the hood.** On `main` they hang open below
  it, with the pinky and ring finger well clear. At this change all four
  curl up onto its underside. The thumbs cannot be judged from these
  views.
- **RowErg: nearly unchanged.** The fingers close a little further on the
  thinner handle and the thumbs still stand at the handle's end.

### The SkiErg thumb

The owner's rule is that the thumb points toward the pole's handle end.
The drawn grip's top is 32.99 mm above the channel centre, which is
right: a real pole grip, or a SkiErg handle, ends a few centimetres above
the fist. Under the rule the straight thumb reaches past that top, so it
has no seat. Measured in the closure's frame, on the right hand (the left
within 0.1 mm unless given):

- The cap of the grip's top is 9.61 mm in radius. The thumb's root is
  15.8 mm above the channel centre and 44.7 mm off the grip's axis.
  Straight, its joints are 69.6 and 101.1 mm up the axis and its tip
  123.4 mm.
- The closure's flat-end thumb mode, given the top as its end, puts the
  tip on the cap's plane 104.1 mm off the axis, with the thumb bent
  about 88°. Over every opposition from −1.5 to 1.5 rad the tip stays 46
  to 150 mm off the axis.
- A search over the opposition and all three joints against the measured
  surface finds no pose inside the thumb's limits with the pad within
  0.5 mm of the grip. The nearest is 19.4 mm off (20.2 mm on the left),
  fully folded. With flexion of 20° or less, it is 41.3 mm off (41.5 mm).

So the closure poses the thumb on the shaft under the palm, a cylinder
of the measured seat radius with no end, and reports it against the
drawn grip:

| SkiErg thumb | `main` | Folded-thumb stage | Second commit |
| --- | --- | --- | --- |
| Stages | 0°, 0°, 0° | 26.2°, 71.6°, 77.3° (the limits) | 0°, 0°, 0° |
| Opposition, left and right | −0.7871, −0.7837 rad | −0.7822, −0.7784 rad | −0.7822, −0.7784 rad |
| The closure's report | on the web's pole, seated | 50.87, 49.96 mm off, open | 79.45, 79.47 mm off, open |
| Skin off the drawn grip, over the samples, left | 18.1 to 30.7 mm | 15.3 to 29.8 mm | 17.9 to 30.4 mm |
| The same, right | 14.0 to 28.5 mm | 11.4 to 28.6 mm | 13.8 to 28.3 mm |

Against `main`, the thumb's two end joints are bit-identical in the
solved pose. Its root is turned 0.28° (left) and 0.29° (right): the
opposition is derived on the measured seat radius, 15.34 mm, where
`main` derives it on the web's 16 mm. Against the folded-thumb stage, the
solved pose differs in the six SkiErg thumb joints and nothing else, over
every joint, hand target and sample the `contact_probe` example prints,
and the skin record differs in the SkiErg thumbs' rows and by at most
0.002 mm anywhere else.

The gate's count stays 8/10. The seat is an open Layer C item with no
step.

### How it was taken

At this change and at `main`, as the
[Blender tooling guide](../../../tools/blender/README.md) says, with this
machine's platform in place of the guide's:

```bash
source .envrc
QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal \
  python3 tools/blender/capture_athlete.py --output build/athlete-a2
blender --background -noaudio --python-exit-code 1 \
  --python tools/blender/athlete_masks.py -- build/athlete-a2
python3 tools/blender/athlete_skin.py build/athlete-a2 --contacts
python3 tools/blender/athlete_record.py build/athlete-a2 \
  docs/evidence/layer-c-grip-surfaces/after
cargo build -p rowplay-app  # the capture's binary embeds the instrumented QML
```

`athlete_masks.py` reads the hand masks from the athlete's `.blend`, so it
needs a Blender that can open that file. The container the rest of this
record was made in had none, which is why the skin was taken apart from
it.
