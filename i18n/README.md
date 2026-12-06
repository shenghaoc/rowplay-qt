# i18n/

ID-based Qt Linguist (`.ts`) catalogues for the app's six languages (en, zh,
de, es, fr, ja). **They are the source of truth and are maintained directly**:
there is no generator and no regeneration step (ADR 0020). The web app's
locale files (`src/lib/locales/*.ts` in rowplay) are read when a string is
added or changed, never executed.

Each message id is the web's dotted key (`dashboard.title`); the `<source>`
stays empty (id-based lookup needs it so — a non-empty source silently breaks
`qsTrId`, `docs/qt-bridges-notes.md` #12), `<oldsource>` holds the English text
and any key missing in a locale carries the English value, matching the web's
per-key fallback. The few desktop-only ids the web has no use for (the
"desktop supplement", listed in `docs/source-map.md`) carry an
`<extracomment>` marking them, with a translation per language where it is
known and the English value otherwise. QML resolves ids through
`Tr.t(id, vars)` (`qsTrId` + `{name}` interpolation, web `interpolate`
parity); the web has no plural rules, so there are no numerus forms.

Rules when editing a catalogue by hand:

- A new UI string uses a web key first, wherever one fits; a wording
  compromise is recorded as a divergence in `docs/source-map.md`. Never invent
  an id outside the supplement.
- Keep the six files in step: the same ids, in the same order, with the same
  `{name}` placeholders in every language (a translation may drop a
  placeholder, as the web's may, but never add one).
- A supplement entry has one placeholder set across its languages, and a
  PR that adds or changes a translation lists it for a native speaker to
  check.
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
