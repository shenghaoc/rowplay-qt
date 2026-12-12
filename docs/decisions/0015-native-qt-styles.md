# ADR 0015 — Native Qt styles for standard controls; our identity in the content

## Status

Accepted. This record supersedes the control layer of ADR 0013, which was
the Basic style with shared controls. ADR 0018 gives the Linux and Plasma
details. ADR 0019 gives the access keys.

## Context

The owner decided that the standard controls must be those of the
platform. The identity of the product must be in its content: the charts,
the metric colours, the tiles, the personal-best cards, the splits table
and the 3D replay with its HUD.

These facts come from the Qt sources:

- **Default style** (`qquickstyle.cpp`). With no style set, Qt uses macOS
  on macOS, Windows on Windows and Fusion on Linux. Qt never selects
  FluentWinUI3 automatically.
- **Style selection.** Qt reads the style from these sources, in this
  sequence: `QQuickStyle::setStyle`, the `-style` argument,
  `QT_QUICK_CONTROLS_STYLE`, the `Style` key of
  `:/qtquickcontrols2.conf`, the default.
- **Native styles.** The macOS and Windows styles draw their controls
  through `QtQuick.NativeStyle`. They give a warning when the application
  replaces a `background` or a `contentItem`.
- **Fallback.** The native styles do not have each control. For example,
  the macOS style has no ToolBar, ToolButton, ToolTip, Drawer, Pane or
  Popup. The two styles declare Fusion as their fallback. But with
  run-time selection, the Controls plugin registers Basic as the fallback,
  and Basic draws these controls.
- **Icon engines.** On macOS, `QAppleIconEngine` maps freedesktop names to
  SF Symbols and also accepts an SF Symbol name. On Windows,
  `QWindowsIconEngine` maps freedesktop names to Segoe glyphs and draws a
  one-character name as that glyph. On Linux, the icon theme of the
  desktop supplies the icon.
- **Packages.** `macdeployqt` and `windeployqt` deploy the platform style
  and `QtQuick.NativeStyle`. The AppImage contains the Controls styles
  that Linux can use.

## Decision

1. **The application forces no style, but Windows uses FluentWinUI3.**
   macOS and Linux get the Qt defaults, which are macOS and Fusion.
   - The Windows style draws its controls light in the dark scheme. The
     light text of the scheme is then not readable. FluentWinUI3 draws the
     two schemes correctly.
   - `qml/+windows/qtquickcontrols2.conf` names FluentWinUI3. Qt reads
     `:/qtquickcontrols2.conf` through a `QFileSelector`, thus only
     Windows gets this file.
   - `qml/qtquickcontrols2.conf` names no style. It is necessary because
     Qt reads the variant only when the base file exists.
   - A `QQuickStyle` call is not possible, because qtbridge does not
     expose it. An environment variable set at start-up is not possible,
     because that is unsafe in Rust 2024 and the crates forbid `unsafe`.
   - `QT_QUICK_CONTROLS_STYLE` overrides the file. The nightly captures use
     it for the Windows style.
2. **The application uses the standard controls with no changes.** It
   does not replace the `background` or the `contentItem` of a control
   that the platform draws. There are four exceptions:
   - A list delegate. An `ItemDelegate` has the data of its row as its
     `contentItem`. It keeps the background, the selection and the hover of
     the style.
   - The split handle of the sidebar. It is a hairline with a 9 px hit
     area. The handle of Basic is a 6 px bar, and the handle of Fusion is
     2 px.
   - The `contentItem` of the drawer. It is a host for the sidebar and for
     the shortcuts in the drawer. It paints nothing.
   - The live-mode spinner. The spinner of the macOS style is a WebP
     animation, and it draws nothing without the WebP plugin of Qt Image
     Formats. No Qt installation of the project has that plugin.

   A dialog with access keys also sets `mnemonicVisible` on the label of
   each standard button (ADR 0019). It replaces nothing.
3. **The content is the identity.** The application draws the charts,
   the metric colours, the tiles, the personal-best cards, the splits
   table and the replay with its HUD.
   - In the HUD, the application draws the panel, the times, the metric
     chips, the verdict and the scrubber. The style draws the play button
     and the speed buttons.
   - The scrubber is content because the slider of the macOS style draws
     its track after the knob at approximately 1.0:1 on the grey HUD.
   - Two files import `QtQuick.Controls.Basic`: the spinner and the
     scrubber.
4. **The colours are relative to the system.**
   - The surfaces, the text and the lines come from the system palette:
     the window colour, the window-text colour, the base colour and tonal
     steps between them.
   - `Theme` fits them to the floors of ADR 0013: 4.5:1 for text and 3:1
     for non-text marks.
   - The PM5 metric colours stay. `Theme` fits them to 4.5:1 on their
     surfaces.
   - The accent is the system accent. The brand blue applies where the
     platform reports no accent.
   - `Theme.dark` comes from the palette in use. Thus the tokens always
     agree with the colours of the native controls.
   - The style draws the selection, the switches and the prominent
     buttons in the colour pairs of the platform. The application sets no
     palette role.
5. **Linux uses Fusion with the palette of the platform theme.** ADR 0018
   gives the rules for the accent, the contrast and Plasma.
6. **Tool buttons use platform symbols.** `Glyphs.qml` gives an SF Symbol
   name on macOS and a Segoe glyph on Windows.
   - On Linux a button has a freedesktop standard action name and an SVG
     data URL of the original path. Qt uses a theme icon for the name
     first, and the SVG is the fallback.
   - The AppImage deploys the image plugin and the library of Qt Svg. The
     repository adds no image asset.

## Consequences

- The application looks like an application of each platform. The
  screens are different on each platform by design. The content is the
  same.
- Where the macOS style has no control, Basic draws it flat, in the
  system palette. This applies to the toolbar, the tool buttons, the tool
  tips, the drawer and the speed buttons of the replay.
- FluentWinUI3 draws the tool bar, the tool buttons, the tool tips, the
  menus and the dialogs. Only the drawer, the panes, the labels and the
  split view come from Basic.
- A `FallbackStyle` in a configuration file gives the bevelled controls
  of Fusion as the fallback. The application sets none.
- Screen readers get the control roles of the platform from the styles.
- The AppImage has no GTK platform theme, thus it does not get the GNOME
  palette.
- The reduce-motion preference of the application does not stop the
  animations of the style. For example, Fusion moves the handle of its
  switch. The preference stops the motion of the content: the HUD fade,
  the drawer movement, the scrubber knob, the replay and the spinner.
- Use the scroll bars of the style. The `ScrollView` of the macOS style
  keeps space for a scroll bar that is not transient. A replaced scroll
  bar caused a binding loop on `contentWidth: availableWidth`.
- [docs/design-system.md](../design-system.md) is the page that applies
  this record.

## Alternatives

- **The Windows style on Windows.** Rejected: it is not readable in the
  dark scheme.
- **Shared controls on the Basic style (ADR 0013).** Rejected: the
  standard controls must be those of the platform.
