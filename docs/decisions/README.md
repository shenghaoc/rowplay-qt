# Architecture decision records

An architecture decision record (ADR) gives one decision of the project.

## Rules

- An ADR describes the decision that is in force.
- When a decision changes, change its ADR in place. An ADR contains no
  amendment history. Git history is the record of the earlier text.
- An ADR has these sections: Status, Context, Decision, Consequences. Add
  Alternatives if they explain the decision.
- An ADR keeps its number and its file name. Code comments refer to an ADR
  by its number.
- If a later ADR replaces all of an ADR, delete the ADR and its row in the
  index. Do not use its number again.

## Index

| ADR | Decision |
| --- | --- |
| [0001](0001-rust-core-with-qt-bridges-and-qt-quick-3d.md) | Rust implements all logic. Qt Bridges for Rust exposes it to QML. Qt Quick 3D and Qt Graphs render. Qt gives each feature that it has: through its Rust interface, or through a small C++ header in `rowplay-qtcore`. |
| [0002](0002-gpl-3-licence-and-asset-provenance.md) | GPL-3.0-or-later, SPDX headers and recorded asset provenance. Common assets of the RowPlay projects are MIT. |
| [0003](0003-gltf-runtime-assets-authored-in-blender.md) | glTF 2.0 `.glb` is the only runtime 3D format. Blender is the authoring tool. No USDZ. |
| [0004](0004-procedural-sky-image-based-lighting.md) | The sky radiance is procedural. The only permitted HDRIs are the CC0 HDRIs of Poly Haven and ambientCG (ADR 0028). |
| [0005](0005-bake-venues-do-not-port-the-environment-builder.md) | The venues are baked `.glb` assets. The runtime generates no venue geometry. |
| [0006](0006-rust-core-first-layering.md) | The crate layers are app, view model, platform and core. A crate of any layer can use Qt. |
| [0007](0007-platform-libraries.md) | The platform libraries are `ureq` (rustls, blocking), `keyring`, `rusqlite` (bundled) and `url` under our redirect policy, with the paths and the settings of Qt. No tokio. The dependency rule: use a maintained library before you write the code. |
| [0008](0008-balsam-components-not-runtimeloader.md) | `balsam` converts the replay packs to QML components in each build. No code uses `RuntimeLoader`. |
| [0011](0011-venue-assets-stay-in-plain-git.md) | Vendored assets stay in plain Git, without Git LFS. The ceiling for `assets/replay/` is 100 MiB. |
| [0012](0012-packaging-route.md) | Packaging with `macdeployqt`, `windeployqt` and Inno Setup, and `linuxdeploy`. Each package has a launch check. Releases are drafts. |
| [0013](0013-cross-platform-design-system.md) | One design system on `Theme.qml` tokens, with a thin layer for platform behaviour. ADR 0015 replaces its control layer. |
| [0014](0014-distribution-on-linux-macos-and-windows.md) | Distribution on Linux, macOS and Windows. Tooling and agents with computer use verify the builds. Signing and notarisation are not decided. |
| [0015](0015-native-qt-styles.md) | Native Qt styles for the standard controls. The identity of the application is in the content. Surfaces and text come from the system palette. |
| [0016](0016-authored-overcast-lighting.md) | The authored rowing environment, course dressing, lighting and skies. Skies that reviewed scripts generate are permitted. Outputs are MIT, and tooling is GPL. |
| [0017](0017-athlete-contact-truth-and-hero-fit.md) | Athlete contact truth and hero fit: the contacts of the athlete with the equipment, and the fit of the athlete to the boat. |
| [0018](0018-plasma-integration-through-qt-and-freedesktop.md) | Plasma integration through Qt and freedesktop. The AppImage keeps Fusion. Kirigami and the KDE frameworks are not used. |
| [0019](0019-access-keys-on-windows-and-linux.md) | Access keys on Windows and Linux: one letter for each context and language, in `desktop.mnemonic.*` ids through `Tr.m`. |
| [0020](0020-venues-vendored-rowplay-code-is-read-not-run.md) | The code of rowplay is read, not run. The venues are vendored assets with no generator in the repository. |
| [0021](0021-reviewed-cc0-athlete-source.md) | The one permitted modelled source of the athlete is the reviewed Human Base Meshes v1.4.1 male snapshot (CC0). |
| [0022](0022-athlete-posed-in-rust.md) | Rust poses the athlete from its own proportions. No motion clips, except the SkiErg reference strokes, which Rust samples. |
| [0024](0024-rust-and-qt-native-data-formats.md) | rowplay-qt is the lead implementation, and rowplay and rowplay-studio are prior art. The data formats are those of Rust and Qt. Numbers cross the bridge as numeric lists. |
| [0025](0025-deformation-block-in-the-frame.md) | The replay frame has a block of 16 floats for deformation. Rust computes it and QML assigns it. |
| [0026](0026-an-outfit-per-sport-on-one-mesh.md) | An outfit for each sport on one mesh. Eight outfit regions are eight more primitives, each drawn with the role material that Rust gives for the sport. |
| [0027](0027-qml-tests-run-qt-on-the-main-thread.md) | QML component tests are a `harness = false` test target. Each file runs Qt on the main thread of its own process. |
| [0028](0028-cc0-assets-from-poly-haven-and-ambientcg.md) | CC0 models, textures and HDRIs from Poly Haven and ambientCG are permitted inputs, with pinned sources outside Git. Material maps are KTX 1 files with BC1 and BC3 blocks. |
| [0029](0029-the-velodrome-is-a-modelled-venue.md) | The velodrome is a modelled venue: a 250 m UCI track in `velodrome.blend`. The BikeErg riders ride its measuring line and stayers' line, which the export gives to Rust. |
| [0030](0030-replay-course-is-a-route-at-an-explicit-scale.md) | The replay course is a route, an explicit scale and lane offsets. The target is one metre on the screen for each logged metre. |
| [0031](0031-replay-motion-is-a-function-of-time.md) | The scene distance and the speed of each athlete are pure functions of the replay time: a monotone cubic curve through the cleaned logged samples. The figures stay on the logged line. |
| [0032](0032-rowerg-stroke-timing-from-published-data.md) | The drive part of the RowErg stroke, the sequence of the body, the blade and the oar angles come from published data. |
| [0033](0033-stroke-surge-from-the-equation-of-motion.md) | The movement of the boat and the skier in a stroke comes from the equation of motion. The roll of the hull is seeded noise. |
| [0034](0034-workout-clock-standing-start-and-finish-glide.md) | The playback is on the workout clock from 0 s. The athlete starts from rest, held by the blades, and glides after the last row with a closed form. The race gap is exact. One reference body for the three sports. |
| [0035](0035-a-row-is-the-end-of-a-drive.md) | A logbook row is the end of a drive, or of a crank turn on the BikeErg, and holds `round(Δt · spm / 60)` strokes. The surge is 0 there. The standing start runs to the end of the second drive. |
| [0036](0036-rests-and-pauses.md) | The clock has the rests of an interval workout in it, and the figures hold there. The rival rests with the player. The scene is in parts from rest, cut at the rests and at the pauses, with a glide to a stop between them. |
| [0038](0038-the-rowing-course-is-a-circuit.md) | After the finish a boat turns to the return lane in the traffic water and comes back to its race lane: a route with a way in and a lap. The lag of the chase camera is along the lane and across it. |
| [0039](0039-lean-wake-and-spray-from-the-motion.md) | The rider and the skier lean by `atan(v²κ/g)`, not with the banking. The wake starts at the stern of the drawn hull and has the rate of the hull speed. The catch spray has the speed of the blade through the water at its entry. |
| [0037](0037-the-hull-floats-on-its-waterplane.md) | The heave and the pitch of the single scull come from its waterplane, the weights and the inertial forces. The authored bob and `intensity` are removed. |
