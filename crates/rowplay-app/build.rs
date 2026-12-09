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

/// Validates the vendored V3 rig pack against the asset contract at build
/// time (Phase 5a spec R2) and writes the name → material-role map the QML
/// material walker and the gate need into `OUT_DIR/replay_assets_meta.json`.
///
/// The scene loads through `balsam`-generated QML components (see
/// [`build_replay_balsam`]), because a `RuntimeLoader` scene is not
/// addressable from QML — no objectNames, no traversable `children`
/// (docs/qt-bridges-notes.md). The contract is enforced here on the exact
/// bytes `balsam` converts; a drift fails the build with the named slot.
/// Development (`ROWPLAY_REPLAY_ASSETS`) re-validates an on-disk pack at
/// startup, so editing the asset surfaces immediately.
fn build_replay_asset_meta(manifest_dir: &Path, out_dir: &Path) {
    let assets = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");
    let rigs = assets.join("rowplay-rigs-v3.glb");
    println!("cargo::rerun-if-changed={}", rigs.display());
    let bytes =
        std::fs::read(&rigs).unwrap_or_else(|error| panic!("read {}: {error}", rigs.display()));
    let library = rowplay_viewmodel::replay::glb::validate_v3(&bytes)
        .unwrap_or_else(|error| panic!("vendored V3 rig pack fails its contract: {error}"));

    // Blender Phase 2: the authored shell and sculls stand in for the V3
    // pack's rowing geometry in the scene. They must carry exactly its rowing
    // names, roles and composite rules, within the triangle budget as drawn,
    // checked here on the bytes balsam converts.
    let shell_path = assets.join("authored").join("rowing-shell.glb");
    println!("cargo::rerun-if-changed={}", shell_path.display());
    let shell_bytes = std::fs::read(&shell_path)
        .unwrap_or_else(|error| panic!("read {}: {error}", shell_path.display()));
    let shell =
        rowplay_viewmodel::replay::rowing_shell::validate_rowing_shell(&shell_bytes, &library)
            .unwrap_or_else(|error| panic!("authored rowing shell fails the V3 contract: {error}"));

    let mut mesh_roles = serde_json::Map::new();
    for entry in &library.mesh_roles {
        mesh_roles.insert(
            entry.name.clone(),
            serde_json::json!({
                "role": entry.role,
                "template": entry.template,
                "slot": entry.slot,
            }),
        );
    }
    let meta = serde_json::json!({
        "byteLength": library.byte_length,
        "assetMode": "balsam",
        "templates": library.manifest.templates.iter().map(|template| serde_json::json!({
            "template": template.template,
            "partCount": template.part_count,
            "materialRoles": template.material_roles,
        })).collect::<Vec<_>>(),
        "leaves": library.leaves.iter().map(|leaf| serde_json::json!({
            "slot": leaf.slot,
            "materialRole": leaf.material_role,
            "bounds": [leaf.bounds.0, leaf.bounds.1],
        })).collect::<Vec<_>>(),
        "meshRoles": mesh_roles,
        "rowingShell": {
            "byteLength": shell.byte_length,
            "renderedTriangles": shell.rendered_triangles,
        },
    });
    std::fs::write(
        out_dir.join("replay_assets_meta.json"),
        serde_json::to_string_pretty(&meta).expect("serialize meta"),
    )
    .expect("write replay_assets_meta.json");

    // The athlete's skin, rest hierarchy and meaning, read from its GLB and
    // checked against its contract, embedded as JSON so the app poses it in
    // Rust (ADR 0022) without shipping the GLB itself (ADR 0008). Builds
    // read the committed export; Blender is an authoring tool only.
    let athlete_glb = assets.join("authored/rowplay-athlete.glb");
    let contract = assets.join("authored/rowplay-athlete.contract.json");
    println!("cargo::rerun-if-changed={}", athlete_glb.display());
    println!("cargo::rerun-if-changed={}", contract.display());
    let athlete_bytes = std::fs::read(&athlete_glb)
        .unwrap_or_else(|error| panic!("read {}: {error}", athlete_glb.display()));
    let contract_json = std::fs::read_to_string(&contract)
        .unwrap_or_else(|error| panic!("read {}: {error}", contract.display()));
    // A contract from another export can pass every structural check, so
    // the pair is checked first: the contract pins its GLB's length and
    // SHA-256.
    rowplay_viewmodel::replay::athlete::verify_export_pair(
        &athlete_bytes,
        &contract_json,
        &rowplay_fixtures::sha256_hex(&athlete_bytes),
    )
    .unwrap_or_else(|error| panic!("the athlete GLB and its contract differ: {error}"));
    let athlete = rowplay_viewmodel::replay::athlete::read_athlete(&athlete_bytes, &contract_json)
        .unwrap_or_else(|error| panic!("the athlete fails its contract: {error}"));
    std::fs::write(
        out_dir.join("replay_athlete.json"),
        serde_json::to_string(&athlete).expect("serialize athlete"),
    )
    .expect("write replay_athlete.json");

    // Layer C: the grip closure's surfaces, measured on the drawn handle,
    // SkiErg grip and BikeErg hoods in each hand's closure frame. They
    // follow the GLBs read above (and their rerun lines): a redrawn grip is
    // re-measured on the next build, and one the measurement cannot take
    // fails the build naming the sport and the node.
    let grip_meshes =
        rowplay_viewmodel::replay::grip_surface::GripMeshes::read(&shell_bytes, &bytes)
            .unwrap_or_else(|error| panic!("read the grip meshes: {error}"));
    let grip_surfaces =
        rowplay_viewmodel::replay::grip_surface::GripSurfaces::measure(&athlete, &grip_meshes)
            .unwrap_or_else(|error| panic!("measure the grip surfaces: {error}"));
    std::fs::write(
        out_dir.join("replay_grip_surfaces.json"),
        serde_json::to_string(&grip_surfaces).expect("serialize grip surfaces"),
    )
    .expect("write replay_grip_surfaces.json");

    // Phase 6a: every vendored venue pair (3 sports x 4 quality tiers) is
    // read back and checked against its contract at build time, so a bad bake
    // fails the build naming the file and rule instead of rendering wrong (the
    // `validate_v3` pattern). Phase 6b embeds the full runtime plan —
    // materials with resolved rcc texture sources and bucketed instance
    // groups — so the scene can build the venue without re-parsing anything.
    let venues = assets.join("venues");
    let mut venue_meta = serde_json::Map::new();
    for sport in ["rower", "skierg", "bike"] {
        for tier in ["low", "medium", "high", "ultra"] {
            let stem = format!("rowplay-venue-{sport}-{tier}");
            let glb = venues.join(format!("{stem}.glb"));
            let contract = venues.join(format!("{stem}.json"));
            println!("cargo::rerun-if-changed={}", glb.display());
            println!("cargo::rerun-if-changed={}", contract.display());
            let glb_bytes = std::fs::read(&glb)
                .unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
            let contract_json = std::fs::read_to_string(&contract)
                .unwrap_or_else(|error| panic!("read {}: {error}", contract.display()));
            let package =
                rowplay_viewmodel::replay::venue::validate_venue(&glb_bytes, &contract_json)
                    .unwrap_or_else(|error| {
                        panic!("vendored venue {stem} fails its contract: {error}")
                    });
            let contract_value: serde_json::Value = serde_json::from_str(&contract_json)
                .unwrap_or_else(|error| panic!("parse {stem} contract: {error}"));
            let plan =
                rowplay_viewmodel::replay::venue_runtime::venue_plan(sport, tier, &contract_value)
                    .unwrap_or_else(|error| panic!("venue plan {stem}: {error}"));
            let mut entry = plan.to_json();
            entry["inventory"] = package.inventory_json();
            venue_meta.insert(stem, entry);
        }
    }
    std::fs::write(
        out_dir.join("replay_venues_meta.json"),
        serde_json::to_string_pretty(&serde_json::Value::Object(venue_meta))
            .expect("serialize venue meta"),
    )
    .expect("write replay_venues_meta.json");
}

/// Converts the vendored packs with Qt's `balsam` into QML components and
/// bundles them (plus their meshes) as a generated module
/// `RowPlay.ReplayAssets` inside a third binary resource.
///
/// `balsam`'s components name every node (`objectName`) and every Joint of
/// the athlete's skin with the contract's bone names, which is what makes
/// both the runtime material walk (role by node name) and Phase 5b posing
/// possible at all; a `RuntimeLoader` scene exposes none of that to QML.
/// Balsam also collapses each pack into its neutral placeholder material and
/// drops the `replayAsset*` extras — harmless, because roles are re-applied
/// from the validated JSON map at runtime (docs/qt-bridges-notes.md).
fn build_replay_balsam(manifest_dir: &Path, out_dir: &Path, rcc: &Path) {
    println!("cargo::rerun-if-env-changed=ROWPLAY_BALSAM");
    let balsam = find_tool("ROWPLAY_BALSAM", "balsam");
    watch_tool(&balsam);
    let assets = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("replay");

    // (source GLB, generated component, module subdirectory, exported type)
    // The venues' stems match `venue_runtime::component_name` ("skierg"
    // trims to "ski"), so the scene can compute component URLs from the
    // sport and tier alone.
    const PACKS: [(&str, &str, &str, &str); 16] = [
        ("authored/buoy.glb", "Buoy.qml", "buoy", "CourseBuoy"),
        (
            "authored/rowing-shell.glb",
            "Rowing_shell.qml",
            "rowing",
            "RowingRig",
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
        // No pack carries an animation today (the athlete is posed from
        // Rust, ADR 0022), but a GLB that did would become auto-running
        // `Timeline`s (plus `.qad` keyframe files) that fight the posing, so
        // the animation component is stripped at conversion time.
        //
        // balsam is a QGuiApplication: with no display it dies initialising
        // the default platform plugin (xcb on a headless CI builder) before
        // converting anything. Conversion never needs a real window, so pin
        // the offscreen plugin — it ships with every Qt build.
        let status = Command::new(&balsam)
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
        writeln!(qmldir, "{exported} 1.0 {subdir}/{component}").expect("format qmldir");
        qrc_entries.push(format!(
            "        <file alias=\"RowPlay/ReplayAssets/{subdir}/{component}\">replay-balsam/{subdir}/{component}</file>"
        ));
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
    let course_path = assets.join("authored/course.json");
    println!("cargo::rerun-if-changed={}", course_path.display());
    let course: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(&course_path).expect("read authored course"))
            .expect("parse authored course");
    let mut instances = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n// Generated from authored/course.json\nimport QtQuick3D\nInstanceList { instances: [\n",
    );
    for entry in course {
        let p = entry["position"].as_array().expect("course position");
        assert_eq!(p.len(), 3);
        let color = entry["color"].as_str().expect("course color");
        assert!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|c| c.is_ascii_hexdigit())
        );
        writeln!(
            instances,
            "InstanceListEntry {{ position: Qt.vector3d({}, {}, {}); color: \"{color}\" }},",
            p[0].as_f64().expect("x"),
            p[1].as_f64().expect("y"),
            p[2].as_f64().expect("z")
        )
        .expect("format instance");
    }
    instances.push_str("] }\n");
    std::fs::write(module_root.join("CourseInstances.qml"), instances)
        .expect("write course instances");
    qmldir.push_str("CourseInstances 1.0 CourseInstances.qml\n");
    qrc_entries.push("        <file alias=\"RowPlay/ReplayAssets/CourseInstances.qml\">replay-balsam/CourseInstances.qml</file>".to_owned());
    build_environment(
        &balsam,
        &assets,
        &module_root,
        &mut qmldir,
        &mut qrc_entries,
    );
    build_dressing(
        &balsam,
        &assets,
        &module_root,
        &mut qmldir,
        &mut qrc_entries,
    );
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

/// Bind the athlete's eight material roles declaratively. The PBR values
/// stay the reviewed asset's; the scene supplies the colours from its
/// palette (so the athlete follows the light and dark schemes) and the
/// ghost's opacity, through properties on the generated component. No
/// runtime walk looks the materials up.
fn bind_athlete_materials(path: &Path) {
    let mut qml = std::fs::read_to_string(path).expect("read generated athlete");
    let mut properties = String::from("    property bool ghost: false\n");
    use rowplay_viewmodel::replay::{athlete::MATERIAL_ROLES, materials::MaterialRole};
    for role in MATERIAL_ROLES.map(MaterialRole::as_id) {
        let suffix = role.strip_prefix("athlete-").expect("an athlete role");
        let property = if suffix == "face-detail" {
            "faceDetail"
        } else {
            suffix
        };
        let material = format!("{}_material", role.replace('-', "_"));
        let marker = format!("    PrincipledMaterial {{\n        id: {material}\n");
        assert_eq!(qml.matches(&marker).count(), 1, "material {role}");
        let start = qml.find(&marker).expect("counted above");
        let end = start + qml[start..].find("    }\n").expect("material block end") + 6;
        let original = &qml[start..end];
        assert!(original.contains(&format!("objectName: \"{role}\"")));
        assert!(
            !original.contains("Texture"),
            "the athlete has an unreviewed map"
        );
        let mut block = original
            .lines()
            .map(|line| {
                if line.trim_start().starts_with("baseColor:") {
                    format!("        baseColor: node.{property}Color")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        block.push('\n');
        // The ghost draws its shorts and trim translucent (the web's
        // `materialSpecs.ghostOpacity`), its body opaque.
        if matches!(suffix, "shorts" | "trim") {
            block = block.replace(
                "alphaMode: PrincipledMaterial.Opaque",
                "alphaMode: node.ghost ? PrincipledMaterial.Blend : PrincipledMaterial.Opaque",
            );
            block = block.replace(
                "        objectName:",
                "        opacity: node.ghost ? 0.45 : 1.0\n        objectName:",
            );
        }
        qml.replace_range(start..end, &block);
        writeln!(
            properties,
            "    required property color {property}Color\n    readonly property Material {property}Material: {material}"
        )
        .expect("format material property");
    }
    assert_eq!(qml.matches("PrincipledMaterial {").count(), 8);
    assert_eq!(qml.matches("    id: node\n").count(), 1);
    qml = qml.replacen("    id: node\n", &format!("    id: node\n{properties}"), 1);
    std::fs::write(
        path,
        format!("// SPDX-License-Identifier: GPL-3.0-or-later\n{qml}"),
    )
    .expect("write athlete material bindings");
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
/// `InstanceList` comes from `authored/vegetation.json`. That file is sorted by
/// variant and then by tier, so each tier's instances are a prefix of its
/// variant's list and `instanceCountOverride` selects the prefix: a tier
/// change uploads nothing. The scene passes the materials in; no runtime walk
/// touches the environment.
fn build_environment(
    balsam: &Path,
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
    const TIERS: usize = 4;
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

    let placements_path = assets.join("authored").join("vegetation.json");
    println!("cargo::rerun-if-changed={}", placements_path.display());
    let placements: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(&placements_path).expect("read authored vegetation"))
            .expect("parse authored vegetation");

    let mut qml = String::from(
        "// SPDX-License-Identifier: GPL-3.0-or-later\n\
         // Generated by build.rs from authored/rowing-environment.glb and\n\
         // authored/vegetation.json (Blender Phase 3). Do not edit.\n\
         import QtQuick3D\n\n\
         Node {\n    id: environment\n    required property int tier\n\
         \x20   required property Material land\n    required property Material far\n\
         \x20   required property Material canopy\n    required property Material reeds\n\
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
        let mut counts = [0_usize; TIERS];
        let mut entries = String::new();
        let mut last_tier = 0;
        for entry in placements.iter().filter(|entry| entry["variant"] == *name) {
            let tier = usize::try_from(entry["tier"].as_u64().expect("vegetation tier"))
                .expect("tier fits");
            assert!(tier < TIERS, "{name}: tier {tier} out of range");
            assert!(
                tier >= last_tier,
                "authored/vegetation.json must list each variant's instances by tier"
            );
            last_tier = tier;
            for count in &mut counts[tier..] {
                *count += 1;
            }
            let p = entry["position"].as_array().expect("vegetation position");
            assert_eq!(p.len(), 3);
            let [x, y, z] = [0, 1, 2].map(|i| p[i].as_f64().expect("coordinate"));
            let yaw = entry["yaw"].as_f64().expect("vegetation yaw");
            let scale = entry["scale"].as_f64().expect("vegetation scale");
            assert!(
                [x, y, z, yaw, scale].iter().all(|v| v.is_finite()) && scale > 0.0,
                "{name}: invalid transform"
            );
            let color = entry["color"].as_str().expect("vegetation color");
            assert!(
                color.len() == 7
                    && color.starts_with('#')
                    && color[1..].bytes().all(|c| c.is_ascii_hexdigit())
            );
            writeln!(
                entries,
                "                InstanceListEntry {{ position: Qt.vector3d({x}, {y}, {z}); eulerRotation: Qt.vector3d(0, {yaw}, 0); scale: Qt.vector3d({scale}, {scale}, {scale}); color: \"{color}\" }},"
            )
            .expect("format vegetation instance");
        }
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
             \x20       instancing: InstanceList {{\n\
             \x20           instanceCountOverride: variant{index}.tierCounts[environment.tierIndex]\n\
             \x20           instances: [\n{entries}            ]\n        }}\n    }}",
            mesh_file(name),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format vegetation model");
    }
    let listed: usize = VARIANTS
        .iter()
        .map(|(name, _)| placements.iter().filter(|e| e["variant"] == *name).count())
        .sum();
    assert_eq!(
        listed,
        placements.len(),
        "authored/vegetation.json names a variant the environment does not have"
    );
    qml.push_str("}\n");
    std::fs::write(module_root.join("EnvironmentScene.qml"), qml).expect("write environment scene");
    qmldir.push_str("EnvironmentScene 1.0 EnvironmentScene.qml\n");
    qrc_entries.push(
        "        <file alias=\"RowPlay/ReplayAssets/EnvironmentScene.qml\">replay-balsam/EnvironmentScene.qml</file>"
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
/// checks the GLB against `authored/dressing.json` first: each mesh's
/// primitives are split by material class, in the order that file records,
/// and the generated `DressingScene.qml` passes one material per primitive.
/// Every structure is one Model, modelled where it stands, with the shadow
/// roles the exporter records; every furniture variant is one instanced
/// Model whose `InstanceList` comes from the placements, sorted by tier so
/// `instanceCountOverride` selects a prefix, as the vegetation does. No
/// runtime walk touches the dressing.
fn build_dressing(
    balsam: &Path,
    assets: &Path,
    module_root: &Path,
    qmldir: &mut String,
    qrc_entries: &mut Vec<String>,
) {
    const TIERS: usize = 4;
    const PREFIX: &str = rowplay_viewmodel::replay::dressing::DRESSING_PREFIX;

    let glb = assets.join("authored").join("rowing-dressing.glb");
    println!("cargo::rerun-if-changed={}", glb.display());
    let placements_path = assets.join("authored").join("dressing.json");
    println!("cargo::rerun-if-changed={}", placements_path.display());
    let bytes =
        std::fs::read(&glb).unwrap_or_else(|error| panic!("read {}: {error}", glb.display()));
    let placements: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&placements_path).expect("read authored dressing"))
            .expect("parse authored dressing");
    let dressing = rowplay_viewmodel::replay::dressing::validate_dressing(&bytes, &placements)
        .unwrap_or_else(|error| {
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
         // authored/dressing.json (Blender Phase 4). Do not edit.\n\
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
    let instances = placements["instances"]
        .as_array()
        .expect("dressing instances");
    for (index, variant) in dressing.variants.iter().enumerate() {
        let mut counts = [0_usize; TIERS];
        let mut entries = String::new();
        let mut last_tier = 0;
        for entry in instances
            .iter()
            .filter(|entry| entry["variant"] == variant.name.as_str())
        {
            let tier =
                usize::try_from(entry["tier"].as_u64().expect("dressing tier")).expect("tier fits");
            assert!(tier < TIERS, "{}: tier {tier} out of range", variant.name);
            assert!(
                tier >= last_tier,
                "authored/dressing.json must list each variant's instances by tier"
            );
            last_tier = tier;
            for count in &mut counts[tier..] {
                *count += 1;
            }
            let p = entry["position"].as_array().expect("dressing position");
            assert_eq!(p.len(), 3);
            let [x, y, z] = [0, 1, 2].map(|i| p[i].as_f64().expect("coordinate"));
            let yaw = entry["yaw"].as_f64().expect("dressing yaw");
            let scale = entry["scale"].as_f64().expect("dressing scale");
            assert!(
                [x, y, z, yaw, scale].iter().all(|v| v.is_finite()) && scale > 0.0,
                "{}: invalid transform",
                variant.name
            );
            let color = entry["color"].as_str().expect("dressing color");
            assert!(
                color.len() == 7
                    && color.starts_with('#')
                    && color[1..].bytes().all(|c| c.is_ascii_hexdigit())
            );
            writeln!(
                entries,
                "                InstanceListEntry {{ position: Qt.vector3d({x}, {y}, {z}); eulerRotation: Qt.vector3d(0, {yaw}, 0); scale: Qt.vector3d({scale}, {scale}, {scale}); color: \"{color}\" }},"
            )
            .expect("format dressing instance");
        }
        // Furniture may be absent at a tier (Low keeps the finish buoys and
        // little else): a variant with no instance at the tier is hidden by
        // a binding rather than drawn with an empty table.
        assert!(
            counts[TIERS - 1] > 0,
            "{} has no instance at any tier",
            variant.name
        );
        writeln!(
            qml,
            "    Model {{\n        id: furniture{index}\n        objectName: \"{PREFIX}{}\"\n\
             \x20       source: \"dressing/meshes/{}\"\n        materials: [{}]\n\
             \x20       castsShadows: false\n        receivesShadows: false\n\
             \x20       readonly property var tierCounts: [{}]\n\
             \x20       visible: furniture{index}.tierCounts[dressing.tierIndex] > 0\n\
             \x20       instancing: InstanceList {{\n\
             \x20           instanceCountOverride: furniture{index}.tierCounts[dressing.tierIndex]\n\
             \x20           instances: [\n{entries}            ]\n        }}\n    }}",
            variant.name,
            balsam_mesh_file(&format!("{PREFIX}{}", variant.name)),
            materials(&variant.classes),
            counts.map(|c| c.to_string()).join(", ")
        )
        .expect("format furniture model");
    }
    let listed: usize = dressing
        .variants
        .iter()
        .map(|variant| {
            instances
                .iter()
                .filter(|e| e["variant"] == variant.name.as_str())
                .count()
        })
        .sum();
    assert_eq!(
        listed,
        instances.len(),
        "authored/dressing.json names a variant the dressing does not have"
    );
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
/// the venue plans' `source` fields point at (Phase 6b spec R3.1). Not a QML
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
