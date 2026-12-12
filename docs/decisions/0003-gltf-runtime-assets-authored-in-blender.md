# ADR 0003 — glTF 2.0 (`.glb`) is the only runtime 3D format; Blender is the authoring tool

Status: accepted

## Context

The replay uses 3D models of the equipment, the athlete and the venues. Qt
Quick 3D can use glTF 2.0 files. rowplay-studio uses USDZ files that it
converted from the glTF files of rowplay.

## Decision

- glTF 2.0 binary (`.glb`) is the only runtime 3D format in the repository.
- Blender is the authoring tool for the assets that the project makes. The
  scripts in `tools/` operate it.
- The repository contains no USDZ files.
- [ASSET_PROVENANCE.md](../../ASSET_PROVENANCE.md) gives the source
  repository, the path, the commit and the SHA-256 of each vendored `.glb`
  file.
- The rig pack gives a material role to each mesh in the glTF extra
  `replayMaterialRole`. The runtime gives each role a `PrincipledMaterial`.

## Consequences

- `balsam` converts each `.glb` file to a QML component in each build
  (ADR 0008).
- Geometry that the runtime generates must have a C++ subclass of
  `QQuick3DGeometry`. ADR 0001 makes an ADR necessary before that. Thus the
  venues are baked (ADR 0005).
