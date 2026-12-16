# ADR 0011 — Vendored assets stay in plain Git, with a 100 MiB ceiling

Status: accepted

## Context

`assets/replay/` contains the vendored and authored replay assets. The file
`crates/rowplay-app/tests/asset_hashes.rs` gives the path, the byte count
and the SHA-256 of each file (ADR 0002). A later move to Git LFS rewrites
the history, thus the storage decision must be clear.

With Git LFS, a clone without `git-lfs` contains pointer text files and not
the asset bytes.

## Decision

- Vendored assets are ordinary Git blobs. The repository does not use Git
  LFS.
- `asset_hashes.rs` fails if the total size of `assets/replay/` is more than
  100 MiB.
- The same test fails if one file of `assets/replay/` is more than 50 MiB.
- The same test puts a limit of 26 MiB on the authored pack. The pack is
  25.9 MiB: the velodrome with its hall and its baked light is 3.5 MiB of
  GLB and 1.1 MiB of source (ADR 0029). The single scull is 1.1 MiB of GLB and
  0.6 MiB of source. The rowing venue is 3.2 MiB of GLB and 1.3 MiB of
  source. The limit was 24 MiB before the rowing course had its true length.
  The tables of its 4,935 plants and 1,463 buoys are 0.8 MiB, and they
  increase with the length of the course and not with the quality. The image
  of the foliage is 1.3 MiB. One image serves all of the plants, thus more
  plants do not increase it. The light of the hall is in the
  vertices, thus it adds no texture.
- The same test puts a limit of 32 MiB on the CC0 material maps of
  `assets/replay/materials/` (ADR 0028). One set of maps at 1,024 px is 2.67 MiB, and one at 512 px is 0.67 MiB.
  The maps are CC0 and not authored assets, thus they have their own directory and
  limit below the same ceiling.

Reasons:

- The provenance system uses the exact bytes in the checkout. Plain Git
  gives them to the SHA-256 test directly.
- With Git LFS, a missing filter gives the same failure as changed bytes.
  That hides a replaced asset in a public repository.
- A clone must not make a third-party tool necessary.
- GitHub gives a warning for a file of more than 50 MiB and refuses a file
  of more than 100 MiB.
  The asset files are much smaller.
- The ceiling makes growth a decision. It is not a target.

## Consequences

- CI does not set `lfs: true`, and contributors do not install `git-lfs`.
- The repository contains the full history of each asset. Put one asset
  family in one commit, and update its hashes and its provenance entry in
  the same commit (ADR 0020).
- If the total goes above the ceiling, write an ADR with new measurements.
  The options are Git LFS or a separate repository for the venue packs.
