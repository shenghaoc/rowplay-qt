# UI access keys — design

ADR 0019 records the decision; #104 is the original design. This page says
where each part lives.

## Data

The access letters live in the `desktop.mnemonic.<key>` entries of the six
catalogues, one letter per language for each web key or supplement id,
marked in the entry's text and never inside a `{name}` placeholder. The
entries sit after the web keys and the rest of the supplement, with the
supplement's note, and are edited directly (`i18n/README.md`; AGENTS.md,
"Internationalisation").

## QML

- `Tr.accessKeys` is false on macOS. `Tr.m(id, vars)` asks for
  `desktop.mnemonic.<id>` where it is true, and for `id` where it is false.
- Menus: `MenuItem { text: Tr.m(key); Accessible.name: Tr.t(key) }`. The
  sort menu's active item adds its arrow after the access text.
- Dialogs: the standard buttons are renamed with `Tr.m` as the dialog
  opens, and an `AccessKeyCues { dialog: … }` sits beside the dialog.
- `AccessKeyCues` (`qml/RowPlay/AccessKeyCues.qml`) attaches `Keys` to the
  dialog's popup item (`contentItem.parent`) and tracks Alt. As the dialog
  opens it binds each footer button's `MnemonicLabel.mnemonicVisible` to
  that state, except for the zh / ja suffix form. It resets on open, on
  close, and when the application goes inactive.

## Tests

- The access-text rules (one marker, read as Qt reads it — the first
  unescaped `&`; an uppercase suffix letter in zh / ja; the plain text once
  the marker is stripped; no marker inside a placeholder; one letter per
  context per language, in every language or none) are the review's
  checklist: each catalogue edit is checked against them by hand
  (`i18n/README.md`).
- `qml/RowPlay/Main.qml`, the gate walk:
  - Steps 200–205 test the application menu (About included), the About
    dialog and the sort menu. Each menu is reopened before each letter, and
    each item's `triggered` is counted.
  - Step 212 tests the logout dialog, pressing Cancel only.
  - Each check logs a `gate keys:` line. The contract needs an active
    window; offscreen and a display with a window manager have one.
- `crates/rowplay-app/tests/qml_runtime_gate.rs`: `ACCESS_KEY_CONTRACT`
  lists the 20 lines. They are required unless the run says access keys
  are off, which it must say exactly on macOS.
- `crates/rowplay-app/tests/qml/GateKeys.qml`: `holdAlt`, `releaseAlt`
  and `pressAlt` send the walk's Alt chords, so the app's QML names no Alt
  modifier.

## Phase 2

- Push buttons: `common.replay`, `landing.exploreDemo`, `landing.connect`,
  `token.connect`, `settings.syncIncremental`, `settings.syncFull`,
  `sync.retry`, `workoutList.compareCancel`, `liveMode.refresh`,
  `replay.closePanel` and About's `about.openLogFolder`. Each screen becomes an access-key context of its own,
  together with the shell's menu button and toolbar.
- Settings rows (`common.demoMode`, `settings.reduceMotion`,
  `liveMode.enabled`, `replay.quality`, `settings.timezoneLabel`,
  `lang.switch`): the letter is in the row's label, and a `Shortcut` with
  `QKeySequence::mnemonic`'s chord toggles, opens or focuses the row's
  control.
- A screen button's underline follows Alt as the dialogs' do. A window-wide
  Alt tracker is needed there, since a window, unlike a popup, does not
  route every key through one item.
- Alt while a menu is open closes the menu, and the letter then reaches the
  window's shortcuts. Phase 2 decides whether that is acceptable.
