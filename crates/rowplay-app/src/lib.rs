// SPDX-License-Identifier: GPL-3.0-or-later
//! rowplay-qt desktop application: the code behind the `rowplay-app`
//! binary, whose `main` calls [`run`].
//!
//! Registers the `RowPlay` QML singletons (Library, Detail, Settings, Sync,
//! Live, Replay — thin adapters over `rowplay-viewmodel` and
//! `rowplay-platform`), mounts the QML module and the compiled translations,
//! and shows the app shell. The Phase 0 smoke window stays available for the
//! stack screenshot test (`ROWPLAY_SMOKE_SCREENSHOT` /
//! `ROWPLAY_SMOKE_EXIT_AFTER_FRAMES`).
//!
//! Before anything else it opens the log file (issue #172,
//! `rowplay_platform::logging`): a release build started from a desktop
//! launcher has nowhere visible for stderr.

#![forbid(unsafe_code)]

mod backend;
// The macOS application menu's titles: compiled into the catalogues by
// `build.rs`, so the binary itself never reads the table.
#[cfg(test)]
mod macos_app_menu;
mod replay;
mod smoke;

use std::process::ExitCode;

use qtbridge::QApp;
use rowplay_platform::logging::{self, StderrEcho};
use rowplay_platform::paths;

/// The freedesktop application ID: the desktop entry's file name without
/// `.desktop`, the AppStream component ID and the macOS bundle identifier
/// (`packaging/`). ADR 0018. Read at run time on Linux only; the tests pin
/// it to `packaging/` on every platform.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const APP_ID: &str = "io.github.shenghaoc.rowplay";

/// The `qml/` tree, compiled to a binary Qt resource by `build.rs`.
static RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay.rcc"));
/// The `i18n/` catalogues, compiled by `build.rs` with `lrelease` to
/// `:/qt/qml/RowPlay/i18n/qml_<lang>.qm`, where `QQmlApplicationEngine`
/// picks them up when `Qt.uiLanguage` changes, and Qt's own
/// `qtbase_<lang>.qm` beside them, which each `qml_<lang>.qm` depends on
/// (the macOS application menu's titles, #80: `macos_app_menu`).
static I18N_RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_i18n.rcc"));
/// The balsam-converted replay packs (Phase 5a): the generated
/// `RowPlay.ReplayAssets` module with the rig and athlete components and
/// their meshes. See `build.rs` for why the scene loads through balsam
/// instead of `RuntimeLoader`.
static REPLAY_RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_replay.rcc"));
/// The venue surface textures (Phase 6b): the Poly Haven set derivatives and
/// the bake's procedural maps, under `/qt/qml/RowPlay/Environments/…`. Bound
/// to venue materials only at High and Ultra (the environments README tiers).
static ENVIRONMENT_RESOURCES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/rowplay_environments.rcc"));

/// Names the desktop entry that launches this process (ADR 0018). Without it
/// Qt falls back to the executable's name: the Wayland `app_id` and X11's
/// `_KDE_NET_WM_DESKTOP_FILE` / `_GTK_APPLICATION_ID` read `rowplay-qt`
/// (`rowplay-app` under Cargo), which names no desktop entry, so a task
/// manager or dock has to guess which launcher, icon and pin a window
/// belongs to. Qt reads the name when it creates a window, so it is set
/// before any QML loads. Linux only: macOS takes the identity from the
/// bundle's `Info.plist` and Windows from the executable, and neither
/// platform reads this value.
fn set_desktop_identity() {
    #[cfg(target_os = "linux")]
    cxx_qt_lib::QGuiApplication::set_desktop_file_name(&cxx_qt_lib::QString::from(APP_ID));
}

/// Opens the log file and records the start (issue #172). Debug builds also
/// print every line to the terminal; a release build prints only while
/// stderr is one, so a desktop launch writes the file alone. Without a log
/// folder (no home directory, a read-only disk) lines stay on stderr.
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

/// Records a panic in the log file before the default hook prints it to
/// stderr: a release build's panic would otherwise leave no trace at all.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        logging::file_logger("panic").error("rowplay-qt panicked:", &[info]);
        default_hook(info);
    }));
}

/// Starts the app and runs it to its end: the `main` of the `rowplay-app`
/// binary.
pub fn run() -> ExitCode {
    // The replay-entry trace's clock starts here (ROWPLAY_REPLAY_TRACE).
    backend::trace::start();
    start_logging();
    let mut app = QApp::new();
    app.application_name("rowplay-qt");
    set_desktop_identity();
    // The registered data must outlive the application: a `static` guarantees that.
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

    // The Phase 0 smoke scene keeps its own window so the stack screenshot
    // test exercises the same QML it always has.
    let smoke_scene = std::env::var_os("ROWPLAY_SMOKE_SCREENSHOT").is_some()
        || std::env::var_os("ROWPLAY_SMOKE_EXIT_AFTER_FRAMES").is_some();
    let root = if smoke_scene {
        "qrc:/qt/qml/RowPlay/SmokeMain.qml"
    } else {
        "qrc:/qt/qml/RowPlay/Main.qml"
    };

    app.register::<smoke::SmokeBackend>()
        .register::<backend::library::LibraryBackend>()
        .register::<backend::detail::DetailBackend>()
        .register::<backend::settings::SettingsBackend>()
        .register::<backend::sync::SyncBackend>()
        .register::<backend::live::LiveBackend>()
        .register::<backend::replay::ReplayBackend>()
        .add_import_path("qrc:/qt/qml")
        .load_qml_from_file(root);
    backend::trace::mark("app.qml-loaded", "");
    let code = app.run();
    logging::logger("app").info("rowplay-qt exited with status", &[&code]);
    // Issue #102: a gate walk that refused a 3D capture ran to its end, but
    // it fails; the walk's "gate capture REFUSED" lines say why.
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
/// services in memory, mounts the QML module and registers the singletons
/// that the tested QML uses.
///
/// `quick_test_main` loads each test file in its own QML engine, and the
/// `RowPlay` QML files use the singletons by their type names. Thus the
/// types must be registered before the call, as [`run`] registers them, and
/// one time only: a second registration of a type is an error. Each test
/// process calls this function one time.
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
    use qtbridge::QmlElement;

    assert!(qtbridge::qresource::register_bytes(RESOURCES));
    assert!(qtbridge::qresource::register_bytes(I18N_RESOURCES));
    <backend::settings::SettingsBackend as QmlElement>::register();
    <backend::sync::SyncBackend as QmlElement>::register();
    <backend::library::LibraryBackend as QmlElement>::register();
    <backend::detail::DetailBackend as QmlElement>::register();
    <backend::live::LiveBackend as QmlElement>::register();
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

    /// The name Qt hands the window system must name the desktop entry the
    /// AppImage ships, the AppStream component and the macOS bundle.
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

    /// Every generated web catalogue has a row, and every row a catalogue:
    /// `build.rs` refuses to build otherwise, and this names the gap first.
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

    /// A title ends in the ellipsis character, as macOS writes it, never in
    /// three full stops (Qt's own source string).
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

    /// The generated source names the dependency and the override, and the
    /// English one pins every application-menu title.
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
