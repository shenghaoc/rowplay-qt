# ADR 0028 — CC0 assets from Poly Haven and ambientCG

Status: accepted

## Context

ADR 0002, ADR 0004 and ADR 0016 prohibit each downloaded mesh, texture and
HDRI. Thus each asset of the replay is made in this repository, with flat
colours or vertex colours. The result is below the quality of assets that
professionals make and publish for all uses.

Two sites publish such assets with the CC0 1.0 licence:

- Poly Haven, <https://polyhaven.com/license>, read on 2026-12-14: "All
  assets (HDRIs, textures and 3D models) on this site are the original work
  of Poly Haven staff, or artists who willingly and directly donate/sell
  their work to Poly Haven. Our assets are all licensed as CC0".
- ambientCG, <https://docs.ambientcg.com/license/>, read on 2026-12-14:
  "All ambientCG assets are provided under the Creative Commons CC0 1.0
  Universal License." and "You can include the raw files in your project,
  for example a video game."

The terms of the Poly Haven API
(<https://github.com/Poly-Haven/Public-API/blob/master/ToS.md>) permit all
uses of the API, and make a `User-Agent` or `Referer` with the name of the
software necessary.

The vendored maps of `assets/replay/environments/` are derivatives of Poly
Haven maps, which rowplay downloaded.

## Decision

### Permitted sources

- A model, a texture and an HDRI from polyhaven.com or ambientcg.com is a
  permitted input. No other site is permitted.
- The download comes from the site or from its official API. A copy from a
  different host is not permitted.
- An asset that shows a real brand, a logo or the design of a proprietary
  product is not permitted. CC0 gives the copyright of the artist and
  nothing more. It does not give a trademark or a design right of a third
  party.
- The prohibitions of ADR 0002 for human models, characters, scans of
  persons, likenesses and user images stay in force. ADR 0021 stays the one
  exception.
- The application downloads nothing at run time.

### Pins and the cache

- `assets/cc0-sources.json` pins each source: the site, the asset
  identifier, the page, the download address, the resolution, the byte
  count and the SHA-256.
- `cargo xtask assets fetch` downloads the sources into `.cache/cc0/`. Git
  ignores this directory. The task refuses a source from a different site,
  a licence that is not `CC0-1.0`, and a file with different bytes.
- The task follows a redirect only to an https address on a host of the
  site or on a file server of the site. `SITES` in
  `crates/xtask/src/assets.rs` lists the file servers. The only one is
  `acg-download.struffelproductions.com`, the file server to which
  `https://ambientcg.com/get` redirects. Examine a host before you add it.
- No source file goes into the repository. The repository has only the
  outputs, with their pins in `asset_hashes.rs`.

### Outputs and licences

- A reviewed script or task makes each output from the pinned sources:
  `cargo xtask assets materials` for material maps, and the Blender
  scripts of `tools/blender/` for models. The changes (the resize, the
  channel layout, the retopology, the fit and the trim) are in that code,
  thus a rebuild gives the output again.
- A map that only changes the size, the encoding or the channel layout of
  a CC0 map stays CC0-1.0. It goes into `assets/replay/materials/`.
- An asset that the owner models on a CC0 base is `MIT AND CC0-1.0`, as
  the athlete is (ADR 0021).
- `ASSET_PROVENANCE.md` has one row for each output: the site, the asset
  identifier, the page, the resolution, the licence and the changes.

### Texture format

Measured with Qt 6.12.1 on Windows 11 and an Intel UHD Graphics 630, with a
`Texture.source` on Direct3D 11, Vulkan and OpenGL:

| File | Result |
| --- | --- |
| KTX 1 with BC1 RGB or BC3 | Loads on the three backends. Qt uses the mip levels of the file. Qt reads the texels as linear data |
| KTX 1 with ASTC 4x4 | Loads on Vulkan and OpenGL. Direct3D 11 draws white |
| KTX 1 with BC1 RGBA, sRGB BC1, sRGB BC3, BC4, BC5, BC7, ETC1 or ETC2 | Qt Quick 3D prints `Unsupported texture format` and the process stops |
| KTX 1 with RGBA8, KTX 2, DDS | Qt does not load the file and draws white |
| PNG, JPEG | Loads. Qt decodes sRGB for a colour map and makes the mip levels with `generateMipmaps` |

`balsam` copies the image files of a glTF and writes a `Texture` with
`generateMipmaps`. It makes no compressed texture.

The maps of ambientCG Grass004, at JPEG quality 85 and as KTX 1 (bytes):

| Edge | Colour, JPEG / BC1 | Normal, JPEG / BC3 | Occlusion and roughness, JPEG / BC1 |
| --- | --- | --- | --- |
| 512 px | 141,099 / 174,880 | 178,451 / 349,656 | 145,502 / 174,880 |
| 1,024 px | 556,808 / 699,172 | 881,542 / 1,398,236 | 708,565 / 699,172 |
| 2,048 px | 1,906,836 / 2,796,328 | 3,664,882 / 5,592,544 | 2,849,744 / 2,796,328 |

A set of three JPEG maps delays the first frame by 60 ms to 110 ms at
1,024 px and by approximately 260 ms at 2,048 px. A set of KTX maps gives
no delay that the measurement shows. In memory, a JPEG map is RGBA8 with
mip levels, 5.3 bytes for each texel. BC1 is 0.67 and BC3 is 1.33.

Thus:

- A material map is a KTX 1 file with its mip levels: BC1 for colour, BC1
  for occlusion (red), roughness (green) and metalness (blue), and BC3 for
  the normal, with x in alpha and y in green.
- A shader of this repository samples these maps. It decodes the sRGB
  values of the colour map and computes z of the normal. A
  `PrincipledMaterial` cannot do these two operations. Thus a
  `PrincipledMaterial` gets its colour map and its normal map as JPEG or
  PNG, and can get its occlusion, roughness and metalness map as BC1.
- `cargo xtask assets materials` writes only BC1 RGB and BC3, the formats
  that do not stop Qt.
- The limit of `assets/replay/materials/` is 32 MiB (ADR 0011). A KTX set
  is 0.67 MiB at 512 px, 2.67 MiB at 1,024 px and 10.67 MiB at 2,048 px.
  The limit holds 11 sets at 1,024 px, or 2 sets at 2,048 px and 3 sets
  at 1,024 px.

## Consequences

- ADR 0002, ADR 0004, ADR 0016 and ADR 0021 refer to this ADR for the two
  sites.
- The gate walk checks the decode in the application: a known texel
  through `MapMaterial` and the same colour through a `PrincipledMaterial`
  must give the same pixels (CONTRIBUTING.md, "The sRGB probe").
- A new CC0 source is a change to `assets/cc0-sources.json`, a row in
  `ASSET_PROVENANCE.md` and pins in `asset_hashes.rs`, in one commit.
- A Qt release can change the formats that Qt Quick 3D loads. Measure
  again before a change of the format.
- The measurements are from one computer. A different GPU can have a
  different result for ASTC.
