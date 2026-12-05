# Venue instancing evidence (#121)

Issue #121 reported that the rowing venue at Medium showed its finish tower
and bank bands but none of its trees or marker furniture. It was observed on
rowplay-qt `5879a90`, before Blender Phases 1–4. This folder records the
audit and the fix's captures. Both were taken on `main`
`43b10f261e494968147a1691ed5245d642eaa850` and on the fix on top of it; the
change was later rebased onto `3851758`. The pinned references are
unchanged: rowplay `173c6fa`, rowplay-studio `3d406a5` (`docs/source-map.md`).

All captures were taken on Linux under Xvfb with the OpenGL RHI on Mesa
llvmpipe, with Qt 6.11.3, at the gate's default 1200 × 800 window. The issue
used Wayland and Qt 6.11.2. They are the issue's reproduction (demo workout
1001, ghost dismissed, seek 0.50091), taken at every tier, and the same
frame for the other two sports. Only demo data and repository assets appear in
them.

## What the audit found

`audit-instrumentation.patch` dumps the live rower Medium variant at the
issue's frame on `main` before the fix (`43b10f2`; it still applies to
`3851758`). Its log is `audit-main.txt`.

- **The instancing path never ran.** The plan's `instanceGroups` is a list
  of `{node, buckets}`. The walk looked it up by archetype name
  (`keyLookup(pines)=undefined`), so every archetype kept `instancing=null`
  and its untinted material. Each one drew a single copy at its own identity
  transform at the venue origin, because the baker premultiplies the group
  transform into the instance records.
- **The branch named a type Qt Quick 3D does not have.** A probe of the
  walk's generated QML fails with `Instance is not a type`. The entry type is
  `InstanceListEntry`.
- **The inventory logged the plan.** `replay venue row: 73 nodes, 8
  instanced groups, 101 instances` counts the plan's records. It matched
  the contract while nothing was instanced.
- **On current `main`, the rower venue no longer uses this path.** Blender
  Phases 3–4 (ADR 0016) hide every web rower venue node (the dump's
  `vis=false` on the bands, woodland, tower and structures). The authored
  environment and dressing draw in their place. So the shipped rower scene
  is the same before and after the fix (`rower.jpg`: 4 px at delta 1, which
  is noise). The SkiErg and BikeErg venues still draw their contracts
  through this path. They were missing every instanced group at every
  tier.
- **There is no culling or LOD rule behind it.** The walk sets no instancing
  LOD range (`instancingLodMin/Max` keep Qt's defaults), so Qt draws every
  entry. The level of detail is the contract's own per-tier variant (the
  rower's groups are 40 / 101 / 207 / 325 instances, Low to Ultra). Each
  variant is a separate balsam component, and the walk shows only the
  current sport and tier.

## The issue's frame

`legacy-venue.patch` (diagnostic, on top of `tier-shots.patch`) hides the
authored environment and dressing and keeps every web rower node, as at
`5879a90`. `rower-legacy.jpg` compares the main walk with the fixed walk on
that scene. `projection.patch`, on top of both and on the fixed walk only,
writes `projection-legacy-rower.txt`: where each live instance projects into
the view (View3D coordinates; the view starts 49 px below the window's top,
under the toolbar).

- **Trees: a defect, fixed.** At Medium, 3 broadleaves, 6 pine trunks,
  3 pine canopies, 3 reed beds and 2 mid ridges fall inside the view at
  44–105 m. With the fix the capture changes 17,995 px. At Low only one
  reed bed is in view (14 px).
- **Marker furniture: the web's tier rule, intended.** The distance boards
  are `addTrackEdgePosts(…, [0, 0, 4, 6][environmentDetail], …)` in the
  web's `renderer3dEnvironment.ts`, so Low and Medium have none. High has
  4 posts and 2 boards and Ultra has 6 and 3. All of them are in view and
  drawn after the fix.

## Every sport, every tier

`skierg.jpg`, `bike.jpg` and `rower.jpg` compare `main` with the fix at Low,
Medium, High and Ultra (`tier-shots.patch`). `capture-diff.txt` has the
figures:

| Capture | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| SkiErg | 1,026 px | 7,795 px | 39,279 px | 44,031 px |
| BikeErg | 552 px | 779 px | 1,669 px | 1,708 px |
| RowErg (shipped) | 4 px, noise | 4 px, noise | 4 px, noise | 4 px, noise |
| RowErg (legacy venue) | 14 px | 17,995 px | 36,954 px | 40,279 px |

`draws.txt` is the new draw inventory for all twelve variants, read back
from the live scene: no broken group. The rower's groups are all replaced by
the authored assets. SkiErg draws 6 / 14 / 16 / 17 groups (32 / 146 / 304 /
461 instances) and BikeErg 1 group (8 / 12 / 16 / 20). The transform sums
equal the contracts' sums, which the gate now asserts.

`skierg-twin.jpg` is the gate's new twin check: hiding the bucket Models
changes 161,707 px of the SkiErg Medium capture by more than delta 8 (the
gate requires 2,000).

## Limits

- Wayland, native hardware, macOS and Windows were not run. The issue's
  Wayland session and this Xvfb run differ in platform plugin and Qt patch
  release.
- The dark band across the SkiErg captures is the contract's `horizon-mid`
  and `horizon-far`. Both are opaque and depth-writing, as the web declares
  them. This change leaves venue geometry and placement alone.
- The projection run also tried `View3D.pickAll` at six pixels with every
  venue Model made pickable. It returned no hits at any of them. The cause
  is unexplained and was not investigated; the projection does not depend
  on it.
- No frame-time re-bench was taken with instancing on. It needs the 5c
  reference machine and is open as T11 in the 6b spec.

## Reproduce

The patches were rebased after the captures were taken. Their added and
removed lines are unchanged; only their context moved. The first version of
`legacy-venue.patch` also held the projection, which needs the fixed walk, so
it applied to the fix only; the before set of `rower-legacy.jpg` was taken
with the hiding alone, which is what `legacy-venue.patch` now holds.
`tier-shots.patch` and `legacy-venue.patch` apply to `3851758` and to this
change.

From the repository root, with the Qt environment of `AGENTS.md`:

```sh
git apply docs/evidence/issue121/tier-shots.patch
ROWPLAY_GATE_PROFILE=captures ROWPLAY_PHASE_SHOTS=1 QT_QPA_PLATFORM=xcb \
  QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 ROWPLAY_GATE_NO_WINDOW_MANAGER=1 \
  ROWPLAY_SMOKE_ARTIFACT_DIR=$PWD/artifacts ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts \
  xvfb-run -a cargo test -p rowplay-app --test qml_runtime_gate -- --nocapture
```

The captures are `artifacts/tier-<sport>-<tier>.png`. Check out `3851758`,
run the same for the before set and compare with `tools/capture-diff.py`.
For the legacy venue, also apply `legacy-venue.patch` on both sides; with the
fix that walk fails its gate by design, since the rower's groups are drawn
instead of replaced. For the projection, apply `projection.patch` on top of
both, with the fix only. `manifest.json` records the SHA-256 of every
original PNG and of each file here.
