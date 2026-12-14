# ADR 0004 — Procedural sky radiance for image-based lighting

Status: accepted

## Context

The replay must have a sky and image-based lighting for each sport and each
colour scheme. The provenance policy of rowplay does not permit HDRI images
that are downloaded, imported or scanned. Qt Quick 3D can generate a sky
from colours and sun parameters.

## Decision

- The sky radiance of the replay is procedural. A palette of zenith,
  horizon, nadir and sun colours for each sport and scheme is its input.
- The palette is Rust data (`rowplay_viewmodel::replay::palette`).
- No HDRI file that is downloaded, imported or scanned goes into the
  repository, and the runtime loads none.
- ADR 0016 gives the skies of the replay and permits sky files that a
  reviewed script generates from the palette.
- [ADR 0028](0028-cc0-assets-from-poly-haven-and-ambientcg.md) permits an
  HDRI from Poly Haven or ambientCG. An HDRI from a different source stays
  prohibited.
- The smoke scene (`qml/RowPlay/SmokeScene.qml`) uses
  `ProceduralSkyTextureData` from `QtQuick3D.Helpers` as its `lightProbe`.

## Consequences

- Tests examine the palette values and do not render.
