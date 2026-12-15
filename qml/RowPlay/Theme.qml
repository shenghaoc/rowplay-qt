// SPDX-License-Identifier: GPL-3.0-or-later
// The design tokens for our own content (ADR 0013, ADR 0015). The standard
// controls use the Qt Quick Controls style of the platform.
// - Surfaces, text and lines come from the system palette. Text has WCAG AA
//   contrast and a non-text mark has 3:1.
// - Each font size and length scales with the system font from a 13 px
//   reference.
// - The accent is the system accent, or the brand blue. Our content draws
//   only non-text marks in it. The metric colours do not follow it.
// - With the OS contrast preference, each colour comes from the pairs of the
//   system palette, and 2 px outlines divide equal surfaces.
pragma Singleton
import QtQuick

QtObject {
    id: theme

    // MARK: - Platform inputs

    // The window colour of the palette in use gives light or dark, thus the
    // tokens agree with the native controls. ROWPLAY_FORCE_COLOR_SCHEME
    // requests a scheme from Qt (Main.qml).
    readonly property bool dark: luminance(sysWindow) < 0.5

    // The OS contrast preference. ROWPLAY_FORCE_CONTRAST=high|normal
    // (Settings.contrastOverride) overrides it.
    readonly property bool highContrast: {
        const forced = Settings.contrastOverride
        if (forced === "high") {
            return true
        }
        if (forced === "normal") {
            return false
        }
        return Application.styleHints.accessibility.contrastPreference === Qt.HighContrast
    }

    /// The size of the system font in pixels.
    readonly property real basePx: {
        const font = Application.font
        if (font.pixelSize > 0) {
            return font.pixelSize
        }
        const screens = Application.screens
        const pxPerMm = screens.length > 0 ? screens[0].logicalPixelDensity : 96 / 25.4
        return Math.max(9, font.pointSize * pxPerMm * 25.4 / 72)
    }
    /// 1.0 at the 13 px design reference.
    readonly property real scale: basePx / 13

    /// Returns a reference length, scaled and rounded to full pixels.
    function px(reference) {
        return Math.max(1, Math.round(reference * scale))
    }

    // MARK: - Motion (the duration and easing tokens of M3)

    /// The reduce-motion preference of the app. Qt gives no OS preference. It
    /// makes each duration below 0.
    readonly property bool reduceMotion: Settings.reduceReplayMotion
    /// A state change of a small element.
    readonly property int durationShort: reduceMotion ? 0 : 150
    /// A panel shows or hides.
    readonly property int durationMedium: reduceMotion ? 0 : 250
    /// A change of the full view.
    readonly property int durationLong: reduceMotion ? 0 : 400
    /// The control points of an `Easing.BezierSpline`: the standard curve of
    /// M3, and its emphasized-decelerate curve for an element that comes into
    /// view.
    readonly property var easingStandard: [0.2, 0.0, 0.0, 1.0, 1.0, 1.0]
    readonly property var easingEmphasized: [0.05, 0.7, 0.1, 1.0, 1.0, 1.0]

    // MARK: - Contrast helpers (WCAG relative luminance)

    function luminance(value) {
        // Qt.tint with transparent converts the value to a color.
        const c = Qt.tint(value, "transparent")
        function channel(v) {
            return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }

    /// Returns `value` as the screen draws it: opaque, each channel rounded to
    /// 8 bits. The rounding can change the contrast by more than 0.04.
    function drawn(value) {
        const c = Qt.tint(value, "transparent")
        return Qt.rgba(Math.round(c.r * 255) / 255, Math.round(c.g * 255) / 255,
                       Math.round(c.b * 255) / 255, 1)
    }

    /// Returns the WCAG 2.x contrast of two colours as given.
    function blendContrast(a, b) {
        const la = luminance(a)
        const lb = luminance(b)
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
    }

    /// Returns the WCAG 2.x contrast of two colours as drawn.
    function contrastRatio(a, b) {
        return blendContrast(drawn(a), drawn(b))
    }

    /// Returns white or near-black, the one with more contrast on `fill`, for
    /// a label on a solid badge. With high contrast, see textOnIn.
    function textOn(fill) {
        return textOnIn(fill, systemColours)
    }

    /// Returns `foreground` composited on the opaque `background`. macOS
    /// reports its text roles with alpha.
    function over(foreground, background) {
        const f = Qt.lighter(foreground, 1.0)
        const b = Qt.lighter(background, 1.0)
        const a = f.a
        return Qt.rgba(f.r * a + b.r * (1 - a), f.g * a + b.g * (1 - a),
                       f.b * a + b.b * (1 - a), 1)
    }

    /// Returns `a` blended toward `b` by `t` (0..1), opaque.
    function mix(a, b, t) {
        const x = Qt.lighter(a, 1.0)
        const y = Qt.lighter(b, 1.0)
        return Qt.rgba(x.r + (y.r - x.r) * t, x.g + (y.g - x.g) * t,
                       x.b + (y.b - x.b) * t, 1)
    }

    /// Returns the lowest contrast of `colour` on `surfaces`.
    function worstContrast(colour, surfaces) {
        var worst = Infinity
        for (let i = 0; i < surfaces.length; ++i) {
            worst = Math.min(worst, contrastRatio(colour, surfaces[i]))
        }
        return worst
    }

    /// fitContrastToward with the system text colour.
    function fitContrast(colour, surfaces, target) {
        return fitContrastToward(colour, sysText, surfaces, target)
    }

    /// Returns a metric or status colour, fitted to 4.5:1 on `surface`
    /// (default: the text surfaces). With high contrast, see hcFit.
    function paletteColour(colour, surface, fallback) {
        if (surface === undefined && fallback === undefined) {
            return paletteColourIn(colour, systemColours)
        }
        if (highContrast) {
            return hcFit(colour, surface, fallback)
        }
        return fitContrast(colour, surface === undefined ? textSurfaces : [surface], 4.5)
    }

    /// With high contrast, returns `colour` if it has 4.5:1 on `surface`
    /// (default: the window). If not, returns `fallback` (default: the window
    /// text).
    function hcFit(colour, surface, fallback) {
        if (!highContrast) {
            return colour
        }
        const base = surface === undefined ? hcWindow : surface
        const text = fallback === undefined ? hcWindowText : fallback
        return contrastRatio(colour, base) >= 4.5 ? colour : text
    }

    // MARK: - Derivations from a palette (pure)
    //
    // Functions of a palette `p`: its opaque `window`, `text`, `button` and
    // `buttonText` colours and its `highContrast` flag. The tokens apply them to
    // `systemColours`. The gate runs them on fixed palettes (`gate contrast`,
    // GateHarness.qml).

    readonly property var systemColours: ({
        window: sysWindow, text: sysText, button: hcButton,
        buttonText: hcButtonText, highContrast: highContrast
    })

    /// Returns `colour` with the minimum move toward `toward` that gets
    /// `target` on all `surfaces`, as the blend and as drawn. If no step gets
    /// it, returns `toward`.
    function fitContrastToward(colour, toward, surfaces, target) {
        for (let step = 0; step <= 50; ++step) {
            const candidate = mix(colour, toward, step / 50)
            if (worstContrast(candidate, surfaces) >= target
                    && surfaces.every(s => blendContrast(candidate, s) >= target)) {
                return candidate
            }
        }
        return Qt.tint(toward, "transparent")
    }

    /// Returns the surfaces: the window, the sidebar (4 % toward the text),
    /// the group and the replay HUD (5 %) and the scrubber track (8 %). With
    /// high contrast, each surface is the window and the track is the button
    /// colour.
    function tonesIn(p) {
        const window = Qt.tint(p.window, "transparent")
        if (p.highContrast) {
            return { window: window, sidebar: window, group: window,
                     track: Qt.tint(p.button, "transparent") }
        }
        return { window: window, sidebar: mix(p.window, p.text, 0.04),
                 group: mix(p.window, p.text, 0.05), track: mix(p.window, p.text, 0.08) }
    }

    /// `paletteColour` for the palette `p`.
    function paletteColourIn(colour, p) {
        if (p.highContrast) {
            return contrastRatio(colour, p.window) >= 4.5 ? colour : p.text
        }
        const t = tonesIn(p)
        return fitContrastToward(colour, p.text, [t.window, t.sidebar, t.group], 4.5)
    }

    /// `textOn` for the palette `p`. With high contrast, it returns the window
    /// or the text colour. The style draws the text on the system accent
    /// (ADR 0015).
    function textOnIn(fill, p) {
        const isDark = luminance(p.window) < 0.5
        const light = p.highContrast ? (isDark ? p.text : p.window) : "#ffffff"
        const deep = p.highContrast ? (isDark ? p.window : p.text) : "#0e1014"
        return contrastRatio(fill, light) >= contrastRatio(fill, deep) ? light : deep
    }

    /// `comparisonOrange` for the palette `p`.
    function comparisonOrangeIn(p) {
        return paletteColourIn(luminance(p.window) < 0.5 ? "#FF9F0A" : "#9A5700", p)
    }

    /// `focusRing` for `accent` and the palette `p`: the accent, fitted to 3:1
    /// on each text surface. With high contrast, the text colour.
    function focusRingIn(accent, p) {
        if (p.highContrast) {
            return Qt.tint(p.text, "transparent")
        }
        const t = tonesIn(p)
        return fitContrastToward(accent, p.text, [t.window, t.sidebar, t.group], 3)
    }

    /// `scrubberFill` for `accent` and the palette `p`: the accent, fitted to
    /// 3:1 on the track and the HUD. With high contrast, the accent if it has
    /// 3:1 on the two, or the button text if not.
    function scrubberFillIn(accent, p) {
        const t = tonesIn(p)
        if (p.highContrast) {
            return Qt.tint(worstContrast(accent, [t.track, t.group]) >= 3 ? accent : p.buttonText,
                           "transparent")
        }
        return fitContrastToward(accent, p.text, [t.track, t.group], 3)
    }

    // MARK: - System palette (high contrast)
    //
    // The colour pairs of the system palette, composited to opaque colours.
    // docs/qt-bridges-notes.md gives the values that Qt reports for each OS.

    readonly property SystemPalette systemPaletteDisabled: SystemPalette {
        colorGroup: SystemPalette.Disabled
    }
    /// The window and text colours of the system, opaque: the base of the
    /// surface, text and line tokens (ADR 0015).
    readonly property color sysWindow: over(systemPalette.window, "#808080")
    readonly property color sysText: over(systemPalette.windowText, sysWindow)
    readonly property color hcWindow: over(systemPalette.window, "#808080")
    readonly property color hcWindowText: over(systemPalette.windowText, hcWindow)
    readonly property color hcButton: over(systemPalette.button, hcWindow)
    readonly property color hcButtonText: over(systemPalette.buttonText, hcButton)
    readonly property color hcHighlight: over(systemPalette.highlight, hcWindow)
    /// For disabled text only (GrayText on Windows).
    readonly property color hcGrayText: over(systemPaletteDisabled.windowText, hcWindow)

    // MARK: - Accent (system accent, brand blue fallback)

    readonly property SystemPalette systemPalette: SystemPalette {
        colorGroup: SystemPalette.Active
    }
    /// Returns the accent of the platform, or transparent if it has none. A theme
    /// that sets no accent gives a Qt default: #308cc6 of Fusion, black (the KDE
    /// theme of qtbase) or transparent. Then the accent is the highlight, unless
    /// the highlight is the Fusion default (ADR 0018, docs/qt-bridges-notes.md).
    /// The gate does a check of this rule with fixed palettes (`gate accent`).
    function resolveAccent(accent, highlight) {
        const a = Qt.tint(accent, "transparent")
        const h = Qt.tint(highlight, "transparent")
        if (a.a > 0 && !Qt.colorEqual(a, "#308cc6") && !Qt.colorEqual(a, "#000000")) {
            return a
        }
        return h.a > 0 && !Qt.colorEqual(h, "#308cc6") ? h : Qt.tint("transparent", "transparent")
    }
    readonly property color systemAccent: resolveAccent(systemPalette.accent,
                                                        systemPalette.highlight)
    readonly property bool systemAccentAvailable: systemAccent.a > 0
    readonly property color brandBlue: dark ? "#0A84FF" : "#0066CC"
    /// The accent from which `focusRing` and `scrubberFill` start. With high
    /// contrast, the system highlight.
    readonly property color accentColor: highContrast ? hcHighlight
                                         : (systemAccentAvailable ? systemAccent : brandBlue)

    // MARK: - Colour palette (the PM5 palette, ADR 0013)

    /// Distance, key emphasis.
    readonly property color primaryBlue: paletteColour(dark ? "#0A84FF" : "#0066CC")
    /// Watts, splits, secondary emphasis and the personal-best capsule.
    readonly property color comparisonOrange: comparisonOrangeIn(systemColours)
    /// Positive deltas, success states, cadence highlights.
    readonly property color energeticGreen: paletteColour(dark ? "#30D158" : "#137333")
    /// Negative deltas, heart rate, finish markers.
    readonly property color alertRed: paletteColour(dark ? "#FF453A" : "#B3261E")
    /// Elevation, descent, cadence accents.
    readonly property color softPurple: paletteColour(dark ? "#BF5AF2" : "#7B2CBF")

    // MARK: - Semantic metric colours (the Metric Mapping Rule: one colour for
    // each metric domain, not the accent)

    readonly property color metricDistance: primaryBlue
    readonly property color metricDuration: paletteColour(dark ? "#64D2FF" : "#007A99")
    /// In dark mode, a lighter blue than distance.
    readonly property color metricPace: paletteColour(dark ? "#409CFF" : "#0066CC")
    readonly property color metricWatts: comparisonOrange
    readonly property color metricHeartRate: alertRed
    readonly property color metricCadence: softPurple

    /// Returns the colour for a `ColorRole` index (rowplay-viewmodel).
    function metricColor(role) {
        switch (role) {
        case 1: return metricDistance
        case 2: return metricDuration
        case 3: return metricPace
        case 4: return metricWatts
        case 5: return metricHeartRate
        case 6: return metricCadence
        default: return textPrimary
        }
    }

    /// Returns green or red for a delta outside the dead-zone `threshold`.
    /// `delta` can be null. `higherIsBetter`
    /// reverses the sign convention. The text of a delta keeps its sign.
    function deltaColor(delta, threshold, higherIsBetter) {
        if (threshold === undefined) threshold = 0.5
        if (higherIsBetter === undefined) higherIsBetter = false
        if (delta === null || delta === undefined || !isFinite(delta)
                || Math.abs(delta) < threshold) {
            return textSecondary
        }
        const positive = higherIsBetter ? delta > 0 : delta < 0
        return positive ? energeticGreen : alertRed
    }

    // MARK: - Surfaces (ADR 0015): the window colour and tonal steps toward its
    // text, with no shadows

    readonly property var tones: tonesIn(systemColours)
    /// The content canvas and the toolbar.
    readonly property color windowBackground: tones.window
    readonly property color sidebarBackground: tones.sidebar
    /// Cards, grouped settings rows, chart panels.
    readonly property color groupBackground: tones.group
    /// The surfaces below text, for the contrast fit.
    readonly property var textSurfaces: [windowBackground, sidebarBackground, groupBackground]
    readonly property color panelBackground: groupBackground
    readonly property color cardBackground: groupBackground
    /// Text fields, push buttons, pop-up buttons.
    readonly property color controlBackground: highContrast ? hcButton
                                               : over(systemPalette.base, sysWindow)
    /// The controls on the replay scene. The surface is opaque, because a
    /// translucent surface puts the metric colours below AA on dark parts of
    /// the scene.
    readonly property color overlayBackground: groupBackground

    // MARK: - Text (the text colour of the system, and steps toward the window
    // with WCAG AA on each text surface)

    readonly property color textPrimary: highContrast ? hcWindowText : sysText
    readonly property color textSecondary: highContrast ? hcWindowText
                                           : fitContrast(mix(sysWindow, sysText, 0.62),
                                                         textSurfaces, 5.5)
    /// Text and glyphs on `controlBackground` and `segmentTrack`. A contrast
    /// theme can give the button text a different colour from the window text.
    readonly property color controlText: highContrast ? hcButtonText : textPrimary
    /// Disabled labels. The contrast floors do not apply.
    readonly property color textDisabled: highContrast ? hcGrayText
                                          : over(systemPaletteDisabled.windowText, sysWindow)

    // MARK: - Lines, washes and control parts

    readonly property color separator: highContrast ? hcWindowText
                                       : mix(sysWindow, sysText, 0.12)
    /// Control outlines, with 3:1 on their surfaces.
    readonly property color controlBorder: highContrast ? hcButtonText
                                           : fitContrast(mix(sysWindow, sysText, 0.3),
                                                         [windowBackground, groupBackground,
                                                          controlBackground], 3)
    /// A selected sidebar row while its list has no focus.
    readonly property color selectionFillInactive: highContrast
                                                   ? hcWindow : Qt.alpha(sysText, 0.09)
    readonly property color selectionOutline: highContrast ? hcHighlight : "transparent"
    /// The track of the replay scrubber (AppSlider).
    readonly property color segmentTrack: tones.track
    /// The fill of the replay scrubber (scrubberFillIn).
    readonly property color scrubberFill: scrubberFillIn(accentColor, systemColours)
    /// The knob of the replay scrubber (AppSlider).
    readonly property color switchKnob: highContrast ? hcButtonText : "#FFFFFF"
    /// The focus ring of our own controls (FocusRing.qml). The outer band is
    /// `focusRingIn` and the inner band is the window colour. Thus one band
    /// has contrast with each item below the ring.
    readonly property color focusRing: focusRingIn(accentColor, systemColours)
    readonly property color focusRingInner: windowBackground
    readonly property int focusRingWidth: 2
    readonly property int focusRingInnerWidth: 1
    /// The distance that the ring extends from its control.
    readonly property int focusRingExtent: focusRingWidth + focusRingInnerWidth
    readonly property color chartGrid: highContrast ? Qt.alpha(hcWindowText, 0.4)
                                       : mix(groupBackground, sysText, 0.07)
    /// Axis lines, with 3:1 on the chart panel.
    readonly property color chartAxis: highContrast ? hcWindowText
                                       : fitContrast(mix(groupBackground, sysText, 0.3),
                                                     [groupBackground], 3)

    // MARK: - Outlines with high contrast
    //
    // Each surface is the window colour, thus 2 px outlines replace the tonal
    // edges.

    /// Cards and panels.
    readonly property int cardBorderWidth: highContrast ? 2 : 0
    /// Grouped forms, popups, the replay HUD.
    readonly property int outlineWidth: highContrast ? 2 : hairline
    /// The edges of the sidebar and the toolbar.
    readonly property int ruleWidth: highContrast ? 2 : hairline

    // MARK: - Replay materials
    //
    // `rowplay_viewmodel::replay::materials` maps each replayMaterialRole to one
    // of these tokens, or to the venue palette for lane paint. Do not put
    // material hex values in other QML files. The one exception is the palette of
    // the rowing scene in `Replay/RowingStyle.qml` (ADR 0016).

    readonly property color replaySkin: dark ? "#c98d68" : "#d99a72"
    /// The athlete top.
    readonly property color replayFabric: dark ? "#2f6fb2" : "#2a62a0"
    readonly property color replayHair: dark ? "#3a2b22" : "#4a372c"
    readonly property color replayFootwear: dark ? "#d8d8dc" : "#eceef0"
    readonly property color replayShorts: dark ? "#23262b" : "#2c3036"
    readonly property color replayTrim: dark ? "#ffd60a" : "#b58900"
    readonly property color replayEye: dark ? "#e8ecef" : "#f4f7f9"
    /// Brows and lips.
    readonly property color replayFaceDetail: dark ? "#8a5a44" : "#96604a"
    /// Rails, frames, flywheel housings.
    readonly property color replayEquipmentDark: dark ? "#1d2126" : "#23272c"
    /// Seats, hulls, shells.
    readonly property color replayEquipmentLight: dark ? "#c9ced4" : "#e4e8ec"
    /// Poles, riggers, chains.
    readonly property color replayEquipmentMetal: dark ? "#9aa3ab" : "#b9c1c8"
    /// Feet, grip bases, tyres.
    readonly property color replayEquipmentRubber: dark ? "#141618" : "#1a1d20"
    readonly property color replayEquipmentGrip: dark ? "#2b2e33" : "#33373c"
    readonly property color replayEquipmentTrim: dark ? "#ff9f0a" : "#9a5700"

    // MARK: - Spacing scale (8-point soft grid)

    readonly property int spacingXxSmall: px(2)    // hairline gaps
    readonly property int spacingXSmall: px(4)     // tight gaps within components
    readonly property int spacingSmall: px(6)      // compact gaps
    readonly property int spacingMedium: px(8)     // default inner padding
    readonly property int spacingLarge: px(12)     // standard component spacing
    readonly property int spacingXLarge: px(16)    // section-level spacing
    readonly property int spacingXxLarge: px(20)   // generous section gaps
    readonly property int spacingXxxLarge: px(24)  // major section separation

    // MARK: - Corner radii

    readonly property int radiusSmall: px(6)   // controls, badges, tags
    readonly property int radiusMedium: px(8)  // cards, panels
    readonly property int radiusLarge: px(12)  // grouped forms, overlays

    // MARK: - Control metrics

    readonly property int controlHeight: px(32)
    readonly property int toolbarHeight: px(52)
    readonly property int iconSize: px(16)
    readonly property int hairline: 1

    /// Returns the column count for a grid of `count` equal cells, each
    /// `minWidth` wide at minimum. The rows are balanced: four tiles make 4 or
    /// 2 + 2, not 3 + 1.
    function balancedColumns(count, width, minWidth, gap) {
        if (!(count > 0)) {
            return 1
        }
        var fit = Math.floor((width + gap) / (minWidth + gap))
        fit = Math.min(count, Math.max(1, fit))
        var rows = Math.ceil(count / fit)
        return Math.ceil(count / rows)
    }

    // MARK: - Width classes
    //
    // The window size classes of M3: compact < 600, medium 600–839, expanded
    // 840–1199, large 1200–1599, extra-large ≥ 1600. They scale with the system
    // font.
    // - Expanded and wider: the sidebar is adjacent to the content.
    // - Medium: the sidebar is a drawer, and the sport filter is a pop-up button.
    // - Compact: the content is one column, and the replay HUD stacks its rows.
    // - Large and extra-large: the detail opens a supporting pane and the
    //   dashboard opens its feed, each if its own column is sufficiently wide.

    readonly property int breakpointMedium: px(600)
    readonly property int breakpointExpanded: px(840)
    readonly property int breakpointLarge: px(1200)
    readonly property int breakpointExtraLarge: px(1600)
    readonly property int widthCompact: 0
    readonly property int widthMedium: 1
    readonly property int widthExpanded: 2
    readonly property int widthLarge: 3
    readonly property int widthExtraLarge: 4

    function widthClass(width) {
        return width < breakpointMedium ? widthCompact
             : width < breakpointExpanded ? widthMedium
             : width < breakpointLarge ? widthExpanded
             : width < breakpointExtraLarge ? widthLarge : widthExtraLarge
    }

    /// True when two panes fit side by side in a page of `pageWidth` with
    /// `pageMargin` on each side, in a large or wider window.
    function twoPanesFit(windowWidth, pageWidth, pageMargin) {
        return widthClass(windowWidth) >= widthLarge
            && Math.min(pageWidth - 2 * pageMargin, contentMaxWidth)
               >= 2 * paneMinWidth + spacingXxLarge
    }

    /// The maximum width of a text column or a form: approximately 90
    /// characters of body text.
    readonly property int readableWidth: px(640)
    /// The maximum width of the dashboard and detail content. A wider window
    /// centres it.
    readonly property int contentMaxWidth: px(1440)
    /// The minimum width of each of two panes or charts side by side.
    readonly property int paneMinWidth: px(460)
    readonly property int tileMaxWidth: px(320)

    // MARK: - Chart sizing

    readonly property int chartHeight: px(220)        // dashboard-level charts
    readonly property int chartStrokeHeight: px(150)  // stroke-level charts

    // MARK: - Typography (on the system font)
    //
    // Tabular figures use the OpenType `tnum` feature, because Qt has no
    // Font.TabularNumbers. A card shows heroMetric one time at most.

    readonly property bool isMac: Qt.platform.os === "osx" || Qt.platform.os === "macos"
    /// Chinese and Japanese glyphs must have more pixels to be legible.
    readonly property bool cjk: Settings.languageCode.indexOf("zh") === 0
                                || Settings.languageCode.indexOf("ja") === 0
    /// The minimum text size in logical pixels: 12 px on Windows and Linux, 11
    /// px on macOS, and 12 px for Chinese and Japanese. The small steps of the
    /// scale stop at this size.
    readonly property int textFloor: cjk || !isMac ? 12 : 11

    function fontPx(reference) {
        return Math.max(textFloor, Math.round(reference * scale))
    }
    /// Returns true if the floor increases a reference size. Then weight and
    /// colour keep the text subordinate.
    function floored(reference) {
        return Math.round(reference * scale) < textFloor
    }

    /// Main view headings.
    readonly property font pageTitle: ({ pixelSize: fontPx(26), weight: Font.DemiBold })
    /// Primary values in summary cards.
    readonly property font heroMetric: ({ pixelSize: fontPx(28), weight: Font.Bold,
                                          features: { "tnum": 1 } })
    /// Panel titles.
    readonly property font sectionHeadline: ({ pixelSize: fontPx(15), weight: Font.DemiBold })
    /// The value on a personal-best card.
    readonly property font cardMetric: ({ pixelSize: fontPx(16), weight: Font.DemiBold,
                                          features: { "tnum": 1 } })
    /// Inline values in detail and replay strips.
    readonly property font stripMetric: ({ pixelSize: fontPx(20), weight: Font.DemiBold,
                                           features: { "tnum": 1 } })
    /// Labels below values. Regular weight if floored.
    readonly property font metricLabel: ({ pixelSize: fontPx(11),
                                           weight: floored(11) ? Font.Normal : Font.Medium })
    /// Dense UI labels. Regular weight if floored.
    readonly property font compactLabel: ({ pixelSize: fontPx(10),
                                            weight: floored(10) ? Font.Normal : Font.Medium })
    /// Sidebar day headers.
    readonly property font sidebarSection: ({ pixelSize: fontPx(11), weight: Font.Bold })
    readonly property font body: ({ pixelSize: fontPx(13), weight: Font.Normal })
    /// List titles, control labels.
    readonly property font bodyEmphasized: ({ pixelSize: fontPx(13), weight: Font.Medium })
    /// Numbers in lists and tables.
    readonly property font tabularBody: ({ pixelSize: fontPx(13), weight: Font.DemiBold,
                                           features: { "tnum": 1 } })
    readonly property font subheadline: ({ pixelSize: fontPx(12), weight: Font.Normal })
    readonly property font chartLabel: ({ pixelSize: fontPx(10), weight: Font.Normal,
                                          features: { "tnum": 1 } })
}
