# ADR 0019 — Access keys on Windows and Linux: generated per-language letters, the style's own handling

Status: accepted (2026-12-02), phase 1 of #104: the infrastructure, the
menus and the dialogs. The screens' push buttons and the settings rows are
phase 2. Refines ADR 0015 decision 2: one property of the style's own label
is set, and nothing the style draws is replaced. Amended by [ADR 0020](0020-venues-vendored-rowplay-code-is-read-not-run.md): the catalogues are now maintained directly (the generator, its letter table and the `i18n_parity` test described below are removed); the per-language letters and the contexts below stay as the rules a reviewer applies.

## Context

Issue #104 holds the design. Windows and KDE expect access keys (mnemonics)
on labelled controls and in menus: Alt+letter acts, and the letter is
underlined while Alt is held. macOS has none. The web runs in a browser and
has no access keys. Studio is macOS only, so neither reference carries a
letter, and every string here is a web locale key with no `&`. The letters
differ per language, because each letter has to occur in its own word and be
unique where it acts.

#104 was written against the shared controls of ADR 0013 (`PushButton`,
`AppMenuItem`), which drew their own `Label`. ADR 0015 deleted them, and the
controls are now the style's. What Qt does with a `&` in a stock control was
read from the sources (qtdeclarative and qtbase). Nine qtdeclarative files
are byte-identical at v6.11.2, which CI pins, and v6.11.3, the local install:
`qquickabstractbutton.cpp`, `qquickmnemoniclabel.cpp`, `qquickiconlabel.cpp`,
`qquickmenu.cpp`, `qquickmenuitem.cpp`, `qquickpopup.cpp`, `qquickoverlay.cpp`,
`qquickshortcutcontext.cpp` and `qquickdialogbuttonbox.cpp`.

- **The binding.** `QQuickAbstractButton::setText` takes
  `QKeySequence::mnemonic(text)` as the button's shortcut. While the button
  is visible and enabled it is grabbed as a window shortcut, so Alt+letter
  clicks it. `QQuickShortcutContext` passes a shortcut only in the active
  window, and not to an item behind a modal popup or one that closes on
  Escape. The popup's own items still get it.
- **macOS.** `QKeySequence::mnemonic` returns an empty sequence on Apple
  platforms (`qt_sequence_no_mnemonics` starts true there; qtbase 6.11.2),
  so nothing is bound. The label would still drop the `&`.
- **The underline.** Every style used here (Fusion, FluentWinUI3, the
  Windows style, Basic) draws a button's and a menu item's text through
  `IconLabel`, whose label is a `MnemonicLabel`. It hides the `&`, and
  underlines the next letter while its `mnemonicVisible` is true. That
  property starts true, and nothing in Qt sets it, so the underline is
  always on. With it false, a `(&X)` suffix is dropped entirely, the
  bracket included, and an inline `&` is only hidden.
- **Menus.** An open `Menu` clicks the item whose letter is pressed with
  no modifier (`QQuickMenu::keyPressEvent`). The Alt key closes it when
  mnemonics are on, to hand Alt to a menu bar.
- **Dialogs.** A `Dialog` is a popup: it takes every key while open and
  focuses its button box, and its standard buttons are the style's
  `Button`s.

So the style already strips, underlines and binds. What it does not do is
wait for Alt.

## Decision

1. **The letters are data in the generator.** `tools/convert-locales.mjs`
   holds `ACCESS_KEYS`, a table of the desktop supplement: one row per key
   (a web key or a supplement id), one letter per language, for all six. It
   writes a parallel id per key, `desktop.mnemonic.<key>`, into every
   catalogue:
   - en, de, es and fr put `&` before the first occurrence of the letter,
     in either case (`&Replay`, `Ab&melden`).
   - zh and ja append the Windows suffix with the uppercase Latin letter
     (`重放(&R)`).
   - A `&` already in the text is doubled (`&Account && data`).
   - A `{name}` placeholder is skipped: the letter is marked at its first
     occurrence outside the placeholders (`A&bout {app}`), so the marker
     never lands in text the app substitutes.
   - The letter must be ASCII alphanumeric, the key a web key or a
     supplement id, the language one of the six, and the letter must occur
     in its string outside its placeholders. Any failure stops the
     generator, so the catalogues are never written with a bad letter.
   - Nothing is hand-edited, and the web ids stay as they are. The access
     ids are supplement ids: each carries the supplement's note, and
     `i18n_parity` reads them from the table, so it fails on a marked id the
     table does not declare and on an unmarked one it does (source map,
     "Desktop supplement").
2. **QML asks with `Tr.m(id)`.** It returns the access text on Windows and
   Linux, and the plain text on macOS (`Tr.accessKeys`), so macOS never sees
   a `&`. `Accessible.name` keeps `Tr.t(id)`, so a screen reader hears the
   word, not the marker.
3. **The style does the rest.** Access texts go on stock controls only: the
   application menu's `MenuItem`s, the sort menu's, and the dialogs'
   standard buttons, renamed as each dialog opens. Nothing draws its own
   underline or binds its own Alt+letter.
4. **Dialog buttons underline only while Alt is held.** `AccessKeyCues`, a
   `QtObject` beside each dialog, follows Alt on the dialog's popup item and
   binds each footer button's `MnemonicLabel.mnemonicVisible` to it.
   - This is the bounded touch that refines ADR 0015 decision 2. One
     property of the style's own label is set, the label is found by that
     property, and in a style with no such label nothing happens.
   - Alt is read with `Keys` attached to the popup item, which every key
     the focused button leaves reaches. An unhandled `ShortcutOverride`
     stays unaccepted there, so the Alt+letter shortcut still fires.
   - The cue is reset when the dialog opens or closes and when the
     application loses the keyboard (Alt+Tab).
5. **Two exceptions keep Qt's always-on underline.**
   - **Menus.** An open menu takes its letters without Alt, and Alt closes
     it, so the letter is what you press there, not a hint. Windows shows a
     menu's letters when the menu was opened from the keyboard; telling a
     keyboard open from a mouse open is not worth the code.
   - **zh and ja.** With the underline off, the label drops the whole
     `(R)`, so a button would change width each time Alt is pressed. On
     Windows that bracket is always shown.
6. **The contexts are listed, and tested.** An access key acts within a
   window, a dialog or an open menu, so a letter has to be unique there.
   `crates/rowplay-viewmodel/tests/i18n_parity.rs` lists the contexts:
   - the application menu: Dashboard, Search, Reload, Account & data,
     About;
   - the sort menu: date, distance, time, pace, power, read from
     `rowplay_viewmodel::library::sort_fields`;
   - the logout dialog: Log out, Cancel;
   - the About dialog: Dismiss. Its Open log folder button is content,
     not a standard button, and gets its letter with the screens' buttons
     in phase 2.
   Its tests fail on any of these:
   - a letter that is not in its string, in any language;
   - two keys of one context with one letter;
   - a key with letters in some languages only;
   - a `Tr.m` id that is not listed;
   - a `Shortcut` that takes Alt+letter or names `AltModifier`.
7. **Existing bindings stay.**
   - Back is Alt+Left (`StandardKey.Back`), not a letter.
   - The replay's keys carry no Alt: Space, Left and Right with or
     without Shift, `[`, `]`, Home and `0`. They act only while the replay
     is shown, where no access key exists yet. The shell's own chords are
     Ctrl+1, F9 and Escape.
   - The `StandardKey`s used (Find, Refresh, Preferences, Quit, Close) have
     no Alt+letter binding on Windows or KDE.
   - The test in decision 6 keeps it so.

## Consequences

- Windows and Linux get Alt+letter on both menus and both dialogs, with the
  letter shown the way each desktop shows it. macOS is unchanged: `Tr.m` is
  `Tr.t` there.
- About is an item of the Windows and Linux application menu too ("About
  {app}", a supplement id), so it has a letter there: B in en, zh, ja and
  de, because Account & data has A.
- Every key in the table needs a letter checked by a speaker of the
  language. en, zh and ja reuse the English letter. de, es and fr were
  chosen for this change and are listed in its pull request for review.
- When the web renames a key, the generator stops on the stale row; the row
  is renamed with it.
- Phase 2 adds the screens' push buttons and the settings rows. A row's
  letter sits in its label and acts on its control, KDE's buddy pattern;
  Qt Quick has no buddy, so each row binds its letter with a `Shortcut`.
  Phase 2 also has to handle Alt while a menu is open: the Alt press closes
  the menu, and the letter then reaches the window's shortcuts.
- The gate walk's keyboard contract checks all of it in a real window
  (20 lines, `ACCESS_KEY_CONTRACT` in `qml_runtime_gate.rs`): each menu
  letter acts, each dialog's underline is hidden at rest, shown with Alt
  and hidden again on release, and each dialog letter acts. The logout
  dialog's Cancel is pressed, never Log out, which deletes the cached
  workouts, the replay data and the stored token.
  On macOS the test requires the contract to report access keys off. The
  contract needs an active window, so it runs offscreen and on a display
  with a window manager, not on CI's bare Xvfb.

## What was checked where (2026-12-02, and after the rebase on 2026-12-05)

- **Linux, Xvfb with a window manager (openbox), and offscreen:** the gate
  walk with the access-key contract, all 19 lines ok, and all 20 after the
  rebase onto `main` added About to the application menu. On Xvfb without a
  window manager the window is never active, so shortcuts cannot fire and
  the contract reports itself skipped, as the rest of the keyboard contract
  does. CI's Linux jobs run that way, so on a pull request the contract is
  skipped there.
- **CI's nightly:** the macOS and Windows App legs run the gate offscreen,
  where the window is active. On Windows the contract runs; on macOS the
  test requires it to report access keys off.
  - The first nightly on this change passed on macOS and failed the sort
    menu's letters on Windows.
  - The cause was the gate's timing, not the access keys: it opened the
    sort menu while About was still in FluentWinUI3's exit transition,
    which takes focus back from the menu when it ends (bridge notes,
    "Platforms and tooling").
  - Reproduced on Linux with `QT_QUICK_CONTROLS_STYLE=FluentWinUI3`. The
    gate now reopens each menu before pressing its letter, and counts the
    item's `triggered`, so the active field's line can no longer pass
    without a trigger. Reverting that failed the sort menu's lines in
    FluentWinUI3 again; after the rebase a quick walk in FluentWinUI3
    passed all 20 lines.
- **KDE Plasma, natively:** not done in this change. The Fedora 44 Plasma
  host was not reachable from the session that wrote it. The pull request
  gives the steps.
- **Windows:** in #81, with the rest of the Windows checks.
- **Mutation:** removing one `Tr.m`, or the cue's binding, failed the
  contract by name. Each of the i18n checks was driven to fail by a
  deliberately wrong row.
