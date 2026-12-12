# ADR 0008 — Replay packs load as `balsam` components in every build; `RuntimeLoader` is not used

Status: accepted

## Context

QML must do two tasks on the replay packs without C++ (ADR 0001). It must
give each rig mesh the material for its `replayMaterialRole` (ADR 0003). It
must set the joints of the athlete from Rust (ADR 0022).

`RuntimeLoader` of `QtQuick3D.AssetUtils` cannot do these tasks. Its
imported nodes have no `objectName`, and QML cannot get them through
`children` (examined in Qt 6.11.2).

`balsam` generates one QML component for each pack. Each node has its glTF
name as its `objectName`, and a skin becomes a `Skin` with named joint
nodes. But `balsam` gives each pack one placeholder material and removes the
glTF `extras`.

## Decision

- `build.rs` runs `balsam --removeComponentAnimations` on each replay pack
  in each build. The packs are the rigs, the athlete, the authored assets
  and the venues.
- `build.rs` finds `balsam` through `qmake -query`. `ROWPLAY_BALSAM`
  overrides the path.
- The generated module `RowPlay.ReplayAssets` is a separate `rcc --binary`
  bundle.
- At build time, `rowplay_viewmodel::replay::glb::validate_v3` examines the
  same rig pack bytes that `balsam` converts. If the pack does not agree
  with its contract, the build fails and names the slot, template or node
  path.
- The binary embeds the rig pack with `include_bytes!` and reads it one time
  (ADR 0024). The scene finds each mesh of the `Rigs` component by its
  `objectName` and gives it the material for its role from `validate_v3`.
- The binary embeds the athlete `.glb` file in the same way. Rust reads the
  skeleton and the constants from it (ADR 0022).
- With `ROWPLAY_REPLAY_ASSETS`, or in a debug build with the repository's
  `assets/replay/`, the application examines the pack on disk at start-up
  and names the slot that fails.
- The scene draws only the `balsam` components. It does not load the
  embedded `.glb` files as scenes. No code uses `RuntimeLoader`.

## Consequences

- `balsam` is a build dependency of `rowplay-app` on each platform, as `rcc`
  and `lrelease` are.
- The role map from `validate_v3` is the source of the material roles of
  the rigs at runtime. `validate_dressing` gives the roles of the dressing,
  and `build.rs` writes them into `DressingScene.qml`. `build.rs` binds the
  materials of the athlete (ADR 0026). The placeholder material of a pack
  is not a colour source.
- The components have no animations. Rust poses the athlete, and the Qt
  animation system does not move the joints.
- A change to an asset makes a rebuild necessary
  (`cargo build -p rowplay-app`). The examination at start-up reports
  contract errors but does not load geometry again.
- The scene uses metres. The Qt Quick 3D defaults for `clipNear`,
  `shadowBias`, `pcfFactor` and `shadowMapFar` are for a scene approximately
  100 times larger. Set them explicitly.
