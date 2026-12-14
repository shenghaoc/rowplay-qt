// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds the binary Qt resources with `rcc --binary`: the QML files
//! (`qml/rowplay.qrc`), the translations, the replay assets and the venue
//! textures. `qtbridge::qresource::register_bytes` registers them. The
//! script generates no C++. Refer to docs/qt-bridges-notes.md.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use strum::VariantArray as _;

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

/// Finds a Qt tool in the qmake install directories.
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

/// Starts this script again when a Qt tool or an embedded Qt file changes.
/// A path that does not exist starts the script on each build.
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

/// Returns the directory of `qtbase_<lang>.qm`: `ROWPLAY_QT_TRANSLATIONS`,
/// or `QT_INSTALL_TRANSLATIONS` from qmake.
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

/// Compiles each `i18n/rowplay_<lang>.ts` into `qml_<lang>.qm` at
/// `:/qt/qml/RowPlay/i18n/`, where `QQmlApplicationEngine` finds it.
///
/// Each catalogue includes its row of `macos_app_menu::APP_MENU` and
/// depends on Qt's `qtbase_<lang>.qm` in the same directory. A catalogue
/// does not load without its dependency (qtbase v6.11.2
/// `QTranslatorPrivate::do_load`), thus a missing Qt catalogue stops the
/// build.
fn build_i18n_resources(rcc: &Path, out_dir: &Path) {
    println!("cargo::rerun-if-env-changed=ROWPLAY_LRELEASE");
    let i18n_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("i18n");
    let i18n_dir = i18n_dir.canonicalize().unwrap_or(i18n_dir);
    // Watch the directory also, for a new catalogue.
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

    // rcc resolves <file> paths from the directory of the .qrc file.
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

/// Examines the replay assets on the bytes that `balsam` converts: the V3
/// rig pack, the shell, the pole and the athlete. A defect stops the build.
///
/// The build writes the grip surfaces as a Rust table
/// (`replay_grip_surfaces.rs`), because their measurement is too slow for
/// start-up (approximately 110 ms).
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
    // The shell and sculls replace the rowing geometry of the V3 pack. They
    // must have its names, roles and composite rules.
    let shell = read("authored/rowing-shell.glb");
    rowplay_viewmodel::replay::rowing_shell::validate_rowing_shell(&shell, &library)
        .unwrap_or_else(|error| panic!("authored rowing shell fails the V3 contract: {error}"));
    // The pole replaces the pole leaves of the V3 pack. Its tip, strap and
    // basket must agree with the solver.
    let pole = read("authored/ski-pole.glb");
    rowplay_viewmodel::replay::ski_pole::validate_ski_pole(&pole, &library)
        .unwrap_or_else(|error| panic!("authored ski pole fails its contract: {error}"));
    // The track bicycle. Its markers give the pose of the athlete.
    let bike = read("authored/bike.glb");
    rowplay_viewmodel::replay::bike::validate_bike(&bike)
        .unwrap_or_else(|error| panic!("authored bike fails its contract: {error}"));
    let athlete =
        rowplay_viewmodel::replay::athlete::read_athlete(&read("authored/rowplay-athlete.glb"))
            .unwrap_or_else(|error| panic!("the athlete GLB is refused: {error}"));

    // The grip surfaces, measured on the handle, the SkiErg grip and the
    // BikeErg drops in the closure frame of each hand.
    let meshes = rowplay_viewmodel::replay::grip_surface::GripMeshes::read(&shell, &pole, &bike)
        .unwrap_or_else(|error| panic!("read the grip meshes: {error}"));
    let surfaces =
        rowplay_viewmodel::replay::grip_surface::GripSurfaces::measure(&athlete, &meshes)
            .unwrap_or_else(|error| panic!("measure the grip surfaces: {error}"));
    write_grip_surfaces(out_dir, &surfaces);
}

/// Writes the grip surfaces as a Rust expression. `{:?}` writes each float
/// in the shortest form that reads back exactly.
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
    writeln!(source, "], bike: {:?} }}", surfaces.bike).expect("format the bike fit");
    std::fs::write(out_dir.join("replay_grip_surfaces.rs"), source)
        .expect("write replay_grip_surfaces.rs");
}

/// Converts the asset packs with `balsam` into the QML module
/// `RowPlay.ReplayAssets` in a binary resource.
///
/// The `balsam` components keep the node names and the bone names, which
/// the material roles and the pose use. `balsam` removes the materials and
/// the `replayAsset*` extras. The scene applies the roles from the JSON map
/// (docs/qt-bridges-notes.md).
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
    const PACKS: [(&str, &str, &str, &str); 14] = [
        ("authored/bike.glb", "Bike.qml", "bike", "BikeRig"),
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

    // The import URI resolves only at /qt/qml/RowPlay/ReplayAssets/, thus
    // each entry has an alias with that path.
    let mut qmldir = String::from("module RowPlay.ReplayAssets\n");
    let mut qrc_entries = Vec::new();
    // The venue variants: the GLB, the module subdirectory, the balsam
    // component and its node count as balsam wrote it.
    let mut venues: Vec<(&str, &str, PathBuf, usize)> = Vec::new();
    for (source, component, subdir, exported) in PACKS {
        let pack_out = module_root.join(subdir);
        std::fs::create_dir_all(&pack_out).expect("create balsam pack dir");
        // Remove the animations. Rust samples the reference strokes of the
        // athlete (ADR 0022), and a converted `Timeline` opposes the pose.
        //
        // balsam is a QGuiApplication and stops without a display, thus
        // use the offscreen plugin.
        let mut command = Command::new(&balsam);
        // The meshes of the athlete get automatic levels of detail. The scene
        // draws the athlete three times (the athlete, the ghost and the
        // reflection), each skinned and morphed in the vertex shader, at a few
        // hundred pixels. ReplayScene.qml sets the distance where they apply.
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
        // The shadow roles and the athlete's level-of-detail bias, which the
        // scene sets on each instance (ReplayScene.qml).
        let roles = rowplay_viewmodel::replay::venue_qml::ModelRoles {
            shadows: matches!(exported, "Athlete" | "Rigs" | "RowingRig" | "BikeRig"),
            lod_bias: exported == "Athlete",
        };
        if roles.shadows || roles.lod_bias {
            let qml = std::fs::read_to_string(&generated).expect("read generated component");
            let bound = rowplay_viewmodel::replay::venue_qml::bind_model_roles(&qml, roles)
                .unwrap_or_else(|error| panic!("{source}: {error}"));
            std::fs::write(&generated, bound).expect("write generated component");
        }
        if exported == "Athlete" {
            bind_athlete_materials(&generated);
        }
        if exported.starts_with("Venue") {
            venues.push((
                source,
                subdir,
                generated.clone(),
                count_venue_nodes(&generated),
            ));
        }
        // The hall probe of the BikeErg (`ReplayScene.qml`, ADR 0016). The
        // venue takes its light from the probe and is in its cube. The
        // athlete and the equipment take the light, but they move, thus the
        // cube that the probe renders one time must not contain them. With no
        // probe (RowErg, SkiErg) the two properties have no effect.
        if exported.starts_with("VenueBike") {
            set_model_reflections(&generated, true, true);
            // Ultra is the last BikeErg pack, thus Medium and High exist.
            if exported == "VenueBikeUltra" {
                for tier in ["medium", "high"] {
                    let dir = module_root.join(format!("venues/bike-{tier}"));
                    let component = format!("Rowplay_venue_bike_{tier}.qml");
                    use_ultra_emitters(&dir, &component, &generated);
                }
            }
        } else if matches!(exported, "Athlete" | "Rigs" | "BikeRig") {
            set_model_reflections(&generated, true, false);
        }
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{subdir}/{component}\">replay-balsam/{subdir}/{component}</file>"
        ));
        writeln!(qmldir, "{exported} 1.0 {subdir}/{component}").expect("format qmldir");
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
    // After the loop: Medium and High of the BikeErg have the light sources
    // of Ultra only when the Ultra pack exists (`use_ultra_emitters`).
    for (source, subdir, generated, balsam_nodes) in &venues {
        style_venue(
            &assets,
            source,
            subdir,
            generated,
            *balsam_nodes,
            &module_root,
            &mut qrc_entries,
        );
    }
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
    for pack in &DRESSING_PACKS {
        build_dressing(
            pack,
            &balsam,
            &tables,
            &assets,
            &module_root,
            &mut qmldir,
            &mut qrc_entries,
        );
    }
    build_hull_sections(&assets, &module_root, &mut qmldir, &mut qrc_entries);
    build_bike_course(&balsam, &tables, &module_root, &mut qrc_entries);
    build_ski_course(&balsam, &tables, &module_root, &mut qrc_entries);
    build_ski_environment(
        &balsam,
        &tables,
        &assets,
        &module_root,
        &mut qmldir,
        &mut qrc_entries,
    );
    tables.check_all_converted();
    std::fs::write(module_root.join("qmldir"), qmldir).expect("write ReplayAssets qmldir");
    qrc_entries.insert(
        0,
        "        <file alias=\"RowPlay/ReplayAssets/qmldir\">replay-balsam/qmldir</file>"
            .to_owned(),
    );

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

/// Writes the facts of a venue variant into the balsam component of its
/// GLB (`venue_qml::style_venue`): the shadow roles and the height changes
/// of the meshes, and for each material the light and dark colours, the
/// vertex colours, the texture bindings of the tier and, in the BikeErg
/// hall, the roughness of the tier and the emission of a light source.
/// Each instance group becomes a Qt instance table for a `FileInstancing`.
/// The scene sets nothing on the variant but the scheme, the bench's
/// casters and the tier's normal maps.
///
/// `balsam_nodes` is the node count of the component as balsam wrote it,
/// which must be that of the contract. The component can have other nodes
/// now (`use_ultra_emitters`).
///
/// A table colour cannot be more than 1. Thus the build divides the tints
/// of a group by its largest channel and multiplies the colours of its
/// material by that channel, in linear light.
fn style_venue(
    assets: &Path,
    glb: &str,
    subdir: &str,
    generated: &Path,
    balsam_nodes: usize,
    module_root: &Path,
    qrc_entries: &mut Vec<String>,
) {
    use rowplay_viewmodel::replay::{venue_qml, venue_runtime};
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
    // The balsam component has each node of the contract and nothing more.
    assert_eq!(
        balsam_nodes,
        package.nodes.len(),
        "{stem}: the nodes of the balsam component and of the contract"
    );
    let fog = |key: &str| {
        contract["environment"][key]
            .as_f64()
            .unwrap_or_else(|| panic!("{stem}: environment.{key} is not a number"))
    };
    let mut facts = venue_qml::VenueFacts {
        nodes: count_venue_nodes(generated),
        fog: (fog("fogNear"), fog("fogFar")),
        hall_box: package.hall_box,
        ..venue_qml::VenueFacts::default()
    };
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
            // Qt's rotation matrix scales by the length of the quaternion, and
            // the contract rounds each component to five decimals.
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
        facts.groups.push(venue_qml::VenueGroup {
            name: group.clone(),
            table: format!("instances/{index}.xml"),
            instances: instances.len(),
        });
    }

    // The emission of the lamps and the skylights of the BikeErg hall, as a
    // multiple of the colour (`rowplay_viewmodel::replay::hall`).
    let emissions = [
        (HALL_LAMP, rowplay_viewmodel::replay::hall::lamp_emission()),
        (
            HALL_SKYLIGHT,
            rowplay_viewmodel::replay::hall::SKYLIGHT_EMISSION,
        ),
    ];
    // The BikeErg hall: a colour map multiplies the base colour, thus a
    // material with its map at High and Ultra is darker than the same
    // material without it at Low and Medium. A Qt colour cannot be more than
    // 1, thus the textured tiers cannot take the albedo of the others.
    // Instead, at a tier without the map, the colour is multiplied by the
    // mean colour of the map of Ultra. Thus each tier has the same mean
    // albedo.
    // The same for the roughness: at a tier without the roughness map of
    // Ultra, the roughness is multiplied by the mean of that map.
    let ultra_textures: serde_json::Map<String, Value> = if stem.starts_with("rowplay-venue-bike-")
    {
        let path = assets.join("venues").join("rowplay-venue-bike-ultra.json");
        println!("cargo::rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let ultra: Value = serde_json::from_str(&text).expect("the Ultra contract is JSON");
        ultra["materials"]
            .as_object()
            .expect("materials")
            .iter()
            .filter(|(_, spec)| spec["textures"].is_object())
            .map(|(name, spec)| (name.clone(), spec["textures"].clone()))
            .collect()
    } else {
        serde_json::Map::new()
    };
    for (name, spec) in contract["materials"].as_object().expect("materials") {
        // The path of a set map of Ultra that this tier does not bind.
        let ultra_only = |slot: &str| {
            ultra_textures
                .get(name)
                .map(|textures| &textures[slot])
                .filter(|map| map["kind"] == "set" && spec["textures"][slot].is_null())
                .and_then(|map| map["path"].as_str())
                .and_then(|path| path.strip_prefix("/replay-assets/"))
                .map(|path| assets.join(path))
        };
        let map_mean = ultra_only("map").map(|path| mean_colour(&path));
        let roughness_mean = ultra_only("roughnessMap").map(|path| mean_channel(&path));
        let colour = |which: &str| {
            let hex = spec["color"][which].as_str().expect("a colour");
            let scale = [0, 1, 2].map(|channel| {
                tint_scales.get(name).copied().unwrap_or(1.0)
                    * map_mean.map_or(1.0, |mean| mean[channel])
            });
            if scale == [1.0; 3] {
                return hex.to_owned();
            }
            srgb_hex((0..3).map(|channel| {
                let at = 1 + 2 * channel;
                let value = u8::from_str_radix(&hex[at..at + 2], 16).expect("a hex colour");
                linear(f64::from(value) / 255.0) * scale[channel]
            }))
        };
        // Four decimals, the precision of the values that the scene set.
        let rounded = |value: f64| (value * 1e4).round() / 1e4;
        let mut material = venue_qml::VenueMaterial {
            light: colour("light"),
            dark: colour("dark"),
            vertex_colors: spec["vertexColors"] == true,
            roughness: roughness_mean
                .map(|mean| rounded(spec["roughness"].as_f64().expect("a roughness") * mean)),
            emission: emissions
                .iter()
                .find(|(source, _)| source == name)
                .map(|(_, emission)| rounded(*emission)),
            ..venue_qml::VenueMaterial::default()
        };
        let textures = spec["textures"].as_object().cloned().unwrap_or_default();
        for (slot, texture) in &textures {
            {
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
                material.textures.push((
                    slot.clone(),
                    format!("qrc:/qt/qml/RowPlay/Environments/{source}"),
                ));
            }
        }
        if textures.contains_key("normalMap") {
            material.normal_strength =
                Some(spec["normalScale"][0].as_f64().expect("a normal scale"));
        }
        facts.materials.insert(name.clone(), material);
    }

    let qml = std::fs::read_to_string(generated).expect("read generated venue");
    let styled = venue_qml::style_venue(&qml, &facts, venue_runtime::venue_offset_y)
        .unwrap_or_else(|error| panic!("venue {stem}: {error}"));
    std::fs::write(generated, styled).expect("write venue component");
}

/// Returns the mean of the first channel of a data image (a roughness map),
/// as Qt reads it: without an sRGB decode.
fn mean_channel(path: &Path) -> f64 {
    println!("cargo::rerun-if-changed={}", path.display());
    let image = image::open(path)
        .unwrap_or_else(|error| panic!("decode {}: {error}", path.display()))
        .to_rgb8();
    let sum: f64 = image
        .pixels()
        .map(|pixel| f64::from(pixel.0[0]) / 255.0)
        .sum();
    sum / f64::from(image.width() * image.height())
}

/// Returns the mean linear colour of an sRGB image.
fn mean_colour(path: &Path) -> [f64; 3] {
    println!("cargo::rerun-if-changed={}", path.display());
    let image = image::open(path)
        .unwrap_or_else(|error| panic!("decode {}: {error}", path.display()))
        .to_rgb8();
    let mut sum = [0.0; 3];
    for pixel in image.pixels() {
        for (total, channel) in sum.iter_mut().zip(pixel.0) {
            *total += linear(f64::from(channel) / 255.0);
        }
    }
    sum.map(|total| total / f64::from(image.width() * image.height()))
}

/// Converts an sRGB channel to linear light.
fn linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Returns `#rrggbb` for three linear channels of 1 or less.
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

/// Exposes the corrective shapes of the athlete as `correctives`, in the
/// order of the frame (ADR 0025), and returns the property declaration.
///
/// balsam lists one `MorphTarget` for each shape of each primitive. Qt
/// Quick 3D reads only the first entry for each shape, and that entry moves
/// the shape on all primitives. Thus the function keeps the first copies
/// and removes the others.
///
/// The order comes from the list of the model. balsam declares morph
/// targets in an order that changes with the C++ standard library (Qt
/// 6.11.2, `qssgqmlutilities.cpp`).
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

/// `PrincipledMaterial.specularAmount` of the skin. The Qt default of 1
/// shows streaks on the faceted face.
const SKIN_SPECULAR: f64 = 0.5;

/// Returns the id of the QML object whose member lines have an indent of
/// `indent` spaces. balsam selects the ids.
#[must_use]
fn qml_object_id(object: &str, indent: usize) -> &str {
    let prefix = format!("{}id: ", " ".repeat(indent));
    let mut ids = object.lines().filter_map(|line| line.strip_prefix(&prefix));
    let id = ids.next().expect("the object has an id");
    assert!(ids.next().is_none(), "one id per object");
    id
}

/// Returns the byte range of the one `PrincipledMaterial` block of the
/// generated QML whose `objectName` is `name`.
fn material_block(qml: &str, name: &str) -> (usize, usize) {
    let line = format!("        objectName: \"{name}\"\n");
    assert_eq!(qml.matches(&line).count(), 1, "material {name}");
    let named = qml.find(&line).expect("counted above");
    let start = qml[..named]
        .rfind("    PrincipledMaterial {\n")
        .expect("a material block");
    let end = start + qml[start..].find("    }\n").expect("material block end") + 6;
    assert!(named < end, "{name} names a material");
    (start, end)
}

/// Draws each outfit region with a role material (ADR 0026). This removes
/// the material that balsam writes for the region. The entry of the region
/// in the `materials` of the model becomes the material of the role that
/// `OutfitRegion::role` gives for the `sport` of the root.
fn bind_outfit_regions(qml: &mut String, root: &str, material_of: &[(&str, String)]) {
    use rowplay_core::models::Sport;
    use rowplay_viewmodel::replay::outfit::OutfitRegion;
    for &region in OutfitRegion::VARIANTS {
        let (start, end) = material_block(qml, <&str>::from(region));
        let id = qml_object_id(&qml[start..end], 8).to_owned();
        qml.replace_range(start..end, "");
        let worn: Vec<&str> = Sport::VARIANTS
            .iter()
            .map(|&sport| {
                let role = <&str>::from(region.role(sport));
                let (_, material) = material_of
                    .iter()
                    .find(|(of, _)| *of == role)
                    .expect("an outfit region takes an athlete role");
                material.as_str()
            })
            .collect();
        // The remaining use of the id is its entry in the materials of the model.
        let entry = |last: &str| format!("                {id}{last}\n");
        let last = if qml.contains(&entry(",")) { "," } else { "" };
        assert_eq!(
            qml.matches(&id).count(),
            1,
            "region {} is used once",
            <&str>::from(region)
        );
        assert!(
            qml.contains(&entry(last)),
            "region {}",
            <&str>::from(region)
        );
        *qml = qml.replace(
            &entry(last),
            &format!(
                "                [{}][{root}.sport]{last}\n",
                worn.join(", ")
            ),
        );
    }
}

/// The material of the glow panel of a lamp of the BikeErg hall.
const HALL_LAMP: &str = "environment:bike:hangar-light-glow";
/// The material of the skylights of the BikeErg hall.
const HALL_SKYLIGHT: &str = "environment:bike:skylight-material";

/// Returns the number of nodes of a balsam component below its root: its
/// `Node` and `Model` objects.
fn count_venue_nodes(component: &Path) -> usize {
    let text = std::fs::read_to_string(component)
        .unwrap_or_else(|error| panic!("read {}: {error}", component.display()));
    let nodes = text
        .lines()
        .filter(|line| matches!(line.trim(), "Node {" | "Model {"))
        .count();
    nodes.checked_sub(1).expect("a balsam component has a root")
}

/// The names of the light sources of the BikeErg hall
/// (`rowplay_viewmodel::replay::hall::EMITTER_NODES`).
const HALL_EMITTERS: [&str; 3] = rowplay_viewmodel::replay::hall::EMITTER_NODES;

/// One `Model` of a balsam component: its first line, its last line and
/// the kind of light source (an index of `HALL_EMITTERS`).
struct EmitterBlock {
    first: usize,
    last: usize,
    kind: usize,
}

/// Returns the `Model` blocks of the light sources in the lines of a
/// balsam component.
#[must_use]
fn emitter_blocks(lines: &[&str]) -> Vec<EmitterBlock> {
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim() != "Model {" {
            at += 1;
            continue;
        }
        let close = format!("{}}}", &line[..line.len() - line.trim_start().len()]);
        let last = (at..lines.len())
            .find(|&index| lines[index] == close)
            .expect("a Model block has an end");
        let kind = lines[at..last].iter().find_map(|inner| {
            let name = inner.trim().strip_prefix("objectName: \"")?;
            let name = name.strip_suffix('"')?;
            HALL_EMITTERS.iter().position(|prefix| {
                name.strip_prefix(prefix)
                    .is_some_and(|rest| rest.parse::<u32>().is_ok())
            })
        });
        if let Some(kind) = kind {
            blocks.push(EmitterBlock {
                first: at,
                last,
                kind,
            });
        }
        at = last + 1;
    }
    blocks
}

/// Gives a Medium or High BikeErg venue the lamps and the skylights of
/// Ultra, in place of its own (ADR 0016).
///
/// The bake has fewer lamps and skylights at Medium and High, at different
/// positions. Thus the light of the hall probe was different at each tier.
/// The function replaces the `Model` blocks of the light sources in the
/// balsam component of the tier with those of Ultra. Each block keeps the
/// mesh file of the tier, which must be the mesh of Ultra byte for byte.
/// The vendored files do not change.
fn use_ultra_emitters(tier_dir: &Path, component: &str, ultra: &Path) {
    let read = |path: &Path| {
        std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    };
    let source_of = |lines: &[&str], block: &EmitterBlock| -> (usize, String) {
        let at = (block.first..block.last)
            .find(|&index| lines[index].trim_start().starts_with("source: \""))
            .expect("a Model has a source");
        let file = lines[at]
            .trim()
            .trim_start_matches("source: \"")
            .trim_end_matches('"');
        (at, file.to_owned())
    };
    let ultra_dir = ultra.parent().expect("the Ultra pack directory");
    let ultra_text = read(ultra);
    let ultra_lines: Vec<&str> = ultra_text.lines().collect();
    let ultra_blocks = emitter_blocks(&ultra_lines);
    let tier_path = tier_dir.join(component);
    let tier_text = read(&tier_path);
    let tier_lines: Vec<&str> = tier_text.lines().collect();
    let tier_blocks = emitter_blocks(&tier_lines);

    // For each kind: the place of the first block of the tier and its mesh.
    let mut places = Vec::new();
    for (kind, prefix) in HALL_EMITTERS.iter().enumerate() {
        let own = tier_blocks
            .iter()
            .find(|block| block.kind == kind)
            .unwrap_or_else(|| panic!("{component} has no {prefix}"));
        let (_, mesh) = source_of(&tier_lines, own);
        let indent = tier_lines[own.first].len() - tier_lines[own.first].trim_start().len();
        places.push((own.first, mesh, indent));
    }
    let mut out: Vec<String> = Vec::new();
    for (at, line) in tier_lines.iter().enumerate() {
        if let Some(kind) = places.iter().position(|(first, _, _)| *first == at) {
            let (_, mesh, indent) = &places[kind];
            for block in ultra_blocks.iter().filter(|block| block.kind == kind) {
                let (source_at, ultra_mesh) = source_of(&ultra_lines, block);
                assert!(
                    std::fs::read(tier_dir.join(mesh)).expect("the mesh of the tier")
                        == std::fs::read(ultra_dir.join(&ultra_mesh)).expect("the mesh of Ultra"),
                    "{component}: the mesh of {} is not that of Ultra",
                    HALL_EMITTERS[kind]
                );
                let ultra_indent =
                    ultra_lines[block.first].len() - ultra_lines[block.first].trim_start().len();
                for (index, line) in ultra_lines
                    .iter()
                    .enumerate()
                    .take(block.last + 1)
                    .skip(block.first)
                {
                    let text = &line[ultra_indent..];
                    let pad = " ".repeat(*indent);
                    if index == source_at {
                        let inner = text.len() - text.trim_start().len();
                        out.push(format!("{pad}{}source: \"{mesh}\"", " ".repeat(inner)));
                    } else {
                        out.push(format!("{pad}{text}"));
                    }
                }
            }
        }
        if tier_blocks
            .iter()
            .any(|block| (block.first..=block.last).contains(&at))
        {
            continue;
        }
        out.push((*line).to_owned());
    }
    let count = |kind: usize| {
        ultra_blocks
            .iter()
            .filter(|block| block.kind == kind)
            .count()
    };
    assert_eq!(
        [count(0), count(1), count(2)],
        [14, 14, 4],
        "the light sources of the Ultra BikeErg venue"
    );
    std::fs::write(&tier_path, out.join("\n") + "\n")
        .unwrap_or_else(|error| panic!("write {}: {error}", tier_path.display()));
}

/// Writes `receivesReflections` and `castsReflections` into each `Model` of
/// a component that balsam generated. Qt's defaults are `false` and `true`.
/// A `ReflectionProbe` lights only a model that receives reflections, and
/// renders into its cube only a model that casts them.
fn set_model_reflections(path: &Path, receives: bool, casts: bool) {
    let qml = std::fs::read_to_string(path).expect("read generated component");
    let mut out = String::with_capacity(qml.len() + 4096);
    let mut models = 0;
    for line in qml.lines() {
        out.push_str(line);
        out.push('\n');
        if line.trim_start() == "Model {" {
            let indent = line.len() - line.trim_start().len() + 4;
            writeln!(out, "{:indent$}receivesReflections: {receives}", "").expect("format");
            writeln!(out, "{:indent$}castsReflections: {casts}", "").expect("format");
            models += 1;
        }
    }
    assert!(models > 0, "{}: no Model to set", path.display());
    assert!(
        !qml.contains("receivesReflections") && !qml.contains("castsReflections"),
        "{}: balsam already sets the reflection properties",
        path.display()
    );
    std::fs::write(path, out).expect("write generated component");
}

/// Binds the eight material roles of the athlete to properties of the
/// generated component, and draws each outfit region with the material of
/// its role in the sport (ADR 0026). The scene supplies the palette colours
/// and the opacity of the ghost. The PBR values stay those of the asset.
///
/// balsam copies the name of a glTF material to its `objectName`. The
/// properties go on the root object, which has no glTF name.
fn bind_athlete_materials(path: &Path) {
    let mut qml = std::fs::read_to_string(path).expect("read generated athlete");
    let roots = qml
        .lines()
        .filter(|line| line.ends_with('{') && !line.starts_with(' '))
        .collect::<Vec<_>>();
    assert_eq!(roots, ["Node {"], "the athlete's root object");
    let root = qml_object_id(&qml, 4).to_owned();
    let mut properties = String::from(
        "    property bool ghost: false\n    // The sport's index in `Sport::VARIANTS`: it chooses the outfit.\n    required property int sport\n",
    );
    use rowplay_viewmodel::replay::athlete::MATERIAL_ROLES;
    let mut material_of = Vec::with_capacity(MATERIAL_ROLES.len());
    for role in MATERIAL_ROLES.map(<&str>::from) {
        let suffix = role.strip_prefix("athlete-").expect("an athlete role");
        let property = if suffix == "face-detail" {
            "faceDetail"
        } else {
            suffix
        };
        let (start, end) = material_block(&qml, role);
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
        // The core glTF material has no specular factor, and the athlete
        // can use no extension.
        if suffix == "skin" {
            assert!(!block.contains("specularAmount"));
            block = block.replace(
                "        objectName:",
                &format!("        specularAmount: {SKIN_SPECULAR}\n        objectName:"),
            );
            assert!(block.contains("specularAmount"));
        }
        // The ghost draws its shorts and trim translucent.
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

/// The authored instance tables (`assets/replay/authored/instances/`), in
/// the XML format of Qt. Qt's `instancer` converts each into the binary
/// table that `FileInstancing` reads.
struct Tables<'a> {
    instancer: &'a Path,
    source: PathBuf,
    out: PathBuf,
    converted: std::cell::RefCell<Vec<String>>,
}

impl Tables<'_> {
    /// Converts one table and returns its text.
    fn convert(&self, name: &str, qrc_entries: &mut Vec<String>) -> String {
        let text = self.read(name);
        self.instance(
            name,
            &self.source.join(format!("{name}.xml")),
            &text,
            qrc_entries,
        );
        self.converted.borrow_mut().push(format!("{name}.xml"));
        text
    }

    fn read(&self, name: &str) -> String {
        let xml = self.source.join(format!("{name}.xml"));
        println!("cargo::rerun-if-changed={}", xml.display());
        std::fs::read_to_string(&xml)
            .unwrap_or_else(|error| panic!("read {}: {error}", xml.display()))
    }

    /// Divides one tiered table into `parts` tables, `{name}-{part}`, in the
    /// order of the source, and returns the tier counts of each part. A part
    /// with no instance has no table and no counts.
    /// `part_of` gets the ordinal and the line of each instance.
    fn convert_split(
        &self,
        name: &str,
        parts: usize,
        part_of: impl Fn(usize, &str) -> usize,
        qrc_entries: &mut Vec<String>,
    ) -> Vec<Option<[usize; 4]>> {
        let text = self.read(name);
        let mut bodies = vec![String::new(); parts];
        let mut ordinal = 0;
        let mut head = String::new();
        let mut tail = String::new();
        for line in text.lines() {
            if line.contains("<Instance ") {
                let body = &mut bodies[part_of(ordinal, line)];
                body.push_str(line);
                body.push('\n');
                ordinal += 1;
            } else if ordinal == 0 {
                head.push_str(line);
                head.push('\n');
            } else {
                tail.push_str(line);
                tail.push('\n');
            }
        }
        self.converted.borrow_mut().push(format!("{name}.xml"));
        bodies
            .into_iter()
            .enumerate()
            .map(|(part, body)| {
                if body.is_empty() {
                    return None;
                }
                let part_name = format!("{name}-{part}");
                let part_text = format!("{head}{body}{tail}");
                self.convert_generated(&part_name, &part_text, qrc_entries);
                Some(
                    rowplay_viewmodel::replay::instance_table::tier_counts(&part_text)
                        .unwrap_or_else(|error| panic!("{part_name}: {error}")),
                )
            })
            .collect()
    }

    /// Converts a table that the build script makes. It is not in
    /// `authored/instances`.
    fn convert_generated(&self, name: &str, text: &str, qrc_entries: &mut Vec<String>) {
        let xml = self.out.join(format!("{name}.xml"));
        std::fs::write(&xml, text).unwrap_or_else(|error| panic!("write {name}.xml: {error}"));
        self.instance(name, &xml, text, qrc_entries);
    }

    /// Runs `instancer` on one XML table and adds the binary to the module.
    fn instance(&self, name: &str, xml: &Path, text: &str, qrc_entries: &mut Vec<String>) {
        let instances = text.matches("<Instance ").count();
        assert!(instances > 0, "instances/{name}.xml places nothing");
        let binary = self.out.join(format!("{name}.bin"));
        let output = Command::new(self.instancer)
            .env("QT_QPA_PLATFORM", "offscreen")
            .arg(xml)
            .arg(&binary)
            .output()
            .unwrap_or_else(|error| panic!("run instancer on {name}.xml: {error}"));
        assert!(
            output.status.success() && binary.is_file(),
            "instancer failed on instances/{name}.xml: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        // instancer does not report a table that it cannot read, thus
        // examine the header (`QtIR`, version, stride, offset, count).
        let bytes = std::fs::read(&binary).expect("read converted instance table");
        let count = bytes
            .get(16..20)
            .map(|field| u32::from_le_bytes(field.try_into().expect("four bytes")));
        assert!(
            bytes.starts_with(b"QtIR") && count == u32::try_from(instances).ok(),
            "instancer converted instances/{name}.xml to {count:?} instances, not {instances}"
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/instances/{name}.bin\">replay-balsam/instances/{name}.bin</file>"
        ));
    }

    /// Makes sure that the scene draws each table.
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

    /// Converts a tiered table and returns the instance count of each tier.
    fn convert_tiered(&self, name: &str, qrc_entries: &mut Vec<String>) -> [usize; 4] {
        let text = self.convert(name, qrc_entries);
        rowplay_viewmodel::replay::instance_table::tier_counts(&text)
            .unwrap_or_else(|error| panic!("authored/instances/{name}.xml: {error}"))
    }
}

/// Builds `EnvironmentScene.qml` from `authored/rowing-environment.glb`
/// (`tools/blender/export_environment.py`).
///
/// balsam converts the GLB only for its meshes. The scene declares the
/// terrain, the far bank, the woodland, one instanced Model for each
/// vegetation variant and one for each card of the far tree line
/// (`tools/blender/impostors.py`). A card is a rectangle of
/// `authored/impostor-cards.glb` with the size of its image in metres, thus
/// the instance scale is one number.
///
/// Each instance table is in tier order, thus `instanceCountOverride`
/// selects the instances of a tier and a tier change uploads no data.
fn build_environment(
    balsam: &Path,
    tables: &Tables,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    // (mesh, material property, receives the shadow of the key light). The
    // terrain receives the shadow of the finish tower at High and Ultra.
    // Nothing here casts a shadow.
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

    let cards = assets.join("authored").join("impostor-cards.glb");
    println!("cargo::rerun-if-changed={}", cards.display());
    let bytes =
        std::fs::read(&cards).unwrap_or_else(|error| panic!("read {}: {error}", cards.display()));
    rowplay_viewmodel::replay::environment::validate_cards(&bytes).unwrap_or_else(|error| {
        panic!(
            "authored/impostor-cards.glb fails its contract: {error}; \
             write it again with `cargo xtask blender impostors`"
        )
    });
    let card_names: Vec<String> = rowplay_viewmodel::replay::environment::card_meshes(
        &rowplay_viewmodel::replay::environment::ENVIRONMENT_CARDS,
    )
    .iter()
    .map(|name| format!("{PREFIX}{name}"))
    .collect();
    build_course_meshes(
        balsam,
        module_root,
        "cards",
        &bytes,
        &card_names,
        qrc_entries,
    );

    let mut qml = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/rowing-environment.glb,\n\
         // authored/impostor-cards.glb and their instance tables. Do not edit.\n\
         import QtQuick3D\n\n\
         Node {\n    id: environment\n    required property int tier\n\
         \x20   required property Material land\n    required property Material far\n\
         \x20   required property Material canopy\n    required property Material reeds\n\
         \x20   // The morph weight of the wind pose of each reed group.\n\
         \x20   required property list<real> reedWind\n\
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
        if *name == "reeds" {
            write_reed_groups(&mut qml, tables, &table, &mesh_file(name), qrc_entries);
            continue;
        }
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
             \x20       source: \"cards/meshes/{}\"\n        materials: [environment.cards[{index}]]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: card{index}.tierCounts[environment.tierIndex]\n\
             \x20       }}\n    }}",
            balsam_mesh_file(&card_names[index]),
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

/// The wind direction of the reeds on the water plane (x, z).
const REED_WIND: [f64; 2] = [0.8, 0.6];

/// Writes the reeds as `REED_GROUPS.len()` instanced models with the `wind`
/// morph target, which bends a clump towards its local +x. A clump turns
/// with the yaw of its instance, thus a group holds the clumps that bend
/// downwind or upwind, and an upwind group has a negative weight. Each
/// group has its own weight (`reedWind`), thus the groups do not move in
/// lockstep. The groups keep the tier order of the table.
fn write_reed_groups(
    qml: &mut String,
    tables: &Tables,
    table: &str,
    mesh: &str,
    qrc_entries: &mut Vec<String>,
) {
    // (sign of the weight) for each group: two downwind, two upwind.
    const REED_GROUPS: [f64; 4] = [1.0, 1.0, -1.0, -1.0];
    const PREFIX: &str = rowplay_viewmodel::replay::environment::ENVIRONMENT_PREFIX;
    let seen = std::cell::Cell::new([0_usize; 2]);
    let counts = tables.convert_split(
        table,
        REED_GROUPS.len(),
        |_, line| {
            let yaw = line
                .split_once("eulerRotation=\"")
                .and_then(|(_, rest)| rest.split(['"', ' ']).nth(1))
                .and_then(|y| y.parse::<f64>().ok())
                .unwrap_or_else(|| panic!("{table}: no yaw in {line}"))
                .to_radians();
            // Qt turns the local +x to (cos yaw, 0, -sin yaw).
            let half = usize::from(yaw.cos() * REED_WIND[0] - yaw.sin() * REED_WIND[1] < 0.0);
            let mut halves = seen.get();
            let part = 2 * half + halves[half] % 2;
            halves[half] += 1;
            seen.set(halves);
            part
        },
        qrc_entries,
    );
    for (group, (sign, counts)) in REED_GROUPS.iter().zip(&counts).enumerate() {
        // A group with no instance has no table. A group with no instance
        // at a tier is not visible, because Qt does not draw an empty
        // instance table.
        let Some(counts) = counts else { continue };
        let weight = if *sign < 0.0 { "-" } else { "" };
        writeln!(
            qml,
            "    Model {{\n        id: reeds{group}\n        objectName: \"{PREFIX}reeds-{group}\"\n\
             \x20       source: \"environment/meshes/{mesh}\"\n        materials: [environment.reeds]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       morphTargets: [\n            MorphTarget {{\n\
             \x20               attributes: MorphTarget.Position | MorphTarget.Normal\n\
             \x20               weight: {weight}environment.reedWind[{group}]\n\
             \x20           }}\n        ]\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       visible: reeds{group}.tierCounts[environment.tierIndex] > 0\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}-{group}.bin\"\n\
             \x20           instanceCountOverride: reeds{group}.tierCounts[environment.tierIndex]\n\
             \x20       }}\n    }}",
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format reed group");
    }
}

/// Writes the section law of the hull as the QML singleton
/// `RowingHullSections`, from the hull node of the shell GLB
/// (`rowing_shell::HullSections`). The water (`RowingWater.qml`,
/// `rowing-water.frag`) uses it to cut its surface to the width of the hull.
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

/// The quality tiers by the names of their generated course files.
const COURSE_TIERS: [(&str, rowplay_core::replay::quality::RenderQuality); 4] = {
    use rowplay_core::replay::quality::RenderQuality;
    [
        ("low", RenderQuality::Low),
        ("medium", RenderQuality::Medium),
        ("high", RenderQuality::High),
        ("ultra", RenderQuality::Ultra),
    ]
};

/// Converts the meshes of one course GLB with balsam, for its meshes only, and
/// adds them to the module at `<course>/meshes/`.
fn build_course_meshes(
    balsam: &Path,
    module_root: &Path,
    course: &str,
    bytes: &[u8],
    names: &[String],
    qrc_entries: &mut Vec<String>,
) {
    let out = module_root.join(course);
    std::fs::create_dir_all(&out)
        .unwrap_or_else(|error| panic!("create the {course} dir: {error}"));
    let glb = out.join(format!("{course}.glb"));
    std::fs::write(&glb, bytes).unwrap_or_else(|error| panic!("write {course}.glb: {error}"));
    let status = Command::new(balsam)
        .env("QT_QPA_PLATFORM", "offscreen")
        .arg("-o")
        .arg(&out)
        .arg(&glb)
        .status()
        .unwrap_or_else(|error| panic!("run balsam on {course}.glb: {error}"));
    assert!(status.success(), "balsam failed on {course}.glb");
    for name in names {
        let file = balsam_mesh_file(name);
        assert!(
            out.join("meshes").join(&file).is_file(),
            "balsam wrote no meshes/{file} for {name}; its mesh naming changed"
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{course}/meshes/{file}\">replay-balsam/{course}/meshes/{file}</file>"
        ));
    }
}

/// Makes the BikeErg course layer (`BikeCourse.qml`). The module
/// `rowplay_viewmodel::replay::velodrome` makes the track mesh of each tier
/// and the lane dash in one GLB, and the lane dash table of each tier. The
/// tier resolver gives the ring segments and the dash count of each tier.
fn build_bike_course(
    balsam: &Path,
    tables: &Tables,
    module_root: &Path,
    qrc_entries: &mut Vec<String>,
) {
    use rowplay_viewmodel::replay::velodrome;

    let mut names = COURSE_TIERS
        .map(|(tier, _)| format!("bike-track-{tier}"))
        .to_vec();
    let meshes: Vec<(&str, u16)> = names
        .iter()
        .zip(COURSE_TIERS)
        .map(|(name, (_, quality))| (name.as_str(), quality.budgets().course_ring_segment_count))
        .collect();
    let bytes = velodrome::track_glb(&meshes);
    names.push("dash".to_owned());
    build_course_meshes(
        balsam,
        module_root,
        "bike-course",
        &bytes,
        &names,
        qrc_entries,
    );
    for (tier, quality) in COURSE_TIERS {
        tables.convert_generated(
            &format!("bike-dashes-{tier}"),
            &velodrome::dash_table(quality.budgets().track_dash_count),
            qrc_entries,
        );
    }
}

/// Makes the SkiErg course layer (`SkiCourse.qml`). The module
/// `rowplay_viewmodel::replay::piste` makes the course mesh of each tier in one
/// GLB, and the comb mark and gate tables of each tier. The tier resolver
/// gives the ring segments, the comb count and the gate count of each tier.
fn build_ski_course(
    balsam: &Path,
    tables: &Tables,
    module_root: &Path,
    qrc_entries: &mut Vec<String>,
) {
    use rowplay_viewmodel::replay::piste;

    let names = COURSE_TIERS
        .map(|(tier, _)| format!("ski-course-{tier}"))
        .to_vec();
    let meshes: Vec<(&str, u16)> = names
        .iter()
        .zip(COURSE_TIERS)
        .map(|(name, (_, quality))| (name.as_str(), quality.budgets().course_ring_segment_count))
        .collect();
    let bytes = piste::course_glb(&meshes);
    build_course_meshes(
        balsam,
        module_root,
        "ski-course",
        &bytes,
        &names,
        qrc_entries,
    );
    for (tier, quality) in COURSE_TIERS {
        let budgets = quality.budgets();
        tables.convert_generated(
            &format!("ski-combs-{tier}"),
            &piste::comb_table(budgets.snow_comb_count),
            qrc_entries,
        );
        tables.convert_generated(
            &format!("ski-gates-{tier}"),
            &piste::gate_table(budgets.snow_gate_count),
            qrc_entries,
        );
    }
}

/// Converts the meshes of `authored/ski-environment.glb`
/// (`tools/blender/export_ski_environment.py`) for `SkiEnvironment.qml`: the
/// terrain and the snowdrifts, one mesh of each for each tier, and the
/// conifer variants.
///
/// Builds `SkiForestScene.qml`: one instanced Model for each conifer variant
/// (`authored/instances/ski-forest-<variant>.xml`) and one for each card of
/// the ridges (`tools/blender/impostors.py`, `build_ski`). A card is a
/// rectangle of `authored/impostor-ski-cards.glb` with the size of its image
/// in metres, thus the instance scale is one number. Each table is in tier
/// order, thus `instanceCountOverride` selects the instances of a tier.
fn build_ski_environment(
    balsam: &Path,
    tables: &Tables,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    use rowplay_viewmodel::replay::environment;
    const PREFIX: &str = environment::SKI_ENVIRONMENT_PREFIX;

    let glb = assets.join("authored").join("ski-environment.glb");
    println!("cargo::rerun-if-changed={}", glb.display());
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    environment::validate_ski_environment(&bytes).unwrap_or_else(|error| {
        panic!(
            "authored/ski-environment.glb fails its contract: {error}; \
             re-export it with `cargo xtask blender ski-environment`"
        )
    });
    let names: Vec<String> = environment::ski_environment_meshes()
        .iter()
        .map(|name| format!("{PREFIX}{name}"))
        .collect();
    build_course_meshes(
        balsam,
        module_root,
        "ski-environment",
        &bytes,
        &names,
        qrc_entries,
    );

    let cards = assets.join("authored").join("impostor-ski-cards.glb");
    println!("cargo::rerun-if-changed={}", cards.display());
    let bytes =
        std::fs::read(&cards).unwrap_or_else(|error| panic!("read {}: {error}", cards.display()));
    environment::validate_ski_cards(&bytes).unwrap_or_else(|error| {
        panic!(
            "authored/impostor-ski-cards.glb fails its contract: {error}; \
             write it again with `cargo xtask blender ski-impostors`"
        )
    });
    let card_names: Vec<String> = environment::card_meshes(&environment::SKI_ENVIRONMENT_CARDS)
        .iter()
        .map(|name| format!("{PREFIX}{name}"))
        .collect();
    build_course_meshes(
        balsam,
        module_root,
        "ski-cards",
        &bytes,
        &card_names,
        qrc_entries,
    );

    let mut qml = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/ski-environment.glb,\n\
         // authored/impostor-ski-cards.glb and their instance tables. Do not edit.\n\
         import QtQuick3D\n\n\
         Node {\n    id: forest\n    required property int tier\n\
         \x20   required property Material tree\n\
         \x20   // One per ridge card, in SKI_ENVIRONMENT_CARDS' order.\n\
         \x20   required property list<Material> cards\n\
         \x20   readonly property int tierIndex: Math.max(0, Math.min(3, tier))\n",
    );
    for (index, name) in environment::SKI_ENVIRONMENT_VARIANTS.iter().enumerate() {
        let table = format!("ski-forest-{name}");
        let counts = tables.convert_tiered(&table, qrc_entries);
        assert!(
            counts[0] > 0,
            "{name} has no Low tree: an empty instance table is not drawn"
        );
        writeln!(
            qml,
            "    Model {{\n        id: variant{index}\n        objectName: \"{PREFIX}{name}\"\n\
             \x20       source: \"ski-environment/meshes/{}\"\n        materials: [forest.tree]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: variant{index}.tierCounts[forest.tierIndex]\n\
             \x20       }}\n    }}",
            balsam_mesh_file(&format!("{PREFIX}{name}")),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format conifer model");
    }
    for (index, name) in environment::SKI_ENVIRONMENT_CARDS.iter().enumerate() {
        let table = format!("impostor-ski-{name}");
        let counts = tables.convert_tiered(&table, qrc_entries);
        assert!(
            counts[0] > 0,
            "the {name} card has no Low instance: an empty instance table is not drawn"
        );
        writeln!(
            qml,
            "    Model {{\n        id: card{index}\n        objectName: \"{PREFIX}impostor-{name}\"\n\
             \x20       source: \"ski-cards/meshes/{}\"\n        materials: [forest.cards[{index}]]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: card{index}.tierCounts[forest.tierIndex]\n\
             \x20       }}\n    }}",
            balsam_mesh_file(&card_names[index]),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format ridge card model");
    }
    qml.push_str("}\n");
    std::fs::write(module_root.join("SkiForestScene.qml"), qml).expect("write ski forest scene");
    qmldir.push_str("SkiForestScene 1.0 SkiForestScene.qml\n");
    qrc_entries.push(
        "        <file alias=\"RowPlay/ReplayAssets/SkiForestScene.qml\">replay-balsam/SkiForestScene.qml</file>"
            .to_owned(),
    );
}

/// Returns the mesh file name that balsam writes for a glTF mesh: lower
/// case, an underscore for each other character, then `_mesh.mesh`.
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

/// A dressing pack: the rowing, SkiErg or BikeErg dressing. The packs have
/// one contract (`rowplay_viewmodel::replay::dressing`).
struct DressingPack {
    /// The GLB in `authored/`.
    glb: &'static str,
    /// The prefix of its mesh names.
    prefix: &'static str,
    /// The generated component.
    scene: &'static str,
    /// The directory of its meshes in the module, and the stem of its
    /// instance tables (`<stem>-<variant>`).
    stem: &'static str,
    /// The part of `cargo xtask blender` that exports it.
    part: &'static str,
    /// Whether the pack stands in the BikeErg hall. Its models then receive
    /// the light of the hall probe and are in its cube (`receivesReflections`
    /// and `castsReflections`, ADR 0016), as the venue nodes that they
    /// replaced were (`set_model_reflections` on `VenueBike*`). The RowErg
    /// and the SkiErg have no probe, and their packs set neither property.
    hall_probe: bool,
}

const DRESSING_PACKS: [DressingPack; 3] = [
    DressingPack {
        glb: "rowing-dressing.glb",
        prefix: rowplay_viewmodel::replay::dressing::DRESSING_PREFIX,
        scene: "DressingScene",
        stem: "dressing",
        part: "dressing",
        hall_probe: false,
    },
    DressingPack {
        glb: "ski-dressing.glb",
        prefix: rowplay_viewmodel::replay::dressing::SKI_DRESSING_PREFIX,
        scene: "SkiDressingScene",
        stem: "ski-dressing",
        part: "ski-dressing",
        hall_probe: false,
    },
    DressingPack {
        glb: "bike-dressing.glb",
        prefix: rowplay_viewmodel::replay::dressing::BIKE_DRESSING_PREFIX,
        scene: "BikeDressingScene",
        stem: "bike-dressing",
        part: "bike-dressing",
        hall_probe: true,
    },
];

/// Builds the scene of a dressing pack (`DressingScene.qml` from
/// `authored/rowing-dressing.glb` and `tools/blender/export_dressing.py`,
/// `SkiDressingScene.qml` from `authored/ski-dressing.glb` and
/// `tools/blender/export_ski_dressing.py`, `BikeDressingScene.qml` from
/// `authored/bike-dressing.glb` and `tools/blender/export_bike_dressing.py`).
///
/// balsam converts the GLB only for its meshes. `validate_dressing` reads
/// the material classes of each mesh, one for each primitive. The scene
/// requires a material for each class that the pack uses. A structure
/// is one Model with the shadow roles of its node. A furniture variant is
/// one instanced Model with a table in tier order. In the BikeErg hall,
/// each Model also receives the hall probe and is in its cube.
fn build_dressing(
    pack: &DressingPack,
    balsam: &Path,
    tables: &Tables,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    let DressingPack {
        glb: glb_name,
        prefix,
        scene,
        stem,
        part,
        hall_probe,
    } = *pack;
    let glb = assets.join("authored").join(glb_name);
    println!("cargo::rerun-if-changed={}", glb.display());
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    let dressing = rowplay_viewmodel::replay::dressing::validate_dressing(&bytes, prefix)
        .unwrap_or_else(|error| {
            panic!(
                "authored/{glb_name} fails its contract: {error}; \
                 re-export it with `cargo xtask blender {part}`"
            )
        });

    let out = module_root.join(stem);
    std::fs::create_dir_all(&out).expect("create dressing dir");
    let status = Command::new(balsam)
        .env("QT_QPA_PLATFORM", "offscreen")
        .arg("--removeComponentAnimations")
        .arg("-o")
        .arg(&out)
        .arg(&glb)
        .status()
        .unwrap_or_else(|error| panic!("run balsam on {glb_name}: {error}"));
    assert!(status.success(), "balsam failed on authored/{glb_name}");
    for mesh in dressing.structures.iter().chain(&dressing.variants) {
        let file = balsam_mesh_file(&format!("{prefix}{}", mesh.name));
        assert!(
            out.join("meshes").join(&file).is_file(),
            "balsam wrote no meshes/{file} for {prefix}{}; its mesh naming changed",
            mesh.name
        );
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{stem}/meshes/{file}\">replay-balsam/{stem}/meshes/{file}</file>"
        ));
    }
    let materials = |classes: &[String]| -> String {
        classes
            .iter()
            .map(|class| format!("dressing.{class}Material"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    // The reflection roles of the hall (ADR 0016). Qt's defaults are
    // `false` and `true`; the venue components write both.
    let reflections = if hall_probe {
        "        receivesReflections: true\n        castsReflections: true\n"
    } else {
        ""
    };

    let mut qml = format!(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/{glb_name} and\n\
         // its instance tables. Do not edit.\n\
         import QtQuick3D\n\n\
         Node {{\n    id: dressing\n    required property int tier\n",
    );
    for class in rowplay_viewmodel::replay::dressing::DRESSING_CLASSES {
        let used = dressing
            .structures
            .iter()
            .chain(&dressing.variants)
            .any(|mesh| mesh.classes.iter().any(|c| c == class));
        if used {
            writeln!(qml, "    required property Material {class}Material").expect("format class");
        }
    }
    qml.push_str("    readonly property int tierIndex: Math.max(0, Math.min(3, tier))\n");
    for structure in &dressing.structures {
        writeln!(
            qml,
            "    Model {{\n        objectName: \"{prefix}{}\"\n        source: \"{stem}/meshes/{}\"\n\
             \x20       materials: [{}]\n        castsShadows: {}\n        receivesShadows: {}\n{reflections}    }}",
            structure.name,
            balsam_mesh_file(&format!("{prefix}{}", structure.name)),
            materials(&structure.classes),
            structure.casts,
            structure.receives
        )
        .expect("format structure model");
    }
    for (index, variant) in dressing.variants.iter().enumerate() {
        let table = format!("{stem}-{}", variant.name);
        let counts = tables.convert_tiered(&table, qrc_entries);
        // A variant with no instance at a tier is not visible, because
        // Qt does not draw an empty instance table.
        writeln!(
            qml,
            "    Model {{\n        id: furniture{index}\n        objectName: \"{prefix}{}\"\n\
             \x20       source: \"{stem}/meshes/{}\"\n        materials: [{}]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n{reflections}\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       visible: furniture{index}.tierCounts[dressing.tierIndex] > 0\n\
             \x20       instancing: FileInstancing {{\n\
             \x20           source: \"instances/{table}.bin\"\n\
             \x20           instanceCountOverride: furniture{index}.tierCounts[dressing.tierIndex]\n\
             \x20       }}\n    }}",
            variant.name,
            balsam_mesh_file(&format!("{prefix}{}", variant.name)),
            materials(&variant.classes),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format furniture model");
    }
    qml.push_str("}\n");
    std::fs::write(module_root.join(format!("{scene}.qml")), qml).expect("write dressing scene");
    writeln!(qmldir, "{scene} 1.0 {scene}.qml").expect("format qmldir");
    qrc_entries.push(format!(
        "        <file alias=\"RowPlay/ReplayAssets/{scene}.qml\">replay-balsam/{scene}.qml</file>"
    ));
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
    write_plank_mean(&manifest_dir, &out_dir);
}

/// Writes the mean linear colour of the plank colour map of the BikeErg
/// track (`BikeCourse.qml`) and the mean of its roughness map as a Rust
/// constant. The tiers without the maps paint the track with its colour and
/// roughness times these means, thus each tier has the same mean albedo and
/// roughness.
fn write_plank_mean(manifest_dir: &Path, out_dir: &Path) {
    let set = manifest_dir.join("../../assets/replay/environments/brown-planks-03");
    let [r, g, b] = mean_colour(&set.join("brown-planks-03-diffuse-512.jpg"));
    let roughness = mean_channel(&set.join("brown-planks-03-roughness-512.jpg"));
    std::fs::write(
        out_dir.join("replay_plank_mean.rs"),
        format!("([{r:?}, {g:?}, {b:?}], {roughness:?})\n"),
    )
    .expect("write replay_plank_mean.rs");
}

/// Bundles the venue textures as a binary resource at
/// `/qt/qml/RowPlay/Environments/`, with the layout of `assets/replay`.
/// The resource is not a QML module.
fn build_environments_resource(manifest_dir: &Path, rcc: &Path, out_dir: &Path) {
    let replay = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");
    let mut entries = Vec::new();
    for (dir, alias_prefix) in [
        (replay.join("environments"), "environments"),
        (replay.join("materials"), "materials"),
        (replay.join("venues").join("procedural"), "procedural"),
        (replay.join("authored"), "authored"),
    ] {
        // Watch the directory. Cargo uses the newest mtime below it.
        println!("cargo::rerun-if-changed={}", dir.display());
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("read {}: {error}", dir.display()))
            .map(|entry| entry.expect("environments entry").path())
            .collect();
        paths.sort();
        for path in paths {
            if alias_prefix == "authored"
                && !matches!(path.extension().and_then(|s| s.to_str()), Some("png"))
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
        entries.len() >= 18 + 2,
        "expected the 18 environment maps plus the procedural PNGs, found {}",
        entries.len()
    );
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

/// Emits run-path entries for the Qt frameworks on macOS.
///
/// `qtbridge-runtime` links the frameworks by `@rpath` but emits no
/// `LC_RPATH` (docs/qt-bridges-notes.md). The entries are `lib/` of the Qt
/// installation, for runs from the tree, and
/// `@executable_path/../Frameworks`, for the `.app` bundle
/// (`tools/package/macos.sh`). Each linked target gets them: the binary,
/// the unit tests of the library and the integration tests.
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
        println!("cargo::rustc-link-arg=-Wl,-rpath,{rpath}");
    }
}
