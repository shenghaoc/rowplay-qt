# The digits' flesh, before and after (Linux, 2026-12-08)

Layer C step A ([design](../../blender-phase5-layer-c-design.md#2-digit-flesh-a)):
the grip closure holds each digit by its own flesh, measured on the mesh,
instead of the web's 0.9 mm (9.5 mm under a thumb on a flat end). No
compression is added or taken.

The athlete as the app draws it, in a native Qt window: Linux, Xvfb with
Mesa llvmpipe (`xcb`, OpenGL), Qt 6.11.2, light scheme, Medium tier. **These
are llvmpipe captures.** Two captures with the same tools
(`capture_athlete.py`, `athlete_masks.py`, `athlete_skin.py --contacts`,
`athlete_record.py`), one machine, one day, the same 23 samples as
[`blender054/`](../blender054/README.md):

| Directory | The closure's flesh | Captured at |
| --- | --- | --- |
| `before/` | the web's | `main`, "docs: record the Layer C design and the owner's decisions" |
| `after/` | the athlete's, from its contract | a provisional commit holding this change's code and none of its documents (below) |

The `after/` manifest names that provisional commit, which is not on the
branch: the evidence cannot be captured at the commit that records it. Its
tree differs from "feat: Blender Phase 5 - hold the digits by their
measured flesh" only in documents, two test comments and this folder; the
instruments and inputs the manifest pins by SHA-256 are that commit's. It
is measurement, not acceptance.

## What is kept

- `before/`: `skin.csv`, `silhouettes.csv` and `manifest.json`. Its
  `skin.csv` is byte for byte `blender054/light/skin.csv`: the athlete on
  `main` reproduces that record, so its panels are not repeated.
- `after/`: the whole record: the panels, `skin.csv`, `silhouettes.csv`,
  `deformation.csv`, `joints.csv` and `manifest.json`, as in `blender054/`.

The native and CPU-skinned hand silhouettes agree in both (minimum IoU
0.9874 before, 0.9853 after, against the tools' floor of 0.97).

## Figures

Distances are to the drawn equipment's own triangles; "inside" is the
signed distance to the grip's labelled cylinder, a diagnostic and not a
distance to the mesh (negative: outside it). Truncated to 0.1 mm, worst
over the samples and both hands; "within 2 mm" counts the samples, both
hands, in which the digit's skin comes within 2 mm of the equipment.

| | RowErg, 8 samples | SkiErg, 11 | BikeErg, 4 |
| --- | --- | --- | --- |
| Helpers seated (the gate's count) | 8/10 → 8/10 | 10/10 → 10/10 | 10/10 → 10/10 |
| Digits whose skin is within 2 mm in every sample | 10/10 → 8/10 | 8/10 → 4/10 | 6/10 → 2/10 |
| Fingers inside the cylinder, deepest | 15.1 → 8.5 mm | 15.9 → 15.8 mm | 4.2 → −1.7 mm |
| Thumb inside the cylinder, deepest | 20.5 → 20.5 mm | off the pole | 17.8 → 14.5 mm |
| Palm landmark to the equipment | 0.4 to 0.5 mm, unchanged | 0.2 to 1.4 mm, unchanged | 2.0 mm, unchanged |

Per digit, before → after:

| RowErg | Off, worst | Inside, deepest | Within 2 mm |
| --- | --- | --- | --- |
| Thumb | 0.0 → 0.0 | 20.5 → 20.5 | 16/16 → 16/16 |
| Index | 0.0 → 0.0 | 15.1 → 8.5 | 16/16 → 16/16 |
| Middle | 0.0 → 0.0 | 13.2 → 4.9 | 16/16 → 16/16 |
| Ring | 0.0 → 0.0 | 13.5 → 3.2 | 16/16 → 16/16 |
| Pinky | 0.0 → 5.2 | 10.2 → 2.9 | 16/16 → 12/16 |

| SkiErg | Off, worst | Inside, deepest | Within 2 mm |
| --- | --- | --- | --- |
| Thumb | 26.3 → 30.7 | −9.2 → −12.3 | 0/22 → 0/22 |
| Index | 0.0 → 5.6 | 13.1 → 6.1 | 22/22 → 20/22 |
| Middle | 0.0 → 0.0 | 14.2 → 5.5 | 22/22 → 22/22 |
| Ring | 0.0 → 0.0 | 15.1 → 9.5 | 22/22 → 22/22 |
| Pinky | 0.0 → 2.9 | 15.9 → 15.8 | 22/22 → 20/22 |

| BikeErg | Off, worst | Inside, deepest | Within 2 mm |
| --- | --- | --- | --- |
| Thumb | 0.0 → 0.0 | 17.8 → 14.5 | 8/8 → 8/8 |
| Index | 0.0 → 2.3 | 4.2 → −2.7 | 8/8 → 0/8 |
| Middle | 0.0 → 2.2 | 2.2 → −2.3 | 8/8 → 0/8 |
| Ring | 7.2 → 11.7 | 1.7 → −1.7 | 0/8 → 0/8 |
| Pinky | 15.9 → 25.8 | 2.4 → −9.2 | 0/8 → 0/8 |

The closure's own reports (`contact_probe`), in mm, truncated, left and
right: the RowErg and SkiErg fingers 0.0 before and after; the RowErg
thumbs 14.58 and 14.56 mm on the wrong side of where the pad should rest
on the handle's end before, 16.61 and 16.57 after (their flesh is now 11.5
to 12.9 mm, not 9.5); the SkiErg thumbs 0.0; the BikeErg index 1.79 and
1.76 → 1.24 and 1.12, middle 2.78 and 2.52 → 2.18 and 2.12, ring 0.16 and
0.34 → 1.13 and 1.10, pinky 2.17 and 2.23 → 0.25 and 0.30, thumb 0.9 and
0.7 → 0.0. Every digit the closure seated before stays inside its 4 mm
contact band, and the RowErg thumbs stay outside it, so the counts do not
move.

## What the figures say

**The fingers sink much less.** At the RowErg's and the SkiErg's phases the
fingers touch the drawn equipment and lie 2 to 5 mm inside the cylinder,
where they lay 12 to 15 mm inside. What remains inside is between the
stations the closure holds: the pads of the phalanges bulge past the flesh
measured at the joints, and the proximal phalanx is not held at all.

**Some digits now stand off, and the helper count and the skin count still
disagree.** None of it is uncompressed flesh:

- **The BikeErg ring finger and pinky** (11.7 and 25.8 mm off): the drawn
  hood lies roughly 9 to 18 mm inside the grip's labelled cylinder under
  them, before as after (before, 7.2 and 15.9 mm off the hood while 1.7
  and 2.4 mm inside the cylinder). Step B measures the hood there.
- **The BikeErg index and middle** (2.3 and 2.2 mm off): the wrap search
  accepts any pose within its 4 mm band, and it settles 1.1 to 2.1 mm off
  by its own report; the skin is a little further.
- **The RowErg pinky at the catch** (5.2 mm; 2.7 and 2.8 mm at the worst
  ulnar step) **and the SkiErg index at the release** (5.6 mm; the pinky
  2.8 and 2.9 mm at the worst ulnar step): one closure is solved per sport
  and hand, yet the same digit's depth in the cylinder varies by up to
  6 mm between samples (the RowErg index: 8.5 mm at the catch, 2.3 mm at the
  finish). The equipment moves in the hand from step to step, and the
  digits at the hand's ends meet it or leave it. Not measured directly
  here.
- **The SkiErg thumbs** (to 30.7 mm, from 26.3): the thumb's opposition is
  derived until its pad meets the pole (`ski_thumb_toward_the_grip_top`);
  held by its measured 12.8 to 12.9 mm of pad, it meets it sooner and
  stays further from the pole's real top. Step B seats it there.

**No compression is proposed.** A compression would close the digits
further. Where the digits are seated they are still 2 to 5 mm inside the
cylinder, so any compression would sink them deeper, and none of the gaps
above comes from flesh standing proud of a grip.

## What did not change

The fist's channel, the hand targets, the arms' solve, the SkiErg arm
closure's passes and the wrists' pinned figures: at every step the
contact probe prints, the hand targets, residuals, pelvis, oar yaw and
wrist metrics are bit for bit the same, and only the finger and thumb
helpers' locals differ (`athlete_checks.rs` passes unchanged). The palm's
seat flesh is untouched.

## The gate's captures

The full walk with the phase shots and close-ups, before (`main`) and
after (the provisional commit), compared with `tools/capture-diff.py`:
every 3D capture differs only at the athletes' hands, the far athlete's
included (crops of every difference were looked at, and the differing
pixels lie in tight clusters on the hands).

Eight 2D screens are also beyond the bound (`dashboard`, the four
`detail` captures, `drawer-medium`, `settings` and `sidebar-compact`: 498
to 1,044 px, delta 2 to 6). That is this machine's run-to-run noise, not
this change, which touches no 2D screen. A second walk, at "feat: Blender
Phase 5 - hold the digits by their measured flesh", against the first
after-walk puts the same screens beyond the bound by as much (525 to
1,130 px, delta 3 to 5). The differing pixels lie in the same places in
both pairs: scattered glyph pixels of delta 2 to 4 in the sidebar and the
content. Every 3D capture of that pair is within the bound, so the second
walk draws the athlete exactly as the first. The 2D bound (400 px) was
measured on another machine; this one exceeds it with unchanged code.
