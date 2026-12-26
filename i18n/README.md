# i18n/

This directory contains the Qt Linguist (`.ts`) catalogues for the six
languages of the application (en, zh, de, es, fr, ja). The catalogues are
the source of the strings. Edit them directly. There is no generator
(ADR 0020).

Format:

- Each message id is a dotted key, for example `dashboard.title`.
- `<source>` must stay empty. A `<source>` with text breaks `qsTrId` with
  no error message (see `docs/qt-bridges-notes.md`).
- `<oldsource>` contains the English text.
- An id with no translation in a language has the English value.
- An `<extracomment>` identifies an id that only the desktop application
  uses.
- QML gets a string with `qsTrId(id)`. `qsTrId(id).arg(a).arg(b)` replaces
  the placeholders `%1` and `%2`.
- A text that depends on a count has `numerus="yes"` and the numerus forms
  of its language: two in en, de, es and fr, one in zh and ja.
  `qsTrId(id, n)` selects the form and replaces `%n`. A message has one
  count. For a second count, use a second message and put it in with `%1`
  (`sync.done`).

Rules:

- For a new string, use an id that exists if its text is applicable. If
  not, make a new id whose name tells its text.
- Give a new id a translation in each language where you know it, and the
  English value in the others.
- Keep the six files in step: the same ids, in the same sequence, with the
  same placeholders. A translation can put them in a different sequence and
  can omit one, but must not add one.
- A pull request that adds or changes a translation must list it, thus an
  AI agent can review it against the English source: the meaning, the
  register, the terms already in use and the style rules of the repository.
  It files each finding as an issue. No person is a gate for this review.
- The ids below `desktop.mnemonic.` are the access keys. ADR 0019 gives
  the rules for their letters.

`crates/rowplay-app/build.rs` runs `lrelease` on these files. It puts each
`qml_<lang>.qm` into the Qt resources at
`:/qt/qml/RowPlay/i18n/qml_<lang>.qm`. `QQmlApplicationEngine` loads the
file at the start and when `Qt.uiLanguage` changes.
