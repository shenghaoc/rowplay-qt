# ADR 0018 — Plasma integration through Qt and freedesktop, with Fusion in the portable AppImage

## Status

Accepted. This record gives the Linux details of ADR 0015.

## Context

The AppImage contains its own Qt. These facts apply to that Qt under KDE
Plasma. They come from the Qt sources and from measurements on a Fedora
KDE Plasma desktop on Wayland.

- **Platform theme.** For `XDG_CURRENT_DESKTOP=KDE`, Qt asks for the
  themes `kde` and `generic`. The AppImage has one theme plugin, that of
  the desktop portal. No plugin has the key `kde`, thus Qt makes its
  built-in `QKdeTheme`, which reads `kdeglobals`.
  - Qt never loads the theme plugin of Plasma (plasma-integration),
    because that plugin belongs to the Qt of the host.
  - Qt uses the portal theme only when a variable forces it or in a
    sandbox. The portal theme then gets the colour scheme and the contrast
    from the portal, and the palette from `QKdeTheme`.
- **Palette.** `QKdeTheme` supplies the Breeze colours for Window,
  WindowText, Base, Button and Highlight. It writes Highlight from
  `[Colors:Selection] BackgroundNormal`.
- **Accent.** `QKdeTheme` never writes `QPalette::Accent`. It starts from
  the black default palette of Qt, in which Qt marks the accent as set.
  Thus the accent is `#000000`, and it does not follow the highlight.
  This is a Qt defect (`docs/qt-bridges-notes.md`).
  - A change of `[General] AccentColor` in `kdeglobals` does not change
    the Qt palette.
  - A change of `[Colors:Selection]` changes the highlight. Thus the
    Plasma accent comes to Qt through the highlight only.
- **Contrast.** `QKdeTheme` has no `contrastPreference()`, and the KDE
  portal supplies no `contrast` value. Qt reports `NoPreference`.
- **Icons.** The `IconImage` of Qt Quick loads an icon-theme file for
  `icon.name` before it uses `icon.source`. Thus a button with a name and
  a source shows the theme icon if the theme has the name.
  - Breeze draws category icons (`preferences-system`) and MIME-type icons
    (`x-office-calendar`) in full colour. The tint of the style changes
    such an icon into a solid shape.
- **Identity.** With no desktop file name, Qt uses the executable name as
  the Wayland `app_id` and as `_KDE_NET_WM_DESKTOP_FILE` and
  `_GTK_APPLICATION_ID` on X11. No desktop entry has that name. The entry
  is `io.github.shenghaoc.rowplay.desktop`.
- **KDE libraries of the host.** The host builds its KDE modules for its
  own Qt. With the Qt of the AppImage, host KDE binaries failed on an
  undefined symbol, and the `org.kde.desktop` style drew incompletely.
- **Services.** The application opens no file dialog and sends no
  notification. On Linux it uses the Secret Service through `keyring` for
  the Concept2 token. On Plasma that service is `ksecretd`. The About
  dialog opens the log folder with `Qt.openUrlExternally`.

## Decision

1. **The AppImage uses Fusion and the palette of the platform theme.**
   It does not use `org.kde.desktop`, because the Qt of the AppImage
   cannot use the KDE modules of the host. A copy of those modules in the
   AppImage, or a second KDE Frameworks stack, removes the
   self-containment of the AppImage for a look.
2. **`Theme.resolveAccent(accent, highlight)` applies the palette rules
   of Qt and names no desktop.**
   - It uses the accent of the palette, unless the accent is a Qt
     default. The defaults are transparent, the `#308cc6` of Fusion, and
     the `#000000` of an uninitialised palette.
   - For a default accent, it uses the highlight. This is the documented
     Qt default for an accent that is not set.
   - If the highlight is also the `#308cc6` of Fusion, the brand blue
     applies.
   - Under high contrast, the accent is the system highlight.
   - The gate walk examines the rule on fixed palettes on each platform.
     It also examines the palette of the session against the same rule.
     No test names a desktop.
3. **High contrast is the preference that Qt reports.** Plasma reports
   none. Thus under Plasma the high-contrast variant starts only with
   `ROWPLAY_FORCE_CONTRAST=high`. The application does not infer the
   preference from the palette.
4. **A command icon is the standard action icon of the theme, or the
   glyph of the application.**
   - On Linux, `Glyphs.platformNames` gives only standard action names
     of the freedesktop Icon Naming Specification: `view-refresh`,
     `go-previous`, `system-search`, `view-sort-ascending`,
     `media-playback-start` and `media-playback-pause`. Each compliant
     theme draws these as monochrome glyphs.
   - The Settings, sidebar, menu, calendar and "more" glyphs have no
     standard action name. They use the SVG of the application on each
     desktop.
   - Each button has its SVG source as the fallback. Thus a desktop with
     no icon theme shows the glyphs of the application.
   - This is the precedence of Qt. The application adds no code for it.
   - The content never uses theme icons.
5. **`rowplay-app` names the desktop entry at start-up.** On Linux it
   calls `QGuiApplication::setDesktopFileName` with
   `io.github.shenghaoc.rowplay` before a window exists.
   - The Wayland `app_id`, `_KDE_NET_WM_DESKTOP_FILE` and
     `_GTK_APPLICATION_ID` then name the desktop entry. Thus a task
     manager connects the window to its launcher, icon and pin.
   - `WM_CLASS` on X11 stays `rowplay-qt`, which the `StartupWMClass` of
     the entry names.
   - The `QApp` of qtbridge does not expose the setter. Thus `rowplay-app`
     depends directly on cxx-qt-lib, at the exact release that qtbridge
     locks. This adds no C++ and no new package to the lockfile.
   - Only the start-up code of `rowplay-app` contains the identity.
   - A unit test compares the ID with the desktop entry, the AppStream
     metadata and `Info.plist`.
   - macOS and Windows do not read this value.
6. **The services are those of Qt and freedesktop.** The application
   uses the Secret Service and `Qt.openUrlExternally` only. It adds no
   direct portal call, notification or KIO.
7. **The application has no global menu.** The global menu of Plasma
   needs a Qt `MenuBar`, and the application has only an in-window menu
   on Linux.

## Consequences

- Under Plasma, the focus ring and the scrubber fill use the accent of
  the user.
- Under Plasma, the toolbar shows Breeze action icons together with
  glyphs of the application.
- A high-contrast Plasma configuration gets no automatic high-contrast
  variant.
- The AppImage contains no file of KDE, Kirigami or the Qt of the host.
- CI runs under Xvfb with no platform theme and no icon theme. A native
  Plasma check is the gate walk by hand on a Plasma desktop
  ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
- On a Fedora 44 host, `tools/package/linux.sh` makes an AppImage that
  stops before `main`. The pinned linuxdeploy tools change `RUNPATH` on the
  RELR-packed system libraries of Fedora. Build local packages in an
  `ubuntu:24.04` container.

## Alternatives

- **`org.kde.desktop` or qqc2-desktop-style in the AppImage.** Rejected:
  see decision 1. A package that uses the Qt and the KDE Frameworks of a
  distribution can use it.
- **Kirigami.** Rejected: it is a second visual system and a KDE
  Frameworks dependency.
- **KConfig.** Rejected: the preferences are a JSON file of the
  application, and the KDE theme of Qt reads `kdeglobals`.
- **KI18n.** Rejected: the catalogues in `i18n/` are the string source.
- **KIO.** Rejected: `Qt.openUrlExternally` opens the log folder, and
  the application has no file dialog.
- **A tray icon, MPRIS and KNotifications.** Rejected: the application
  has no background activity, media session or notification.
- **Plasma widgets.** Rejected: the application is a window.
- **Detection of Plasma in product code or tests.** Rejected: the
  accent, contrast and icon rules are those of Qt and freedesktop. They
  apply on each desktop that implements them.
