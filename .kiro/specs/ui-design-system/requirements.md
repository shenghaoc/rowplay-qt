# UI design system — requirements

rowplay-qt gets one visual design system of its own, the same on Linux,
macOS and Windows, and a thin platform-behaviour layer that holds the only
per-OS differences. This is the UI work `docs/roadmap.md` banked under "UI
follow-ups". The decision record is ADR 0013, which replaces the unmerged
Apple-HIG pass (#47). It is delivered as a stack of seven PRs
(`tasks.md`).

## R0 — Scope and invariants

- R0.1 UI and presentation only. No change to the view-model logic, the 3D
  scene, `applyFrame`, the bench code or the gate hooks, except where a
  requirement below names a Rust change, and except 1/7's pre-existing
  defects that lived in Rust (the stroke pace axis, the trend chart's date
  list and the splits table rows: #48, #51 and #59).
- R0.2 No new strings. Every `Tr.t` id is an existing web key
  (the retired `i18n_parity` test (ADR 0020)), and `i18n/*.ts` is never edited. Where Qt supplies a
  title (the macOS menu-item roles), Qt's own catalogues translate it. The
  one app-owned translation is of Qt's string, not a web key: the
  Preferences item's title in the platform's wording, "Settings…" and its
  macOS translations (#80, ADR 0013, `src/macos_app_menu.rs`).
- R0.3 Nothing is added under `assets/` (`asset_hashes`). No C++. No new
  Rust dependency. Packaging is unchanged (ADR 0012).
- R0.4 Every new source file (QML, Rust, scripts) carries the SPDX header,
  as the repository's source files do. Every new QML file is listed
  in `qml/RowPlay/qmldir` and `qml/rowplay.qrc`.
- R0.5 The QML runtime-error gate stays green: no TypeError,
  ReferenceError, binding loop or "Unable to assign", and every
  `Singleton.member` resolves. The gate walk and its captures stay intact.
- R0.6 Numbers and dates are formatted in Rust. QML may do layout
  arithmetic but never formats a data value.
- R0.7 `Accessible.name` on every control and tile. An icon-only button
  carries its label as both its accessible name and its tooltip.

## R1 — Tokens (`Theme.qml`)

- R1.1 The PM5 palette and the Metric Mapping Rule from Studio's `DESIGN.md`
  are unchanged. The metric colours never follow the accent.
- R1.2 Surfaces and text use this repository's own neutral light and dark
  ramps. Every text level passes WCAG AA (≥ 4.5:1) on every surface it is
  used on, and control outlines and the focus ring reach ≥ 3:1.
  Radii, spacing and chart styling are this repository's own.
  *Corrected 2026-12-02 (#76):* R1.2 also asked that text on an accent
  fill pass AA, which white or near-black cannot meet on every system
  accent. Under ADR 0015 that text is the style's, in the platform's own
  colour pairs; the accent's marks in our content (the focus ring, the
  replay scrubber's fill) reach ≥ 3:1.
- R1.3 Every font size and length derives from the system font
  (`Qt.application.font`) as a ratio of a 13 px reference, with no
  hardcoded pixel sizes beyond the window's own size and hairline or 2 px
  strokes. Controls are about 32 px tall at the reference.
  Nothing clips at 125 % and 150 % text. No text is smaller than the text
  floor (round 2): 12 px on Windows and Linux, 11 px on macOS, and 12 px
  everywhere in Chinese and Japanese, at default settings; a caption the
  floor lifts to the body's size stays subordinate by weight and colour.
  Nothing is clipped or overlaps in Chinese or Japanese at the default size
  or at KDE's 14 pt test font.
- R1.4 The colour scheme follows `Qt.styleHints.colorScheme`
  (`ROWPLAY_FORCE_COLOR_SCHEME` pins it).
- R1.5 The accent follows the system accent (`palette.accent`) for
  selection, focus rings, switch-on and prominent buttons. The brand blue is
  the fallback when the platform reports none.
- R1.6 The OS contrast preference (`Qt.styleHints.accessibility`, Qt 6.10+)
  maps every colour role to the system palette's pairs, as Windows'
  contrast themes require (round 2): surfaces and text from window /
  windowText, selection and the accent's roles from highlight /
  highlightedText, controls from button / buttonText, placeholders from
  placeholderText (where it reaches 4.5:1) and disabled text from the
  Disabled group. Nothing of the tonal ramps stays. A metric or status
  colour stays only where it reaches 4.5:1 on the window, else it is the
  window text. Where two surfaces become the same colour, a 2 px outline
  keeps them apart (sidebar and toolbar edges, cards, grouped forms,
  popups, the replay HUD). The palette's window colour decides light or
  dark. `ROWPLAY_FORCE_CONTRAST` pins the preference, and
  `ROWPLAY_FORCE_COLOR_SCHEME` also asks Qt for its scheme, so the macOS
  and Windows palettes follow it.

## R2 — Controls on the Basic style

- R2.1 `qml/qtquickcontrols2.conf` selects Basic. The shared controls draw
  every visual from the tokens: `Icon`, `FocusRing`, `ToolbarButton`,
  `PushButton`, `SegmentedControl`, `ToggleSwitch`, `InputField`,
  `PopupButton`, `FormSection` / `FormRow`, `ChartTheme` and, from 6/7,
  `AppSlider`.
- R2.2 Every stock popup and indicator the app uses has a themed
  replacement: `AppToolTip`, `AppMenu` / `AppMenuItem` / `AppMenuSeparator`,
  `AppScrollBar`, `AppProgressBar`, `AppBusyIndicator`, `AppDialog` and
  `AppDialogButtonBox`. The `PopupButton` list is its own. The replay
  scrubber's `Slider` is themed with the replay (6/7). No raw Basic or
  Fusion look remains once the stack is complete.
- R2.3 The palette on `ApplicationWindow` sets every role from the tokens,
  mapped by how Basic uses each role, as the safety net for any stock
  control.
- R2.4 Every focusable control draws a visible focus ring on keyboard focus,
  and text fields draw it while focused. A click on a toolbar button does not
  take focus. The ring is two-tone, through the one `FocusRing` component
  (round 2): a 2 px outer band in the accent (the text colour under high
  contrast, or where the accent falls below 3:1 on the window) and a 1 px
  inner band in the window colour right outside the control, so one of
  the two contrasts with any control or surface.
- R2.5 Icons are monochrome original path data in `Icon.qml`. Outside the
  toolbar a button shows an icon or a label, never both. At most one
  prominent or destructive button per view.
- R2.6 Motion (thumb slides, indeterminate progress, the busy spinner) stops
  under the reduce-motion preference.

## R3 — Shell

- R3.1 A full-height sidebar and a content area with a toolbar. Toolbar
  buttons are icon-only, with tooltips and accessible names.
- R3.2 The sport filter is a segmented control (exclusive, instantly
  applied).
- R3.3 Sidebar rows have a focused (accent) and an unfocused (neutral)
  selection, sentence-case section headers and no all caps.
- R3.4 The empty state replaces only the content area.
- R3.5 Width classes (round 2), HarmonyOS's breakpoints scaled with the
  system font: compact below 600 px, medium below 840 px, large from
  840 px. Large is the full layout. Below it the sidebar is a drawer, a
  modal one over the content at medium and the list's own page under the
  toolbar at compact, so the window shows one column at a time; a leading
  toolbar button with an existing name opens it, as do the sidebar toggle
  and Find, and the sport filter takes its compact form. Grids drop
  columns with the width, and the replay HUD's controls and the detail's
  rate and heart-rate charts stack where they do not fit side by side.
  The minimum window is 480 × 480, its width scaled with the text.

## R4 — Platform layer

- R4.1 Shortcuts use `StandardKey` where one exists: Preferences, Quit,
  Close, Find, Refresh and Back. The replay keys (Space, arrows, `[` `]`,
  Home / 0) stay. A sidebar toggle uses F9 on Linux and Windows and
  Ctrl+Cmd+S on macOS, and is disabled during the replay. No custom shortcut
  shadows the platform's Quit or Close.
- R4.2 macOS gets the native menu bar, with menu-item roles (Preferences,
  Quit, About), so Qt supplies the key equivalents and the titles, in the
  UI language: "About rowplay", "Settings…" and "Quit rowplay" in English
  (#80, R0.2).
  Windows and Linux get a menu button at the toolbar's trailing edge.
  Existing keys only (`settings.title`, `pwa.reload`, …).
- R4.3 `DialogButtonBox` keeps its default layout, so the platform orders the
  dialog buttons. No `MacLayout`.
- R4.4 Native title bars everywhere.
- R4.5 Settings stay an in-app page with no dismiss button. On macOS the
  application menu's Settings… item (⌘,) reaches it. Back navigation,
  Escape and the toolbar toggle close it.
- R4.6 A toolbar button's tooltip names its command's shortcut in the
  platform's notation, "Reload (⌘R)" or "Reload (F5)" (round 2), from the
  `Shortcut`'s `nativeText`: no new strings. Its key names are Qt's, in
  the UI language, and follow a live switch (`Tr.keys`, #80). The
  application menu holds no Quit or window-management items.

## R5 — Dashboard and detail

- R5.1 Balanced tile and PB grids, charts on `ChartTheme`, the metric grid
  and the splits table on the tokens.
- R5.2 No `toUpperCase()` anywhere in `qml/`, and sentence case throughout.
- R5.3 Nothing is conveyed by colour alone. Deltas and the race verdict
  carry a sign, word or glyph.
- R5.4 Screen-reader names lead with the part that tells an item from its
  neighbours (round 2): a sidebar row with its title, a split row with
  its number. Names built from data come from Rust, and every word in
  them is translated.

## R6 — Settings

- R6.1 A grouped page: the label on the leading edge and at most two
  controls on the trailing edge. Clicking anywhere on a row toggles its
  switch, while the control keeps the focus. Footers carry the notes.
- R6.2 Nothing is reachable only by hover: the timezone note is visible
  (#63).
- R6.3 The logout dialog uses `AppDialog` with PushButtons in the platform
  order.
- R6.4 The timezone picker filters as you type (round 2), named and
  placed with the existing `workoutList.search`, by city, UTC offset or
  zone name, and stays operable from the keyboard alone. The language
  picker stays a plain pop-up button.
- R6.5 An error says what went wrong where it happened, with its retry
  there when one exists (round 2): a failed sync is labelled "Sync
  failed" above its error, with "Retry sync" in the row; a refused date
  marks its own field. Success is a status line, never a dialog.

## R7 — Replay

- R7.1 Playback controls float over the scene on an opaque surface, so
  their text and metric colours pass AA whatever the scene shows behind
  them.
- R7.2 While playing, the HUD hides after about 3 s without pointer
  movement. It reappears on pointer movement, a tap, a replay key, a
  keyboard focus move or pause, never hides while keyboard focus is inside
  it, and appears instantly under reduce motion.
- R7.3 The sidebar is hidden while the replay is shown and its width is
  restored on exit (#62). Back navigation and the keyboard work.
- R7.4 A camera framing inset is added only if it touches neither the replay
  pose, the camera maths nor their tests; otherwise auto-hide is the answer.

## R8 — Documentation

- R8.1 ADR 0013; `docs/source-map.md` rows and divergences;
  `docs/roadmap.md`; `docs/qt-bridges-notes.md` with the per-OS findings;
  this spec's tasks ticked in the PR that delivers them.
- R8.2 The AGENTS.md coding-style line names the Basic style and the shared
  controls. The README shows a single current set of screenshots in place of
  the stale `docs/screenshots/phase-04-*`, keeping repository growth small
  (ADR 0009 / 0011).
- R8.3 ADR 0013 records what round 2 did not adopt and why (Mica and
  acrylic, Kirigami and qqc2-desktop-style, HarmonyOS Sans and the Huawei
  visual language), and where each platform was checked; AGENTS.md's
  style lines give round 2's rules.

## R9 — Validation (every PR in the stack)

- R9.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo test --workspace` under `ci.yml`'s Linux recipe
  (Xvfb + Mesa) including the gate, the retired `i18n_parity` test (ADR 0020) and `asset_hashes`, and
  `git diff --check`, all with exit status 0.
- R9.2 Before and after captures in light and dark for the screens a PR
  touches, in its PR body, with pixel statistics read before any visual
  reading.
