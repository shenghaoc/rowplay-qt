# The athlete's deformation, before and after the shoulder weights (Windows, 2026-12-08)

The athlete as the app draws it, in a native Qt window: Windows 11, Qt
6.11.2, Direct3D 11 (Qt's default there, on the machine's first adapter, an
Intel UHD Graphics 630), light scheme, Medium tier. Two captures with the
same tools (`capture_athlete.py --selection deformation`), one machine, one
day:

| Directory | Athlete | Captured at the commit |
| --- | --- | --- |
| `before/` | the heat-solved weights, as merged with Phase 5.4 | "tools: measure the athlete's deformation at its joints" |
| `after/` | the shoulders repainted and the thighs' reach up the back cut | "fix: Blender Phase 5 - repaint the athlete's shoulder weights" |

Each `manifest.json` pins the commit, the instruments, the `.blend`, GLB and
contract, the equipment and the executable it ran. It is measurement, not
acceptance: the owner judges the athlete from captures like these.

The samples are the ten phases a deformation is judged at, by step of the
2,001-step cycle: RowErg catch 0, mid-drive 380, finish 760 and half-slide
1380; SkiErg plant 0, pull 300, release 540 and recovery 1100; BikeErg top
0 and quarter 500. Each has the chase view, both hands and their masks, and
six joint views (shoulder, elbow, hip, knee, torso, back), as drawn and in
clay with the equipment hidden.

## What is kept

`tools/blender/athlete_record.py` wrote both records from the captures'
directories. `after/` is whole. `before/` keeps the tables, the manifest
and the clay sheets; its panels and drawn sheets were removed by hand, since
[`blender054/`](../blender054/README.md) already shows that athlete.

- `joints.csv`: per sample and joint region, the rest area, the surface
  kept, the 5th percentile of the smallest stretch and the 95th of the
  largest, and the rest area's shares compressed below half and stretched
  past 2×. The regions are fixed in the rest pose (spheres about the
  shoulder, elbow, wrist, hip and knee joints; the torso between them), so
  the two captures compare triangle for triangle.
- `deformation.csv`: the same measures by each triangle's dominant bone.
  Those regions move with the weights: `pelvis` grew to take the back of
  the hips from `thighs`, so its rows do not compare.
- `<sport>-joints-clay.jpg`, `<sport>-joints.jpg`: a row per sample and a
  column per joint view.
- `<sport>-panel.jpg`, `silhouettes.csv`, `manifest.json`: as in
  `blender054/`.

There is no `skin.csv`: these captures measure no contact. The hands' skin
is the same in both (no vertex a hand or finger bone weights changed), and
the native and CPU-skinned hand silhouettes agree to the same figure in
both, a minimum IoU of 0.9894 against the tools' floor of 0.97.

## Figures

Per joint region over the ten phases, before → after, truncated to two
decimals. "Compressed" is the share of the region's rest area whose area
fell below half; "stretched" is the share whose largest principal stretch
passed 2×.

| | Shoulders | Elbows | Wrists | Hips | Knees | Torso |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Compressed, mean % | 14.92 → 11.09 | 2.59 | 3.93 | 6.28 → 6.29 | 4.55 | 3.35 → 1.51 |
| Compressed, worst % | 22.31 → 16.92 | 8.80 | 9.78 | 14.05 → 14.73 | 7.58 | 6.92 → 2.46 |
| Stretched, mean % | 0.61 → 3.66 | 0.01 | 0.82 | 0.40 → 0.40 | 0.00 | 2.21 → 3.95 |
| Stretched, worst % | 1.04 → 5.83 | 0.18 | 3.36 | 2.70 → 2.70 | 0.09 | 4.95 → 7.18 |
| Surface kept, mean % | 86.70 → 93.97 | 100.21 | 97.96 | 98.37 → 98.36 | 98.03 | 101.09 → 104.03 |
| Surface kept, worst % | 77.42 → 88.16 | 94.00 | 94.12 | 89.41 → 89.23 | 96.89 | 94.99 → 97.41 |

The elbows, wrists and knees are unchanged to every digit: no weight there
changed.

Per phase, compressed % and then stretched %:

| Sample | Shoulders | Hips | Torso |
| --- | --- | --- | --- |
| RowErg catch | 20.6 → 16.5, 0.9 → 3.8 | 14.1 → 14.7, 2.7 → 2.7 | 2.0 → 0.6, 3.2 → 7.2 |
| RowErg mid-drive | 20.0 → 15.0, 1.0 → 3.5 | 9.6 → 9.9, 0.3 → 0.3 | 3.0 → 1.4, 2.1 → 3.2 |
| RowErg finish | 0.0 → 0.0, 0.3 → 2.5 | 8.6 → 9.0, 0.0 → 0.0 | 1.6 → 1.2, 2.2 → 3.5 |
| RowErg half-slide | 22.3 → 14.1, 0.8 → 3.2 | 11.4 → 11.7, 0.6 → 0.6 | 3.3 → 1.6, 1.7 → 2.5 |
| SkiErg plant | 15.1 → 11.6, 0.0 → 3.8 | 3.3 → 3.1, 0.0 → 0.0 | 3.3 → 1.0, 2.3 → 4.3 |
| SkiErg pull | 20.5 → 16.9, 0.6 → 5.8 | 2.0 → 1.6, 0.0 → 0.0 | 2.8 → 1.0, 5.0 → 4.9 |
| SkiErg release | 0.7 → 1.5, 0.3 → 4.1 | 0.6 → 0.4, 0.0 → 0.0 | 2.6 → 2.1, 1.4 → 4.6 |
| SkiErg recovery | 5.9 → 4.6, 0.0 → 1.8 | 1.0 → 0.8, 0.0 → 0.0 | 1.0 → 1.3, 0.0 → 2.0 |
| BikeErg top | 22.0 → 15.4, 1.0 → 4.0 | 5.6 → 5.2, 0.2 → 0.2 | 6.9 → 2.4, 2.0 → 3.7 |
| BikeErg quarter | 22.1 → 15.4, 1.0 → 4.0 | 6.6 → 6.3, 0.2 → 0.2 | 6.9 → 2.5, 2.2 → 3.7 |

### The upper arms over one set of triangles

The rebuild record carried one figure by dominant bone: the upper arms'
compressed share at the RowErg mid-drive. `deformation.csv` reads 7.56 %
before and 2.57 % after, over 4,572 and 4,036 triangles: the repaint moved
the 536 nearest the shoulder to the shoulders' (430) and the torso's (106)
labels, so the two rows do not compare. Over the same triangles:

| RowErg mid-drive, before → after | Rest area | Compressed % | Stretched % | Surface kept % |
| --- | ---: | ---: | ---: | ---: |
| The 4,572 triangles labelled upper arm before | 0.2073 m² | 7.56 → 8.10 | 2.37 → 9.89 | 103.71 → 110.94 |
| The 4,036 still labelled upper arm after | 0.1678 m² | 0.40 → 2.57 | 1.48 → 7.23 | 109.78 → 113.70 |
| The 536 the repaint relabelled | 0.0394 m² | 38.02 → 31.65 | 6.14 → 21.20 | 77.88 → 99.17 |

This table is not `athlete_record.py`'s. It was measured once, with
`athlete_skin.py`'s own functions (`skin_all`, `region_row`) and
`audit_athlete.stretch`: each export skinned at the `row-middrive-chase`
record of its capture (the two poses are the same to 1e-6), the triangle
sets taken from each export's dominant-bone labels, and the measures taken
over one set on both. The two exports have the same triangles and rest
positions.

What the figures and the sheets show is in
[the rebuild record](../../blender-phase5-athlete-rebuild.md#deformation).

![RowErg joints in clay, after](after/row-joints-clay.jpg)
