// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt-free i18n parity checks (Phase 4, spec R7.5), run in CI:
//!
//! 1. every id in the committed `i18n/rowplay_*.ts` catalogues is either a
//!    web key (908 at the pinned web commit, pinned in `WEB_KEYS` with
//!    their fingerprint) or a desktop supplement id. A
//!    supplement message carries the generator's `<extracomment>` mark, and
//!    the marked ids must be exactly the ids `tools/convert-locales.mjs`
//!    declares: those in `DESKTOP_SUPPLEMENT`, and `desktop.mnemonic.<key>`
//!    for each key in its access-key table `ACCESS_KEYS`. So an id that is
//!    neither cannot pass as either. All six catalogues share that key set,
//!    the `<oldsource>` texts and the marks;
//! 2. a web translation may drop a `{name}` placeholder but never add one,
//!    and a supplement entry has the English placeholder set in every
//!    language;
//! 3. every translation id used by a literal `Tr.t("…")` call in `qml/` is a
//!    web key or a supplement id;
//! 4. when the pinned web checkout (`reference/rowplay`) and Node are
//!    available, `tools/convert-locales.mjs --check` confirms the committed
//!    catalogues match a fresh regeneration (skipped in CI, which has
//!    neither). That run compares the unmarked ids with the web's own keys;
//!    CI compares them with `WEB_KEYS`, so an id renamed in every catalogue
//!    fails there too;
//! 5. the access keys (#104, ADR 0019): every `desktop.mnemonic.<key>` text
//!    marks one letter of its language's string, outside its `{name}`
//!    placeholders, every key has a letter in all six languages, the letters
//!    are unique within each listed menu and dialog, every `Tr.m` call names
//!    a listed key, and no QML shortcut takes an Alt+letter chord from them.
//!
//! The `.ts` files are generated deterministically by
//! `tools/convert-locales.mjs`, so a small hand-rolled scanner is enough —
//! no XML dependency in the Qt-free workspace. The checks return their
//! findings, so the self-tests at the end can prove each one fires.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const LANGUAGES: [&str; 6] = ["en", "zh", "de", "es", "fr", "ja"];

/// The web `en` key set at the commit pinned in `docs/source-map.md`, as a
/// count and a fingerprint of the sorted keys (`web_key_fingerprint`). CI
/// has no web checkout, so these stand in for the keys: an id renamed in
/// every catalogue keeps the count but changes the fingerprint. When the
/// web pin moves, regenerate the catalogues and take both values from the
/// failure message.
const WEB_KEYS: WebKeys = WebKeys {
    count: 908,
    fingerprint: 0x564d_a00f_7838_a79e,
};

#[derive(Clone, Copy, Debug)]
struct WebKeys {
    count: usize,
    fingerprint: u64,
}

/// FNV-1a (64-bit) over the ids in order, each followed by `\n`.
fn web_key_fingerprint<'a>(ids: impl IntoIterator<Item = &'a str>) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for id in ids {
        for byte in id.bytes().chain(std::iter::once(b'\n')) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The `<extracomment>` the generator puts on every supplement message
/// (`SUPPLEMENT_NOTE` in `tools/convert-locales.mjs`).
const SUPPLEMENT_NOTE: &str =
    "Desktop supplement: no web key (tools/convert-locales.mjs, docs/source-map.md).";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// One message of a generated catalogue.
#[derive(Clone, Debug)]
struct Message {
    id: String,
    oldsource: String,
    translation: String,
    /// Carries the generator's supplement mark.
    supplement: bool,
}

/// Extracts the messages of a generated `.ts` file. `<source>` is empty in
/// the canonical ID-based shape (lrelease only embeds the id lookup then);
/// the English text lives in `<oldsource>`. Values may span lines (the docs
/// markdown), so the scanner works on the whole text between `<message …>`
/// and `</message>`.
fn parse_ts(path: &Path) -> Vec<Message> {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut messages = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("<message id=\"") {
        rest = &rest[start + "<message id=\"".len()..];
        let id_end = rest.find('"').expect("message id closes");
        let id = rest[..id_end].to_owned();
        rest = &rest[id_end..];
        let end = rest.find("</message>").expect("message closes");
        let block = &rest[..end];
        rest = &rest[end..];

        let source = extract_element(block, "source").unwrap_or_default();
        assert!(
            source.is_empty(),
            "{}: <source> must be empty for id-based lookup (got {source:?})",
            path.display()
        );
        let supplement = match extract_element(block, "extracomment") {
            None => false,
            Some(note) if unescape(&note) == SUPPLEMENT_NOTE => true,
            Some(note) => panic!(
                "{}: {id}: unexpected <extracomment> {note:?} (the generator writes only \
                 the supplement mark)",
                path.display()
            ),
        };
        let oldsource = extract_element(block, "oldsource").unwrap_or_default();
        let translation = extract_element(block, "translation").unwrap_or_default();
        messages.push(Message {
            id: unescape(&id),
            oldsource: unescape(&oldsource),
            translation: unescape(&translation),
            supplement,
        });
    }
    messages
}

fn extract_element(block: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = block.find(&open)? + open.len();
    let end = start + block[start..].find(&close)?;
    Some(block[start..end].to_owned())
}

/// `{name}` placeholder tokens in a message, web `interpolate` syntax.
fn placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        match rest.find('}') {
            Some(close) => {
                let name = &rest[..close];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    found.insert(name.to_owned());
                }
                rest = &rest[close + 1..];
            }
            None => break,
        }
    }
    found
}

/// The keys of the `const <name> = new Map([` block in
/// `tools/convert-locales.mjs`, read from the script's text (one `["id", {`
/// per entry, as its comment asks).
fn declared_map_keys(script: &str, name: &str) -> BTreeSet<String> {
    let start = script
        .find(&format!("const {name} = new Map(["))
        .unwrap_or_else(|| panic!("{name} block in tools/convert-locales.mjs"));
    let body = &script[start..];
    let end = body
        .find("\n]);")
        .unwrap_or_else(|| panic!("{name} block closes with `]);` at the start of a line"));
    let entry = regex::Regex::new(r#"(?m)^\s*\["([A-Za-z0-9_.]+)",\s*\{"#).expect("regex");
    let mut ids = BTreeSet::new();
    for captures in entry.captures_iter(&body[..end]) {
        let id = captures[1].to_owned();
        assert!(ids.insert(id.clone()), "{name} declares {id} twice");
    }
    assert!(
        !ids.is_empty(),
        "no {name} entries found — the scanner pattern is stale"
    );
    ids
}

/// The ids `tools/convert-locales.mjs` declares in `DESKTOP_SUPPLEMENT`.
fn declared_supplement_ids(script: &str) -> BTreeSet<String> {
    declared_map_keys(script, "DESKTOP_SUPPLEMENT")
}

/// The keys of the supplement's access-key table, `ACCESS_KEYS`: each has a
/// `desktop.mnemonic.<key>` supplement id.
fn declared_access_keys(script: &str) -> BTreeSet<String> {
    declared_map_keys(script, "ACCESS_KEYS")
}

fn load_catalogues() -> Vec<(&'static str, Vec<Message>)> {
    let i18n = repo_root().join("i18n");
    LANGUAGES
        .iter()
        .map(|&language| {
            (
                language,
                parse_ts(&i18n.join(format!("rowplay_{language}.ts"))),
            )
        })
        .collect()
}

fn load_generator_script() -> String {
    let path = repo_root().join("tools/convert-locales.mjs");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Every supplement id the generator declares: `DESKTOP_SUPPLEMENT`'s, and an
/// access id per `ACCESS_KEYS` key.
fn load_declared_supplement() -> BTreeSet<String> {
    let script = load_generator_script();
    let mut ids = declared_supplement_ids(&script);
    ids.extend(
        declared_access_keys(&script)
            .into_iter()
            .map(|key| format!("{ACCESS_KEY_PREFIX}{key}")),
    );
    ids
}

/// The key-set, mark and placeholder rules (items 1 and 2 of the module
/// docs). `catalogues` starts with `en`.
fn catalogue_problems(
    catalogues: &[(&str, Vec<Message>)],
    declared: &BTreeSet<String>,
    web_keys: WebKeys,
) -> Vec<String> {
    let mut problems = Vec::new();
    let (first, english_messages) = &catalogues[0];
    assert_eq!(*first, "en", "the first catalogue must be en");

    let mut english: BTreeMap<&str, &Message> = BTreeMap::new();
    for message in english_messages {
        if english.insert(&message.id, message).is_some() {
            problems.push(format!("en: duplicate id {}", message.id));
        }
    }
    let marked: BTreeSet<String> = english
        .values()
        .filter(|m| m.supplement)
        .map(|m| m.id.clone())
        .collect();
    for id in marked.difference(declared) {
        problems.push(format!(
            "en: {id} is marked as a supplement id but DESKTOP_SUPPLEMENT does not declare it"
        ));
    }
    for id in declared.difference(&marked) {
        problems.push(format!(
            "en: DESKTOP_SUPPLEMENT declares {id} but the catalogue has no supplement message for it"
        ));
    }
    // `english` is sorted by id, so the fingerprint sees the keys in order.
    let web: Vec<&str> = english
        .values()
        .filter(|m| !m.supplement)
        .map(|m| m.id.as_str())
        .collect();
    let fingerprint = web_key_fingerprint(web.iter().copied());
    if web.len() != web_keys.count {
        problems.push(format!(
            "en: {} web ids, expected {} (the pinned web's en key set; these have \
             fingerprint {fingerprint:#018x})",
            web.len(),
            web_keys.count
        ));
    } else if fingerprint != web_keys.fingerprint {
        problems.push(format!(
            "en: the {} unmarked ids are not the pinned web's en key set: fingerprint \
             {fingerprint:#018x}, expected {:#018x}. An id was renamed or invented; after a \
             web pin bump, update WEB_KEYS",
            web.len(),
            web_keys.fingerprint
        ));
    }

    for (language, messages) in catalogues {
        let mut seen = BTreeSet::new();
        for message in messages {
            let id = &message.id;
            if !seen.insert(id.as_str()) {
                problems.push(format!("{language}: duplicate id {id}"));
            }
            let Some(english_message) = english.get(id.as_str()) else {
                problems.push(format!("{language}: id not in the en key set: {id}"));
                continue;
            };
            if message.oldsource != english_message.oldsource {
                problems.push(format!(
                    "{language}: <oldsource> for {id} must equal the English text"
                ));
            }
            if message.supplement != english_message.supplement {
                problems.push(format!(
                    "{language}: {id} is marked differently from en (supplement: {})",
                    message.supplement
                ));
            }
            if message.translation.is_empty() {
                problems.push(format!(
                    "{language}: empty translation for {id} (missing keys must be filled with \
                     the English value, matching the web fallback)"
                ));
            }
            let english_set = placeholders(&english_message.oldsource);
            let translated = placeholders(&message.translation);
            if english_message.supplement {
                // The supplement is ours: every language substitutes the
                // same values, so the sets match exactly.
                if translated != english_set {
                    problems.push(format!(
                        "{language}: supplement entry {id} has placeholders {translated:?}, \
                         en has {english_set:?}"
                    ));
                }
            } else {
                // Placeholder parity is one-directional for web keys, like
                // the web: a translation may drop a placeholder (the web fr
                // `dashboard.emptyTrend` once hardcoded "Une seule séance"
                // instead of "{n} session" — see docs/source-map.md), but a
                // placeholder the English source lacks would never be
                // substituted and would show as a literal "{name}" bug.
                let extra: Vec<_> = translated.difference(&english_set).cloned().collect();
                if !extra.is_empty() {
                    problems.push(format!(
                        "{language}: translation for {id} has placeholders absent from the \
                         English source: {extra:?}"
                    ));
                }
            }
        }
        if seen.len() != english.len() {
            problems.push(format!(
                "{language}: {} ids, en has {}",
                seen.len(),
                english.len()
            ));
        }
    }
    problems
}

/// Item 3: every literal `Tr.t` id is a web key or a supplement id.
fn qml_id_problems(
    uses: &[(String, String)],
    web: &BTreeSet<String>,
    supplement: &BTreeSet<String>,
) -> Vec<String> {
    uses.iter()
        .filter(|(_, id)| !web.contains(id) && !supplement.contains(id))
        .map(|(file, id)| {
            format!("{file}: Tr.t id \"{id}\" is neither a web key nor a desktop supplement id")
        })
        .collect()
}

fn all_qml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read qml dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            all_qml_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "qml") {
            out.push(path);
        }
    }
}

#[test]
fn every_catalogue_has_the_web_and_supplement_key_set() {
    let problems = catalogue_problems(&load_catalogues(), &load_declared_supplement(), WEB_KEYS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_supplement_entry_has_one_placeholder_set() {
    // Covered by catalogue_problems too; kept as its own test so a failure
    // names the rule.
    let catalogues = load_catalogues();
    let english: BTreeMap<&str, &Message> =
        catalogues[0].1.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut checked = 0usize;
    for (language, messages) in &catalogues {
        for message in messages.iter().filter(|m| m.supplement) {
            let english_set = placeholders(&english[message.id.as_str()].oldsource);
            assert_eq!(
                placeholders(&message.translation),
                english_set,
                "{language}: supplement entry {} has a placeholder set that differs from en",
                message.id
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no supplement messages found");
}

#[test]
fn every_translation_id_used_in_qml_exists() {
    let catalogues = load_catalogues();
    let (web, supplement): (Vec<&Message>, Vec<&Message>) =
        catalogues[0].1.iter().partition(|m| !m.supplement);
    let web: BTreeSet<String> = web.into_iter().map(|m| m.id.clone()).collect();
    let supplement: BTreeSet<String> = supplement.into_iter().map(|m| m.id.clone()).collect();

    // Literal `Tr.t("some.id"` / `.t("some.id"` call sites. Dynamic ids are
    // not allowed (spec R7.5): the scanner only recognises literals, and a
    // dynamic call would silently escape the check — hence the strict
    // follow-character assertion below.
    let pattern = regex::Regex::new(r#"\.t\(\s*"([A-Za-z0-9_.]+)"\s*[,)]"#).expect("regex");
    let mut qml_files = Vec::new();
    all_qml_files(&repo_root().join("qml"), &mut qml_files);
    assert!(!qml_files.is_empty(), "no QML files found");

    let mut uses = Vec::new();
    for path in qml_files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for captures in pattern.captures_iter(&text) {
            uses.push((path.display().to_string(), captures[1].to_owned()));
        }
    }
    assert!(
        !uses.is_empty(),
        "no Tr.t(…) ids found in qml/ — the scanner pattern is stale"
    );
    let problems = qml_id_problems(&uses, &web, &supplement);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn committed_catalogues_match_a_fresh_regeneration() {
    let root = repo_root();
    let locales = root.join("reference/rowplay/src/lib/locales");
    if !locales.is_dir() {
        eprintln!("skipping regeneration check: no reference/rowplay checkout (CI)");
        return;
    }
    let node = Command::new("node").arg("--version").output();
    if node.is_err() {
        eprintln!("skipping regeneration check: node is not installed");
        return;
    }
    let status = Command::new("node")
        .arg(root.join("tools/convert-locales.mjs"))
        .arg("--check")
        .current_dir(&root)
        .status()
        .expect("run convert-locales.mjs --check");
    assert!(
        status.success(),
        "i18n/rowplay_*.ts are stale: rerun `node tools/convert-locales.mjs`"
    );
}

// ---- Access keys (#104, ADR 0019) ----

/// The generated access-key ids, `desktop.mnemonic.<key>`, where the key is
/// a web key or a supplement id.
const ACCESS_KEY_PREFIX: &str = "desktop.mnemonic.";

/// Languages that write an access key as a Latin letter in parentheses after
/// the text (`取消(&C)`, the Windows convention); the others mark a letter of
/// the text itself (`&Cancel`).
const SUFFIX_LANGUAGES: [&str; 2] = ["zh", "ja"];

/// Where a context's QML names its keys.
enum KeySource {
    /// One `Tr.m("key")` literal per key.
    Literals,
    /// One call over a model, written as given (the sort menu's Repeater);
    /// its keys come from the view-model, which builds that model.
    Dynamic(&'static str),
}

/// One menu or dialog whose controls carry access keys. Its letters must be
/// unique in every language. Letters of different contexts never meet: an
/// open menu or a modal dialog takes the keyboard, and Qt blocks the window's
/// shortcuts behind it (`QQuickShortcutContext::isBlockedByPopup`).
struct AccessKeyContext {
    name: &'static str,
    file: &'static str,
    source: KeySource,
    keys: Vec<&'static str>,
}

/// Every access-key context. A control gets a letter only by being listed
/// here: `every_tr_m_call_names_a_listed_access_key` fails on any other.
fn access_key_contexts() -> Vec<AccessKeyContext> {
    use rowplay_viewmodel::library::{sort_field_id, sort_fields};
    vec![
        AccessKeyContext {
            name: "the application menu",
            file: "qml/RowPlay/Main.qml",
            source: KeySource::Literals,
            keys: vec![
                "nav.dashboard",
                "workoutList.search",
                "pwa.reload",
                "settings.title",
                "nav.about",
            ],
        },
        AccessKeyContext {
            name: "the sort menu",
            file: "qml/RowPlay/SidebarPanel.qml",
            source: KeySource::Dynamic("Tr.m(modelData)"),
            keys: sort_fields().map(sort_field_id).to_vec(),
        },
        AccessKeyContext {
            name: "the logout dialog",
            file: "qml/RowPlay/SettingsScreen.qml",
            source: KeySource::Literals,
            keys: vec![
                "auth.logout",
                "settings.deleteAction",
                "workoutList.compareCancel",
            ],
        },
        AccessKeyContext {
            name: "the About dialog",
            file: "qml/RowPlay/Main.qml",
            source: KeySource::Literals,
            keys: vec!["common.dismiss"],
        },
    ]
}

#[derive(Debug, PartialEq)]
enum AccessKeyForm {
    /// A letter of the text: `Ab&melden`.
    Inline,
    /// A letter in parentheses after the text: `取消(&C)`.
    Suffix,
}

/// An access-key text read as Qt reads it (`QKeySequence::mnemonic`,
/// `QQuickMnemonicLabel`): `&&` is a literal `&` and `&X` marks X.
#[derive(Debug)]
struct AccessKey {
    /// The text the control shows, without the suffix in the suffix form.
    shown: String,
    letter: char,
    /// In the inline form, the index in `shown` (in characters) of the
    /// marked letter.
    at: usize,
    form: AccessKeyForm,
}

fn parse_access_key(marked: &str) -> Result<AccessKey, String> {
    let chars: Vec<char> = marked.chars().collect();
    let mut shown: Vec<char> = Vec::new();
    let mut marker: Option<(char, usize)> = None;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            match chars.get(i + 1) {
                Some('&') => {
                    shown.push('&');
                    i += 2;
                    continue;
                }
                Some(&letter) => {
                    if marker.is_some() {
                        return Err(format!("more than one access key in {marked:?}"));
                    }
                    marker = Some((letter, shown.len()));
                    i += 1;
                    continue;
                }
                None => return Err(format!("a trailing & in {marked:?}")),
            }
        }
        shown.push(chars[i]);
        i += 1;
    }
    let Some((letter, at)) = marker else {
        return Err(format!("no access key in {marked:?}"));
    };
    if !letter.is_ascii_alphanumeric() {
        return Err(format!(
            "the access key {letter:?} in {marked:?} is not an ASCII letter or digit"
        ));
    }
    let n = shown.len();
    if n >= 3 && at == n - 2 && shown[n - 3] == '(' && shown[n - 1] == ')' {
        return Ok(AccessKey {
            shown: shown[..n - 3].iter().collect(),
            letter,
            at,
            form: AccessKeyForm::Suffix,
        });
    }
    Ok(AccessKey {
        shown: shown.into_iter().collect(),
        letter,
        at,
        form: AccessKeyForm::Inline,
    })
}

/// `language → id → translation` for all six catalogues.
fn catalogues() -> BTreeMap<&'static str, BTreeMap<String, String>> {
    load_catalogues()
        .into_iter()
        .map(|(language, messages)| {
            let messages = messages
                .into_iter()
                .map(|message| (message.id, message.translation))
                .collect();
            (language, messages)
        })
        .collect()
}

/// The keys that have an access key, from the English catalogue.
fn access_key_keys(
    catalogues: &BTreeMap<&'static str, BTreeMap<String, String>>,
) -> BTreeSet<String> {
    catalogues["en"]
        .keys()
        .filter_map(|id| id.strip_prefix(ACCESS_KEY_PREFIX))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_parser_reads_access_keys_as_qt_does() {
    let key = parse_access_key("&Account && data").expect("inline");
    assert_eq!(
        (key.shown.as_str(), key.letter, key.form),
        ("Account & data", 'A', AccessKeyForm::Inline)
    );
    let key = parse_access_key("Ab&melden").expect("inline");
    assert_eq!(
        (key.shown.as_str(), key.letter, key.at),
        ("Abmelden", 'm', 2)
    );
    let key = parse_access_key("取消(&C)").expect("suffix");
    assert_eq!(
        (key.shown.as_str(), key.letter, key.form),
        ("取消", 'C', AccessKeyForm::Suffix)
    );
    assert!(parse_access_key("Cancel").is_err(), "no letter");
    assert!(parse_access_key("&Can&cel").is_err(), "two letters");
    assert!(parse_access_key("Cancel&").is_err(), "a trailing &");
    assert!(parse_access_key("&é").is_err(), "not ASCII");
    assert!(
        parse_access_key("A && B").is_err(),
        "an escaped & is no letter"
    );
}

/// The rules for one access text: `marked`, the `id` of `language`'s
/// catalogue, for the key whose text is `plain` (item 5 of the module docs).
fn access_key_text_problems(language: &str, id: &str, plain: &str, marked: &str) -> Vec<String> {
    // The key-set test already holds every language to en's ids, so a
    // language without a letter shows up here as unmarked text.
    let parsed = match parse_access_key(marked) {
        Ok(parsed) => parsed,
        Err(why) => {
            return vec![format!(
                "{language}: {id}: {why} (a key needs a letter in all six languages)"
            )];
        }
    };
    let mut problems = Vec::new();
    let want = if SUFFIX_LANGUAGES.contains(&language) {
        AccessKeyForm::Suffix
    } else {
        AccessKeyForm::Inline
    };
    if parsed.form != want {
        problems.push(format!(
            "{language}: {id} = {marked:?} is in the {:?} form, {language} writes {want:?}",
            parsed.form
        ));
    }
    if parsed.form == AccessKeyForm::Suffix && !parsed.letter.is_ascii_uppercase() {
        problems.push(format!(
            "{language}: {id} = {marked:?}: the parenthesised letter is written in capitals"
        ));
    }
    if parsed.shown != plain {
        problems.push(format!(
            "{language}: {id} = {marked:?} shows {:?}, not the key's text {plain:?}",
            parsed.shown
        ));
    }
    if parsed.form == AccessKeyForm::Inline {
        // A placeholder is replaced before the control shows the text, so a
        // letter marked inside one marks whatever is substituted there.
        let at = parsed
            .shown
            .char_indices()
            .nth(parsed.at)
            .map_or(parsed.shown.len(), |(byte, _)| byte);
        let pattern = regex::Regex::new(r"\{[A-Za-z0-9_]+\}").expect("regex");
        if let Some(placeholder) = pattern
            .find_iter(&parsed.shown)
            .find(|m| m.range().contains(&at))
        {
            problems.push(format!(
                "{language}: {id} = {marked:?} marks a letter inside the placeholder {}",
                placeholder.as_str()
            ));
        }
    }
    problems
}

#[test]
fn access_keys_mark_a_letter_of_their_own_string_in_every_language() {
    let catalogues = catalogues();
    let keys = access_key_keys(&catalogues);
    assert!(
        !keys.is_empty(),
        "no {ACCESS_KEY_PREFIX}* ids in the catalogues"
    );

    let mut failures = Vec::new();
    for key in &keys {
        let id = format!("{ACCESS_KEY_PREFIX}{key}");
        for language in LANGUAGES {
            let messages = &catalogues[language];
            let Some(plain) = messages.get(key.as_str()) else {
                failures.push(format!("{language}: {id} has no plain key {key}"));
                continue;
            };
            failures.extend(access_key_text_problems(
                language,
                &id,
                plain,
                &messages[&id],
            ));
        }
    }
    assert!(failures.is_empty(), "access keys:\n{}", failures.join("\n"));
}

#[test]
fn self_test_an_access_text_breaking_a_rule_fails() {
    let id = "desktop.mnemonic.nav.about";
    for (language, plain, marked) in [
        ("en", "About {app}", "A&bout {app}"),
        ("de", "Über {app}", "Ü&ber {app}"),
        ("ja", "{app} について", "{app} について(&B)"),
        ("en", "Account & data", "&Account && data"),
    ] {
        assert_eq!(
            access_key_text_problems(language, id, plain, marked),
            Vec::<String>::new(),
            "{language}: {marked:?}"
        );
    }
    for (language, plain, marked, expected) in [
        (
            "en",
            "About {app}",
            "About {a&pp}",
            "inside the placeholder {app}",
        ),
        (
            "en",
            "About {app}",
            "About {&app}",
            "inside the placeholder {app}",
        ),
        ("en", "About {app}", "About {app}", "no access key"),
        ("en", "About {app}", "About {app}(&B)", "in the Suffix form"),
        (
            "ja",
            "{app} について",
            "{&app} について",
            "in the Inline form",
        ),
        ("zh", "取消", "取消(&c)", "written in capitals"),
        ("de", "Über {app}", "Ü&ber", "not the key's text"),
    ] {
        let problems = access_key_text_problems(language, id, plain, marked);
        assert!(
            problems.iter().any(|p| p.contains(expected)),
            "{language}: {marked:?} should fail with {expected:?}: {problems:?}"
        );
    }
}

#[test]
fn access_keys_are_unique_within_each_context() {
    let catalogues = catalogues();
    let keys = access_key_keys(&catalogues);
    let contexts = access_key_contexts();

    let mut failures = Vec::new();
    let mut listed = BTreeSet::new();
    for context in &contexts {
        for key in &context.keys {
            listed.insert((*key).to_owned());
            if !keys.contains(*key) {
                failures.push(format!(
                    "{}: {key} has no {ACCESS_KEY_PREFIX}{key} (add it to ACCESS_KEYS in \
                     tools/convert-locales.mjs)",
                    context.name
                ));
            }
        }
        for language in LANGUAGES {
            let mut taken: BTreeMap<char, &str> = BTreeMap::new();
            for key in &context.keys {
                let Some(marked) = catalogues[language].get(&format!("{ACCESS_KEY_PREFIX}{key}"))
                else {
                    continue;
                };
                let Ok(parsed) = parse_access_key(marked) else {
                    continue; // reported by the per-string test
                };
                let letter = parsed.letter.to_ascii_uppercase();
                if let Some(other) = taken.insert(letter, key) {
                    failures.push(format!(
                        "{language}: {} gives {letter} to both {other} and {key}",
                        context.name
                    ));
                }
            }
        }
    }
    for key in keys.difference(&listed) {
        failures.push(format!(
            "{ACCESS_KEY_PREFIX}{key} is in no access-key context (list it in \
             access_key_contexts, or drop its letters)"
        ));
    }
    assert!(failures.is_empty(), "access keys:\n{}", failures.join("\n"));
}

#[test]
fn every_tr_m_call_names_a_listed_access_key() {
    let root = repo_root();
    let contexts = access_key_contexts();
    let literal = regex::Regex::new(r#"Tr\.m\(\s*"([A-Za-z0-9_.]+)"\s*[,)]"#).expect("regex");

    let mut qml_files = Vec::new();
    all_qml_files(&root.join("qml"), &mut qml_files);
    let mut failures = Vec::new();
    let mut calls = 0usize;
    for path in qml_files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let relative = path
            .strip_prefix(&root)
            .expect("under the repo")
            .to_string_lossy()
            .replace('\\', "/");
        let here: Vec<&AccessKeyContext> = contexts
            .iter()
            .filter(|context| context.file == relative)
            .collect();

        let mut accounted = 0usize;
        let mut literals = BTreeSet::new();
        for captures in literal.captures_iter(&text) {
            let key = &captures[1];
            accounted += 1;
            literals.insert(key.to_owned());
            let listed = here.iter().any(|context| {
                matches!(context.source, KeySource::Literals) && context.keys.contains(&key)
            });
            if !listed {
                failures.push(format!(
                    "{relative}: Tr.m(\"{key}\") is in no access-key context of this file"
                ));
            }
        }
        for context in &here {
            match context.source {
                KeySource::Literals => {
                    for key in &context.keys {
                        if !literals.contains(*key) {
                            failures.push(format!(
                                "{relative}: {} lists {key}, but the file has no Tr.m(\"{key}\")",
                                context.name
                            ));
                        }
                    }
                }
                KeySource::Dynamic(call) => {
                    let found = text.matches(call).count();
                    if found == 0 {
                        failures.push(format!(
                            "{relative}: {} expects {call}, which the file lacks",
                            context.name
                        ));
                    }
                    accounted += found;
                }
            }
        }
        // Any other Tr.m call would carry letters no context checks.
        let all = text.matches("Tr.m(").count();
        if all != accounted {
            failures.push(format!(
                "{relative}: {} Tr.m call(s) that are neither a literal key nor a listed \
                 context's call",
                all - accounted
            ));
        }
        calls += all;
    }
    assert!(
        calls > 0,
        "no Tr.m(…) calls found in qml/ — the scanner is stale"
    );
    assert!(failures.is_empty(), "Tr.m calls:\n{}", failures.join("\n"));
}

/// Alt+letter and Alt+digit belong to the access keys on Windows and Linux.
/// The shell's own chords are StandardKeys or Ctrl/F-key chords; Back is
/// Alt+Left, which takes no letter, and the replay's keys are bare (Space,
/// the arrows, `[`, `]`, Home, 0), which an open menu or modal dialog blocks.
/// The StandardKeys the shell uses (Find, Refresh, Preferences, Quit, Close,
/// Back) bind no Alt+letter on Linux, KDE or Windows in Qt's table
/// (`qplatformtheme.cpp`, docs/qt-bridges-notes.md), so only the literal
/// sequences need scanning. The gate walk's own Alt chords are sent from
/// `crates/rowplay-app/tests/qml/GateKeys.qml`, outside `qml/`.
#[test]
fn no_shortcut_takes_an_alt_letter_chord() {
    let sequence = regex::Regex::new(r"sequences?\s*:").expect("regex");
    let string = regex::Regex::new(r#""([^"]*)""#).expect("regex");
    let mut qml_files = Vec::new();
    all_qml_files(&repo_root().join("qml"), &mut qml_files);

    let mut failures = Vec::new();
    let mut scanned = 0usize;
    for path in qml_files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for line in text.lines().filter(|line| sequence.is_match(line)) {
            for captures in string.captures_iter(line) {
                let chord = &captures[1];
                scanned += 1;
                let parts: Vec<&str> = chord.split('+').collect();
                let (key, modifiers) = parts.split_last().expect("split yields one part");
                let alt = modifiers
                    .iter()
                    .any(|modifier| modifier.eq_ignore_ascii_case("alt"));
                if alt && key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()) {
                    failures.push(format!("{}: {chord}", path.display()));
                }
            }
        }
        if text.contains("AltModifier") {
            failures.push(format!(
                "{}: a key handler reads Qt.AltModifier; Alt+letter belongs to the access keys",
                path.display()
            ));
        }
    }
    assert!(
        scanned > 0,
        "no shortcut sequences found in qml/ — the scanner is stale"
    );
    assert!(
        failures.is_empty(),
        "shortcuts on Alt+letter, which the access keys own:\n{}",
        failures.join("\n")
    );
}

// ---- Self-tests: each rule above fires on a catalogue that breaks it ----

fn message(id: &str, english: &str, translation: &str, supplement: bool) -> Message {
    Message {
        id: id.to_owned(),
        oldsource: english.to_owned(),
        translation: translation.to_owned(),
        supplement,
    }
}

/// A two-language corpus: two web keys and one supplement id.
fn sample() -> (Vec<(&'static str, Vec<Message>)>, BTreeSet<String>) {
    let en = vec![
        message("a.title", "Title", "Title", false),
        message("a.count", "{n} items", "{n} items", false),
        message("s.version", "Version {version}", "Version {version}", true),
    ];
    let de = vec![
        message("a.title", "Title", "Titel", false),
        message("a.count", "{n} items", "{n} Einträge", false),
        message("s.version", "Version {version}", "Version {version}", true),
    ];
    let declared = BTreeSet::from(["s.version".to_owned()]);
    (vec![("en", en), ("de", de)], declared)
}

/// The sample's two web keys, as `WEB_KEYS` pins the real ones.
fn sample_keys() -> WebKeys {
    WebKeys {
        count: 2,
        fingerprint: web_key_fingerprint(["a.count", "a.title"]),
    }
}

#[test]
fn self_test_the_sample_passes() {
    let (catalogues, declared) = sample();
    assert_eq!(
        catalogue_problems(&catalogues, &declared, sample_keys()),
        Vec::<String>::new()
    );
}

#[test]
fn self_test_a_supplement_placeholder_set_that_differs_fails() {
    for translation in ["Version", "Version {version} {build}", "Version {v}"] {
        let (mut catalogues, declared) = sample();
        catalogues[1].1[2].translation = translation.to_owned();
        let problems = catalogue_problems(&catalogues, &declared, sample_keys());
        assert!(
            problems
                .iter()
                .any(|p| p.contains("de: supplement entry s.version has placeholders")),
            "{translation:?}: {problems:?}"
        );
    }
}

#[test]
fn self_test_a_web_translation_may_drop_but_not_add_a_placeholder() {
    let (mut catalogues, declared) = sample();
    catalogues[1].1[1].translation = "Einträge".to_owned();
    assert!(catalogue_problems(&catalogues, &declared, sample_keys()).is_empty());
    catalogues[1].1[1].translation = "{n} Einträge {extra}".to_owned();
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("absent from the English source")),
        "{problems:?}"
    );
}

#[test]
fn self_test_an_undeclared_marked_id_fails() {
    let (mut catalogues, declared) = sample();
    for (_, messages) in &mut catalogues {
        messages.push(message("x.invented", "Invented", "Invented", true));
    }
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("x.invented is marked as a supplement id but")),
        "{problems:?}"
    );
}

#[test]
fn self_test_an_unmarked_extra_id_fails_the_web_count() {
    let (mut catalogues, declared) = sample();
    for (_, messages) in &mut catalogues {
        messages.push(message("x.invented", "Invented", "Invented", false));
    }
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems.iter().any(|p| p.contains("3 web ids, expected 2")),
        "{problems:?}"
    );
}

#[test]
fn self_test_a_web_id_renamed_in_every_catalogue_fails_the_fingerprint() {
    let (mut catalogues, declared) = sample();
    for (_, messages) in &mut catalogues {
        messages[0].id = "x.invented".to_owned();
    }
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("the 2 unmarked ids are not the pinned web's en key set")),
        "{problems:?}"
    );
}

#[test]
fn self_test_the_fingerprint_is_fnv1a_and_separates_ids() {
    // No ids leave FNV-1a's offset basis. ["a"] hashes "a\n": one round
    // past the published FNV-1a value for "a", 0xaf63dc4c8601ec8c.
    assert_eq!(web_key_fingerprint([]), 0xcbf2_9ce4_8422_2325);
    assert_eq!(web_key_fingerprint(["a"]), 0x089b_dc07_b544_e7b2);
    assert_ne!(
        web_key_fingerprint(["ab", "c"]),
        web_key_fingerprint(["a", "bc"])
    );
}

#[test]
fn self_test_a_declared_but_missing_or_unmarked_supplement_fails() {
    let (catalogues, mut declared) = sample();
    declared.insert("s.missing".to_owned());
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("declares s.missing but the catalogue has no")),
        "{problems:?}"
    );

    let (mut catalogues, declared) = sample();
    catalogues[1].1[2].supplement = false;
    let problems = catalogue_problems(&catalogues, &declared, sample_keys());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("de: s.version is marked differently")),
        "{problems:?}"
    );
}

#[test]
fn self_test_qml_ids_outside_both_sets_fail() {
    let web = BTreeSet::from(["a.title".to_owned()]);
    let supplement = BTreeSet::from(["s.version".to_owned()]);
    let uses = vec![
        ("Main.qml".to_owned(), "a.title".to_owned()),
        ("Main.qml".to_owned(), "s.version".to_owned()),
        ("Main.qml".to_owned(), "x.invented".to_owned()),
    ];
    assert_eq!(
        qml_id_problems(&uses, &web, &supplement),
        vec![
            "Main.qml: Tr.t id \"x.invented\" is neither a web key nor a desktop supplement id"
                .to_owned()
        ]
    );
}

#[test]
fn self_test_the_declared_ids_are_read_from_the_script() {
    let script = r#"
const OTHER = new Map([["not.this", { en: "x" }]]);
const DESKTOP_SUPPLEMENT = new Map([
  // a comment
  ["settings.reduceMotion", {
    en: "Reduce motion",
  }],
  ["liveMode.neverUpdated", { en: "—" }],
]);
const AFTER = [["nor.this", { en: "y" }]];
const ACCESS_KEYS = new Map([
  // a comment
  ["nav.dashboard", { en: "D", zh: "D", de: "D", es: "P", fr: "T", ja: "D" }],
  ["nav.about", { en: "B", zh: "B", de: "B", es: "A", fr: "P", ja: "B" }],
]);
"#;
    assert_eq!(
        declared_supplement_ids(script),
        BTreeSet::from([
            "liveMode.neverUpdated".to_owned(),
            "settings.reduceMotion".to_owned()
        ])
    );
    assert_eq!(
        declared_access_keys(script),
        BTreeSet::from(["nav.about".to_owned(), "nav.dashboard".to_owned()])
    );
}
