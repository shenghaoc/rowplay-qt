# ADR 0019 — Access keys on Windows and Linux: per-language letters, the style's own handling

## Status

Accepted. The menus and the dialogs have access keys. Access keys for the
push buttons of the screens and for the settings rows are tracked in #104.

## Context

Windows and KDE give an access key to a labelled control and to a menu
item. Alt+letter operates the control, and the letter has an underline
while Alt is down. macOS has no access keys. The letters are different in
each language, because a letter must occur in its word and must be unique
where it operates.

These facts come from the Qt sources (qtdeclarative and qtbase):

- **Binding.** `QQuickAbstractButton::setText` uses
  `QKeySequence::mnemonic(text)` as the shortcut of the button. While the
  button is visible and enabled, Alt+letter clicks it.
- **Scope.** `QQuickShortcutContext` passes a shortcut only in the active
  window. It does not pass a shortcut to an item behind a modal popup. The
  items of the popup get the shortcut.
- **macOS.** `QKeySequence::mnemonic` returns an empty sequence on Apple
  platforms. Thus Qt binds nothing there.
- **Underline.** Fusion, FluentWinUI3 and Basic draw the text of a button
  through `IconLabel`, and the text of a menu item through
  `MenuItemIconLabel`, a subclass of `IconLabel`. In the two types the
  label is a `MnemonicLabel`. `MenuItemIconLabel` also shows the shortcut
  of the action of the item. The label hides the `&` and underlines the next letter
  while `mnemonicVisible` is true.
  - `mnemonicVisible` starts true, and Qt never changes it. Thus the
    underline always shows.
  - With `mnemonicVisible` false, the label removes a `(&X)` suffix fully.
    It only hides an inline `&`.
- **Menus.** An open `Menu` clicks the item whose letter the user presses
  with no modifier (`QQuickMenu::keyPressEvent`). The Alt key closes the
  menu.
- **Dialogs.** A `Dialog` is a popup. It gets each key while it is open,
  and its standard buttons are `Button` controls of the style.

Thus the style hides the `&`, underlines the letter and binds Alt+letter.
It does not make the underline conditional on Alt.

## Decision

1. **The letters are data in the catalogues.** Each access key has one
   `desktop.mnemonic.<key>` id in each of the six catalogues, with one
   letter for each language.
   - en, de, es and fr put `&` before the first occurrence of the letter,
     in upper or lower case (`&Replay`, `Ab&melden`).
   - zh and ja add the uppercase Latin letter in brackets at the end
     (`重放(&R)`), as Windows does.
   - A `&` that is part of the text becomes `&&` (`&Account && data`).
   - The letter is at its first occurrence that is not in a `{name}`
     placeholder (`A&bout {app}`). Thus the marker is never in text that
     the application replaces.
   - The letter must be an ASCII letter or digit, and it must occur in
     its string.
   - Each key must have a letter in each of the six languages.
   - The plain id of the key does not change.
2. **QML uses `Tr.m(id)`.** `Tr.m` returns the access text on Windows and
   Linux, and the plain text on macOS (`Tr.accessKeys`). Thus macOS never
   gets a `&`. `Accessible.name` uses `Tr.t(id)`, thus a screen reader
   says the word and not the marker.
3. **The style does the other work.** Only stock controls get an
   access text. No component draws its own underline or binds its own
   Alt+letter.
4. **A dialog button shows the underline only while Alt is down.** Each
   dialog has an `AccessKeyCues` object. This is the behaviour of Windows
   and KDE.
   - `AccessKeyCues` binds `mnemonicVisible` of the label of each footer
     button to the state of Alt. It finds the label by that property. If a
     style has no such label, nothing occurs.
   - It reads Alt with `Keys` on the popup item of the dialog. An
     unhandled `ShortcutOverride` stays not accepted there, thus the
     Alt+letter shortcut continues to operate.
   - It sets the Alt state to off when the dialog opens or closes, and
     when the application becomes inactive (Alt+Tab).
   - This is the only change to a control of the style (ADR 0015). The
     application replaces nothing.
5. **Two cases keep the underline that always shows.**
   - **Menus.** An open menu accepts its letters without Alt, and Alt
     closes it. Thus the letter is the key that the user presses there.
   - **zh and ja.** With the underline off, the label removes the full
     `(R)`. The width of the button then changes each time the user
     presses Alt. Windows always shows that bracket.
6. **A letter is unique in its context.** An access key operates in a
   window, a dialog or an open menu. These contexts have access keys:

   | Context | Keys |
   |---|---|
   | Application menu | Dashboard, Search, Reload, Account & data, About |
   | Sort menu | date, distance, time, pace, power, from `rowplay_viewmodel::library::sort_fields` |
   | Logout dialog | Log out or Delete my cached data (the dialog shows one of them), Cancel |
   | About dialog | Dismiss |

   The Open log folder button of the About dialog is content and has no
   access key.
7. **No shortcut uses Alt+letter.**
   - Back is Alt+Left (`StandardKey.Back`), which is not a letter.
   - The replay keys have no Alt: Space, Left and Right with or without
     Shift, `[`, `]`, Home and `0`.
   - The other shortcuts of the window are Ctrl+1, F9 and Escape.
   - The `StandardKey` values in use (Find, Refresh, Preferences, Quit,
     Close) have no Alt+letter binding on Windows or KDE.
8. **A test examines that a letter is unique.** The test
   `crates/rowplay-viewmodel/tests/access_keys.rs` checks that no two access
   keys in one menu or dialog of rule 6 have the same letter, in each of the
   six catalogues. The reviewer applies the other parts of rules 1 and 7,
   because maintainers edit the catalogues by hand (ADR 0020). These are
   defects:
   - a letter that is not in its string
   - two keys with the same letter in one context
   - a key with letters in some languages only
   - a `Tr.m` id that has no `desktop.mnemonic` entry
   - a `Shortcut` that uses Alt+letter

## Consequences

- Windows and Linux have Alt+letter on the two menus and the two dialogs.
  On macOS, `Tr.m` is the same as `Tr.t`.
- The application menu of Windows and Linux contains About. Its letter is
  B in en, zh, ja and de, because Account & data has A.
- en, zh and ja use the English letter.
- If an id gets a new name, its `desktop.mnemonic.<key>` id gets the same
  new name.
- The gate walk examines the keys in a real window
  (`ACCESS_KEY_CONTRACT` in `crates/rowplay-app/tests/qml_runtime_gate.rs`).
  - Each menu letter must operate its item.
  - The underline of each dialog must show with Alt down only. A zh or
    ja text keeps its `(X)` underlined (`AccessKeyCues.qml`). The
    contract runs in each language.
  - Each dialog letter must operate its button. The walk presses Cancel
    in the logout dialog and never Log out, which deletes the cached
    workouts, the replay data and the stored token.
  - On macOS, the walk must report that access keys are off.
  - The contract must have an active window. It runs offscreen and on a
    display with a window manager. On Xvfb with no window manager, the
    walk reports that it skipped the contract. The Linux jobs of CI run
    that way.
  - The walk opens each menu again before it presses a letter. In
    FluentWinUI3, a popup that closes gets focus back from the menu at the
    end of its exit transition.
- For a settings row, the letter is in the label and must operate the
  control. Qt Quick has no buddy, thus each row needs a `Shortcut`.
- While a menu is open, Alt closes the menu and the letter then goes to
  the shortcuts of the window. The work in #104 must include this case.
