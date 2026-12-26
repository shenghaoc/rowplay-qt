// SPDX-License-Identifier: GPL-3.0-or-later
//! The titles of the macOS application menu in each UI language (ADR 0013).
//!
//! The Cocoa plugin of Qt translates the role items in the
//! `MAC_APPLICATION_MENU` context (`qt_mac_applicationmenu_string`, qtbase
//! v6.11.2, `qcocoamenuitem.mm`). `build.rs` compiles this table into each
//! `qml_<lang>.qm`.
//!
//! The title is not a `qsTrId` id: `i18n/` holds only the generated web
//! catalogues. `build.rs`, the unit tests and the QML runtime gate use this
//! file through `#[path]`.

/// The Qt catalogue and the Settings title of one UI language.
pub(crate) struct AppMenuCatalogue {
    /// The language code of the app: `i18n/rowplay_<language>.ts` and
    /// `Qt.uiLanguage`.
    pub language: &'static str,
    /// The Qt catalogue: `qtbase_<qtbase>.qm`. Qt names Simplified Chinese
    /// `zh_CN`.
    pub qtbase: &'static str,
    /// The title of the Preferences item, as macOS 13 and later apps give it
    /// (`docs/source-map.md`).
    pub settings: &'static str,
}

/// All UI languages, in the alphabetical order of `i18n/`.
pub(crate) const APP_MENU: [AppMenuCatalogue; 6] = [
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

/// The Qt translation context of the application menu.
pub(crate) const QT_CONTEXT: &str = "MAC_APPLICATION_MENU";

/// The Qt source string for the title of the Preferences item.
pub(crate) const QT_PREFERENCES: &str = "Preferences...";

/// All `MAC_APPLICATION_MENU` source strings (qtbase v6.11.2,
/// `application_menu_strings` in `qcocoamenuitem.mm`).
///
/// `qtbase_en.qm` holds no messages, thus the English catalogue gives each
/// title. Without them, the English menu gets a translation from the
/// `qt_<system locale>.qm` that `QQmlApplicationEngine` installs at start-up
/// if Qt has it.
pub(crate) const QT_SOURCES: [&str; 7] = [
    "About %1",
    QT_PREFERENCES,
    "Services",
    "Hide %1",
    "Hide Others",
    "Show All",
    "Quit %1",
];

/// Returns the `.ts` source that `build.rs` compiles into
/// `qml_<language>.qm`: the dependency on the Qt catalogue and the
/// `MAC_APPLICATION_MENU` titles.
#[must_use]
pub(crate) fn catalogue_ts(entry: &AppMenuCatalogue) -> String {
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
