# UI access keys — requirements

Access keys (mnemonics) on Windows and Linux, as designed in #104. The
decision record is ADR 0019. Phase 1 is the infrastructure, the menus and
the dialogs; phase 2 is the screens' push buttons and the settings rows.

## R0 — Scope and invariants

- R0.1 The web ids stay as they are. Access texts are supplement ids,
  maintained directly in the six catalogues like every other id
  (`i18n/README.md`).
- R0.2 No C++, no new Rust dependency, nothing under `assets/`.
- R0.3 Stock controls only: no `background` or `contentItem` is replaced
  (ADR 0015).
- R0.4 macOS shows no `&` and binds no Alt+letter.
- R0.5 A control's `Accessible.name` stays the plain web text.
- R0.6 The QML runtime-error gate, the tests, fmt and clippy stay
  green.

## R1 — Letters

- R1.1 One letter per key and language, for all six languages, in one table.
- R1.2 en, de, es and fr mark a letter of the text itself; zh and ja append
  `(&X)` with an uppercase Latin letter.
- R1.3 A letter is ASCII alphanumeric and occurs in its string (in either
  case) outside its `{name}` placeholders; a `&` in the text is escaped.
- R1.4 The generator refuses a bad row: an unknown key or language, a
  letter that is missing or not in its string outside its placeholders.
- R1.5 The de, es and fr letters are reviewed by native speakers.

## R2 — Controls

- R2.1 A control with an access key takes `Tr.m(id)`: the access text on
  Windows and Linux, the plain text on macOS.
- R2.2 The `&` is not shown, and Alt+letter activates the control.
- R2.3 A dialog's buttons underline their letter only while Alt is held.
- R2.4 An open menu's items can be chosen by their letter.

## R3 — Contexts and conflicts

- R3.1 The contexts are each menu, each dialog and, in phase 2, each
  screen.
- R3.2 A letter missing from its string, two keys of one context sharing
  a letter in a language, and a key with letters in some languages only
  are defects; the review checks each catalogue edit for them.
- R3.3 No shortcut takes an Alt+letter chord. Back (Alt+Left) and the
  replay's keys are checked against the access keys.

## R4 — Verification

- R4.1 The gate walk presses every phase 1 letter and holds Alt in each
  dialog, wherever the window can be active.
- R4.2 On macOS the gate requires the access keys to be off.
- R4.3 KDE Plasma natively: Alt shows the underlines and every key acts.
- R4.4 Windows: checked in #81.
