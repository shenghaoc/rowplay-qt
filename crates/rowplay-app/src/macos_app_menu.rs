// SPDX-License-Identifier: GPL-3.0-or-later
//! The macOS application menu's titles in each UI language (#80, ADR 0013).
//!
//! The About, Preferences and Quit items carry `Qt.labs.platform` menu-item
//! roles, so Qt's Cocoa plugin moves them into the application menu and
//! titles them itself: `qt_mac_applicationmenu_string` (qtbase v6.11.2,
//! `qcocoamenuitem.mm`) looks up "About %1", "Preferences..." and "Quit %1"
//! through `QCoreApplication::translate` in the `MAC_APPLICATION_MENU`
//! context (after a `QMenuBar` lookup that no Qt catalogue fills), and the
//! item's own `text:` is discarded.
//!
//! `build.rs` compiles this table into every `qml_<lang>.qm`, the catalogue
//! `QQmlApplicationEngine` loads (and reloads on every `Qt.uiLanguage`
//! change) from `:/qt/qml/RowPlay/i18n/`:
//! - the catalogue declares a dependency on Qt's own `qtbase_<qt>.qm`,
//!   which `build.rs` embeds beside it, so Qt's strings (the application
//!   menu's included) follow the UI language;
//! - it carries an app-owned `MAC_APPLICATION_MENU` translation of
//!   "Preferences..." in the platform's macOS 13+ wording. `QTranslator`
//!   searches a catalogue's own messages before its dependencies', so this
//!   one wins over qtbase's "Einstellungen...", "Preferencias…" and so on.
//!
//! It is not a `Tr.t` id and not a web key: it lives outside `i18n/`, which
//! holds only the generated web catalogues.
//!
//! Shared by `build.rs`, which compiles it, the app's unit tests and the
//! QML runtime gate, which checks it at run time (all through `#[path]`).

/// One UI language's Qt catalogue and Settings title.
pub struct AppMenuCatalogue {
    /// The app's language code: `i18n/rowplay_<language>.ts` and the value
    /// `Main.qml` assigns to `Qt.uiLanguage`.
    pub language: &'static str,
    /// Qt's catalogue for that language: `qtbase_<qtbase>.qm` in
    /// `QT_INSTALL_TRANSLATIONS`. Qt names Simplified Chinese `zh_CN`.
    pub qtbase: &'static str,
    /// The Preferences item's title: what macOS 13+ apps call the item in
    /// that language (checked against macOS's own apps: TextEdit's
    /// application menu, read by the release workflow's macOS leg with
    /// `tools/package/macos-app-menu.py`; see `docs/source-map.md`).
    pub settings: &'static str,
}

/// Every UI language, in the order of `i18n/` (alphabetical).
pub const APP_MENU: [AppMenuCatalogue; 6] = [
    AppMenuCatalogue {
        language: "de",
        qtbase: "de",
        settings: "Einstellungen …",
    },
    AppMenuCatalogue {
        language: "en",
        qtbase: "en",
        settings: "Settings…",
    },
    AppMenuCatalogue {
        language: "es",
        qtbase: "es",
        settings: "Ajustes…",
    },
    AppMenuCatalogue {
        language: "fr",
        qtbase: "fr",
        settings: "Réglages…",
    },
    AppMenuCatalogue {
        language: "ja",
        qtbase: "ja",
        settings: "設定…",
    },
    AppMenuCatalogue {
        language: "zh",
        qtbase: "zh_CN",
        settings: "设置…",
    },
];

/// The `MAC_APPLICATION_MENU` context Qt's Cocoa plugin translates in.
pub const QT_CONTEXT: &str = "MAC_APPLICATION_MENU";

/// Qt's source string for the Preferences item's title.
pub const QT_PREFERENCES: &str = "Preferences...";

/// Every `MAC_APPLICATION_MENU` source string (qtbase v6.11.2,
/// `qcocoamenuitem.mm`'s `application_menu_strings`): About, Preferences
/// and Quit, and the items Qt adds itself (Services, Hide, Hide Others,
/// Show All).
///
/// `qtbase_en.qm` holds no messages, so the English catalogue states these
/// titles itself, identical to the source. Without them, Qt's English menu
/// would take a translation from whichever other catalogue is installed:
/// `QQmlApplicationEngine` also installs `qt_<system locale>.qm` from Qt's
/// own translations directory at start-up (found in a development build,
/// absent from the macOS bundle), and an English UI on a German Mac would
/// read "Über rowplay-qt".
pub const QT_SOURCES: [&str; 7] = [
    "About %1",
    QT_PREFERENCES,
    "Services",
    "Hide %1",
    "Hide Others",
    "Show All",
    "Quit %1",
];

/// The `.ts` source `build.rs` compiles into `qml_<language>.qm` together
/// with `i18n/rowplay_<language>.ts`: the dependency on Qt's catalogue and
/// the app-owned `MAC_APPLICATION_MENU` titles.
#[must_use]
pub fn catalogue_ts(entry: &AppMenuCatalogue) -> String {
    let messages: String = QT_SOURCES
        .iter()
        .filter_map(|&source| {
            let translation = if source == QT_PREFERENCES {
                entry.settings
            } else if entry.language == "en" {
                source
            } else {
                return None;
            };
            Some(format!(
                "    <message>\n        <source>{}</source>\n        <translation>{}</translation>\n    </message>\n",
                xml_escape(source),
                xml_escape(translation)
            ))
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE TS>\n<TS version=\"2.1\" language=\"{}\">\n<dependencies>\n    <dependency catalog=\"qtbase_{}\"/>\n</dependencies>\n<context>\n    <name>{QT_CONTEXT}</name>\n{messages}</context>\n</TS>\n",
        entry.language, entry.qtbase
    )
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
