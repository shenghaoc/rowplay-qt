# UI access keys — tasks

Ticked in the pull request that delivers them.

- [x] T1 Phase 1 data.
  - [x] T1.1 `ACCESS_KEYS` in the retired locale generator (ADR 0020) for the
    application menu (About included), the sort menu, the logout dialog
    and the About dialog: 13 keys × 6 languages, a table of the desktop
    supplement. Bad rows stop the generator, and a letter is never taken
    from inside a `{name}` placeholder.
  - [x] T1.2 Catalogues regenerated: 934 ids per language, 13 of them
    `desktop.mnemonic.*`, marked as supplement ids; `--check` passes.
  - [x] T1.3 The letters listed in `docs/source-map.md`.
- [x] T2 Phase 1 QML.
  - [x] T2.1 `Tr.accessKeys` and `Tr.m`.
  - [x] T2.2 The application menu and the sort menu use `Tr.m`, with
    `Accessible.name` from `Tr.t`.
  - [x] T2.3 The logout dialog's and About's standard buttons use `Tr.m`.
  - [x] T2.4 `AccessKeyCues`: a dialog's underline only while Alt is held.
- [x] T3 Phase 1 tests.
  - [x] T3.1 the retired `i18n_parity` test (ADR 0020): the context list, letter, uniqueness,
    completeness, `Tr.m` id and Alt-chord checks, and a parser test.
  - [x] T3.2 The gate walk's access-key contract (20 lines), required by
    `qml_runtime_gate.rs` except on macOS, where it must report off.
  - [x] T3.3 Mutation checks: each i18n check failed on a wrong row, and
    the gate contract failed by name without a `Tr.m` or the cue binding.
- [x] T4 Phase 1 docs: ADR 0019, ADR 0015's note, `docs/design-system.md`,
  `docs/source-map.md`, `docs/roadmap.md`, `docs/qt-bridges-notes.md`,
  `AGENTS.md`, `i18n/README.md`.
- [ ] T5 Phase 1 native checks.
  - [ ] T5.1 KDE Plasma (Fedora 44, Wayland): Alt shows the dialogs'
    underlines, and every key acts, in en and one of zh / ja. The gate walk
    under Wayland runs the contract natively; the rest is by hand.
  - [ ] T5.2 Windows, in #81.
  - [ ] T5.3 The de, es and fr letters reviewed by native speakers.
- [ ] T6 Phase 2: the screens' push buttons, and About's Open log folder.
- [ ] T7 Phase 2: the settings rows.
