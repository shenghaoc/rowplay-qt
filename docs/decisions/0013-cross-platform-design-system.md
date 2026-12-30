# ADR 0013 — One cross-platform design system on Qt Quick Controls Basic, plus a thin platform-behaviour layer

## Status

Accepted. ADR 0015 supersedes the control layer of this record, which was
the Basic style with shared controls for each button, field and menu. The
rules below stay in force.

## Context

rowplay-qt is one product on Linux, macOS and Windows. It must not copy
the look of one platform on the other platforms. These constraints apply:

- The repository has no hand-written C++ (ADR 0001).
- qtbridge has no `QQuickStyle` binding. Thus a configuration file
  selects the Quick Controls style.
- The asset tests pin the bytes below `assets/`. SF Symbols have a licence
  for Apple platforms only. Thus the symbols are original path data.
- Each user-visible string comes from the catalogues in `i18n/`.
- Qt reports the system preferences: the palette, the accent, the colour
  scheme, the contrast preference and the system font.

## Decision

### Design rules

The guidelines of Apple, Microsoft, GNOME, KDE and Material 3 are sources
of principles. They are not sources of a look.

- **Layout.** The window has a sidebar and a content area with a toolbar.
  The window does not show the sidebar while it shows the replay.
- **Width classes.** `Theme.widthClass` gives the five window size classes
  of Material 3. The limits are 600, 840, 1200 and 1600 px, scaled with
  the text.
  - At 840 px and more, the sidebar is adjacent to the content.
  - From 600 px to 839 px, the sidebar is a modal drawer above the content.
  - Below 600 px, the sidebar is a page below the toolbar, and the window
    shows one column.
  - At 1200 px and more, the detail screen opens a second pane where its
    column is sufficiently wide.
  - The content is 1440 px wide at most. Text and forms are 640 px wide at
    most. The two limits scale with the text.
  - The minimum window is 480 px wide, scaled with the text, and 480 px
    high.
- **Toolbar.** A toolbar button shows an icon only. It has a tooltip and
  an accessible name. The tooltip shows the shortcut of the command in the
  notation of the platform.
- **Settings.** The settings are groups of rows. A row has its label on
  the leading edge and its control on the trailing edge. A click on the
  label of a switch row operates the switch. The switch is the only focus
  stop of the row.
- **Buttons.** A view has one prominent or destructive button at most.
- **Icons.** The symbols of the application are monochrome and come from
  original path data in `Glyphs.qml`.
- **Errors.** An error message appears where the error occurred, together
  with its retry control. A success is a status line and never a dialog.
- **Accessibility.**
  - Colour is never the only sign. A delta and the race verdict have a
    sign, a word or a glyph.
  - No function is available through hover only.
  - A screen-reader name starts with the part that identifies the item.
  - The focus ring has two bands, thus it is visible on each background.
    The outer band has the accent colour and the inner band has the window
    colour.
  - Text is in sentence case.
- **Contrast floors.** Text of the content has 4.5:1 or more on its
  surface. A non-text mark of the content, such as a chart axis or an
  outline, has 3:1 or more.
- **Replay.** The playback controls float above the replay scene on an
  opaque surface. A translucent surface decreased the text contrast below
  4.5:1. While the replay plays, the controls hide after 3 s with no
  pointer movement. They come back at the finish of the workout and stay
  in the finish glide (ADR 0034).
- **Hit areas.** Each control of the replay HUD has a hit area of 40 px
  or more. The hit areas do not overlap.
- **Motion.** The animations of the content use three duration tokens
  (150 ms, 250 ms, 400 ms) and the standard and emphasized-decelerate
  curves of Material 3. The reduce-motion preference sets each duration
  to 0.
- **Colour.** The PM5 palette and the Metric Mapping Rule of the
  `DESIGN.md` of RowPlay Studio colour the metrics. The metric colours
  never use the accent.

### Platform behaviour

- **Type and scale.** Each font size and each length is a ratio of the
  system font (`Qt.application.font`) to a 13 px reference. Thus a larger
  system font scales the full interface and does not clip it.
- **Text floor.** No text is smaller than 12 px on Windows and Linux,
  which is the Windows minimum for body text. The floor is 11 px on macOS.
  For Chinese and Japanese it is 12 px on each platform.
- **Colour scheme.** The window colour of the palette in use sets light or
  dark (ADR 0015).
- **Accent.** The focus ring and the scrubber fill use the system accent,
  fitted to 3:1. The brand blue is the fallback. The style draws the text
  on the accent, because no single text colour has 4.5:1 on each accent.
- **High contrast.** Under the contrast preference of the system, each
  colour comes from the pairs of the system palette, as the Windows
  contrast themes make necessary.
  - Surfaces and text use window and window text.
  - The accent uses the highlight.
  - Controls use button and button text.
  - Disabled labels use the text of the disabled group.
  - A metric colour stays only where it has 4.5:1 on the window.
  - Surfaces that get the same colour get 2 px outlines.
- **Shortcuts.** The application uses `QKeySequence.StandardKey` where one
  exists: Preferences, Quit, Close, Find, Refresh and Back.
  - Where the platform has no Preferences key, the application adds none.
    The toolbar and the application menu open the settings.
  - Qt has no standard key for the sidebar, and the application adds none.
    The first button of the toolbar shows and hides the sidebar at each
    width.
  - The second button of the toolbar opens the dashboard on each platform.
    It has no shortcut, because Qt has no standard key for it.
  - No custom shortcut replaces the Quit key or the Close key of the
    platform.
  - The replay has its own keys.
- **Menus.** macOS has the native menu bar. Its About, Preferences and
  Quit items have roles, thus Qt moves them into the application menu.
  Windows and Linux have a menu button at the trailing edge of the
  toolbar.
- **Application menu titles (macOS).** Qt gives the role items their
  titles from its `MAC_APPLICATION_MENU` strings and ignores the `text` of
  the item.
  - The Qt strings obey the UI language through a `.qm` dependency
    ([qt-bridges-notes.md](../qt-bridges-notes.md), "No `QTranslator`").
  - Each catalogue also has an application title for "Preferences..." in
    the macOS wording, for example "Settings…"
    (`crates/rowplay-app/src/macos_app_menu.rs`). A catalogue finds its own
    messages before those of its dependencies.
  - After a change of the UI language, the Settings title changes
    immediately. Qt changes the About and Quit titles when the window gets
    focus again. The application does not force this.
- **Dialog buttons.** Each dialog declares its buttons in a
  `DialogButtonBox` footer, and each button has a `buttonRole`. The style
  puts them in the sequence of the platform. The dialogs do not use
  `Dialog.standardButtons`: its buttons get the text of the application
  only when the dialog opens, and Qt then draws no underline for the access
  key ([qt-bridges-notes.md](../qt-bridges-notes.md#access-keys-and-popups)).
- **Window frame.** Each platform has its native title bar.
- **Settings page.** The settings are a page in the window. The
  Preferences key, the menu, Back and Escape open or close it.

## Consequences

- The users get the behaviour of their platform: shortcuts, menus, dialog
  button sequence, text size, accent, contrast and title bars.
- `QtQuick.Shapes` and `Qt.labs.platform` are runtime QML modules. The
  packaging scripts deploy the modules that `qml/` imports.
- The key names in the tooltips are Qt strings (`Shortcut.nativeText`).
  They obey the UI language through `Tr.keys`.
- Tooling and an agent with computer use verify the platform behaviour
  (ADR 0014). #66 tracks the open macOS check.

## Alternatives

- **The Apple guidelines on each platform.** Rejected: the product is
  cross-platform and must not copy the Mac.
- **Mica and acrylic backdrops (Windows 11).** Rejected: Qt Quick has no
  API for them, thus C++ is necessary. Translucent surfaces also decrease
  the text contrast.
- **Kirigami and qqc2-desktop-style.** Rejected: each one is a KDE
  dependency and a second visual system (ADR 0018).
- **HarmonyOS Sans, Roboto and other brand typefaces.** Rejected: the type
  is the system font on each platform.
- **Material ripples, elevation, state layers and the Material style.**
  Rejected: the platform styles draw their own states.
- **High contrast inferred from the palette colours.** Rejected: an
  ordinary black-on-white palette then looks like a contrast theme.
