# Replay environment maps

This directory contains surface maps for the baked venues of the SkiErg and
the BikeErg. The rower has no baked venue. The venues are generic. The maps do not show a real route, venue, weather or time of day.
The application loads no asset from the network.

Each set is a 512 px derivative of the Poly Haven 1K JPEG maps, resized and
compressed again. The licence of each set is
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The rows in
`ASSET_PROVENANCE.md` and the pins in
`crates/rowplay-app/tests/asset_hashes.rs` cover each file.

## Use by tier

`texture_sets_for` in `crates/rowplay-viewmodel/src/replay/tier.rs` gives
the sets of each sport and tier.

- Low and Medium load no set.
- High loads the diffuse map and the roughness map of each set.
- Ultra adds the OpenGL normal map of each set.

| Sport | Sets at High | Sets at Ultra |
| --- | --- | --- |
| RowErg | none | none |
| SkiErg | `rock-01` | `rock-01` and `brown-planks-03` |
| BikeErg | `brushed-concrete-2`, `concrete-floor-painted`, `brown-planks-03` | the same three |

If a tier budget changes, change this table in the same commit.

## Sets

The surface column gives the use of the set in the web venue builder.

| Directory | Poly Haven asset | Creator | Retrieved | Surface |
| --- | --- | --- | --- | --- |
| `rock-01` | [Rock 01](https://polyhaven.com/a/rock_01) | Rob Tuytel | 2026-07-26 | SkiErg rock shoulder |
| `brown-planks-03` | [Brown Planks 03](https://polyhaven.com/a/brown_planks_03) | Rob Tuytel | 2026-07-25 | BikeErg track and safety boards, SkiErg terrace (Ultra) |
| `brushed-concrete-2` | [Brushed Concrete 2](https://polyhaven.com/a/brushed_concrete_2) | Dimitrios Savva (Photography), Dario Barresi (Processing) | 2026-07-25 | BikeErg arena slab and infield |
| `concrete-floor-painted` | [Concrete Floor Painted](https://polyhaven.com/a/concrete_floor_painted) | Rob Tuytel | 2026-07-25 | BikeErg wall and staging bays |

## Files

The MD5 column is the value of the source 1K map in the public asset API of
Poly Haven.

| File | SHA-256 | Source MD5 |
| --- | --- | --- |
| `rock-01/rock-01-diffuse-512.jpg` | `1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898` | `5897cd4496982b03cad0c3e2358486c0` |
| `rock-01/rock-01-roughness-512.jpg` | `511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0` | `d524d822733ce9958a74ef89285ca99b` |
| `rock-01/rock-01-normal-gl-512.jpg` | `6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087` | `d5a1d0797aaeb1ac3520504911058903` |
| `brown-planks-03/brown-planks-03-diffuse-512.jpg` | `3b53a63afb2a1ce6ee1fa45e6c7bab5b0241cb5f03f267e8c223b3e7694b66c2` | `6c9fdc21afcdf171d0a39999392a70f4` |
| `brown-planks-03/brown-planks-03-roughness-512.jpg` | `edc3f1996678a5d3ba5a306180ff6b4a0d0364b9cbdcf4e2ef0362cafbf0e3ee` | `7c205220c96d8fc72b1fae2ae8d7ccb6` |
| `brown-planks-03/brown-planks-03-normal-gl-512.jpg` | `6ef4b139a08ef9f0bf75e84c0182176d5866fa2e4364c0ba5685b45e16834f37` | `4944cb903b7d7c4029310deb8a51d69e` |
| `brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | `e0552acd803f63c2e055aac8c096f5a1dddc4668cd3008017bcdc0f46a2e173f` | `a8dcaf190900eff56de4571eef76cb7d` |
| `brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | `500e543fa6bf4a14a43233352ff6273b326ab63f0e49b5d0af14edb729e43f55` | `c77b5b219f98aa5e458d183c9700fde2` |
| `brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | `18a8e69e29c18478b07ac00cdb4ceada80f3be3a5fdfd4a0b3b05824ba2fd7b4` | `83544a8457287355d3c854791b7e7915` |
| `concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | `19c89793bd4a07d5f233799a0a372da2faa58b9ecf50d47220e762ba9101dd1e` | `07cee8ac8966a2f84fd7bc2ecb416de9` |
| `concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | `0ba04433f0a61569d4e1d19eef1e947364ad43280b92ebb0e4c7bf5cd98cc613` | `5af13a648433a32f7b3b4d6ac51a4b4c` |
| `concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | `20253d5ec67097b4ee522afd787e926396add5c55a2565bc40fe3917ccecb66a` | `95eeeb46f335e3b4ba76340193dc1b7d` |
