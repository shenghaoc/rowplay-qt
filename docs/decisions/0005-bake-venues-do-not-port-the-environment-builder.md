# ADR 0005 — Venues are baked `.glb` assets; the runtime generates no venue geometry

Status: accepted

## Context

The web application builds its three venues with approximately 3,200 lines
of three.js geometry code (`src/lib/replay/renderer3dEnvironment.ts`). The
venues are a regatta basin, a Nordic stadium and a velodrome. A port of that
code must generate geometry at runtime. In Qt Quick 3D, that is a C++
subclass of `QQuick3DGeometry`, which ADR 0001 does not permit, or a large
mesh pipeline in Rust.

## Decision

- The venues are baked assets. Each sport has one venue `.glb` file for each
  quality tier, baked from the builder of the web application and vendored
  with provenance (ADR 0002, ADR 0003, ADR 0020).
- No code in the repository bakes the venues.
- The runtime does not generate venue geometry. It loads baked or authored
  assets and applies the sky (ADR 0004, ADR 0016), the lighting and the
  materials.
- The authored rowing environment and course dressing of ADR 0016 replace
  the land and the structures of the rowing venue.

## Consequences

- The quality tiers (low, medium, high, ultra) select a baked variant or set
  features on and off. They do not change generated geometry.
- A native venue builder in Rust, Blender and QML is possible future work.
