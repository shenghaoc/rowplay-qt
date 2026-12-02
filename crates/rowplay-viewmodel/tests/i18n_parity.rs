// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt-free i18n parity checks (Phase 4, spec R7.5), run in CI:
//!
//! 1. all six committed `i18n/rowplay_*.ts` catalogues have exactly the web
//!    `en` key set (908 web + 6 desktop supplements + 12 access keys = 926
//!    ids) and identical `<source>` texts and `{name}`
//!    placeholder sets per id;
//! 2. every translation id used by a literal `Tr.t("…")` call in `qml/`
//!    exists in that key set;
//! 3. when the pinned web checkout (`reference/rowplay`) and Node are
//!    available, `tools/convert-locales.mjs --check` confirms the committed
//!    catalogues match a fresh regeneration (skipped in CI, which has
//!    neither);
//! 4. the access keys (#104, ADR 0019): every `desktop.mnemonic.<key>` text
//!    marks one letter that is in its language's string, every key has a
//!    letter in all six languages or in none, the letters are unique within
//!    each listed menu and dialog, every `Tr.m` call names a listed key, and
//!    no QML shortcut takes an Alt+letter chord from them.
//!
//! The `.ts` files are generated deterministically by
//! `tools/convert-locales.mjs`, so a small hand-rolled scanner is enough —
//! no XML dependency in the Qt-free workspace.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const LANGUAGES: [&str; 6] = ["en", "zh", "de", "es", "fr", "ja"];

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

/// Extracts `(id, oldsource, translation)` triples from a generated `.ts`
/// file. `<source>` is empty in the canonical ID-based shape (lrelease only
/// embeds the id lookup then); the English text lives in `<oldsource>`.
/// Values may span lines (the docs markdown), so the scanner works on the
/// whole text between `<message …>` and `</message>`.
fn parse_ts(path: &Path) -> Vec<(String, String, String)> {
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
        let oldsource = extract_element(block, "oldsource").unwrap_or_default();
        let translation = extract_element(block, "translation").unwrap_or_default();
        messages.push((unescape(&id), unescape(&oldsource), unescape(&translation)));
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
fn every_catalogue_has_exactly_the_english_key_set() {
    let i18n = repo_root().join("i18n");
    let english: BTreeMap<String, String> = parse_ts(&i18n.join("rowplay_en.ts"))
        .into_iter()
        .map(|(id, source, _)| (id, source))
        .collect();
    // 908 web keys + 6 desktop supplements (tools/convert-locales.mjs
    // DESKTOP_SUPPLEMENT: settings.reduceMotion and settings.appVersion,
    // which the web has no equivalents for, and the four Phase 8 liveMode
    // panel keys the web has not grown yet — refresh, neverUpdated,
    // notImplemented, rateLimitRetry; see docs/source-map.md) + 12 access
    // keys (ACCESS_KEYS, `desktop.mnemonic.*`: the four menus and dialogs
    // in ACCESS_KEY_CONTEXTS below).
    assert_eq!(
        english.len(),
        926,
        "expected 908 web keys + 6 desktop supplements + 12 access keys = 926"
    );

    for language in LANGUAGES {
        let path = i18n.join(format!("rowplay_{language}.ts"));
        let messages = parse_ts(&path);
        assert_eq!(
            messages.len(),
            english.len(),
            "{language}: message count diverges from en"
        );
        for (id, oldsource, translation) in &messages {
            let Some(english_source) = english.get(id) else {
                panic!("{language}: id not in the en key set: {id}");
            };
            assert_eq!(
                oldsource, english_source,
                "{language}: <oldsource> for {id} must equal the English text"
            );
            assert!(
                !translation.is_empty(),
                "{language}: empty translation for {id} (missing keys must be \
                 filled with the English value, matching the web fallback)"
            );
            // Placeholder parity is one-directional, like the web: a
            // translation may drop a placeholder (the web fr
            // `dashboard.emptyTrend` hardcodes "Une seule séance" instead of
            // "{n} session" — see docs/source-map.md), but a placeholder the
            // English source lacks would never be substituted and would show
            // as a literal "{name}" bug.
            let extra = placeholders(translation)
                .difference(&placeholders(oldsource))
                .cloned()
                .collect::<Vec<_>>();
            assert!(
                extra.is_empty(),
                "{language}: translation for {id} has placeholders absent \
                 from the English source: {extra:?}"
            );
        }
    }
}

#[test]
fn every_translation_id_used_in_qml_exists() {
    let i18n = repo_root().join("i18n");
    let ids: BTreeSet<String> = parse_ts(&i18n.join("rowplay_en.ts"))
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();

    // Literal `Tr.t("some.id"` / `.t("some.id"` call sites. Dynamic ids are
    // not allowed (spec R7.5): the scanner only recognises literals, and a
    // dynamic call would silently escape the check — hence the strict
    // follow-character assertion below.
    let pattern = regex::Regex::new(r#"\.t\(\s*"([A-Za-z0-9_.]+)"\s*[,)]"#).expect("regex");
    let mut qml_files = Vec::new();
    all_qml_files(&repo_root().join("qml"), &mut qml_files);
    assert!(!qml_files.is_empty(), "no QML files found");

    let mut checked = 0usize;
    for path in qml_files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for captures in pattern.captures_iter(&text) {
            let id = &captures[1];
            assert!(
                ids.contains(id),
                "{}: Tr.t id \"{id}\" is not in the web key set",
                path.display()
            );
            checked += 1;
        }
    }
    assert!(
        checked > 0,
        "no Tr.t(…) ids found in qml/ — the scanner pattern is stale"
    );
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

/// The generated access-key ids: `desktop.mnemonic.<web key>`.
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
            keys: vec!["auth.logout", "workoutList.compareCancel"],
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
            form: AccessKeyForm::Suffix,
        });
    }
    Ok(AccessKey {
        shown: shown.into_iter().collect(),
        letter,
        form: AccessKeyForm::Inline,
    })
}

/// `language → id → translation` for all six catalogues.
fn catalogues() -> BTreeMap<&'static str, BTreeMap<String, String>> {
    let i18n = repo_root().join("i18n");
    LANGUAGES
        .iter()
        .map(|&language| {
            let messages = parse_ts(&i18n.join(format!("rowplay_{language}.ts")))
                .into_iter()
                .map(|(id, _, translation)| (id, translation))
                .collect();
            (language, messages)
        })
        .collect()
}

/// The web keys that have an access key, from the English catalogue.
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
    assert_eq!((key.shown.as_str(), key.letter), ("Abmelden", 'm'));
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
            // The key-set test already holds every language to en's ids, so
            // a language without a letter shows up here as unmarked text.
            let marked = &messages[&id];
            let parsed = match parse_access_key(marked) {
                Ok(parsed) => parsed,
                Err(why) => {
                    failures.push(format!(
                        "{language}: {id}: {why} (a key needs a letter in all six languages)"
                    ));
                    continue;
                }
            };
            let want = if SUFFIX_LANGUAGES.contains(&language) {
                AccessKeyForm::Suffix
            } else {
                AccessKeyForm::Inline
            };
            if parsed.form != want {
                failures.push(format!(
                    "{language}: {id} = {marked:?} is in the {:?} form, {language} writes {want:?}",
                    parsed.form
                ));
            }
            if parsed.form == AccessKeyForm::Suffix && !parsed.letter.is_ascii_uppercase() {
                failures.push(format!(
                    "{language}: {id} = {marked:?}: the parenthesised letter is written in capitals"
                ));
            }
            if parsed.form == AccessKeyForm::Inline
                && !plain
                    .chars()
                    .any(|c| c.eq_ignore_ascii_case(&parsed.letter))
            {
                failures.push(format!(
                    "{language}: {id}: the letter {} is not in {plain:?}",
                    parsed.letter
                ));
            }
            if &parsed.shown != plain {
                failures.push(format!(
                    "{language}: {id} = {marked:?} shows {:?}, not the key's text {plain:?}",
                    parsed.shown
                ));
            }
        }
    }
    assert!(failures.is_empty(), "access keys:\n{}", failures.join("\n"));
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
        for captures in literal.captures_iter(&text) {
            let key = &captures[1];
            accounted += 1;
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
                        if !text.contains(&format!("Tr.m(\"{key}\")")) {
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
