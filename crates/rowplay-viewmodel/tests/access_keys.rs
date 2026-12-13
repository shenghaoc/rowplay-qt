// SPDX-License-Identifier: GPL-3.0-or-later
//! No two access keys of a menu or a dialog are the same in a language
//! (ADR 0019). The letters come from the `desktop.mnemonic.*` messages of the
//! catalogues in `i18n/`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use rowplay_viewmodel::library::{sort_field_id, sort_fields};

const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ja", "zh"];

/// The menus and dialogs with access keys, and the ids that each one shows.
fn contexts() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            "application menu",
            vec![
                "nav.dashboard",
                "workoutList.search",
                "pwa.reload",
                "settings.title",
                "nav.about",
            ],
        ),
        (
            "sort menu",
            sort_fields().into_iter().map(sort_field_id).collect(),
        ),
        // The logout dialog shows one of these two, by the state of the token.
        (
            "logout dialog with a token",
            vec!["auth.logout", "workoutList.compareCancel"],
        ),
        (
            "logout dialog without a token",
            vec!["settings.deleteAction", "workoutList.compareCancel"],
        ),
        ("About dialog", vec!["common.dismiss"]),
    ]
}

/// Returns the letter that `&` marks. `&&` is a literal `&`.
fn access_key(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let mut keys = Vec::new();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => {}
                Some(key) => keys.push(key.to_ascii_lowercase()),
                None => return None,
            }
        }
    }
    match keys[..] {
        [key] => Some(key),
        _ => None,
    }
}

/// Returns the access key of each `desktop.mnemonic.<id>` message of `lang`.
fn access_keys(lang: &str) -> BTreeMap<String, char> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../i18n")
        .join(format!("rowplay_{lang}.ts"));
    let catalogue = std::fs::read_to_string(&path).expect("read the catalogue");
    read_access_keys(lang, &catalogue)
}

/// Returns the access key of each `desktop.mnemonic.<id>` message of the `.ts`
/// text of `lang`.
fn read_access_keys(lang: &str, catalogue: &str) -> BTreeMap<String, char> {
    let mut reader = Reader::from_str(catalogue.trim_start_matches('\u{feff}'));
    let mut keys = BTreeMap::new();
    loop {
        let (message, has_content) = match next_event(&mut reader, lang) {
            Event::Start(element) => (element, true),
            Event::Empty(element) => (element, false),
            Event::Eof => return keys,
            _ => continue,
        };
        if message.name().as_ref() != "message" {
            continue;
        }
        let Some(id) = attribute(&message, "id", lang) else {
            continue;
        };
        let Some(id) = id.strip_prefix("desktop.mnemonic.") else {
            continue;
        };
        let at = format!("{lang} {id}");
        assert!(has_content, "{at}: no translation");
        let text = translation(&mut reader, &at);
        let key =
            access_key(&text).unwrap_or_else(|| panic!("{at}: not one access key in {text:?}"));
        assert!(
            keys.insert(id.to_owned(), key).is_none(),
            "{at}: the id occurs twice"
        );
    }
}

/// Reads to the end of the open `<message>` and returns the decoded text of its
/// `<translation>`.
fn translation(reader: &mut Reader<&[u8]>, at: &str) -> String {
    let mut text: Option<String> = None;
    let mut inside = false;
    loop {
        let part = match next_event(reader, at) {
            Event::Start(element) | Event::Empty(element) if inside => {
                panic!("{at}: <{}> in the translation", element.name().as_ref())
            }
            Event::Start(element) if element.name().as_ref() == "translation" => {
                // Qt writes `type` only for a translation that is not complete
                // or not in use.
                if let Some(kind) = attribute(&element, "type", at) {
                    panic!("{at}: the translation is {kind}");
                }
                assert!(text.is_none(), "{at}: two translations");
                text = Some(String::new());
                inside = true;
                continue;
            }
            Event::Empty(element) if element.name().as_ref() == "translation" => {
                panic!("{at}: empty translation")
            }
            Event::End(element) if element.name().as_ref() == "translation" => {
                inside = false;
                continue;
            }
            Event::End(element) if element.name().as_ref() == "message" => break,
            Event::Text(part) if inside => part.xml10_content().into_owned(),
            Event::CData(part) if inside => part.xml10_content().into_owned(),
            Event::GeneralRef(reference) if inside => match reference.resolve_char_ref() {
                Ok(Some(character)) => character.to_string(),
                Ok(None) => resolve_predefined_entity(&reference)
                    .unwrap_or_else(|| panic!("{at}: unknown entity &{};", &*reference))
                    .to_owned(),
                Err(error) => panic!("{at}: {error}"),
            },
            Event::Eof => panic!("{at}: the message does not end"),
            _ => continue,
        };
        if let Some(text) = &mut text {
            text.push_str(&part);
        }
    }
    let text = text.unwrap_or_else(|| panic!("{at}: no translation"));
    assert!(!text.trim().is_empty(), "{at}: empty translation");
    text
}

fn next_event<'a>(reader: &mut Reader<&'a [u8]>, at: &str) -> Event<'a> {
    reader
        .read_event()
        .unwrap_or_else(|error| panic!("{at}: {error}"))
}

/// Returns the decoded value of the attribute `name`.
fn attribute(element: &BytesStart, name: &str, at: &str) -> Option<String> {
    let found = element
        .try_get_attribute(name)
        .unwrap_or_else(|error| panic!("{at}: {error}"))?;
    let value = found
        .normalized_value(XmlVersion::Implicit1_0)
        .unwrap_or_else(|error| panic!("{at}: {error}"));
    Some(value.into_owned())
}

#[test]
fn access_keys_are_unique_in_each_menu_and_dialog() {
    let contexts = contexts();
    let listed: BTreeSet<&str> = contexts.iter().flat_map(|(_, ids)| ids.clone()).collect();
    let mut defects = Vec::new();
    for lang in LANGUAGES {
        let keys = access_keys(lang);
        // A new access key must get a context here, or nothing examines it.
        let found: BTreeSet<&str> = keys.keys().map(String::as_str).collect();
        assert_eq!(found, listed, "{lang}: the ids with an access key");
        for (context, ids) in &contexts {
            let mut owners = BTreeMap::new();
            for id in ids {
                if let Some(other) = owners.insert(keys[*id], *id) {
                    defects.push(format!(
                        "{lang} {context}: {other} and {id} have {:?}",
                        keys[*id]
                    ));
                }
            }
        }
    }
    assert!(defects.is_empty(), "{}", defects.join("\n"));
}

#[test]
fn the_marker_is_read_past_a_literal_ampersand() {
    assert_eq!(access_key("&Account && data"), Some('a'));
    assert_eq!(access_key("Account && &data"), Some('d'));
    assert_eq!(access_key("重放(&R)"), Some('r'));
    assert_eq!(access_key("no marker"), None);
    assert_eq!(access_key("&two &keys"), None);
}

#[test]
fn each_spelling_of_the_marker_gives_the_same_key() {
    for marker in ["&amp;", "&#38;", "&#x26;"] {
        let catalogue = format!(
            r#"<!DOCTYPE TS><TS><context>
                <message id="desktop.mnemonic.workoutList.sortTime">
                    <source></source>
                    <translation>{marker}Duration</translation>
                </message>
            </context></TS>"#
        );
        let keys = read_access_keys("en", &catalogue);
        assert_eq!(keys.get("workoutList.sortTime"), Some(&'d'), "{marker}");
    }
}
