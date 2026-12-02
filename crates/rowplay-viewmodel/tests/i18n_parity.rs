// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt-free i18n parity checks (Phase 4, spec R7.5), run in CI:
//!
//! 1. every id in the committed `i18n/rowplay_*.ts` catalogues is either a
//!    web key (908 at the pinned web commit, pinned in `WEB_KEYS` with
//!    their fingerprint) or a desktop supplement id. A
//!    supplement message carries the generator's `<extracomment>` mark, and
//!    the marked ids must be exactly the ids `tools/convert-locales.mjs`
//!    declares in `DESKTOP_SUPPLEMENT`, so an id that is neither cannot pass
//!    as either. All six catalogues share that key set, the `<oldsource>`
//!    texts and the marks;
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
//!    fails there too.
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

/// The ids `tools/convert-locales.mjs` declares in `DESKTOP_SUPPLEMENT`, read
/// from the script's text (one `["id", {` per entry, as its comment asks).
fn declared_supplement_ids(script: &str) -> BTreeSet<String> {
    let start = script
        .find("const DESKTOP_SUPPLEMENT = new Map([")
        .expect("DESKTOP_SUPPLEMENT block in tools/convert-locales.mjs");
    let body = &script[start..];
    let end = body
        .find("\n]);")
        .expect("DESKTOP_SUPPLEMENT block closes with `]);` at the start of a line");
    let entry = regex::Regex::new(r#"(?m)^\s*\["([A-Za-z0-9_.]+)",\s*\{"#).expect("regex");
    let mut ids = BTreeSet::new();
    for captures in entry.captures_iter(&body[..end]) {
        let id = captures[1].to_owned();
        assert!(
            ids.insert(id.clone()),
            "DESKTOP_SUPPLEMENT declares {id} twice"
        );
    }
    assert!(
        !ids.is_empty(),
        "no DESKTOP_SUPPLEMENT entries found — the scanner pattern is stale"
    );
    ids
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

fn load_declared_supplement() -> BTreeSet<String> {
    let path = repo_root().join("tools/convert-locales.mjs");
    let script =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    declared_supplement_ids(&script)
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
"#;
    assert_eq!(
        declared_supplement_ids(script),
        BTreeSet::from([
            "liveMode.neverUpdated".to_owned(),
            "settings.reduceMotion".to_owned()
        ])
    );
}
