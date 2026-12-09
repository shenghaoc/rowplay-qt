# ADR 0005 — Venues are baked `.glb` assets; the runtime generates no venue geometry

Status: accepted (2026-09-11).

## Context

The web app builds its regatta basin, Nordic stadium and velodrome venues
procedurally in `src/lib/replay/renderer3dEnvironment.ts` (about 3,200 lines
of three.js geometry code). Porting that line by line would need runtime
geometry generation, which in Qt Quick 3D means subclassing
`QQuick3DGeometry` in C++ (ADR 0001 forbids quiet C++) or a large custom mesh
pipeline in Rust.

## Decision

- **Venues are baked assets.** Each sport's venue is a `.glb` per quality
  tier, baked once from the web's builder and vendored with provenance
  (ADR 0002, ADR 0003, ADR 0020). Nothing in the repository bakes them.
- The runtime never generates venue geometry; it loads baked or authored
  assets and applies the sky (ADR 0004, ADR 0016), lighting and materials.
- A native venue builder, written as Rust, Blender and QML from a reading
  of the web's builder, is future work. ADR 0016's authored rowing
  environment and dressing already replace the rowing venue's land and
  structures.

## Consequences

- Quality tiers (low / medium / high / ultra) select between baked variants or
  toggle features rather than changing generated geometry.
