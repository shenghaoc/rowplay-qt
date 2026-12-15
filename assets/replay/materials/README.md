# Replay material maps

This directory contains material maps from CC0 sources
([ADR 0028](../../../docs/decisions/0028-cc0-assets-from-poly-haven-and-ambientcg.md)).
The licence of each map is
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The
application loads no asset from the network.

`cargo xtask assets fetch` downloads the sources that
`assets/cc0-sources.json` pins. `cargo xtask assets materials` makes the
maps from them. The rows in `ASSET_PROVENANCE.md` and the pins in
`crates/rowplay-app/tests/asset_hashes.rs` cover each file.

## Format

Each map is a KTX 1 file with all its mip levels. Qt 6.12.1 loads only
these two block formats on each desktop backend, and it reads the texels as
linear data (ADR 0028).

| Map | Format | Contents |
| --- | --- | --- |
| `-color-` | BC1 | The colour as sRGB values. The shader decodes them |
| `-normal-` | BC3 | The OpenGL normal: x in alpha, y in green. The shader computes z |
| `-orm-` | BC1 | Occlusion in red, roughness in green, metalness in blue |

`MapMaterial.qml` and `map-surface.frag` are the one place that samples and
decodes these maps. Only a shader can sample the colour map and the normal
map. A `PrincipledMaterial` cannot decode them.

A set that only small parts use keeps the chain from 512 px down
(`-512.ktx`): the levels above 512 px are not written, thus the file is the
mip tail of the 1K chain. The closest camera that shows the part decides the
edge.

## Sets

| Directory | Source | Page | Resolution | Tile | Surface |
| --- | --- | --- | --- | --- | --- |
| `concrete_floor_painted` | Poly Haven Concrete Floor Painted | <https://polyhaven.com/a/concrete_floor_painted> | 512 px, the mip tail of 1K | 3.0 m | The velodrome infield, from Medium up (`BikeCourse.qml`) |
| `grass004` | ambientCG Grass004 | <https://ambientcg.com/a/Grass004> | 1K (1,024 px) | 1.4 m | The rowing banks and the island lawn, from Medium up (`RowingLandMaterial.qml`) |
| `leather037` | ambientCG Leather037 | <https://ambientcg.com/a/Leather037> | 512 px, from the 1K archive | 0.03 m and 0.05 m | The bar tape and the saddle of the bicycle, from Medium up (`ReplayScene.qml`). No colour map |
| `rubber004` | ambientCG Rubber004 | <https://ambientcg.com/a/Rubber004> | 512 px, from the 1K archive | 0.04 m | The tyres of the bicycle, from Medium up (`ReplayScene.qml`). No colour map |
| `snow005` | ambientCG Snow005 | <https://ambientcg.com/a/Snow005> | 1K (1,024 px) | 1.5 m | The groomed snow of the SkiErg course, from Medium up (`SkiCourse.qml`). No colour map |
| `snow010a` | ambientCG Snow010A | <https://ambientcg.com/a/Snow010A> | 1K (1,024 px) | 3.0 m | The SkiErg terrain and snowdrifts, from Medium up (`SkiEnvironment.qml`). No colour map |

A set for a surface that keeps its own colour has no colour map. The
changes to the source maps of a set: the colour, the OpenGL normal,
the roughness and the ambient occlusion keep their size. The task packs
them as the table above gives, makes the mip levels with a box filter
(the colour in linear light, the normal with a new length of 1), and
encodes the blocks. The displacement map and the DirectX normal map are not
used. An ambientCG set comes from one archive; a Poly Haven set comes from
the pinned map files, and its `arm` map is the ORM layout.

The mean of a colour map in linear light, which the task prints:
Grass004 (0.1269, 0.1612, 0.0343) and Concrete Floor Painted
(0.0924, 0.0754, 0.0533). `map-surface.frag` divides the map by it, thus
the map gives the detail and the mesh keeps the colour of the scheme.
