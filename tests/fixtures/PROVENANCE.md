# Fixture provenance

Every file in this directory (except this note and `manifest.json`) was copied
verbatim from **shenghaoc/rowplay-studio** at commit `3d406a5b7677372de35fb0817c7133a2589c6564`
(`Tests/RowPlayCoreTests/Fixtures/`). Studio in turn derived them from the
rowplay web app's verified helpers; the `replay-current-main-*` files record the
web commit and source-file hashes they were exported from inside the JSON.

They are the parity oracle for `rowplay-core`: a Rust port is accepted only when
it reproduces these expected values (floats within the per-fixture tolerance the
test states). Never edit a fixture by hand. To refresh, run
`python3 tools/vendor-fixtures.py <path-to-rowplay-studio-checkout>` and record
the new commit here. `manifest.json` lists the SHA-256 of every file and is
checked by `crates/rowplay-fixtures` tests.

Redaction policy: see `Concept2/REDACTION.md` (copied from Studio). No fixture
contains real athlete data, tokens, cookies, or hardware identifiers.

Eight fixtures are generated locally rather than vendored:

- `replay-row-phase-parity.json` pins the web avatar's rower stroke-phase
  calibration (seat slide, oar sweep yaw, oar dip roll per cycle) directly
  from the **rowplay web repo** at commit `173c6facbcedef419ad39168c5e3e642abb7e57e`,
  because the Studio-derived corpus has no phase coverage — the hole that let
  Studio's inverted rower phase port cleanly (the seat driven farthest from the
  feet at the catch). Regenerate with
  `node tools/gen-row-phase-parity.mjs --rowplay-repo reference/rowplay`
  (Node ≥ 23.6, web node_modules present).
- `replay-rig-phase-parity.json` (parity coverage audit stage 2,
  `docs/parity-coverage.md`) sweeps the **composed** web avatar calibration for
  all three sports over the full cycle — rig-local transforms and the V4
  contact landmarks from `renderer3d{Row,Ski,Bike}Avatar.ts` at the pinned
  rowplay commit `173c6fa` (384 samples × 2 timing sweeps). Regenerate with
  `node --experimental-transform-types tools/gen-rig-phase-parity.mjs`
  (Node 23.6 to 25; Node 26 rejects the flag). Generator 1.2.0 (issue #129)
  added each rower sample's rendered blades: `blade{Left,Right}Rotation`, the
  blade's own Euler (its x is the web's `(1 − bladeFeather) · π/2` roll), and
  `blade{Left,Right}Quaternion`, the blade's world quaternion, which the
  generator rebuilds from the oar group's and the blade's rotations and
  refuses to record unless the two agree to 1e-12. The regeneration is
  otherwise additive with one exception, recorded as **unexplained**: on an
  x86_64 Linux host, Node 23.11.1, 24.23.0 and 25.9.0 produced identical
  files that differ from the committed one in 98 numbers across 14 samples,
  each at most 6 ULP (1.33e-15) away. The three Node versions agree, so the
  difference follows the host rather than the Node version; the earlier file's
  host was not recorded. The regenerated file is committed whole, as
  generated.
- `replay-v4-hand-parity.json` (issue #40) records the web's **rendered**
  V4 SkiErg hand continuity through the dense guard's own sweep — the
  hand bone's, elbow's and contact point's per-step deltas, and the
  residual between that contact point and the target the sport drives it
  onto — by driving the real `ReplayV4MotionController` on the real
  avatar with the production wiring (`gripEffectorOffsets` included).
  Regenerate with
  `node --experimental-transform-types tools/gen-v4-hand-parity.mjs`
  (Node ≥ 23.6, web `node_modules` present). It is the oracle the dense
  guard compares against instead of its former continuity budgets; the
  generator refuses to write unless the driven chain closes on its target
  (worst residual < 1e-6) and the avatar actually moved.
- `replay-athlete-oar-parity.json` (refs issue #163) records the RowErg
  oar solve of the web's **authored athlete**: the real RowErg avatar and the
  real athlete controller, wired as `renderer3d.ts` wires a RowErg lane (its
  own `gripEffectorOffsets`, `gripContractFor` and `replayV4ArmContactReach`,
  evaluated from that file) and driven in the renderer's order through
  `refineV4Targets`. Per sample and side (the 128 RowErg poses of
  `replay-rig-phase-parity.json`): the sampled shoulder, contact offset, reach
  origin, arm reach, reach correction, requested reach, oar pin, inboard
  lever, blade roll, preferred yaw and rendered oar yaw, plus the first of the
  web's two solves. A recording proxy around the controller observes the
  values the web's own calls returned. The generator refuses to write unless
  the reconstructed shoulder equals the `rower-shoulder-*` node, the real
  `solveRowerOarYaw` fed the recording reproduces both solves' yaws (1e-12),
  and every sample renders the same bits again in reverse order. It records
  the SHA-256 of the athlete pack it loaded (`assetSha256s`), which the port
  test checks against `assets/replay/`. Regenerate with
  `node --experimental-transform-types tools/gen-athlete-oar-parity.mjs`
  (web `node_modules` present; generated on Node 22.23.5, and a second run
  wrote the same bytes).
- `replay-hull-roll-parity.json` (issue #186) records the RowErg lane's
  accents as the web **renders** them: the real `CourseRenderer3D.placeAvatar`
  places the real RowErg avatar under a lane group, and the fixture reads the
  athlete group's `rotation.z` (the hull roll, damped by the avatar's
  `rollDamp = 1 − 0.8 · bladeWater`), `position.y` (bob) and `position.z`
  (surge), and the lane's position and yaw. The renderer needs a DOM and a
  GPU, so `placeAvatar` runs against a host carrying only the fields it reads
  (`animPhase`, `reduceMotion`, `sport`, the real `loopAngle` and the RowErg
  `SPORT_PROFILES` entry read from the source); host and profile throw on any
  other read. Beside each of the 128 RowErg poses of
  `replay-rig-phase-parity.json` it records the inputs: the renderer clock
  and cadence, the cues `animate` returned (observed by wrapping it) and the
  web motion graph's `bladeWater`. The generator refuses to write unless the
  roll rebuilt from those inputs equals the rendered one (1e-15), the
  returned `rollDamp` is `1 − 0.8 · bladeWater`, some samples have their
  blades fully buried (54 do), every sample renders the same bits again in
  reverse order, and the reference checkout is the pinned commit with no
  modified or untracked file. Regenerate with
  `node --experimental-transform-types tools/gen-hull-roll-parity.mjs`
  (web `node_modules` present; generated on Node 24.23.0 on Windows, and a
  second run wrote the same bytes; Node 26 no longer accepts the flag).
- `replay-ski-arm-closure-parity.json` (issue #44) records the same sweep's
  **absolute** SkiErg arm-closure positions at 280 steps (every eighth step,
  plus every step around the two wrist-refinement snaps, 516–535 and
  1393–1405), in the avatar group's frame: the pelvis the V4 `prepare`
  lands, each shoulder and arm reach `refineV4Targets` samples, what
  `placePoleArms` hands the V4 chain (hand target position and orientation,
  elbow marker, pole tip) and what the chain renders (hand, its orientation,
  elbow, grip-channel contact). Generated from rowplay commit `173c6fa` by
  driving the real avatar and `ReplayV4MotionController` wired exactly as
  for `replay-v4-hand-parity.json`: the production effector offsets, without
  the production `gripContract`. That omission moves no recorded position
  (two drives agree to 1.0e-9 m) and the hand frame by under 9.9e-5 rad, and
  it leaves bone roll unrecorded (tracked in issue #190). Regenerate with
  `node --experimental-transform-types tools/gen-ski-arm-closure-parity.mjs`.
  The per-step deltas of the hand oracle cannot see a chain displaced by the
  same amount on every step or drifting with the phase; this fixture can.
  The generator refuses to write unless the chain closes on the target it
  was handed (< 1e-6), the sampled shoulder is the posed upper arm (< 1e-9)
  and the pole stays rigid (< 1e-9), and refuses a reference checkout whose
  tracked files differ from the pinned commit.
- `replay-stroke-model-parity.json` (parity coverage audit ranking 5,
  `docs/parity-coverage.md`) pins the **production stroke-pose pipeline**:
  `buildStrokeTimeline`, `strokePoseAt` and `fallbackStrokePose` imported from
  `src/lib/replay/strokeModel.ts` at the pinned rowplay commit `173c6fa` and
  fed nine varied timelines (real and synthetic, interval rests, a
  non-advancing anchor, degenerate rows, an empty timeline) plus a
  boundary-inclusive query-time sweep — 129 pose samples. The sibling
  `stroke-pose-parity.json` drives the Studio-semantics `compute_at_time`
  instead and predates the web's 2026-07 rework (#171). Regenerate with
  `node tools/gen-stroke-model-parity.mjs --rowplay-repo reference/rowplay`
  (Node ≥ 23.6; no node_modules needed).
- `replay-venue-shadow-parity.json` (issue #96) records which venue meshes
  the web lets cast and receive the key light's shadow at the two tiers that
  have one (High and Ultra), under the names the vendored GLBs use. The
  flags are read off the scene the web's production renderer builds:
  `CourseRenderer3D`, constructed headless as the web's own
  `renderer3d.test.ts` constructs it (a stand-in `WebGLRenderer`, stub
  `document` and `window`), so the environment builder's objects and the
  renderer's own infield, apron and vertical arcs carry whatever flags the
  web leaves on them; one rendered frame must not change any. The venue's
  roots are then named as the bake names the GLBs' nodes. 464 meshes over
  six variants. Regenerate with
  `node --experimental-transform-types tools/gen-venue-shadow-parity.mjs`
  (Node ≥ 24, web `node_modules` present); the generator refuses a
  reference checkout that is not at the pin.

All of them record the web source-file SHA-256s inside the JSON, and
`tools/vendor-fixtures.py` preserves their manifest entries. After
regenerating one, run `python3 tools/vendor-fixtures.py reference/rowplay-studio`:
it rehashes that fixture's manifest entry (size and SHA-256), which the
`crates/rowplay-fixtures` tests check. Never hand-edit any of them.

Float parsing note: the generated fixtures serialise every double at 17
significant digits (`toPrecision(17)`), and serde_json's **default** fast
float parser mis-rounds a fraction of such literals by 1 ULP (the
Studio-exported corpora hit the same class) — enough to flip a knife-edge
comparison like the `cycleFrac < driveFrac` seam (it flipped one sample of
this fixture on its first run). The workspace therefore enables serde_json's
`float_roundtrip` feature (root `Cargo.toml`, landed as its own PR ahead of
this fixture); `crates/rowplay-fixtures/tests/float_roundtrip.rs` pins the
property — every float literal in every fixture reads back bit-identical to
its nearest double.

| Fixture | Bytes | SHA-256 |
| --- | ---: | --- |
| `Concept2/REDACTION.md` | 1765 | `53d8eca59e87720aabc797b840658c342813ef7d47bf8b30b4e23e49682d7e91` |
| `Concept2/bike-steady.fixture.json` | 855 | `f1dba05f05bc41273d2625c604bffb7be1fb27ecba065c6c8b87029aaf24232b` |
| `Concept2/rower-interval.fixture.json` | 1632 | `c74f5eac23949cb18c3c2b5cd7468183e41f5948f767ed29f2db0b0ec8ec8ef9` |
| `Concept2/rower-steady.fixture.json` | 1059 | `ddcc58c3f1796a17b8b289b3e7c2581c61c7d49ec6973e9836a84a08aebd9d41` |
| `Concept2/ski-steady.fixture.json` | 863 | `07f2a8170f7570e7b84b4722b97f5e96dc2d41c76fe9355006341d5dadb28db0` |
| `duration-band-parity.json` | 6120 | `b25819daecb6458eb1a32d226965aeeb66335d2166028dfdbfaca8cb4d918ee4` |
| `performance-predictor-parity.json` | 1304 | `46cdec99696325feacdd1bd1df89409fdc5704b2fefc2bf34f995ecc2343712d` |
| `replay-current-main-2d.json` | 112327 | `407a4a4db8b4c96dcf0121fec5018f820be5485e6d3111f084c1a98baeea2693` |
| `replay-rig-phase-parity.json` | 1245127 | see `manifest.json` — generated locally by `tools/gen-rig-phase-parity.mjs` (avatar parented to a throwaway `THREE.Scene` so `placePoleArms` runs; numbers serialised through `toPrecision(17)` for byte-identity across Node versions on one host, though not across hosts (up to 6 ULP, see above); skierg samples record `hipsRotation` and left `shoulderLeft` position; since the 173c6fa pin every sample also records the pre-IK `handTargets` from `avatar.v4HandTargets` — post-pole-solve for skierg, the oar-solved grip for rower, the static bar anchor for bike, with a rower identity self-check against the hand node; since generator 1.2.0 every rower sample also records both blades' rendered roll and world quaternion, self-checked against the oar group) |
| `replay-current-main-equipment.json` | 61418 | `d403eb47c835dc2c8766ac13f235c7a6313962f2157bf5854e37932921f9d865` |
| `replay-current-main-grips.json` | 55216 | `50940759fe637d35267a3b20eb60f92fb8bc5debff6ce7f43c087b39563b962b` |
| `replay-current-main-motion.json` | 482320 | `e47ffdf5e2332ce86911bda2b8b963f5b3ec559f252feee8aa8aaf9bbfdee230` |
| `replay-race-gap-parity.json` | 3283 | `e526bd38de15812967d573645f6177945a91b7f4ab048cd3378355c7b90987b8` |
| `replay-race-result-parity.json` | 6401 | `98558fd0dbaa9c73f1467e3e7479a23495d226734d1ed01fc38d52b9e2df5ff7` |
| `replay-rival-sources-parity.json` | 5404 | `35e252dcd69a3df8d40fbaa4855ba059f2e1571d25495bf525a256c34f05e04d` |
| `stroke-pose-parity.json` | 2385 | `b72484dfdbc335ae2652a0f86f245c98be6db250424edc60c2805655953d57ae` |
| `replay-row-phase-parity.json` | 29459 | `ec426b6890bce64e0854837b569df42175198cc75e991f6255c2ea2bb446853d` |
| `replay-stroke-model-parity.json` | 96504 | `11e3072f42921050af59d33a1e07d3c2475dd94078e2a3daca5a28499c3673a1` |
| `replay-venue-shadow-parity.json` | 82832 | `e0139e8ec71b9da4245358713a9e962f638459066ed966e25c99d438a75e7c96` |
| `replay-athlete-oar-parity.json` | 422199 | `18296d13801ae81fc3fdb0b65d7a3b39b972570331316d775c2d791263fc69d1` |
| `replay-hull-roll-parity.json` | 128414 | `7032b5c0fe6a87f3652047d9925f74da8c05df67707c7e8e87dc9db608cab236` |

## Phase 5 contact equipment oracle

`replay-contact-equipment-parity.json` is generated locally by
`tools/gen-contact-equipment-parity.mjs` using rowplay
`173c6facbcedef419ad39168c5e3e642abb7e57e`. It records four actual composed
rower carriage/pelvis states and both SkiErg fitted V3 shaft/grip meshes in
five phases. `sourceFileSha256s` and `assetSha256` in the JSON pin the evaluated
sources and input GLB. `manifest.json` pins the output bytes/SHA-256.

The recorder builds the real web avatars, parents them to a scene, runs the
web's asset-fitting function and animation/contact placement, then reads the
rendered nodes and geometry. It does not derive expected dimensions using
Rust constants. Existing fixtures are unchanged. Reproduce with Node 24.21.0:

```sh
node --experimental-transform-types tools/gen-contact-equipment-parity.mjs
python3 tools/vendor-fixtures.py reference/rowplay-studio
```

## Licence

rowplay-studio is (c) shenghaoc; the fixtures are reused here by the same
author under this repository's GPL-3.0-or-later licence.
