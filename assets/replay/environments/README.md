# Replay environment maps

This directory contains surface maps for the baked venue of the SkiErg. The
rower and the BikeErg have no baked venue. The venue is generic. The maps do not show a real route, venue, weather or time of day.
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
| SkiErg | `rock-01` | `rock-01` |
| BikeErg | none | none |

If a tier budget changes, change this table in the same commit.

## Sets

The surface column gives the use of the set in the web venue builder.

| Directory | Poly Haven asset | Creator | Retrieved | Surface |
| --- | --- | --- | --- | --- |
| `rock-01` | [Rock 01](https://polyhaven.com/a/rock_01) | Rob Tuytel | 2026-07-26 | SkiErg rock shoulder |

## Files

The MD5 column is the value of the source 1K map in the public asset API of
Poly Haven.

| File | SHA-256 | Source MD5 |
| --- | --- | --- |
| `rock-01/rock-01-diffuse-512.jpg` | `1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898` | `5897cd4496982b03cad0c3e2358486c0` |
| `rock-01/rock-01-roughness-512.jpg` | `511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0` | `d524d822733ce9958a74ef89285ca99b` |
| `rock-01/rock-01-normal-gl-512.jpg` | `6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087` | `d5a1d0797aaeb1ac3520504911058903` |
