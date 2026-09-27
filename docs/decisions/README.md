# Architecture decision records

Numbered, immutable once accepted. A superseding decision gets a new number and
links back. Format: context, decision, consequences.

| ADR | Decision |
| --- | --- |
| [0001](0001-rust-core-with-qt-bridges-and-qt-quick-3d.md) | Rust for all logic; Qt Bridges for Rust to QML; Qt Quick 3D and Qt Graphs; Qt 6.11; no C++ |
| [0002](0002-gpl-3-licence-and-asset-provenance.md) | GPL-3.0-or-later, SPDX headers, asset provenance; common RowPlay-family assets we author are MIT, their tooling GPL (amended) |
| [0003](0003-gltf-runtime-assets-authored-in-blender.md) | glTF 2.0 `.glb` is the only runtime 3D format; Blender authors; no USDZ |
| [0004](0004-procedural-sky-image-based-lighting.md) | Procedural sky radiance for IBL; no downloaded, imported or scanned HDRI |
| [0005](0005-bake-venues-do-not-port-the-environment-builder.md) | Bake venues to `.glb` with the web exporter; do not port `renderer3dEnvironment.ts` |
| [0006](0006-rust-core-first-layering.md) | Rust core first: app → platform → core, nothing testable depends on Qt |
| [0007](0007-platform-libraries.md) | Platform libraries: `ureq` (rustls, blocking), `keyring` 3 with explicit native backends, `rusqlite` (bundled), `directories`; no `url`, no tokio |
| [0008](0008-balsam-components-not-runtimeloader.md) | Replay packs converted by `balsam` into QML components in every build; `RuntimeLoader` is not used (supersedes the development-time loader consequence of 0003) |
| [0009](0009-vendored-assets-stay-in-plain-git.md) | Vendored assets stay as plain Git blobs; a 50 MB tripwire under `assets/replay/` forces a deliberate revisit before Phase 6 venues |
| [0010](0010-venue-baking-route.md) | ~~Venue baking runs the web builder headless in Node; instances live in a contract, not the GLB~~ (superseded by 0020) |
| [0011](0011-venue-assets-stay-in-plain-git.md) | Venues stay in plain Git; the ADR 0009 ceiling is raised to 100 MB on measured sizes |
| [0012](0012-packaging-route.md) | Packaging: `macdeployqt` bundle + DMG, `windeployqt` + Inno Setup (per-user; installer and zip carry an app-local VC++ runtime, amended 2026-12-06), `linuxdeploy` AppImage; launch-checked release bundles; ad-hoc signing by default; draft releases on `v*` tags; Flatpak deferred |
| [0013](0013-cross-platform-design-system.md) | One design system of our own on every OS, on Qt Quick Controls Basic and `Theme.qml` tokens (neutral AA ramps, system-font scale, system accent, high-contrast variant), plus a thin platform-behaviour layer (StandardKey shortcuts, native macOS menu bar, platform dialog order) |
| [0014](0014-distribution-on-linux-macos-and-windows.md) | Distribution on Linux, macOS and Windows (supersedes the Linux-only policy recorded after 0012); Windows ships CI-verified only; signing and notarisation are open decisions |
| [0015](0015-native-qt-styles.md) | Native Qt styles for standard controls (macOS, Windows, Fusion; no forced style), our identity in the content (charts, metric colours, tiles, replay and HUD); surfaces and text from the system palette, fitted to the contrast floors (supersedes 0013's control layer) |
| [0016](0016-authored-overcast-lighting.md) | Script-generated, prefiltered skies permitted; Direction C rowing and blue-hour companion; stationary course cues, unchanged replay mechanics; procedural assets from reviewed scripts, modelled assets from a reviewed `.blend` plus a deterministic export and validation script; outputs and `.blend` sources MIT, tooling GPL; the authored rowing environment replaces the baked venue's rowing land and vegetation round the basin, and the authored course dressing its structures and island; the SkiErg and BikeErg skies are Qt's procedural sky, baked (amended) |
| [0017](0017-athlete-contact-truth-and-hero-fit.md) | Athlete restored to Blender Phase 5: #130 first, contact-truth audit, owner decision before refinement/replacement; Phase 6 hero fit, Phase 7 water polish (supersedes only ADR 0016’s dropped-rower and budget-exemption consequence) |
| [0018](0018-plasma-integration-through-qt-and-freedesktop.md) | Plasma integration through Qt and freedesktop: the portable AppImage keeps Fusion (bundled `org.kde.desktop` rejected), the accent by Qt's palette rules (an unset accent is the highlight), contrast as Qt reports it, standard action icons from the theme with our SVGs as fallback, the desktop entry named at start-up; Kirigami, KConfig, KI18n, KIO, tray and MPRIS not adopted (amends 0015's Linux decisions 5 and 6) |
| [0019](0019-access-keys-on-windows-and-linux.md) | Access keys on Windows and Linux: per-language letters generated into `desktop.mnemonic.*` ids, `Tr.m` (plain text on macOS), the style's own strip, underline and Alt+letter binding; dialog buttons underline only while Alt is held, menus and zh / ja keep Qt's underline; contexts listed and tested in `i18n_parity` (refines 0015's decision 2) |
| [0020](0020-venues-vendored-rowplay-code-is-read-not-run.md) | rowplay's code is read, never run: no Node tooling, no fixtures recorded from running the web, `i18n/*.ts` maintained directly; venues are vendored assets with no in-repo generator, a native builder ported by reading the source is future work (supersedes 0010; amends 0005, 0011, 0019) |
| [0021](0021-reviewed-cc0-athlete-source.md) | Owner accepts Route 3A and a 60k target / 75k ceiling; permit only the exact reviewed Human Base Meshes v1.4.1 male snapshot as the replacement athlete's modelled-source input (narrow exception to ADR 0002); CC0 base + MIT RowPlay modifications, GPL tooling |
