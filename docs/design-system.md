# The design system

rowplay-qt looks like each platform's app: its standard controls are Qt Quick
Controls in the platform's own style. It looks like rowplay in its content:
the charts, the metric colours, the tiles and personal-best cards, the splits
table, and the 3D replay with its HUD.

The decisions behind this page:
- [ADR 0015](decisions/0015-native-qt-styles.md): native Qt styles for
  standard controls.
- [ADR 0013](decisions/0013-cross-platform-design-system.md): kept for the
  type scale, the lengths, the width classes, the focus ring on our own
  focusables and the contrast floors.
- [ADR 0019](decisions/0019-access-keys-on-windows-and-linux.md): access
  keys on Windows and Linux.

The rules for writing QML are in [Writing QML](#writing-qml).

## Six principles

1. **Accessible by construction.** Accessibility is built into every
   control, not added after.
   - Every control and tile has an `Accessible.name`, and the styles give
     the controls their platform roles.
   - Enabled text drawn by our content meets 4.5:1 and our marks 3:1 on
     their surfaces, and no text is set under `Theme.textFloor`. Disabled
     text and platform-drawn controls follow the platform style.
   - Focus is always visible: the style draws it on its controls and
     `FocusRing` on ours.
   - Nothing is conveyed by colour alone and nothing is reachable only by
     hover.
   - App-owned motion stills under reduce motion; Qt owns animations inside
     platform-drawn controls.
   - The replay HUD's controls answer within at least 40 px (`HitArea`),
     without moving and with no two hit areas overlapping.
2. **Native by default.**
   - A platform-drawn standard control uses the style's background and
     content; the bounded structural exceptions are listed below.
   - Icons are the platform's, named. A dialog's buttons follow the
     platform's order. macOS gets its menu bar.
3. **Our identity lives in the content.**
   - The PM5 palette and the Metric Mapping Rule colour the metrics.
   - Tiles, cards, the splits table, the charts and the replay are drawn
     by us.
   - That is where rowplay looks like rowplay.
4. **Qt before custom code.** Where Qt has an API for a platform behaviour
   (a shortcut, its notation, a dialog's buttons, an icon, the palette, a
   responsive layout, a hit area), it is used before anything is written.
   Custom components are for content. The few exceptions are bounded and
   listed in ADR 0015.
5. **Relative to the system.**
   - Lengths and type scale from the system font.
   - Surfaces, text and lines derive from the system palette, fitted to the
     contrast floors.
   - The accent is the system's. Text on it (the selection, the prominent
     buttons) is the style's, in the platform's own colour pairs, as every
     native app shows it. Our content uses the accent only for non-text
     marks, the focus ring and the scrubber's fill, fitted to 3:1 (#76).
   - Light or dark follows the palette in use, and high contrast follows
     the system's contrast preference.
   - A contrast floor is met as drawn, at 8 bits a channel, not by the
     unrounded blend. The runtime gate sweeps 204 accents over six
     palettes for our own pairs: the personal-best capsule's label, the
     focus ring and the scrubber's fill.
6. **Same product, native manners.** Every platform has the same screens,
   web-localized content strings and behaviour. The native macOS application
   menu's role titles are Qt's, translated into the UI language, with
   Settings… in the platform's wording (ADR 0013, #80).
   The manners are each platform's own:
   the controls, the icons, the shortcuts and their notation, the dialog
   order and the menus.

## Platform behaviour → Qt API

| Platform behaviour | Qt API | Where |
|---|---|---|
| The platform's control look | Qt's default on macOS (macOS) and Linux (Fusion); FluentWinUI3 on Windows, through a file-selected configuration | `qml/qtquickcontrols2.conf` (no style) and `qml/+windows/qtquickcontrols2.conf` (ADR 0015) |
| A control the style lacks (on macOS: tool button, tool tip, drawer, pane, popup) | Qt's run-time fallback, Basic; the styles declare Fusion, but Basic wins | ADR 0015, "Context" |
| Scroll bars (transient or not, as the system says) | the style's `ScrollBar`, through `ScrollView` | the screens and the sidebar |
| Keyboard shortcuts | `Shortcut { sequences: [StandardKey.Find] }`, `StandardKey.Refresh`, `.Preferences`, `.Back`, `.Quit`, `.Close` | `Main.qml` |
| A shortcut in the platform's notation and the UI language | `Shortcut.nativeText`, read through `Tr.keys` so it follows a live switch, in the tooltip | `CommandButton` |
| Access keys (Windows, Linux) | a `&` in a stock control's text: the style's `IconLabel` hides it and underlines the letter, and `AbstractButton` binds `QKeySequence::mnemonic` (Alt+letter), which is empty on macOS; an open `Menu` takes the bare letter | `Tr.m(id)` (`desktop.mnemonic.*` ids, plain text on macOS), the two menus and the two dialogs (ADR 0019) |
| An access key's underline only while Alt is held | none in Qt Quick (the label's `mnemonicVisible` starts true); `AccessKeyCues` binds it to Alt on a dialog's buttons | `AccessKeyCues` (ADR 0019) |
| Icons | `icon.name` uses SF Symbols through `QAppleIconEngine` and Segoe glyphs through `QWindowsIconEngine`. On Linux `icon.name` is a freedesktop standard action name, drawn from the desktop's icon theme where it has one, and `icon.source`, an SVG of our glyph decoded by packaged Qt Svg, is the fallback: Qt loads a theme file for the name before the source (ADR 0018). Glyphs with no standard action name use the SVG. | `Glyphs.qml`, `CommandButton` |
| A dialog's buttons and their order | `Dialog.standardButtons`, renamed with web strings as the dialog opens | About, the logout confirmation |
| The macOS menu bar | `Qt.labs.platform` `MenuBar` with `AboutRole`, `PreferencesRole`, `QuitRole` | `Main.qml` (a `ToolButton` and `Menu` elsewhere) |
| The desktop entry a window belongs to (Linux) | `QGuiApplication::setDesktopFileName` with the app ID, which becomes the Wayland `app_id` and X11's `_KDE_NET_WM_DESKTOP_FILE` / `_GTK_APPLICATION_ID` | `rowplay-app`'s `main.rs` (ADR 0018) |
| The system palette | `SystemPalette` (active, inactive and disabled groups), composited opaque | `Theme.qml`, the sidebar's selection |
| Light or dark | the palette in use (`Theme.dark` from its window colour); `Qt.styleHints.colorScheme` only to pin it in tests | `Theme.qml`, `Main.qml` |
| The accent | A valid non-default `SystemPalette.accent` is used. When it is one of Qt's defaults (Fusion's `#308cc6`, the uninitialised palette's black, or transparent), use the usable highlight, Qt's documented default for an unset accent; use brand blue only when neither provides a usable accent. High contrast uses the system highlight (ADR 0018). | `Theme.resolveAccent`, `Theme.accentColor` |
| High contrast | `Qt.styleHints.accessibility.contrastPreference` (Qt 6.10) | `Theme.highContrast` |
| Text size | `Qt.application.font`, as a ratio of a 13 px reference | `Theme.px`, `Theme.fontPx` |
| Reduce motion | none in Qt 6.11; the app's own preference drives the motion tokens | `Theme.durationShort/Medium/Long` |
| Screen readers | `Accessible.name`, `.description`, `.role` | every control and tile |
| Responsive layouts | `Theme.widthClass` (M3's five classes, scaled with the text) and `LayoutItemProxy` | `Main.qml`, the detail, the dashboard |
| Touch targets | `containmentMask` reaching past a control's edges | the replay HUD (`HitArea`) |
| The busy spinner | `BusyIndicator`, except on macOS, where the style's needs the WebP plugin | the live-mode panel (`AppBusyIndicator` until then) |

## Per platform

| | macOS | Windows | Linux |
|---|---|---|---|
| Style | macOS (NSView-drawn) | FluentWinUI3, named by `qml/+windows/qtquickcontrols2.conf`; CI also captures the Windows style | Fusion |
| Controls the style lacks | Basic | Basic (the drawer, panes, labels, the split view) | (Fusion has them) |
| Icons | SF Symbols | Segoe Fluent Icons (Windows 11), Segoe MDL2 Assets | the icon theme's standard action icons where it has them (Breeze under Plasma), otherwise our original SVG, decoded by Qt Svg in the AppImage |
| Palette | the system's | the system's | the platform theme's. In the AppImage under Plasma, qtbase's KDE theme reads `kdeglobals`, and the accent comes through the highlight (ADR 0018). Elsewhere the generic or GNOME theme's, and the portal only for the colour scheme and contrast when forced or sandboxed |
| How it is checked | natively, with the gate walk and scratch probes | CI captures in a real window (#81) | CI under Xvfb (the generic path, no theme); natively by hand on a Plasma desktop with the gate walk, light and dark, 150 % text included (ADR 0018) |
| Access keys | none (Qt binds none; `Tr.m` gives the plain text) | Alt+letter; dialog buttons underline while Alt is held, menus always, zh / ja always; the nightly's offscreen walk runs the gate's contract, and #81 checks it by hand | the same as Windows; the gate's contract runs offscreen or on Xvfb with a window manager, not in CI's Xvfb jobs; Plasma by hand is still to do (ADR 0019) |
| Known issues | the style's spinner needs the WebP plugin; the slider's track beyond the knob all but vanishes on a grey surface | none known from CI's captures; the Windows style, which the app does not use, was unreadable under the dark scheme | GTK 3 platform-theme integration remains separate; Plasma reports no contrast preference to Qt, so high contrast engages there only when forced; the toolbar mixes theme icons with ours on a themed desktop |

## What stays ours

Content, drawn by us:
- the charts (`ChartTheme`, `StrokeChart`) and `MetricTile`;
- the personal-best cards and the splits table;
- the sidebar rows' personal-best capsule, in the comparison orange with
  its label in `Theme.textOn`;
- the replay scene and its HUD panel, with `AppSlider` as the scrubber
  (its fill is `Theme.scrubberFill`);
- `FocusRing` on our own focusables;
- `Icon`, the glyphs drawn in content.

Bounded exceptions to "native by default", each in ADR 0015:
- a list delegate's content (the sidebar's rows);
- the sidebar's split handle;
- the Basic-fallback Drawer's structural content host for reparenting the sidebar and its shortcuts;
- the live-mode spinner, until the WebP plugin ships.

One bounded touch of a style's control, in ADR 0019: a dialog's standard
buttons have their label's `mnemonicVisible` bound to the Alt key, so the
access key is underlined only while Alt is held. Nothing is replaced.

## Access keys

Windows and Linux give labelled controls an access key: Alt+letter acts,
and the letter is underlined while Alt is held (ADR 0019). macOS has none.

- A control with an access key takes its text from `Tr.m("key")`, and
  its `Accessible.name` from `Tr.t("key")`. `Tr.m` returns `desktop.mnemonic.key`, the text with its
  `&`, on Windows and Linux, and the plain text on macOS.
- The letters are marked in the `desktop.mnemonic.<key>` entries of
  `i18n/*.ts` (desktop supplement), one letter per language, edited by hand
  (ADR 0020).
  en, de, es and fr mark a letter of the word (`&Replay`); zh and ja add
  the Latin letter in brackets (`重放(&R)`). A letter is never taken from
  inside a `{name}` placeholder (`A&bout {app}`).
- A letter is unique within its context: a menu, a dialog, a window. A
  letter missing from its string, a letter used twice in
  one context, a key with letters in some languages only, an unlisted
  `Tr.m` id, and a shortcut that takes Alt+letter are defects; review
  applies those rules
  now.
- Only stock controls take an access text. The style strips the `&`,
  underlines the letter and binds Alt+letter.
- A dialog with access keys gets an `AccessKeyCues` beside it, so its
  buttons' underline shows only while Alt is held. Menus keep Qt's
  underline: an open menu takes its letters without Alt. zh and ja keep it
  too, because Qt drops the whole `(R)` when the underline is off.
- Phase 1 covers the application menu, About included, the sort menu, the
  logout dialog and the About dialog's standard button. The screens' push
  buttons, About's Open log folder and the settings rows are phase 2
  ([roadmap](roadmap.md#access-keys-adr-0019)).

## Writing QML

- One module per directory with a `qmldir`.
- Strings go through `Tr.t("dotted.key", { vars })`: never `qsTr` with
  inline English, never hardcoded user-visible text
  ([i18n/README.md](../i18n/README.md)). Text is in sentence case (no
  `toUpperCase()`).
- Each platform's own Qt Quick Controls style, and no palette role set
  (ADR 0015). Use the standard controls as-is: never override `background`
  or `contentItem` on one. Custom components are for content, within the
  exceptions listed in [What stays ours](#what-stays-ours). `CommandButton`
  is a stock tool button configured once: the platform's icon, and a
  tooltip with the shortcut.
- Our own content takes its colours from `Theme`'s tokens, which derive
  from the system palette and are fitted to the contrast floors. The only
  literal colours outside `Theme` are `transparent`, alpha washes of its
  tokens, the smoke test's own, and the rowing scene's palette in
  `Replay/RowingStyle.qml` (ADR 0016), which colours only the 3D scene,
  never text or controls.
- Type goes through `Theme.fontPx`.
- A layout that depends on the window's width reads `Theme.widthClass`. A
  content layout that splits into panes also checks its own column against
  `Theme.paneMinWidth`, since the sidebar takes part of the window.
- Our animations use `Theme`'s motion tokens: `durationShort`,
  `durationMedium` and `durationLong`, with `easingStandard` or
  `easingEmphasized` as an `Easing.BezierSpline`. Reduce motion makes these
  durations 0. No literal duration, except a spinner's period.
- New symbols are original path data in `Glyphs.qml`, never image files.
- Data values are formatted, and per-frame arithmetic done, in Rust
  ([architecture](architecture.md#layers)).
