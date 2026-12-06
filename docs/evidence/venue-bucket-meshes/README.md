# Venue bucket meshes (Phase 6b spec T12)

Gate walks on `main` logged Quick 3D warnings like these, and passed:

```
QSSG.warning: Failed to find file: :/qt/qml/RowPlay/Replay/meshes/mesh_8_mesh.mesh
QSSG.warning: Failed to load mesh: :/qt/qml/RowPlay/Replay/meshes/mesh_8_mesh.mesh
```

This folder records what they meant and the change that ends them. Every
run was taken on `main` `0304b2f` and on the change on top of it. The
pinned references are unchanged: rowplay `173c6fa`, rowplay-studio
`3d406a5` (`docs/source-map.md`); nothing was ported from them. All runs
were taken on Linux under Xvfb with the OpenGL RHI on Mesa llvmpipe, with
Qt 6.11.3 and rustc 1.98.1, at the gate's default 1200 × 800 window. Only
demo data and repository assets appear in the captures.

## The cause

The venue walk draws each instance group's shade buckets through one Model
per bucket (#121). Bucket 0 is the balsam archetype itself. Every further
bucket was a clone, made with
`Qt.createQmlObject("import QtQuick3D; Model {}", node.parent, …)`, which
copied the archetype's `source`.

- balsam writes that path relative to its component:
  `meshes/mesh_8_mesh.mesh`.
- Since Qt 6 a url property keeps a relative URL as written and resolves it
  only where it is used ("Changes to Qt QML", URL resolution).
- Quick 3D resolves a Model's `source` in the Model's own QML context. The
  clone's is the context `Qt.createQmlObject` ran in, `ReplayScene.qml`'s.

`diagnostics.patch` logs both resolutions for every clone. On `main`
(`log-main.txt`):

```
diag clone environment:rower:island-shrubs#bucket1 | archetype source: meshes/mesh_8_mesh.mesh
  | resolved in archetype context: qrc:/qt/qml/RowPlay/ReplayAssets/venues/rower-medium/meshes/mesh_8_mesh.mesh
  | resolved in clone context: qrc:/qt/qml/RowPlay/Replay/meshes/mesh_8_mesh.mesh
```

The second path does not exist, so the clone loads no mesh. At the full
walk's SkiErg twin, the same patch logs every bucket Model's `bounds`. On
`main` each archetype has its mesh's bounds, and every `#bucketN` clone has
the empty box (minimum +3.4e38, maximum −3.4e38): nothing was loaded. With
the change every clone has its archetype's bounds (`log-fix.txt`).

## Where it came from

`9bc984d` ("Instance the venue groups and gate what they draw", #121) made
the instancing path run for the first time. The clone code was older, but
the group lookup it sat behind never matched, so it never ran. A captures
walk on `43b10f2` logged none of these warnings, and a full walk on
`e7a58ab` logged them. `9bc984d` lies between the two and is the first
commit on which the clone branch can run. This was read from the diff, not
bisected.

## What was missing

The instances in bucket clones, from the change's walk (`log-fix.txt`,
summed per variant):

| Venue | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| SkiErg | 12 of 32 | 45 of 146 | 118 of 304 | 174 of 461 |
| Rower | 16 of 40 | 48 of 101 | 110 of 207 | 156 of 325 |
| BikeErg | 0 of 8 | 0 of 12 | 0 of 16 | 0 of 20 |

The rower's venue groups are all hidden by design (Blender Phases 3–4
replace them), so nothing it shows changes. BikeErg's only group has one
bucket. SkiErg drew 31–39 % fewer instances than it built. The gate's
SkiErg twin (`replay-ski-uninstanced`, at least 2,000 px) passed on bucket
0's draws alone.

The full walk with phase shots and close-ups on `main` logs 1,262 "Failed
to find file" lines for 26 distinct paths (`log-main.txt`); the quick walk
logged 44 for 8 when the warnings were first seen, on `27aeace`. With the
change the full walk, the captures walk and the release quick walk log no
Quick 3D warning of any kind.

## The change

- The clone takes `Qt.resolvedUrl(node.source, node)`. Qt 6.11's
  two-argument form resolves in the context of the object it is given, here
  the archetype's.
- The draw inventory (`replay venue <sport> draws <tier>`) counts a group
  as drawn or replaced only when each bucket Model's `source`, resolved in
  its own context, names its archetype's file. The check reads QML
  properties, so it runs on every platform.
- `qml_runtime_gate.rs` forbids `Failed to find file` and `Failed to load
  mesh`. Quick 3D logs them only where it renders: an offscreen walk of the
  unfixed scene logged none.

Both checks were run against the change with only the clone line reverted:

- quick walk under Xvfb: the test fails on `Failed to find file`, and the
  log also has `replay venue FAILED row: instance groups not drawn: …;
  bucket meshes not their archetype's: environment:rower:broadleaves#bucket1
  loads qrc:/qt/qml/RowPlay/Replay/meshes/mesh_46_mesh.mesh, …`;
- quick walk offscreen: no Quick 3D warning, and the test fails on the
  venue failure ("a venue failed to load").

## Captures

`capture-diff.txt` holds `tools/capture-diff.py` over the full walk with
phase shots and close-ups, and over every sport at every tier
(`docs/evidence/issue121/tier-shots.patch`, the #121 reproduction frames).

- Every capture outside the 3D bound shows the SkiErg venue: `replay-ski`
  (6,311 px), the eight `phase-ski-*` shots and close-ups (5,800–15,375
  px), the step-529 strip from `step526` on (129–14,704 px, growing along
  the strip) and `tier-ski-medium`, `-high` and `-ultra` (702,
  23,678 and 15,623 px). `tier-ski-low` frames none of the missing
  instances.
- Every pixel that changed by more than delta 8 lies in the horizon band
  (y 64–351 of 800), and 75–98 % of them are green-dominant afterwards
  (green above red and within 5 of blue or above it), against sky, snow and
  the navy mountain before: the missing pines, pine crowns and broadleaves.
  The crops (`skierg-medium.jpg`, `skierg-high.jpg`,
  `skierg-ultra.jpg`, `skierg-step540.jpg`; `main` above, the change below)
  show them. On `main` some pine trunks stand without a crown: trunks and
  crowns are separate groups, bucketed apart, so such a trunk drew from its
  group's bucket 0 while its crown sat in a clone.
- The rower, ghost, BikeErg and uninstanced twin captures are within the
  noise bound.
- Two 2D screens, which this change cannot reach, are just outside the 2D
  bound: `settings` (558 px, delta 4) and `sidebar-compact` (450 px, delta
  3). That is this container's noise, which runs above CI's 2D bound: two
  full walks of the change, one with `diagnostics.patch` (logging only) and
  one without, differed by up to 549 px at delta 6 on 2D screens (three
  `detail` screens outside the bound) and by at most 105 px at delta 3 on
  3D captures.
