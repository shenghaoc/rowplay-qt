// SPDX-License-Identifier: GPL-3.0-or-later
//! The library of the rowplay-qt desktop application. The `main` of the
//! `rowplay-app` binary calls [`run`].
//!
//! It registers the `RowPlay` QML singletons, mounts the QML module and the
//! compiled translations, and shows the app shell. The smoke window is for
//! the stack screenshot test (`ROWPLAY_SMOKE_SCREENSHOT`,
//! `ROWPLAY_SMOKE_EXIT_AFTER_FRAMES`). It opens the log file first, because
//! a release build from a desktop launcher shows no stderr.

#![forbid(unsafe_code)]

mod backend;
// `build.rs` compiles this table into the catalogues. The binary does not
// read it.
#[cfg(test)]
mod macos_app_menu;
mod replay;
mod smoke;

use std::process::ExitCode;

use qtbridge::{QApp, QmlElement};
use rowplay_platform::logging::{self, StderrEcho};
use rowplay_platform::paths;

/// The freedesktop application ID (ADR 0018): the name of the desktop entry,
/// the AppStream component ID and the macOS bundle identifier
/// (`packaging/`). Only Linux reads it at run time.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "the tests read it on every system")
)]
const APP_ID: &str = "io.github.shenghaoc.rowplay";

/// The domain of [`APP_ID`]. `QSettings` has it in the name of its store.
const ORGANIZATION_DOMAIN: &str = "shenghaoc.github.io";

/// The `qml/` tree. `build.rs` compiles it to a binary Qt resource.
static RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay.rcc"));
/// The `i18n/` catalogues, compiled with `lrelease` to
/// `:/qt/qml/RowPlay/i18n/qml_<lang>.qm`, and the `qtbase_<lang>.qm` on
/// which each one depends (`macos_app_menu`).
static I18N_RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_i18n.rcc"));
/// The generated `RowPlay.ReplayAssets` module: the rig and athlete
/// components that balsam converts, and their meshes.
static REPLAY_RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_replay.rcc"));
/// The venue surface textures under `/qt/qml/RowPlay/Environments/…`. Venue
/// materials use them only at High and Ultra.
static ENVIRONMENT_RESOURCES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_environments.rcc"));

/// Sets the name of the desktop entry that starts this process (ADR 0018).
/// Without it, Qt gives the name of the executable as the Wayland `app_id`
/// and the X11 desktop-file properties, and a dock cannot find the launcher
/// of a window. Qt reads the name when it creates a window, thus set it
/// before QML loads. Linux only.
fn set_desktop_identity() {
    #[cfg(target_os = "linux")]
    cxx_qt_lib::QGuiApplication::set_desktop_file_name(&cxx_qt_lib::QString::from(APP_ID));
}

/// Opens the log file and records the start. A debug build also prints each
/// line to the terminal. If no log folder is available, the lines go to
/// stderr only.
fn start_logging() {
    let log = logging::logger("app");
    let echo = if cfg!(debug_assertions) {
        StderrEcho::Always
    } else {
        StderrEcho::WhenTerminal
    };
    if let Err(error) = paths::log_dir().and_then(|dir| logging::init_file_log(&dir, echo)) {
        log.warn("log file unavailable; logging to stderr only", &[&error]);
    }
    install_panic_hook();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    log.info(
        "rowplay-qt started:",
        &[
            &env!("CARGO_PKG_VERSION"),
            &profile,
            &std::env::consts::OS,
            &std::env::consts::ARCH,
        ],
    );
}

/// Records a panic in the log file before the default hook prints it.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        logging::file_logger("panic").error("rowplay-qt panicked:", &[info]);
        default_hook(info);
    }));
}

/// Registers the `RowPlay` QML singletons, one time in a process: a second
/// registration of a type is an error. [`run`], the QML tests and
/// `tests/qmltypes.rs` call it, thus each one has the same types. QML makes
/// the instance of a singleton at its first use.
pub fn register_singletons() {
    smoke::SmokeBackend::register();
    backend::library::LibraryBackend::register();
    backend::detail::DetailBackend::register();
    backend::settings::SettingsBackend::register();
    backend::sync::SyncBackend::register();
    backend::live::LiveBackend::register();
    backend::replay::ReplayBackend::register();
}

/// Starts the app and runs it to its end: the `main` of the `rowplay-app`
/// binary.
pub fn run() -> ExitCode {
    backend::trace::start();
    // The paths of the log, the cache and the preferences have these names.
    rowplay_qtcore::standard_paths::set_application("rowplay-qt", ORGANIZATION_DOMAIN);
    start_logging();
    // Before the engine, thus no text shows without its catalogue.
    backend::AppState::get().locale().set_default();
    let mut app = QApp::new();
    set_desktop_identity();
    // The registered data must outlive the application, thus it is `static`.
    assert!(
        qtbridge::qresource::register_bytes(RESOURCES),
        "failed to register the QML resource bundle"
    );
    assert!(
        qtbridge::qresource::register_bytes(I18N_RESOURCES),
        "failed to register the i18n resource bundle"
    );
    assert!(
        qtbridge::qresource::register_bytes(REPLAY_RESOURCES),
        "failed to register the replay asset bundle"
    );
    assert!(
        qtbridge::qresource::register_bytes(ENVIRONMENT_RESOURCES),
        "failed to register the environment texture bundle"
    );

    let smoke_scene = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT").is_some()
        || std::env::var_os("ROWPLAY_SMOKE_EXIT_AFTER_FRAMES").is_some();
    let root = if smoke_scene {
        "qrc:/qt/qml/RowPlay/SmokeMain.qml"
    } else {
        "qrc:/qt/qml/RowPlay/Main.qml"
    };

    register_singletons();
    app.add_import_path("qrc:/qt/qml").load_qml_from_file(root);
    backend::trace::mark("app.qml-loaded", "");
    let code = app.run();
    logging::logger("app").info("rowplay-qt exited with status", &[&code]);
    // A gate walk that refused a 3D capture fails after it runs to its end.
    let refused = backend::capture_check::refused_in_process();
    if code == 0 && refused > 0 {
        eprintln!(
            "gate: {refused} 3D capture(s) refused (issue #102); the walk's log names each one \
             and its likely cause"
        );
        return ExitCode::from(3);
    }
    ExitCode::from(u8::try_from(code.clamp(0, 255)).unwrap_or(1))
}

/// Prepares this process for Qt Quick Test (`tests/quick.rs`): opens the
/// services in memory, mounts the QML module and registers the singletons.
///
/// `quick_test_main` loads each test file in its own QML engine, and the
/// `RowPlay` QML files use the singletons by their type names. Thus the
/// types must be registered before the call, and one time only
/// ([`register_singletons`]). Each test process calls this function one
/// time.
///
/// # Panics
///
/// When a resource bundle does not register, or the services are already
/// open.
#[cfg(feature = "quick-test")]
pub fn set_up_quick_test() {
    backend::AppState::open_in_memory();
    register_for_quick_test();
}

/// As [`set_up_quick_test`], but the workout cache is the SQLite file
/// `cache_file`, as in the app. The preferences and the token stay in
/// memory.
///
/// # Panics
///
/// As [`set_up_quick_test`], and when the file cannot be opened.
#[cfg(feature = "quick-test")]
pub fn set_up_quick_test_with_cache_file(cache_file: &std::path::Path) {
    backend::AppState::open_with_cache_file(cache_file);
    register_for_quick_test();
}

#[cfg(feature = "quick-test")]
fn register_for_quick_test() {
    assert!(qtbridge::qresource::register_bytes(RESOURCES));
    assert!(qtbridge::qresource::register_bytes(I18N_RESOURCES));
    register_singletons();
}

#[cfg(test)]
mod tests {
    use super::APP_ID;
    use super::macos_app_menu::{APP_MENU, QT_PREFERENCES, catalogue_ts};

    fn packaging(path: &str) -> String {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/");
        std::fs::read_to_string(format!("{root}{path}"))
            .unwrap_or_else(|error| panic!("read packaging/{path}: {error}"))
    }

    /// The application ID is the name in the desktop entry, the AppStream
    /// component and the macOS bundle.
    #[test]
    fn the_desktop_identity_matches_the_packaging() {
        let desktop = packaging(&format!("linux/{APP_ID}.desktop"));
        assert!(
            desktop.lines().any(|line| line == format!("Icon={APP_ID}")),
            "the desktop entry's icon is not {APP_ID}"
        );
        let metainfo = packaging(&format!("linux/{APP_ID}.metainfo.xml"));
        assert!(metainfo.contains(&format!("<id>{APP_ID}</id>")));
        assert!(metainfo.contains(&format!(
            "<launchable type=\"desktop-id\">{APP_ID}.desktop</launchable>"
        )));
        assert!(packaging("macos/Info.plist").contains(&format!("<string>{APP_ID}</string>")));
    }

    /// Each generated web catalogue has a row, and each row has a catalogue.
    #[test]
    fn every_ui_language_has_a_row() {
        let i18n = concat!(env!("CARGO_MANIFEST_DIR"), "/../../i18n");
        let mut languages: Vec<String> = std::fs::read_dir(i18n)
            .expect("read i18n/")
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                Some(
                    name.strip_prefix("rowplay_")?
                        .strip_suffix(".ts")?
                        .to_owned(),
                )
            })
            .collect();
        languages.sort();
        let rows: Vec<&str> = APP_MENU.iter().map(|entry| entry.language).collect();
        assert_eq!(languages, rows);
    }

    /// A title ends in the ellipsis character, not in three full stops.
    #[test]
    fn settings_titles_end_in_an_ellipsis() {
        for entry in &APP_MENU {
            assert!(
                entry.settings.ends_with('\u{2026}') && !entry.settings.contains("..."),
                "{}: {:?}",
                entry.language,
                entry.settings
            );
        }
    }

    /// The generated source contains the dependency and the Settings title.
    /// The English source contains each application-menu title.
    #[test]
    fn the_catalogue_source_names_the_dependency_and_the_titles() {
        let german = catalogue_ts(&APP_MENU[0]);
        assert!(german.contains("<dependency catalog=\"qtbase_de\"/>"));
        assert!(german.contains(&format!("<source>{QT_PREFERENCES}</source>")));
        assert!(german.contains(&format!(
            "<translation>{}</translation>",
            APP_MENU[0].settings
        )));
        assert_eq!(german.matches("<message>").count(), 1);
        let chinese = catalogue_ts(&APP_MENU[5]);
        assert!(chinese.contains("<dependency catalog=\"qtbase_zh_CN\"/>"));
        let english = catalogue_ts(&APP_MENU[1]);
        assert_eq!(english.matches("<message>").count(), 7);
        assert!(
            english
                .contains("<source>Quit %1</source>\n        <translation>Quit %1</translation>")
        );
    }
}
