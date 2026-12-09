# i18n/

ID-based Qt Linguist (`.ts`) catalogues for the app's six languages (en, zh,
de, es, fr, ja). **They are the strings' source and are maintained
directly**: there is no generator and no regeneration step (ADR 0020).

Each message id is a dotted key (`dashboard.title`); the `<source>` stays
empty (id-based lookup needs it so — a non-empty source silently breaks
`qsTrId`, `docs/qt-bridges-notes.md` #12), `<oldsource>` holds the English
text and an id with no translation in a language carries the English value.
Most ids came from the web app's locale files, and the rest are the
desktop's own, marked by an `<extracomment>`. QML resolves ids through
`Tr.t(id, vars)` (`qsTrId` + `{name}` interpolation); there are no plural
rules, so there are no numerus forms.

Rules when editing a catalogue by hand:

- A new string reuses an existing id whose wording fits, or gets a new id
  named for what it says, with a translation per language where it is known
  and the English value otherwise.
- Keep the six files in step: the same ids, in the same order, with the same
  `{name}` placeholders in every language (a translation may drop a
  placeholder, but never add one).
- An id has one placeholder set across its languages, and a PR that adds
  or changes a translation lists it for a native speaker to check.
- The ids under `desktop.mnemonic.` are the desktop's access keys (#104,
  ADR 0019): a key's text with one letter marked, `&Dashboard` or, in zh and
  ja, `仪表板(&D)`. The letter occurs in the string itself, outside any
  `{name}` placeholder, and is unique within the context (menu or dialog) that
  shows it. QML asks for them with `Tr.m(key)`, which returns the plain id on
  macOS.

`crates/rowplay-app/build.rs` runs `lrelease` over these files and bundles
`qml_<lang>.qm` into the app's Qt resources at
`:/qt/qml/RowPlay/i18n/qml_<lang>.qm`, where `QQmlApplicationEngine` picks
them up automatically when `Qt.uiLanguage` changes.
