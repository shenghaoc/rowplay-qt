# ADR 0002 — GPL-3.0-or-later with SPDX headers and recorded asset provenance

Status: accepted

## Context

Qt Quick 3D and Qt Graphs have only the GPLv3 licence in the open-source
edition of Qt. The other RowPlay projects, rowplay and rowplay-studio, have
the MIT licence. They cannot use artwork that has only the GPL licence.

## Decision

- The repository has the licence GPL-3.0-or-later (`LICENSE`). Each source
  file starts with `SPDX-License-Identifier: GPL-3.0-or-later`. Source files
  are Rust, QML, scripts and workflows.
- `LICENSES/` contains the licence texts: GPL-3.0-or-later, MIT and CC0-1.0.
- Assets and fixtures from rowplay or rowplay-studio keep their MIT or CC0
  terms. [ASSET_PROVENANCE.md](../../ASSET_PROVENANCE.md) lists the assets
  and `tests/fixtures/PROVENANCE.md` lists the fixtures. Each entry gives
  the source repository, the path, the commit and the SHA-256.
- No downloaded human model, third-party character, scan, likeness, avatar
  generator output or user image goes into the repository. ADR 0021 gives
  the one exception.
- A model, a texture or an HDRI from a different source is permitted only
  from Poly Haven and ambientCG, with the CC0 1.0 licence and the
  conditions of [ADR 0028](0028-cc0-assets-from-poly-haven-and-ambientcg.md).

### Common assets of the RowPlay projects are MIT

A visual asset for use in rowplay, rowplay-studio and rowplay-qt is MIT if
these two conditions are true:

- The owner (shenghaoc, who owns the three repositories) has its copyright.
- Its provenance is clean. Each input from a different source is in the
  record, and the licence of that input permits MIT.

The rule applies to models and their `.blend` sources, textures, generated
skies and probes, placement data and the manifest of a pack. All files in
`assets/replay/authored/` are such assets. The MIT text is
`LICENSES/MIT-rowplay.txt`.

- The ownership and the provenance give the licence. The procedure that
  made the asset does not. The licence of a tool does not apply to its
  output.
- The source of the application stays GPL-3.0-or-later. This includes the
  Blender tooling that makes MIT assets.
- An input from a different source keeps its terms, and the record gives its
  source and licence. This is also true for the work of the owner in a
  different repository. Inputs from rowplay keep their MIT notice. CC0
  material stays CC0. A map that only changes the size or the encoding of
  a CC0 map is CC0-1.0. An asset that the owner models on a CC0 base is
  `MIT AND CC0-1.0`.
- Each asset has an entry in `ASSET_PROVENANCE.md` that gives its licence,
  its inputs and its tooling. Do not give the MIT licence to an asset if its
  ownership or its inputs are not clear.
- A text asset that can contain a comment contains
  `SPDX-License-Identifier: MIT`. Binary assets and JSON data have no
  header. The provenance entry is their licence.

## Consequences

- `qtbridge` has the licence `LicenseRef-Qt-Commercial OR LGPL-3.0-only`.
  A GPLv3 application can link it and Qt.
- Contributors add the SPDX header to each new file. The pull request
  template has an item for it.
- `crates/rowplay-app/tests/asset_hashes.rs` fails if a file in
  `assets/replay/authored/` has no MIT row in `ASSET_PROVENANCE.md`. The
  reviewer examines the inputs in the record.
