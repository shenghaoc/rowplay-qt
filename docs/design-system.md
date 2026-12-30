# The design system

The standard controls are Qt Quick Controls in the style of each platform.
The content gives rowplay-qt its identity: the charts, the metric colours,
the tiles, the personal-best cards, the splits table and the 3D replay
with its HUD.

These records contain the decisions:

- [ADR 0015](decisions/0015-native-qt-styles.md): native Qt styles for the
  standard controls.
- [ADR 0013](decisions/0013-cross-platform-design-system.md): the type
  scale, the lengths, the width classes, the focus ring, the contrast
  floors and the platform behaviour.
- [ADR 0018](decisions/0018-plasma-integration-through-qt-and-freedesktop.md):
  Linux and Plasma.
- [ADR 0019](decisions/0019-access-keys-on-windows-and-linux.md): access
  keys.

## Principles

1. **Accessible.**
   - Each control and each tile has an `Accessible.name`. The styles give
     the controls their platform roles.
   - Enabled text of the content has a contrast of 4.5:1 or more on its
     surface. A mark of the content has 3:1 or more.
   - No text is smaller than `Theme.textFloor`.
   - Disabled text and the controls that the platform draws obey the
     platform style.
   - Focus is always visible. The style draws focus on its controls, and
     `FocusRing` draws it on the content.
   - Colour is never the only sign of a state. No function is available
     through hover only.
   - The reduce-motion preference of the application stops the motion of
     the content. The animations in a control of the style stay.
   - Each control of the replay HUD has a hit area of 40 px or more
     (`HitArea`). The hit areas do not overlap.
2. **Native by default.** A standard control keeps the background and the
   content of the style. The platform supplies the icons by name and puts
   the buttons of a dialog in sequence. macOS has its menu bar.
3. **Identity in the content.** The PM5 palette and the Metric Mapping
   Rule colour the metrics. The application draws the tiles, the cards,
   the splits table, the charts and the replay.
4. **Qt before custom code.** If Qt has an API for a platform behaviour,
   use that API. Custom components are for the content only.
5. **Relative to the system.**
   - The lengths and the type sizes scale with the system font.
   - The surfaces, the text and the lines come from the system palette.
     `Theme` fits them to the contrast floors.
   - The accent is the system accent. The style draws the text on the
     accent in the colour pairs of the platform. The content uses the
     accent for the focus ring and the scrubber fill only.
   - The palette in use sets light or dark. The contrast preference of
     the system sets high contrast.
   - `Theme` measures a contrast on the colours as drawn, at 8 bits for
     each channel.
   - The runtime gate measures the label of the personal-best capsule, the
     focus ring and the scrubber fill. It uses 200 or more accents on six
     fixed palettes.
6. **Same product, platform manners.** Each platform has the same screens,
   the same strings and the same behaviour. The controls, the icons, the
   shortcuts, the dialog button sequence and the menus are those of the
   platform.

## Platform behaviour and Qt API

| Platform behaviour | Qt API | Location |
|---|---|---|
| Control style | The Qt default on macOS (macOS) and Linux (Fusion). FluentWinUI3 on Windows, from a file-selected configuration. | `qml/qtquickcontrols2.conf`, `qml/+windows/qtquickcontrols2.conf` |
| Scroll bars | The `ScrollBar` of the style, through `ScrollView`. | The screens, the sidebar |
| Keyboard shortcuts | `Shortcut` with `StandardKey.Find`, `.Refresh`, `.Preferences`, `.Back`, `.Quit` and `.Close`. | `Main.qml` |
| Shortcut text in a tooltip | `Shortcut.nativeText`, read through `Tr.keys`, thus the text obeys a change of the UI language. | `CommandButton` |
| Access keys (Windows, Linux) | A `&` in the text of a stock control. See [Access keys](#access-keys). | `Tr.m` |
| Icons | `icon.name` gives SF Symbols on macOS and Segoe glyphs on Windows. On Linux, `icon.name` is a freedesktop standard action name and `icon.source` is the SVG of the glyph. Qt uses the theme icon first. | `Glyphs.qml`, `CommandButton` |
| Dialog buttons and their sequence | A `DialogButtonBox` footer whose buttons have a `buttonRole`. The style gives the sequence. Do not change the text of a standard button when the dialog opens: Qt then shows no underline ([Access keys and popups](qt-bridges-notes.md#access-keys-and-popups)). | The About dialog, the logout dialog |
| macOS menu bar | `Qt.labs.platform` `MenuBar` with `AboutRole`, `PreferencesRole` and `QuitRole`. Windows and Linux have a `ToolButton` with a `Menu`. | `Main.qml` |
| Desktop entry of a window (Linux) | `QGuiApplication::setDesktopFileName` with the application ID. | `crates/rowplay-app/src/lib.rs` |
| System palette | `SystemPalette` (active and disabled groups), composited to opaque colours. | `Theme.qml` |
| Light or dark | The window colour of the palette (`Theme.dark`). `Qt.styleHints.colorScheme` is set only for `ROWPLAY_FORCE_COLOR_SCHEME`. | `Theme.qml`, `Main.qml` |
| Accent | `Theme.resolveAccent` (see ADR 0018). Under high contrast, the system highlight. | `Theme.accentColor` |
| High contrast | `Qt.styleHints.accessibility.contrastPreference`, or `ROWPLAY_FORCE_CONTRAST`. | `Theme.highContrast` |
| Text size | `Qt.application.font`, as a ratio of a 13 px reference. | `Theme.px`, `Theme.fontPx` |
| Reduce motion | The preference of the application sets the motion tokens to 0. The code reads no system preference. | `Theme.durationShort`, `durationMedium`, `durationLong` |
| Screen readers | `Accessible.name`, `Accessible.description`, `Accessible.role`. | Each control and tile |
| Responsive layouts | `Theme.widthClass` (the five window size classes of Material 3, scaled with the text) and `LayoutItemProxy`. | `Main.qml`, the detail screen |
| Hit areas | A `containmentMask` larger than the control. | The replay HUD (`HitArea`), the split handle |
| Busy spinner | `AppBusyIndicator`, a `BusyIndicator` of the Basic style with content of the application. | The live-mode panel |

## Platforms

| | macOS | Windows | Linux |
|---|---|---|---|
| Style | macOS | FluentWinUI3 | Fusion |
| Controls that the style does not have | Basic: tool bar, tool button, tool tip, drawer, pane, popup | Basic: drawer, panes, labels, split view | None |
| Icons | SF Symbols | Segoe Fluent Icons (Windows 11) or Segoe MDL2 Assets | Standard action icons of the icon theme. If the theme does not have the name, the SVG of the application. |
| Palette | The system palette | The system palette | The palette of the platform theme. Under Plasma, the KDE theme of qtbase reads `kdeglobals`. |
| Access keys | None | Alt+letter | Alt+letter |
| Checks | The gate walk, natively | The nightly captures in a real window, for the two styles, light and dark. An agent with computer use checks the contrast themes, input and the installer (ADR 0014); [roadmap.md](roadmap.md) lists the open defects. | CI under Xvfb, with no platform theme. The gate walk by hand on a Plasma desktop. |
| Known limits | The spinner of the style needs the WebP plugin. The slider of the style shows almost no track after the knob on a grey surface. | The Windows style is not readable in the dark scheme. The application does not use it. | Plasma reports no contrast preference. The AppImage has no GTK platform theme. On a themed desktop the toolbar shows theme icons and application glyphs together. |

The procedure for a native gate walk is in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## What the application draws

The application draws the content:

- the charts (`ChartTheme`, `StrokeChart`) and `MetricTile`. `ChartCursor`
  gives the values at a point to the pointer, the keyboard and the screen
  reader
- the personal-best cards and the splits table
- the personal-best capsule of a sidebar row, in the comparison orange with
  its label in `Theme.textOn`
- the replay scene and its HUD panel, with `AppSlider` as the scrubber
- `FocusRing` on the focusable items of the content
- `Icon`, for the glyphs in the content

ADR 0015 gives the exceptions to "Native by default".

## Access keys

On Windows and Linux, Alt+letter operates a control that has an access
key. macOS has no access keys.
[ADR 0019](decisions/0019-access-keys-on-windows-and-linux.md) gives the
rules for the letters, the contexts that have access keys and the checks.

- For a control with an access key, set `text` to `Tr.m("key")` and
  `Accessible.name` to `qsTrId("key")`.
- Give an access text to a stock control only.
- Do not give a `Shortcut` an Alt+letter sequence.

## Writing QML

- Make one module for each directory, with a `qmldir`.
- Get each string from `qsTrId("dotted.key")`. Do not use `qsTr` with
  English text. Do not write user-visible text in QML. See
  [i18n/README.md](../i18n/README.md).
- Write text in sentence case. Do not use `toUpperCase()` on text.
- Use the standard controls with no changes. Do not replace the
  `background` or the `contentItem` of a control that the platform draws,
  except in the four cases of
  [ADR 0015](decisions/0015-native-qt-styles.md) (decision 2). Do not set
  a palette role.
- Write a custom component for content only, or for an exception in
  [What the application draws](#what-the-application-draws).
- Use `CommandButton` for a command in a toolbar. It is a stock tool
  button with the platform icon and a tooltip that shows the shortcut.
- Get the colours of the content from the tokens of `Theme`.
- Use a literal colour out of `Theme` only for these: `transparent`, an
  alpha wash of a token, the colours of the smoke test and of the sRGB
  probe of the gate walk (`Replay/SrgbProbe.qml`), and the palette of the
  rowing scene in `Replay/RowingStyle.qml`. That palette colours the 3D
  scene only (ADR 0016).
- Set each type size through `Theme.fontPx`.
- If a layout depends on the window width, read `Theme.widthClass`.
- If a content layout divides into panes, also compare its column with
  `Theme.paneMinWidth`, because the sidebar uses a part of the window.
- Use the motion tokens of `Theme` for each animation: `durationShort`,
  `durationMedium` or `durationLong`, with `easingStandard` or
  `easingEmphasized` as an `Easing.BezierSpline`. The only literal
  duration is the period of a spinner.
- Add a new symbol as original path data in `Glyphs.qml`. Do not add an
  image file.
- Format data values in Rust. Do the arithmetic of each frame in Rust. See
  [architecture.md](architecture.md).

### qmllint

`just qmllint` runs Qt's qmllint over `qml/` with `qml/.qmllint.ini`, and CI
fails on a warning. It is a test of `rowplay-app` (`tests/qmllint.rs`), thus
Cargo first builds the `RowPlay.ReplayAssets` module that the replay
imports. The test uses the qmllint beside `qmake` (`QMAKE`, or `qmake` on
`PATH`), or the binary that `QMLLINT` names.

- Put `pragma ComponentBehavior: Bound` in each file with a delegate or an
  inline `Component`. Give a delegate a `required property` for each model
  role that it reads, and read the role through the delegate's id in its
  children.
- Use `let` or `const`, not a `var` in a block.
- Read `Application`, not `Qt.application` or `Qt.styleHints`: qmllint
  knows the members of `Application`.
- Cast an item from `Repeater.itemAt`, `Menu.itemAt` or
  `Instantiator.objectAt` with `as` to the delegate type.
- Where qmllint cannot know a type, for example `Loader.item` of an inline
  `Component` or the gate's keyboard helper, put
  `// qmllint disable missing-property` and `// qmllint enable
  missing-property` around the reads, with a comment that gives the
  reason.
- The second run of the test turns on the compiler category and lists
  each function and binding that qmlsc cannot compile, with the line and
  column of each compiler message. It is a report:
  `build.rs` stores the QML source with `rcc --binary`, thus the
  application does not compile QML ahead of time, and the engine compiles
  it at run time.
