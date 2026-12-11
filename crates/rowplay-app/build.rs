// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiles `qml/rowplay.qrc` into a binary Qt resource with `rcc --binary`,
//! and (Phase 4) compiles the `i18n/rowplay_<lang>.ts` catalogues with
//! `lrelease` into a second binary resource that places `qml_<lang>.qm` at
//! `:/qt/qml/RowPlay/i18n/`, where `QQmlApplicationEngine` picks translations
//! up automatically when `Qt.uiLanguage` changes. Each `qml_<lang>.qm` also
//! carries the macOS application menu's titles and depends on Qt's own
//! `qtbase_<lang>.qm`, embedded beside it (#80, `src/macos_app_menu.rs`).
//!
//! qtbridge's `include_bytes_qml!` embeds one file per call as a byte-literal
//! token stream, which does not scale to `.glb` assets; `rcc --binary` plus
//! `qtbridge::qresource::register_bytes` keeps the standard Qt resource
//! pipeline (and `qmllint`/`qmlls` working on plain directories). No C++ is
//! generated or compiled here. See docs/qt-bridges-notes.md.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "src/macos_app_menu.rs"]
mod macos_app_menu;

fn qmake() -> String {
    std::env::var("QMAKE").unwrap_or_else(|_| "qmake".to_owned())
}

fn qmake_query(key: &str) -> Option<PathBuf> {
    let output = Command::new(qmake()).arg("-query").arg(key).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if value.is_empty() {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

/// Finds a Qt tool (`rcc`, `lrelease`) through the qmake install directories.
fn find_tool(env_override: &str, tool: &str) -> PathBuf {
    if let Some(path) = std::env::var_os(env_override) {
        return PathBuf::from(path);
    }
    let name = if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_owned()
    };
    for key in [
        "QT_INSTALL_LIBEXECS",
        "QT_INSTALL_BINS",
        "QT_HOST_LIBEXECS",
        "QT_HOST_BINS",
    ] {
        if let Some(dir) = qmake_query(key) {
            let candidate = dir.join(&name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    panic!(
        "rowplay-app: could not find Qt's {tool} tool. Put qmake on PATH (or set QMAKE), \
         or point {env_override} at the {tool} executable."
    );
}

/// Reruns this script when a Qt tool's binary, or a file Qt ships that the
/// build embeds (`qtbase_<lang>.qm`), changes (a Qt upgrade or reinstall at
/// the same path), not only when a listed input does. Only an absolute path
/// that exists: a missing path would rerun it on every build.
fn watch_tool(tool: &Path) {
    if tool.is_absolute() && tool.is_file() {
        println!("cargo::rerun-if-changed={}", tool.display());
    }
}

fn find_rcc() -> PathBuf {
    find_tool("ROWPLAY_RCC", "rcc")
}

fn find_lrelease() -> PathBuf {
    find_tool("ROWPLAY_LRELEASE", "lrelease")
}

fn rcc_binary(rcc: &Path, qrc: &Path, out: &Path) {
    let status = Command::new(rcc)
        .arg("--binary")
        .arg("--no-compress")
        .arg("-o")
        .arg(out)
        .arg(qrc)
        .status()
        .unwrap_or_else(|e| panic!("run rcc --binary on {}: {e}", qrc.display()));
    assert!(
        status.success(),
        "rcc --binary failed for {}",
        qrc.display()
    );
}

/// Qt's own catalogues (`qtbase_<lang>.qm`): `ROWPLAY_QT_TRANSLATIONS`, or
/// `QT_INSTALL_TRANSLATIONS` through qmake.
fn find_qt_translations() -> PathBuf {
    println!("cargo::rerun-if-env-changed=ROWPLAY_QT_TRANSLATIONS");
    if let Some(path) = std::env::var_os("ROWPLAY_QT_TRANSLATIONS") {
        return PathBuf::from(path);
    }
    qmake_query("QT_INSTALL_TRANSLATIONS").unwrap_or_else(|| {
        panic!(
            "qmake reports no QT_INSTALL_TRANSLATIONS; install Qt's translations \
             (aqt's qttranslations archive) or point ROWPLAY_QT_TRANSLATIONS at the \
             directory holding qtbase_<lang>.qm"
        )
    })
}

/// Compiles every `i18n/rowplay_<lang>.ts` with `lrelease` into
/// `OUT_DIR/i18n/qml_<lang>.qm`, then bundles them with `rcc` under the
/// prefix `QQmlApplicationEngine` searches when `Qt.uiLanguage` is set.
///
/// Each catalogue is compiled together with its row of
/// `macos_app_menu::APP_MENU` (the application menu's titles and a
/// dependency on `qtbase_<lang>.qm`), and Qt's `qtbase_<lang>.qm` is copied
/// into the same resource directory, where `QTranslator` resolves the
/// dependency. A dependency that does not load fails the whole catalogue
/// (qtbase v6.11.2 `QTranslatorPrivate::do_load`), so a missing Qt
/// catalogue stops the build here rather than leaving the app untranslated.
fn build_i18n_resources(rcc: &Path, out_dir: &Path) {
    println!("cargo::rerun-if-env-changed=ROWPLAY_LRELEASE");
    let i18n_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("i18n");
    let i18n_dir = i18n_dir.canonicalize().unwrap_or(i18n_dir);
    // The directory too: a catalogue that another branch adds must rerun
    // this script, not only a change to one listed below.
    println!("cargo::rerun-if-changed={}", i18n_dir.display());

    let mut languages = Vec::new();
    for entry in std::fs::read_dir(&i18n_dir).expect("read i18n/") {
        let path = entry.expect("i18n dir entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(language) = name
            .strip_prefix("rowplay_")
            .and_then(|rest| rest.strip_suffix(".ts"))
        else {
            continue;
        };
        println!("cargo::rerun-if-changed={}", path.display());
        languages.push(language.to_owned());
    }
    languages.sort();
    assert!(
        !languages.is_empty(),
        "no i18n/rowplay_<lang>.ts catalogues found; the Linguist catalogues in i18n/ are the translation source"
    );

    let menu_languages: Vec<&str> = macos_app_menu::APP_MENU
        .iter()
        .map(|entry| entry.language)
        .collect();
    assert_eq!(
        languages, menu_languages,
        "i18n/ and src/macos_app_menu.rs disagree on the UI languages; give every \
         catalogue an APP_MENU row (its qtbase catalogue and Settings title)"
    );

    let lrelease = find_lrelease();
    watch_tool(&lrelease);
    let qt_translations = find_qt_translations();
    let qm_dir = out_dir.join("i18n");
    std::fs::create_dir_all(&qm_dir).expect("create OUT_DIR/i18n");

    let mut qrc_entries = Vec::new();
    for entry in &macos_app_menu::APP_MENU {
        let language = entry.language;
        let qtbase = format!("qtbase_{}.qm", entry.qtbase);
        let qtbase_source = qt_translations.join(&qtbase);
        assert!(
            qtbase_source.is_file(),
            "{} not found: qml_{language}.qm depends on it; install Qt's translations or \
             set ROWPLAY_QT_TRANSLATIONS",
            qtbase_source.display()
        );
        watch_tool(&qtbase_source);
        std::fs::copy(&qtbase_source, qm_dir.join(&qtbase))
            .unwrap_or_else(|error| panic!("copy {}: {error}", qtbase_source.display()));

        let menu_ts = qm_dir.join(format!("app_menu_{language}.ts"));
        std::fs::write(&menu_ts, macos_app_menu::catalogue_ts(entry))
            .unwrap_or_else(|error| panic!("write {}: {error}", menu_ts.display()));
        let ts = i18n_dir.join(format!("rowplay_{language}.ts"));
        let qm = qm_dir.join(format!("qml_{language}.qm"));
        let status = Command::new(&lrelease)
            .arg(&ts)
            .arg(&menu_ts)
            .arg("-qm")
            .arg(&qm)
            .status()
            .expect("run lrelease");
        assert!(status.success(), "lrelease failed for {}", ts.display());
        qrc_entries.push(format!("        <file>i18n/qml_{language}.qm</file>"));
        qrc_entries.push(format!("        <file>i18n/{qtbase}</file>"));
    }

    // rcc resolves <file> paths relative to the .qrc location, so the
    // generated catalogue lives next to the compiled qm files in OUT_DIR.
    let qrc = out_dir.join("rowplay_i18n.qrc");
    std::fs::write(
        &qrc,
        format!(
            "<!DOCTYPE RCC>\n<RCC version=\"1.0\">\n    <qresource prefix=\"/qt/qml/RowPlay\">\n{}\n    </qresource>\n</RCC>\n",
            qrc_entries.join("\n")
        ),
    )
    .expect("write rowplay_i18n.qrc");
    rcc_binary(rcc, &qrc, &out_dir.join("rowplay_i18n.rcc"));
}

/// Checks the replay's assets at build time (Phase 5a spec R2) on the exact
/// bytes `balsam` converts, so a drift fails the build with the named slot
/// instead of rendering wrong: the V3 rig pack, the authored shell and pole,
/// and the athlete. The app reads the pack and the athlete itself at start-up, from
/// the same files embedded with `include_bytes!` (`src/replay/assets.rs`).
///
/// The grip surfaces are the one value written here: their measurement takes
/// about 110 ms in a release build, too long for start-up, so `build.rs`
/// writes it as a Rust table (`replay_grip_surfaces.rs`).
fn build_replay_asset_meta(manifest_dir: &Path, out_dir: &Path) {
    let assets = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");
    let read = |path: &str| {
        let file = assets.join(path);
        println!("cargo::rerun-if-changed={}", file.display());
        std::fs::read(&file).unwrap_or_else(|error| panic!("read {}: {error}", file.display()))
    };
    let rigs = read("rowplay-rigs-v3.glb");
    let library = rowplay_viewmodel::replay::glb::validate_v3(&rigs)
        .unwrap_or_else(|error| panic!("vendored V3 rig pack fails its contract: {error}"));
    // Blender Phase 2: the authored shell and sculls stand in for the V3
    // pack's rowing geometry in the scene. They must carry exactly its rowing
    // names, roles and composite rules, within the triangle budget as drawn.
    let shell = read("authored/rowing-shell.glb");
    rowplay_viewmodel::replay::rowing_shell::validate_rowing_shell(&shell, &library)
        .unwrap_or_else(|error| panic!("authored rowing shell fails the V3 contract: {error}"));
    // Blender Phase 6: the authored pole stands in for the V3 pack's pole
    // leaves, drawn at the solver's length. Its names and roles are the
    // pack's, and its tip, strap and basket agree with the solver's.
    let pole = read("authored/ski-pole.glb");
    rowplay_viewmodel::replay::ski_pole::validate_ski_pole(&pole, &library)
        .unwrap_or_else(|error| panic!("authored ski pole fails its contract: {error}"));
    let athlete =
        rowplay_viewmodel::replay::athlete::read_athlete(&read("authored/rowplay-athlete.glb"))
            .unwrap_or_else(|error| panic!("the athlete GLB is refused: {error}"));

    // Layer C: the grip closure's surfaces, measured on the drawn handle,
    // SkiErg grip and BikeErg hoods in each hand's closure frame. A redrawn
    // grip is re-measured on the next build, and one the measurement cannot
    // take fails the build naming the sport and the node.
    let meshes = rowplay_viewmodel::replay::grip_surface::GripMeshes::read(&shell, &pole, &rigs)
        .unwrap_or_else(|error| panic!("read the grip meshes: {error}"));
    let surfaces =
        rowplay_viewmodel::replay::grip_surface::GripSurfaces::measure(&athlete, &meshes)
            .unwrap_or_else(|error| panic!("measure the grip surfaces: {error}"));
    write_grip_surfaces(out_dir, &surfaces);
}

/// Writes the measured grip surfaces as the Rust expression that builds
/// them. `{:?}` writes each float in the shortest form that reads back
/// exactly.
fn write_grip_surfaces(
    out_dir: &Path,
    surfaces: &rowplay_viewmodel::replay::grip_surface::GripSurfaces,
) {
    use rowplay_core::replay::hand_grip::GripShape;
    let mut source = String::from(
        "// Generated by build.rs from the measured grip surfaces. Do not edit.\nGripSurfaces { grips: [\n",
    );
    for sport in &surfaces.grips {
        source.push_str("    [\n");
        for grip in sport {
            let shape = match &grip.surface.shape {
                GripShape::Cylinder => "GripShape::Cylinder".to_owned(),
                GripShape::Revolution(profile) => format!(
                    "GripShape::revolution(vec!{:?}).expect(\"two stations\")",
                    profile.into_iter().collect::<Vec<_>>()
                ),
                GripShape::Sections(sections) => {
                    let mut list = String::from("GripShape::sections(vec![");
                    for section in sections {
                        write!(
                            list,
                            "GripSection {{ axial: {:?}, edges: vec!{:?} }}, ",
                            section.axial, section.edges
                        )
                        .expect("format section");
                    }
                    list + "]).expect(\"two stations\")"
                }
            };
            writeln!(
                source,
                "        MeasuredGrip {{ surface: GripSurface {{ radius: {:?}, shape: {shape}, \
                 thumb_end_axial: {:?} }}, roundness: {:?}, radii: {:?}, extent: {:?}, drawn: {:?} }},",
                grip.surface.radius,
                grip.surface.thumb_end_axial,
                grip.roundness,
                grip.radii,
                grip.extent,
                grip.drawn
            )
            .expect("format grip");
        }
        source.push_str("    ],\n");
    }
    source.push_str("] }\n");
    std::fs::write(out_dir.join("replay_grip_surfaces.rs"), source)
        .expect("write replay_grip_surfaces.rs");
}

/// Converts the vendored packs with Qt's `balsam` into QML components and
/// bundles them (plus their meshes) as a generated module
/// `RowPlay.ReplayAssets` inside a third binary resource.
///
/// `balsam`'s components name every node (`objectName`) and every Joint of
/// the athlete's skin with its glTF bone names, which is what makes
/// both the runtime material walk (role by node name) and Phase 5b posing
/// possible at all; a `RuntimeLoader` scene exposes none of that to QML.
/// Balsam also collapses each pack into its neutral placeholder material and
/// drops the `replayAsset*` extras — harmless, because roles are re-applied
/// from the validated JSON map at runtime (docs/qt-bridges-notes.md).
fn build_replay_balsam(manifest_dir: &Path, out_dir: &Path, rcc: &Path) {
    println!("cargo::rerun-if-env-changed=ROWPLAY_BALSAM");
    let balsam = find_tool("ROWPLAY_BALSAM", "balsam");
    watch_tool(&balsam);
    println!("cargo::rerun-if-env-changed=ROWPLAY_INSTANCER");
    let instancer = find_tool("ROWPLAY_INSTANCER", "instancer");
    watch_tool(&instancer);
    let assets = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");

    // (source GLB, generated component, module subdirectory, exported type)
    const PACKS: [(&str, &str, &str, &str); 17] = [
        ("authored/buoy.glb", "Buoy.qml", "buoy", "CourseBuoy"),
        (
            "authored/rowing-shell.glb",
            "Rowing_shell.qml",
            "rowing",
            "RowingRig",
        ),
        (
            "authored/ski-pole.glb",
            "Ski_pole.qml",
            "ski-pole",
            "SkiPole",
        ),
        ("rowplay-rigs-v3.glb", "Rowplay_rigs_v3.qml", "rigs", "Rigs"),
        (
            "authored/rowplay-athlete.glb",
            "Rowplay_athlete.qml",
            "athlete",
            "Athlete",
        ),
        (
            "venues/rowplay-venue-rower-low.glb",
            "Rowplay_venue_rower_low.qml",
            "venues/rower-low",
            "VenueRowerLow",
        ),
        (
            "venues/rowplay-venue-rower-medium.glb",
            "Rowplay_venue_rower_medium.qml",
            "venues/rower-medium",
            "VenueRowerMedium",
        ),
        (
            "venues/rowplay-venue-rower-high.glb",
            "Rowplay_venue_rower_high.qml",
            "venues/rower-high",
            "VenueRowerHigh",
        ),
        (
            "venues/rowplay-venue-rower-ultra.glb",
            "Rowplay_venue_rower_ultra.qml",
            "venues/rower-ultra",
            "VenueRowerUltra",
        ),
        (
            "venues/rowplay-venue-skierg-low.glb",
            "Rowplay_venue_skierg_low.qml",
            "venues/skierg-low",
            "VenueSkiLow",
        ),
        (
            "venues/rowplay-venue-skierg-medium.glb",
            "Rowplay_venue_skierg_medium.qml",
            "venues/skierg-medium",
            "VenueSkiMedium",
        ),
        (
            "venues/rowplay-venue-skierg-high.glb",
            "Rowplay_venue_skierg_high.qml",
            "venues/skierg-high",
            "VenueSkiHigh",
        ),
        (
            "venues/rowplay-venue-skierg-ultra.glb",
            "Rowplay_venue_skierg_ultra.qml",
            "venues/skierg-ultra",
            "VenueSkiUltra",
        ),
        (
            "venues/rowplay-venue-bike-low.glb",
            "Rowplay_venue_bike_low.qml",
            "venues/bike-low",
            "VenueBikeLow",
        ),
        (
            "venues/rowplay-venue-bike-medium.glb",
            "Rowplay_venue_bike_medium.qml",
            "venues/bike-medium",
            "VenueBikeMedium",
        ),
        (
            "venues/rowplay-venue-bike-high.glb",
            "Rowplay_venue_bike_high.qml",
            "venues/bike-high",
            "VenueBikeHigh",
        ),
        (
            "venues/rowplay-venue-bike-ultra.glb",
            "Rowplay_venue_bike_ultra.qml",
            "venues/bike-ultra",
            "VenueBikeUltra",
        ),
    ];

    let module_root = out_dir.join("replay-balsam");
    let _ = std::fs::remove_dir_all(&module_root);
    std::fs::create_dir_all(&module_root).expect("create replay-balsam dir");

    // Files land in OUT_DIR/replay-balsam/… but the module must sit at
    // /qt/qml/RowPlay/ReplayAssets/… for the import URI to resolve, so every
    // entry carries an alias with the module-relative resource path.
    let mut qmldir = String::from("module RowPlay.ReplayAssets\n");
    let mut qrc_entries = Vec::new();
    for (source, component, subdir, exported) in PACKS {
        let pack_out = module_root.join(subdir);
        std::fs::create_dir_all(&pack_out).expect("create balsam pack dir");
        // The athlete carries the SkiErg's reference strokes as glTF
        // animations, which Rust samples to pose it (ADR 0022). Converted,
        // they would become auto-running `Timeline`s (plus `.qad` keyframe
        // files) that fight the posing, so the animation component is
        // stripped at conversion time, for every pack.
        //
        // balsam is a QGuiApplication: with no display it dies initialising
        // the default platform plugin (xcb on a headless CI builder) before
        // converting anything. Conversion never needs a real window, so pin
        // the offscreen plugin — it ships with every Qt build.
        let mut command = Command::new(&balsam);
        // The athlete's meshes get automatic levels of detail: it is drawn
        // three times (itself, the ghost and the rowing water's reflection),
        // each skinned and morphed in the vertex shader, at a few hundred
        // pixels. The scene sets how soon they apply (ReplayScene.qml).
        if exported == "Athlete" {
            command.arg("--generateMeshLevelsOfDetail");
        }
        let status = command
            .env("QT_QPA_PLATFORM", "offscreen")
            .arg("--removeComponentAnimations")
            .arg("-o")
            .arg(&pack_out)
            .arg(assets.join(source))
            .status()
            .unwrap_or_else(|error| panic!("run balsam on {source}: {error}"));
        assert!(status.success(), "balsam failed on {source}");
        let generated = pack_out.join(component);
        assert!(
            generated.is_file(),
            "balsam produced no {component} for {source}"
        );
        if exported == "Athlete" {
            bind_athlete_materials(&generated);
        }
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{subdir}/{component}\">replay-balsam/{subdir}/{component}</file>"
        ));
        let registered = if exported.starts_with("Venue") {
            wrap_venue(
                &assets,
                source,
                subdir,
                component,
                exported,
                &module_root,
                &mut qrc_entries,
            )
        } else {
            component.to_owned()
        };
        writeln!(qmldir, "{exported} 1.0 {subdir}/{registered}").expect("format qmldir");
        let meshes = pack_out.join("meshes");
        if meshes.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&meshes)
                .expect("read meshes dir")
                .map(|entry| entry.expect("mesh entry").path())
                .collect();
            files.sort();
            for file in files {
                let name = file.file_name().expect("mesh name").to_string_lossy();
                qrc_entries.push(format!(
                    "        <file alias=\"RowPlay/ReplayAssets/{subdir}/meshes/{name}\">replay-balsam/{subdir}/meshes/{name}</file>"
                ));
            }
        }
    }
    // The course buoys: one instanced Model, `RowingCourse.qml`.
    let tables = Tables {
        instancer: &instancer,
        source: assets.join("authored").join("instances"),
        out: module_root.join("instances"),
        converted: std::cell::RefCell::default(),
    };
    std::fs::create_dir_all(&tables.out).expect("create instances dir");
    tables.convert("course", &mut qrc_entries);
    build_environment(
        &balsam,
        &tables,
        &assets,
        &module_root,
        &mut qmldir,
        &mut qrc_entries,
    );
    build_dressing(
        &balsam,
        &tables,
        &assets,
        &module_root,
        &mut qmldir,
        &mut qrc_entries,
    );
    build_hull_sections(&assets, &module_root, &mut qmldir, &mut qrc_entries);
    tables.check_all_converted();
    std::fs::write(module_root.join("qmldir"), qmldir).expect("write ReplayAssets qmldir");
    qrc_entries.insert(
        0,
        "        <file alias=\"RowPlay/ReplayAssets/qmldir\">replay-balsam/qmldir</file>"
            .to_owned(),
    );

    // rcc resolves <file> paths relative to the .qrc location, so the
    // generated resource lives next to the balsam output in OUT_DIR.
    let qrc = out_dir.join("rowplay_replay.qrc");
    std::fs::write(
        &qrc,
        format!(
            "<!DOCTYPE RCC>\n<RCC version=\"1.0\">\n    <qresource prefix=\"/qt/qml\">\n{}\n    </qresource>\n</RCC>\n",
            qrc_entries.join("\n")
        ),
    )
    .expect("write rowplay_replay.qrc");
    rcc_binary(rcc, &qrc, &out_dir.join("rowplay_replay.rcc"));
}

/// Phase 6b: a venue variant's walk data, as a QML component that extends
/// the balsam component of its GLB (`<exported>.qml`, beside it), which the
/// module registers in its place.
///
/// The vendored contract is checked against the GLB first
/// (`rowplay_viewmodel::replay::venue::validate_venue`). balsam's materials
/// carry each light colour, metalness, roughness, alpha, lighting and
/// culling; the component adds what balsam cannot, per material: the light
/// and dark colours the scene switches between, the vertex colours and the
/// tier's texture bindings. Each instance group becomes a Qt instance table
/// (`instances/<n>.xml`), read by a `FileInstancing` of the component. Its
/// tints are the instances' colours; a table's colour cannot exceed 1, so a
/// tinted group's tints are divided by its largest channel and its own
/// material's colours multiplied by it, in linear light. Nothing of the venue
/// passes through Rust at runtime.
fn wrap_venue(
    assets: &Path,
    glb: &str,
    subdir: &str,
    component: &str,
    exported: &str,
    module_root: &Path,
    qrc_entries: &mut Vec<String>,
) -> String {
    use serde_json::Value;
    let stem = glb
        .strip_prefix("venues/")
        .and_then(|name| name.strip_suffix(".glb"))
        .expect("a venue GLB");
    let contract_path = assets.join("venues").join(format!("{stem}.json"));
    println!("cargo::rerun-if-changed={}", contract_path.display());
    let contract_text = std::fs::read_to_string(&contract_path)
        .unwrap_or_else(|error| panic!("read {}: {error}", contract_path.display()));
    let glb_bytes =
        std::fs::read(assets.join(glb)).unwrap_or_else(|error| panic!("read {glb}: {error}"));
    let package = rowplay_viewmodel::replay::venue::validate_venue(&glb_bytes, &contract_text)
        .unwrap_or_else(|error| panic!("vendored venue {stem} fails its contract: {error}"));
    let contract: Value = serde_json::from_str(&contract_text).expect("validated above");
    // The GLB's JSON chunk, for the materials of each node's mesh.
    let length = u32::from_le_bytes(glb_bytes[12..16].try_into().expect("four bytes")) as usize;
    let gltf: Value = serde_json::from_slice(&glb_bytes[20..20 + length]).expect("validated above");
    let nodes = gltf["nodes"].as_array().expect("nodes");
    let materials_of = |node: &Value| -> Vec<String> {
        let Some(mesh) = node["mesh"].as_u64() else {
            return Vec::new();
        };
        gltf["meshes"][mesh as usize]["primitives"]
            .as_array()
            .expect("primitives")
            .iter()
            .map(|primitive| {
                let material = primitive["material"].as_u64().expect("a material") as usize;
                gltf["materials"][material]["name"]
                    .as_str()
                    .expect("a named material")
                    .to_owned()
            })
            .collect()
    };

    let out = module_root.join(subdir);
    std::fs::create_dir_all(out.join("instances")).expect("create venue instances dir");
    let mut tint_scales = std::collections::HashMap::new();
    let mut groups = String::new();
    let mut tables = String::new();
    let instancing = contract["instancing"].as_object().expect("instancing");
    for (index, (group, instances)) in instancing.iter().enumerate() {
        let instances = instances.as_array().expect("an instance list");
        let numbers = |value: &Value| -> Vec<f64> {
            value
                .as_array()
                .expect("a vector")
                .iter()
                .map(|number| number.as_f64().expect("a number"))
                .collect()
        };
        let tinted = instances.iter().filter(|i| i.get("c").is_some()).count();
        assert!(
            tinted == 0 || tinted == instances.len(),
            "{stem}: group {group} tints only some instances"
        );
        let scale = instances
            .iter()
            .filter_map(|instance| instance.get("c"))
            .flat_map(&numbers)
            .fold(0.0, f64::max);
        let mut xml =
            String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<InstanceTable>\n");
        for instance in instances {
            let (position, rotation, size) = (
                numbers(&instance["p"]),
                numbers(&instance["q"]),
                numbers(&instance["s"]),
            );
            // The contract writes each component to five decimals, and Qt's
            // rotation matrix scales by the quaternion's length.
            let length = rotation.iter().map(|v| v * v).sum::<f64>().sqrt();
            let [x, y, z, w] = [0, 1, 2, 3].map(|i| rotation[i] / length);
            write!(
                xml,
                "<Instance position=\"{} {} {}\" quaternion=\"{x} {y} {z} {w}\" scale=\"{} {} {}\"",
                position[0], position[1], position[2], size[0], size[1], size[2]
            )
            .expect("format instance");
            if let Some(tint) = instance.get("c") {
                let channels = numbers(tint).into_iter().map(|channel| channel / scale);
                write!(xml, " color=\"{}\"", srgb_hex(channels)).expect("format tint");
            }
            xml.push_str("/>\n");
        }
        xml.push_str("</InstanceTable>\n");
        std::fs::write(out.join("instances").join(format!("{index}.xml")), xml)
            .expect("write venue instance table");
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{subdir}/instances/{index}.xml\">replay-balsam/{subdir}/instances/{index}.xml</file>"
        ));
        if tinted > 0 {
            let node = nodes
                .iter()
                .find(|node| node["name"] == group.as_str())
                .expect("validated group");
            for material in materials_of(node) {
                let users = nodes
                    .iter()
                    .filter(|other| materials_of(other).contains(&material))
                    .count();
                assert_eq!(users, 1, "{stem}: tinted group {group} shares {material}");
                tint_scales.insert(material, scale);
            }
        }
        writeln!(
            groups,
            "        {group:?}: {{ instancing: group{index}, instances: {} }},",
            instances.len()
        )
        .expect("format group");
        writeln!(
            tables,
            "    FileInstancing {{ id: group{index}; source: \"instances/{index}.xml\" }}"
        )
        .expect("format table");
    }

    let mut materials = String::new();
    for (name, spec) in contract["materials"].as_object().expect("materials") {
        let colour = |which: &str| {
            let hex = spec["color"][which].as_str().expect("a colour");
            match tint_scales.get(name) {
                Some(scale) => srgb_hex((1..7).step_by(2).map(|at| {
                    let channel = u8::from_str_radix(&hex[at..at + 2], 16).expect("a hex colour");
                    linear(f64::from(channel) / 255.0) * scale
                })),
                None => hex.to_owned(),
            }
        };
        let mut fields = vec![
            format!("light: \"{}\"", colour("light")),
            format!("dark: \"{}\"", colour("dark")),
        ];
        if spec["vertexColors"] == true {
            fields.push("vertexColors: true".to_owned());
        }
        let textures = spec["textures"].as_object().cloned().unwrap_or_default();
        if !textures.is_empty() {
            // The environments resource holds `environments/<family>/<file>`
            // and `procedural/<file>` (build_environments_resource).
            let sources = textures.iter().map(|(slot, texture)| {
                let (source, file) = match texture["kind"].as_str() {
                    Some("set") => {
                        let path = texture["path"]
                            .as_str()
                            .and_then(|path| path.strip_prefix("/replay-assets/"));
                        (path, path.map(|path| assets.join(path)))
                    }
                    Some("procedural") => {
                        let png = texture["png"].as_str();
                        (png, png.map(|png| assets.join("venues").join(png)))
                    }
                    _ => (None, None),
                };
                let (Some(source), Some(file)) = (source, file) else {
                    panic!("{stem}: material {name} binds {texture}");
                };
                assert!(
                    file.is_file(),
                    "{stem}: material {name} binds {}, which is missing",
                    file.display()
                );
                format!("{slot}: \"qrc:/qt/qml/RowPlay/Environments/{source}\"")
            });
            fields.push(format!(
                "textures: {{ {} }}",
                sources.collect::<Vec<_>>().join(", ")
            ));
        }
        if textures.contains_key("normalMap") {
            fields.push(format!("normalStrength: {}", spec["normalScale"][0]));
        }
        writeln!(materials, "        {name:?}: {{ {} }},", fields.join(", "))
            .expect("format material");
    }

    let base = component.strip_suffix(".qml").expect("a QML component");
    let file = format!("{exported}.qml");
    std::fs::write(
        out.join(&file),
        format!(
            "// SPDX-License-Identifier: GPL-3.0-or-later\n\
             // Generated by build.rs from venues/{stem}.glb and .json. Do not edit.\n\
             import QtQuick\nimport QtQuick3D\n\n{base} {{\n\
             \x20   readonly property int venueNodes: {}\n\
             \x20   // Each material's colours and the tier's texture bindings.\n\
             \x20   readonly property var venueMaterials: ({{\n{materials}    }})\n\
             \x20   // Each instanced archetype's table and instance count.\n\
             \x20   readonly property var venueGroups: ({{\n{groups}    }})\n{tables}}}\n",
            package.nodes.len()
        ),
    )
    .expect("write venue component");
    qrc_entries.push(format!(
        "        <file alias=\"RowPlay/ReplayAssets/{subdir}/{file}\">replay-balsam/{subdir}/{file}</file>"
    ));
    file
}

/// An sRGB colour's channel in linear light.
fn linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// `#rrggbb` for three channels in linear light, none above 1.
fn srgb_hex(channels: impl Iterator<Item = f64>) -> String {
    let mut hex = String::from("#");
    for channel in channels {
        assert!(channel <= 1.0 + 1e-9, "a colour channel above 1: {channel}");
        let encoded = if channel <= 0.003_130_8 {
            channel * 12.92
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        };
        write!(
            hex,
            "{:02x}",
            (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
        )
        .expect("format channel");
    }
    hex
}

/// Expose the athlete's corrective shapes as `correctives`, the list of
/// morph targets the scene sets a weight on, in the frame's order (ADR
/// 0025). Returns the property's declaration.
///
/// balsam writes one `MorphTarget` per shape per primitive and lists them
/// all on the model, a primitive after another. Qt Quick 3D reads only the
/// first of that list, as many as the mesh has shapes, and entry *i* moves
/// shape *i* on every primitive (measured: weights on the other copies draw
/// the same pixels as no weight). So the list's first copy of each shape is
/// kept and the rest are removed. An athlete without shapes gets an empty
/// list.
///
/// The order comes from the model's list, never from the declarations:
/// balsam sorts its resources with an unstable `std::sort` that leaves morph
/// targets equal (Qt 6.11.2, `qssgqmlutilities.cpp`), so libstdc++ and
/// libc++ declare them in different orders.
fn bind_corrective_shapes(qml: &mut String) -> String {
    use rowplay_viewmodel::replay::frame::CORRECTIVE_NAMES;
    const LIST: &str = "morphTargets: [";
    const NONE: &str = "    readonly property list<MorphTarget> correctives: []\n";
    let Some(open) = qml.find(LIST) else {
        assert!(!qml.contains("MorphTarget {"), "morph targets on no model");
        return NONE.to_owned();
    };
    let body = open + LIST.len();
    let close = body + qml[body..].find(']').expect("morph target list end");
    let listed: Vec<String> = qml[body..close]
        .split(',')
        .map(|id| id.trim().to_owned())
        .collect();
    assert_eq!(qml.matches(LIST).count(), 1);
    assert!(
        listed.len() >= CORRECTIVE_NAMES.len(),
        "the athlete lists {} corrective shapes",
        listed.len()
    );
    let (kept, copies) = listed.split_at(CORRECTIVE_NAMES.len());
    qml.replace_range(
        body..close,
        &format!(
            "\n                {}\n            ",
            kept.join(",\n                ")
        ),
    );
    let declaration = |qml: &str, id: &str| {
        let marker = format!("    MorphTarget {{\n        id: {id}\n");
        assert_eq!(qml.matches(&marker).count(), 1, "morph target {id}");
        let start = qml.find(&marker).expect("counted above");
        let end = start
            + qml[start..]
                .find("    }\n")
                .expect("morph target block end")
            + 6;
        start..end
    };
    for (id, name) in kept.iter().zip(CORRECTIVE_NAMES) {
        let block = &qml[declaration(qml, id)];
        assert!(
            block.contains(&format!("objectName: \"{name}\""))
                && block.contains("attributes: MorphTarget.Position\n"),
            "morph target {id} is not the position shape {name}"
        );
    }
    // A later primitive's copy: drop its declaration.
    for id in copies {
        let range = declaration(qml, id);
        qml.replace_range(range, "");
    }
    assert_eq!(qml.matches("MorphTarget {").count(), kept.len());
    format!(
        "    readonly property list<MorphTarget> correctives: [{}]\n",
        kept.join(", ")
    )
}

/// `PrincipledMaterial.specularAmount` of the athlete's skin (Qt's default
/// is 1).
const SKIN_SPECULAR: f64 = 0.5;

/// The id of the QML object whose members are the lines of `object` indented
/// by `indent` spaces. A binding names another object by its id, and balsam
/// chooses the ids, so they are read from its output and never assumed.
#[must_use]
fn qml_object_id(object: &str, indent: usize) -> &str {
    let prefix = format!("{}id: ", " ".repeat(indent));
    let mut ids = object.lines().filter_map(|line| line.strip_prefix(&prefix));
    let id = ids.next().expect("the object has an id");
    assert!(ids.next().is_none(), "one id per object");
    id
}

/// Draw each outfit region with a role's material (ADR 0026). balsam writes
/// a material for the region's glTF material; it is removed, and the
/// region's entry in the model's `materials` becomes the material of the
/// role `OutfitRegion::role` gives for the root's `sport`. So a region has
/// that role's colour, PBR values and ghost opacity, and the eight role
/// materials stay the athlete's only materials.
fn bind_outfit_regions(qml: &mut String, root: &str, material_of: &[(&str, String)]) {
    use rowplay_core::models::Sport;
    use rowplay_viewmodel::replay::outfit::OUTFIT_REGIONS;
    for region in OUTFIT_REGIONS {
        let name = format!("        objectName: \"{}\"\n", region.as_id());
        assert_eq!(qml.matches(&name).count(), 1, "region {}", region.as_id());
        let named = qml.find(&name).expect("counted above");
        let start = qml[..named]
            .rfind("    PrincipledMaterial {\n")
            .expect("a material block");
        let end = start + qml[start..].find("    }\n").expect("material block end") + 6;
        assert!(named < end, "{} names a material", region.as_id());
        let id = qml_object_id(&qml[start..end], 8).to_owned();
        qml.replace_range(start..end, "");
        let worn = Sport::ALL.map(|sport| {
            let role = region.role(sport).as_id();
            let (_, material) = material_of
                .iter()
                .find(|(of, _)| *of == role)
                .expect("an outfit region takes an athlete role");
            material.as_str()
        });
        // What is left of the id is its entry in the model's materials.
        let entry = |last: &str| format!("                {id}{last}\n");
        let last = if qml.contains(&entry(",")) { "," } else { "" };
        assert_eq!(
            qml.matches(&id).count(),
            1,
            "region {} is used once",
            region.as_id()
        );
        assert!(qml.contains(&entry(last)), "region {}", region.as_id());
        *qml = qml.replace(
            &entry(last),
            &format!(
                "                [{}][{root}.sport]{last}\n",
                worn.join(", ")
            ),
        );
    }
}

/// Bind the athlete's eight material roles declaratively, and draw each
/// outfit region with the material of the role it has in the sport (ADR
/// 0026). The PBR values
/// stay the reviewed asset's; the scene supplies the colours from its
/// palette (so the athlete follows the light and dark schemes) and the
/// ghost's opacity, through properties on the generated component. No
/// runtime walk looks the materials up.
///
/// A material is found by its `objectName`, which balsam copies from the
/// glTF material's name. The properties go on the document's root object,
/// which is balsam's own wrapper around the glTF scene and has no glTF name.
fn bind_athlete_materials(path: &Path) {
    let mut qml = std::fs::read_to_string(path).expect("read generated athlete");
    let roots = qml
        .lines()
        .filter(|line| line.ends_with('{') && !line.starts_with(' '))
        .collect::<Vec<_>>();
    assert_eq!(roots, ["Node {"], "the athlete's root object");
    let root = qml_object_id(&qml, 4).to_owned();
    let mut properties = String::from(
        "    property bool ghost: false\n    // The sport's index in `Sport::ALL`: it chooses the outfit.\n    required property int sport\n",
    );
    use rowplay_viewmodel::replay::{athlete::MATERIAL_ROLES, materials::MaterialRole};
    let mut material_of = Vec::with_capacity(MATERIAL_ROLES.len());
    for role in MATERIAL_ROLES.map(MaterialRole::as_id) {
        let suffix = role.strip_prefix("athlete-").expect("an athlete role");
        let property = if suffix == "face-detail" {
            "faceDetail"
        } else {
            suffix
        };
        let name = format!("        objectName: \"{role}\"\n");
        assert_eq!(qml.matches(&name).count(), 1, "material {role}");
        let named = qml.find(&name).expect("counted above");
        let start = qml[..named]
            .rfind("    PrincipledMaterial {\n")
            .expect("a material block");
        let end = start + qml[start..].find("    }\n").expect("material block end") + 6;
        assert!(named < end, "{role} names a material");
        let original = &qml[start..end];
        let material = qml_object_id(original, 8).to_owned();
        assert!(
            !original.contains("Texture"),
            "the athlete has an unreviewed map"
        );
        let mut block = original
            .lines()
            .map(|line| {
                if line.trim_start().starts_with("baseColor:") {
                    format!("        baseColor: {root}.{property}Color")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        block.push('\n');
        // The skin's specular is halved: at Qt's default the faceted face
        // shows waxy streaks. glTF's core material has no such factor, and
        // the athlete may use no extension, so it is set here.
        if suffix == "skin" {
            assert!(!block.contains("specularAmount"));
            block = block.replace(
                "        objectName:",
                &format!("        specularAmount: {SKIN_SPECULAR}\n        objectName:"),
            );
            assert!(block.contains("specularAmount"));
        }
        // The ghost draws its shorts and trim translucent (the web's
        // `materialSpecs.ghostOpacity`), its body opaque.
        if matches!(suffix, "shorts" | "trim") {
            block = block.replace(
                "alphaMode: PrincipledMaterial.Opaque",
                &format!(
                    "alphaMode: {root}.ghost ? PrincipledMaterial.Blend : PrincipledMaterial.Opaque"
                ),
            );
            block = block.replace(
                "        objectName:",
                &format!("        opacity: {root}.ghost ? 0.45 : 1.0\n        objectName:"),
            );
        }
        qml.replace_range(start..end, &block);
        material_of.push((role, material.clone()));
        writeln!(
            properties,
            "    required property color {property}Color\n    readonly property Material {property}Material: {material}"
        )
        .expect("format material property");
    }
    bind_outfit_regions(&mut qml, &root, &material_of);
    assert_eq!(qml.matches("PrincipledMaterial {").count(), 8);
    properties.push_str(&bind_corrective_shapes(&mut qml));
    let id = format!("\n    id: {root}\n");
    assert_eq!(qml.matches(&id).count(), 1);
    qml = qml.replacen(&id, &format!("{id}{properties}"), 1);
    std::fs::write(
        path,
        format!("// SPDX-License-Identifier: GPL-3.0-or-later\n{qml}"),
    )
    .expect("write athlete material bindings");
}

/// The authored instance tables (`assets/replay/authored/instances/`), which
/// the Blender exporters write in Qt's XML format: each is converted with
/// Qt's `instancer` tool into the binary table `FileInstancing` reads, and
/// bundled at `RowPlay/ReplayAssets/instances/<name>.bin`.
struct Tables<'a> {
    instancer: &'a Path,
    source: PathBuf,
    out: PathBuf,
    converted: std::cell::RefCell<Vec<String>>,
}

impl Tables<'_> {
    /// Converts one table and returns its text.
    fn convert(&self, name: &str, qrc_entries: &mut Vec<String>) -> String {
        let xml = self.source.join(format!("{name}.xml"));
        println!("cargo::rerun-if-changed={}", xml.display());
        let text = std::fs::read_to_string(&xml)
            .unwrap_or_else(|error| panic!("read {}: {error}", xml.display()));
        let instances = text.matches("<Instance ").count();
        assert!(
            instances > 0,
            "authored/instances/{name}.xml places nothing"
        );
        let binary = self.out.join(format!("{name}.bin"));
        let output = Command::new(self.instancer)
            .env("QT_QPA_PLATFORM", "offscreen")
            .arg(&xml)
            .arg(&binary)
            .output()
            .unwrap_or_else(|error| panic!("run instancer on {name}.xml: {error}"));
        assert!(
            output.status.success() && binary.is_file(),
            "instancer failed on authored/instances/{name}.xml: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        // The binary's header (`QtIR`, version, stride, offset, count):
        // instancer reports an unreadable table only on its output.
        let bytes = std::fs::read(&binary).expect("read converted instance table");
        let count = bytes
            .get(16..20)
            .map(|field| u32::from_le_bytes(field.try_into().expect("four bytes")));
        assert!(
            bytes.starts_with(b"QtIR") && count == u32::try_from(instances).ok(),
            "instancer converted authored/instances/{name}.xml to {count:?} instances, not {instances}"
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/instances/{name}.bin\">replay-balsam/instances/{name}.bin</file>"
        ));
        self.converted.borrow_mut().push(format!("{name}.xml"));
        text
    }

    /// Every table in the directory is one the scene draws.
    fn check_all_converted(&self) {
        println!("cargo::rerun-if-changed={}", self.source.display());
        let mut found: Vec<String> = std::fs::read_dir(&self.source)
            .expect("read authored/instances")
            .map(|entry| {
                entry
                    .expect("instance table entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        found.sort();
        let mut converted = self.converted.borrow().clone();
        converted.sort();
        assert_eq!(
            found, converted,
            "authored/instances holds a table the scene does not draw, or lacks one it does"
        );
    }

    /// Converts a tiered table and returns the instances each tier draws.
    fn convert_tiered(&self, name: &str, qrc_entries: &mut Vec<String>) -> [usize; 4] {
        let text = self.convert(name, qrc_entries);
        rowplay_viewmodel::replay::instance_table::tier_counts(&text)
            .unwrap_or_else(|error| panic!("authored/instances/{name}.xml: {error}"))
    }
}

/// Blender Phase 3: the rowing environment, exported from its reviewed source
/// file (`authored/rowing-environment.blend`) by
/// `tools/blender/export_environment.py`.
///
/// balsam converts `authored/rowing-environment.glb` for its meshes only: the
/// component it writes carries placeholder materials and is not registered.
/// `rowplay_viewmodel::replay::environment::validate_environment` checks the
/// GLB first, since only its meshes reach the scene. A generated
/// `EnvironmentScene.qml` declares the Models: the terrain, the far bank, the
/// woodland, and one instanced Model per vegetation variant whose
/// `FileInstancing` reads `instances/vegetation-<variant>.bin`. Each table is
/// sorted by tier, so each tier's instances are a prefix of it and
/// `instanceCountOverride` selects the prefix: a tier change uploads nothing.
/// The far bank's tree line is drawn the same way from
/// `instances/impostor-<variant>.bin` (`tools/blender/impostors.py`): one
/// instanced Model per card, each Qt's unit `#Rectangle` with that card's
/// material, whose rows carry the card's size as their scale.
/// The scene passes the materials in; no runtime walk touches the
/// environment.
fn build_environment(
    balsam: &Path,
    tables: &Tables,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    // (mesh, material property, receives the key light's shadow): the land
    // parts, then the vegetation variants. The terrain takes over the web
    // venue's banks, which the web flags as receivers (venue_shadow_flags),
    // so the retained finish tower still shadows the quay at High and Ultra;
    // nothing here casts, as the web's trees and horizon do not.
    const LAND: [(&str, &str, bool); 3] = [
        ("terrain", "land", true),
        ("far-bank", "far", false),
        ("woodland", "canopy", false),
    ];
    const VARIANTS: [(&str, &str); 6] = [
        ("tree-broadleaf-a", "canopy"),
        ("tree-broadleaf-b", "canopy"),
        ("tree-conifer", "canopy"),
        ("tree-poplar", "canopy"),
        ("shrub", "canopy"),
        ("reeds", "reeds"),
    ];
    const PREFIX: &str = rowplay_viewmodel::replay::environment::ENVIRONMENT_PREFIX;
    let mesh_file = |name: &str| balsam_mesh_file(&format!("{PREFIX}{name}"));

    let glb = assets.join("authored").join("rowing-environment.glb");
    println!("cargo::rerun-if-changed={}", glb.display());
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    rowplay_viewmodel::replay::environment::validate_environment(&bytes).unwrap_or_else(|error| {
        panic!(
            "authored/rowing-environment.glb fails its contract: {error}; \
             re-export it with `cargo xtask blender environment`"
        )
    });
    // The validator holds the land parts and variants the GLB must carry;
    // the lists above add each one's material and shadow flag.
    assert_eq!(
        LAND.map(|(name, _, _)| name),
        rowplay_viewmodel::replay::environment::ENVIRONMENT_LAND
    );
    assert_eq!(
        VARIANTS.map(|(name, _)| name),
        rowplay_viewmodel::replay::environment::ENVIRONMENT_VARIANTS
    );

    let out = module_root.join("environment");
    std::fs::create_dir_all(&out).expect("create environment dir");
    let status = Command::new(balsam)
        .env("QT_QPA_PLATFORM", "offscreen")
        .arg("--removeComponentAnimations")
        .arg("-o")
        .arg(&out)
        .arg(&glb)
        .status()
        .unwrap_or_else(|error| panic!("run balsam on the environment: {error}"));
    assert!(
        status.success(),
        "balsam failed on authored/rowing-environment.glb"
    );
    for name in LAND
        .iter()
        .map(|(name, _, _)| *name)
        .chain(VARIANTS.iter().map(|(name, _)| *name))
    {
        let file = mesh_file(name);
        assert!(
            out.join("meshes").join(&file).is_file(),
            "balsam wrote no meshes/{file} for {PREFIX}{name}; its mesh naming changed"
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/environment/meshes/{file}\">replay-balsam/environment/meshes/{file}</file>"
        ));
    }

    let mut qml = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/rowing-environment.glb and\n\
         // its instance tables (Blender Phase 3). Do not edit.\n\
         import QtQuick3D\n\n\
         Node {\n    id: environment\n    required property int tier\n\
         \x20   required property Material land\n    required property Material far\n\
         \x20   required property Material canopy\n    required property Material reeds\n\
         \x20   // One per far-bank card, in ENVIRONMENT_CARDS' order.\n\
         \x20   required property list<Material> cards\n\
         \x20   readonly property int tierIndex: Math.max(0, Math.min(3, tier))\n",
    );
    for (name, material, receives) in LAND {
        writeln!(
            qml,
            "    Model {{\n        objectName: \"{PREFIX}{name}\"\n        source: \"environment/meshes/{}\"\n\
             \x20       materials: [environment.{material}]\n        castsShadows: false\n        receivesShadows: {receives}\n    }}",
            mesh_file(name)
        )
        .expect("format land model");
    }
    for (index, (name, material)) in VARIANTS.iter().enumerate() {
        let table = format!("vegetation-{name}");
        let counts = tables.convert_tiered(&table, qrc_entries);
        assert!(
            counts[0] > 0,
            "{name} has no Low instance: an empty instance table is not drawn"
        );
        writeln!(
            qml,
            "    Model {{\n        id: variant{index}\n        objectName: \"{PREFIX}{name}\"\n\
             \x20       source: \"environment/meshes/{}\"\n        materials: [environment.{material}]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: variant{index}.tierCounts[environment.tierIndex]\n\
             \x20       }}\n    }}",
            mesh_file(name),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format vegetation model");
    }
    for (index, name) in rowplay_viewmodel::replay::environment::ENVIRONMENT_CARDS
        .iter()
        .enumerate()
    {
        let table = format!("impostor-{name}");
        let counts = tables.convert_tiered(&table, qrc_entries);
        assert!(
            counts[0] > 0,
            "the {name} card has no Low instance: an empty instance table is not drawn"
        );
        writeln!(
            qml,
            "    Model {{\n        id: card{index}\n        objectName: \"{PREFIX}impostor-{name}\"\n\
             \x20       source: \"#Rectangle\"\n        materials: [environment.cards[{index}]]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: card{index}.tierCounts[environment.tierIndex]\n\
             \x20       }}\n    }}",
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format card model");
    }
    qml.push_str("}\n");
    std::fs::write(module_root.join("EnvironmentScene.qml"), qml).expect("write environment scene");
    qmldir.push_str("EnvironmentScene 1.0 EnvironmentScene.qml\n");
    qrc_entries.push(
        "        <file alias=\"RowPlay/ReplayAssets/EnvironmentScene.qml\">replay-balsam/EnvironmentScene.qml</file>"
            .to_owned(),
    );
}

/// The hull's section law as a QML singleton, `RowingHullSections`, read
/// from the shell's hull node (`rowing_shell::HullSections`, written by
/// `shell.py`): the water's opening (`RowingWater.qml`, `rowing-water.frag`)
/// cuts the surface to the hull's width in the hull's own frame, so its
/// constants are the GLB's, never copied by hand. `{:?}` writes each float
/// in the shortest form that reads back exactly.
fn build_hull_sections(
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    let glb = assets.join("authored").join("rowing-shell.glb");
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    let law = rowplay_viewmodel::replay::rowing_shell::HullSections::read(&bytes)
        .unwrap_or_else(|error| panic!("the rowing shell's hull carries no section law: {error}"));
    let [c0, c1, c2, c3, c4, c5] = law.beam;
    let qml = format!(
        "// SPDX-License-Identifier: GPL-3.0-or-later
         // Generated by build.rs from authored/rowing-shell.glb's hull node
         // (replayHullSections, shell.py hull_sections). Do not edit.
         pragma Singleton
import QtQuick

         QtObject {{
             // The cockpit's end walls along the hull (m, z toward the stern).
             readonly property vector2d span: Qt.vector2d({:?}, {:?})
             // The half-beam at the sheer, a polynomial in the span's normalised
             // station: powers 0-3, then 4-5.
             readonly property vector4d beamLow: Qt.vector4d({c0:?}, {c1:?}, {c2:?}, {c3:?})
             readonly property vector2d beamHigh: Qt.vector2d({c4:?}, {c5:?})
             // Under the water: the waterline's share of the half-beam, the draft,
             // the bottom's superellipse exponent, and the hull's skin (m).
             readonly property vector4d below: Qt.vector4d({:?}, {:?}, {:?}, {:?})
             // Over the water: the sheer's height (m) and the topsides' flare exponent.
             readonly property vector2d above: Qt.vector2d({:?}, {:?})
         }}
",
        law.span[0],
        law.span[1],
        law.waterline_share,
        law.draft,
        law.fullness,
        law.skin,
        law.topside,
        law.flare,
    );
    std::fs::write(module_root.join("RowingHullSections.qml"), qml)
        .expect("write RowingHullSections.qml");
    qmldir.push_str("singleton RowingHullSections 1.0 RowingHullSections.qml\n");
    qrc_entries.push(
        "        <file alias=\"RowPlay/ReplayAssets/RowingHullSections.qml\">replay-balsam/RowingHullSections.qml</file>"
            .to_owned(),
    );
}

/// balsam's mesh file name for a glTF mesh: lower case, every other
/// character an underscore, then `_mesh.mesh` (the buoy's `Sphere` became
/// `sphere_mesh.mesh`). Checked on the files balsam wrote.
fn balsam_mesh_file(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("{stem}_mesh.mesh")
}

/// Blender Phase 4: the rowing course dressing, exported from its reviewed
/// source file (`authored/rowing-dressing.blend`) by
/// `tools/blender/export_dressing.py`.
///
/// balsam converts `authored/rowing-dressing.glb` for its meshes only, as
/// for the environment. `rowplay_viewmodel::replay::dressing::validate_dressing`
/// checks the GLB and reads its extras first: each mesh's primitives are
/// split by material class, in the order its extras list, and the generated
/// `DressingScene.qml` passes one material per primitive. Every structure is
/// one Model, modelled where it stands, with the shadow roles its node's
/// extras give; every furniture variant is one instanced Model whose
/// `FileInstancing` reads `instances/dressing-<variant>.bin`, sorted by tier
/// so `instanceCountOverride` selects a prefix, as the vegetation does. No
/// runtime walk touches the dressing.
fn build_dressing(
    balsam: &Path,
    tables: &Tables,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    const PREFIX: &str = rowplay_viewmodel::replay::dressing::DRESSING_PREFIX;

    let glb = assets.join("authored").join("rowing-dressing.glb");
    println!("cargo::rerun-if-changed={}", glb.display());
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    let dressing =
        rowplay_viewmodel::replay::dressing::validate_dressing(&bytes).unwrap_or_else(|error| {
            panic!(
                "authored/rowing-dressing.glb fails its contract: {error}; \
                 re-export it with `cargo xtask blender dressing`"
            )
        });

    let out = module_root.join("dressing");
    std::fs::create_dir_all(&out).expect("create dressing dir");
    let status = Command::new(balsam)
        .env("QT_QPA_PLATFORM", "offscreen")
        .arg("--removeComponentAnimations")
        .arg("-o")
        .arg(&out)
        .arg(&glb)
        .status()
        .unwrap_or_else(|error| panic!("run balsam on the dressing: {error}"));
    assert!(
        status.success(),
        "balsam failed on authored/rowing-dressing.glb"
    );
    for mesh in dressing.structures.iter().chain(&dressing.variants) {
        let file = balsam_mesh_file(&format!("{PREFIX}{}", mesh.name));
        assert!(
            out.join("meshes").join(&file).is_file(),
            "balsam wrote no meshes/{file} for {PREFIX}{}; its mesh naming changed",
            mesh.name
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/dressing/meshes/{file}\">replay-balsam/dressing/meshes/{file}</file>"
        ));
    }
    // One material per primitive, in the exporter's class order.
    let materials = |classes: &[String]| -> String {
        classes
            .iter()
            .map(|class| format!("dressing.{class}Material"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let mut qml = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/rowing-dressing.glb and\n\
         // its instance tables (Blender Phase 4). Do not edit.\n\
         import QtQuick3D\n\n\
         Node {\n    id: dressing\n    required property int tier\n",
    );
    for class in rowplay_viewmodel::replay::dressing::DRESSING_CLASSES {
        writeln!(qml, "    required property Material {class}Material").expect("format class");
    }
    qml.push_str("    readonly property int tierIndex: Math.max(0, Math.min(3, tier))\n");
    for structure in &dressing.structures {
        writeln!(
            qml,
            "    Model {{\n        objectName: \"{PREFIX}{}\"\n        source: \"dressing/meshes/{}\"\n\
             \x20       materials: [{}]\n        castsShadows: {}\n        receivesShadows: {}\n    }}",
            structure.name,
            balsam_mesh_file(&format!("{PREFIX}{}", structure.name)),
            materials(&structure.classes),
            structure.casts,
            structure.receives
        )
        .expect("format structure model");
    }
    for (index, variant) in dressing.variants.iter().enumerate() {
        let table = format!("dressing-{}", variant.name);
        let counts = tables.convert_tiered(&table, qrc_entries);
        // Furniture may be absent at a tier (Low keeps the finish buoys and
        // little else): a variant with no instance at the tier is hidden by
        // a binding rather than drawn with no instances.
        writeln!(
            qml,
            "    Model {{\n        id: furniture{index}\n        objectName: \"{PREFIX}{}\"\n\
             \x20       source: \"dressing/meshes/{}\"\n        materials: [{}]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       visible: furniture{index}.tierCounts[dressing.tierIndex] > 0\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: furniture{index}.tierCounts[dressing.tierIndex]\n\
             \x20       }}\n    }}",
            variant.name,
            balsam_mesh_file(&format!("{PREFIX}{}", variant.name)),
            materials(&variant.classes),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format furniture model");
    }
    qml.push_str("}\n");
    std::fs::write(module_root.join("DressingScene.qml"), qml).expect("write dressing scene");
    qmldir.push_str("DressingScene 1.0 DressingScene.qml\n");
    qrc_entries.push(
        "        <file alias=\"RowPlay/ReplayAssets/DressingScene.qml\">replay-balsam/DressingScene.qml</file>"
            .to_owned(),
    );
}

fn main() {
    println!("cargo::rerun-if-env-changed=QMAKE");
    println!("cargo::rerun-if-env-changed=ROWPLAY_RCC");
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let qrc = manifest_dir
        .join("..")
        .join("..")
        .join("qml")
        .join("rowplay.qrc");
    let qrc = qrc.canonicalize().unwrap_or(qrc);
    println!("cargo::rerun-if-changed={}", qrc.display());

    let rcc = find_rcc();
    watch_tool(&rcc);
    let listed = Command::new(&rcc)
        .arg("--list")
        .arg(&qrc)
        .output()
        .expect("run rcc --list");
    assert!(
        listed.status.success(),
        "rcc --list failed: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    for line in String::from_utf8_lossy(&listed.stdout).lines() {
        let path = Path::new(line.trim());
        if !path.as_os_str().is_empty() {
            println!("cargo::rerun-if-changed={}", path.display());
        }
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    emit_apple_rpaths();
    rcc_binary(&rcc, &qrc, &out_dir.join("rowplay.rcc"));
    build_i18n_resources(&rcc, &out_dir);
    build_replay_balsam(&manifest_dir, &out_dir, &rcc);
    build_replay_asset_meta(&manifest_dir, &out_dir);
    build_environments_resource(&manifest_dir, &rcc, &out_dir);
}

/// Bundles the venue surface textures — the Poly Haven set derivatives and
/// the bake's procedural maps — as a fourth binary resource under
/// `/qt/qml/RowPlay/Environments/…`, mirroring the `assets/replay` layout
/// the venue components' texture URLs point at (Phase 6b). Not a QML
/// module: plain resources the scene's `Texture { source }` bindings load.
fn build_environments_resource(manifest_dir: &Path, rcc: &Path, out_dir: &Path) {
    let replay = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");
    let mut entries = Vec::new();
    // Two layouts: `environments/<family>/<file>` and `procedural/<file>`.
    for (dir, alias_prefix) in [
        (replay.join("environments"), "environments"),
        (replay.join("venues").join("procedural"), "procedural"),
        (replay.join("authored"), "authored"),
    ] {
        // The directory too, for files another branch adds (see i18n).
        // Cargo compares the newest mtime found anywhere under a directory,
        // so this also covers the files inside each `<family>/`.
        println!("cargo::rerun-if-changed={}", dir.display());
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("read {}: {error}", dir.display()))
            .map(|entry| entry.expect("environments entry").path())
            .collect();
        paths.sort();
        for path in paths {
            if alias_prefix == "authored"
                && !matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("ktx" | "png")
                )
            {
                continue;
            }
            if path.is_dir() {
                let name = path.file_name().expect("dir name").to_string_lossy();
                let mut sub: Vec<PathBuf> = std::fs::read_dir(&path)
                    .expect("read set dir")
                    .map(|entry| entry.expect("set entry").path())
                    .filter(|sub| sub.is_file())
                    .collect();
                sub.sort();
                for file in sub {
                    let file_name = file.file_name().expect("file name").to_string_lossy();
                    println!("cargo::rerun-if-changed={}", file.display());
                    entries.push(format!(
                        "        <file alias=\"{alias_prefix}/{name}/{file_name}\">{}</file>",
                        file.display()
                    ));
                }
            } else {
                let name = path.file_name().expect("file name").to_string_lossy();
                println!("cargo::rerun-if-changed={}", path.display());
                entries.push(format!(
                    "        <file alias=\"{alias_prefix}/{name}\">{}</file>",
                    path.display()
                ));
            }
        }
    }
    assert!(
        entries.len() >= 39 + 4,
        "expected the 39 environment maps plus the procedural PNGs, found {}",
        entries.len()
    );
    // Absolute <file> paths need no qrc-relative resolution; rcc accepts them.
    let qrc = out_dir.join("rowplay_environments.qrc");
    std::fs::write(
        &qrc,
        format!(
            "<!DOCTYPE RCC>\n<RCC version=\"1.0\">\n    <qresource prefix=\"/qt/qml/RowPlay/Environments\">\n{}\n    </qresource>\n</RCC>\n",
            entries.join("\n")
        ),
    )
    .expect("write rowplay_environments.qrc");
    rcc_binary(rcc, &qrc, &out_dir.join("rowplay_environments.rcc"));
}

/// Apple targets: link the Qt frameworks with run-path search entries.
///
/// `qtbridge-runtime` links the frameworks by `@rpath` but emits no
/// `LC_RPATH` (docs/qt-bridges-notes.md #10), so every binary aborted before
/// `main` unless `DYLD_FALLBACK_FRAMEWORK_PATH` pointed at the Qt install.
/// Two entries cover both lives of the binary: the Qt install's `lib/` for
/// `cargo run` / `cargo test` from the tree, and `@executable_path/../
/// Frameworks` for the `.app` bundle, where `macdeployqt` copies the
/// frameworks (Phase 9, `tools/package/macos.sh`). Bins and the crate's own
/// test harness get them; the integration tests link no Qt.
fn emit_apple_rpaths() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "macos" {
        return;
    }
    let Some(qt_libs) = qmake_query("QT_INSTALL_LIBS") else {
        panic!("rowplay-app: qmake -query QT_INSTALL_LIBS returned nothing on macOS");
    };
    for rpath in [
        qt_libs.display().to_string(),
        "@executable_path/../Frameworks".to_owned(),
    ] {
        println!("cargo::rustc-link-arg-bins=-Wl,-rpath,{rpath}");
        println!("cargo::rustc-link-arg-tests=-Wl,-rpath,{rpath}");
    }
}
