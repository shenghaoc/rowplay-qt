# ADR 0021 — Use the reviewed CC0 Human Base Meshes snapshot for the replacement athlete

Status: accepted.

## Context

[ADR 0002](0002-gpl-3-licence-and-asset-provenance.md) prohibits each
downloaded human model, third-party character, scan, likeness,
avatar-generator output and user image.
[ADR 0017](0017-athlete-contact-truth-and-hero-fit.md) makes a provenance
decision necessary before a human source enters the repository. The athlete
is built from the anatomy of Blender Human Base Meshes v1.4.1, which is CC0.

## Decision

### One source exception

This ADR supersedes the prohibition of ADR 0002 only for this snapshot, as
the modelled source of the athlete.

| Identity | Pin |
| --- | --- |
| Upstream | Blender Human Base Meshes v1.4.1, Dan Ulrich / Blender Studio |
| Official distribution | [Blender demo files](https://www.blender.org/download/demo-files/) and [v1.4.1 bundle](https://download.blender.org/demo/asset-bundles/human-base-meshes/human-base-meshes-bundle-v1.4.1.zip) |
| Anatomical base licence | CC0-1.0; [local licence text](../../LICENSES/CC0-1.0.txt) |
| Reviewed source repository | [shenghaoc/rowplay](https://github.com/shenghaoc/rowplay) |
| Pinned reference commit | `173c6facbcedef419ad39168c5e3e642abb7e57e` |
| Exact reviewed path | `static/replay-assets/source/rowplay-human-base-male-v1.4.1.blend` |
| Reviewed source bytes | 2,246,454 |
| Reviewed source SHA-256 | `1defdfb22b53ce3bd779acfa96278ccfdff17f0e1178fa94967d600a9e27c457` |
| Extraction source at that commit | `scripts/extract-replay-athlete-base-blender.py` |
| Extraction script SHA-256 | `f7dc3af883f0a340ec2a9a6ac7cfd79cfc8e411dfd39056cf74a1e35e52f8764` |

- The snapshot keeps the realistic male body and two eyes, applies one
  Multires level and removes the library layout.
- The permitted input is this exact `.blend`. Do not download a different
  copy of the human. No SHA-256 of the upstream archive is recorded.
- The exception does not include other members of the bundle, a different
  version or a different extraction.
- These inputs must have a separate decision: other downloaded humans,
  MakeHuman or MPFB output, community morphs, clothing and hair packs,
  third-party textures, scans, likenesses, user images and a future
  replacement human.
- New hair, clothing, footwear and detail work must be original and
  generic. Record each input separately. No new third-party texture is
  approved.

### Licence and source ownership

- The licence is a CC0 anatomical base with MIT RowPlay modifications:
  `MIT (rowplay) + CC0-1.0`, and `MIT AND CC0-1.0` in machine-readable
  form.
- The anatomical source stays CC0 where it is not changed. The owner has
  no exclusive MIT ownership of it.
- The RowPlay modifications have
  [the RowPlay MIT notice](../../LICENSES/MIT-rowplay.txt).
- The application, export and validation tooling is GPL-3.0-or-later.
- `ASSET_PROVENANCE.md` records each source, output and input with its own
  path and hash.

The athlete is a modelled asset
([ADR 0016](0016-authored-overcast-lighting.md)). The committed `.blend`
holds the final anatomy, the bone and helper positions and the skin
weights. A deterministic exporter validates and exports it. A Python body
generator is not the sculpt authority. An application build uses the
committed outputs through balsam and does not run Blender.

### Budget and scope

- The full athlete GLB has a target of 60,000 exported triangles and a
  hard limit of 75,000. The count includes the body, head, hands, eyes,
  hair, clothing, footwear and each detail part.
- Duplicates at attribute seams do not add triangles.
- The exporter rejects more than 75,000 triangles. A count from 60,001 to
  75,000 must have a measured justification in the pull request.
- The athlete keeps these contracts:
  - the replay semantics and the stroke timing in Rust
  - the frame ([ADR 0025](0025-deformation-block-in-the-frame.md))
  - the sport phases, the equipment truth and the owner of each contact
    target
  - the names, hierarchy and roles of the 19 semantic bones
  - the roles and hierarchy of the 32 helpers
  - the digit chains of three joints
- These values are derived again on the final anatomy: the bone
  transforms, the helper pivots and geometry, the digit lengths, the
  closure limits, all skin weights and the palm and contact calibration.
- Contact acceptance is on the skin, for the RowErg, the SkiErg and the
  BikeErg. Helper counts do not accept contact.
- A change to the semantic skeleton, the frame or the owner of deformation
  or contact must have a separate architectural decision.
- This ADR permits no change to the shell, the cockpit, the seat, the
  rails, the stretcher or the riggers. Those belong to
  [the hero fit](../hero-fit.md).

## Consequences

- No commit can bring in the CC0 source without this decision.
- All other source prohibitions of ADR 0002 stay in force.
  [ADR 0028](0028-cc0-assets-from-poly-haven-and-ambientcg.md) permits CC0
  textures and models from Poly Haven and ambientCG. It permits no human
  model.
- A new measurement must identify the asset, the source, the instrument
  and the renderer state. This ADR does not accept a skin.
