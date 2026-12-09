# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E1/E8/E9/E2a: runtime atmosphere, AO, SSR, SSGI and glow toggles.

Adds writable x* properties to RowingStyle and binds the scene environment,
the water and the glass to them. Defaults reproduce main exactly, so the
"base" variant is the unpatched look. Applied in memory by tools/xcap.py.
"""

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/ReplayScene.qml",
    "qml/RowPlay/Replay/RowingDressing.qml",
    "qml/RowPlay/Replay/RowingWater.qml",
]

STYLE = "qml/RowPlay/Replay/RowingStyle.qml"
SCENE = "qml/RowPlay/Replay/ReplayScene.qml"
DRESSING = "qml/RowPlay/Replay/RowingDressing.qml"
WATER = "qml/RowPlay/Replay/RowingWater.qml"

DEFAULTS = {
    "xFogMatched": False, "xFogNear": 45.0, "xFogFar": 180.0, "xFogDensity": 0.35,
    "xFogCurve": 1.0,
    "xAoStrength": 0.0, "xAoDistance": 1.5, "xAoSoftness": 40.0, "xAoSampleRate": 3,
    "xSsr": False, "xSsgi": False, "xGlow": False, "xWindows": 0.0,
    "xWaterRoughness": -1.0,
    "xGrade": False,
    "xFogColor": "",
    # e11 showed glowBloom 0.15 feeds every pixel into the additive glow (the
    # whole blue-hour frame +50 levels, the sky clipped); e12 sets bloom 0 and
    # a threshold above the sky so that only lit windows glow.
    "xGlowBloom": 0.15, "xGlowMin": 1.0,
}

HAZE = {"xFogMatched": True, "xFogNear": 10.0, "xFogFar": 700.0, "xFogDensity": 0.75,
        "xFogCurve": 0.6}
HAZE2 = {"xFogMatched": True, "xFogNear": 0.0, "xFogFar": 900.0, "xFogDensity": 0.9,
         "xFogCurve": 0.5}
AO = {"xAoStrength": 60.0, "xAoDistance": 1.5, "xAoSoftness": 40.0, "xAoSampleRate": 3}

VARIANTS = {
    "base": {},
    "haze": HAZE,
    "haze2": HAZE2,
    "ao": AO,
    "ssr": {"xSsr": True},
    "ssgi": {"xSsgi": True},
    "glow": {"xGlow": True, "xWindows": 3.0},
    "ao2": {"xAoStrength": 100.0, "xAoDistance": 6.0, "xAoSoftness": 50.0, "xAoSampleRate": 4},
    "grade": {"xGrade": True},
    "combo": dict(HAZE, **AO, xSsr=True),
    "combo-dark": dict(HAZE, xSsr=True, xGlow=True, xWindows=3.0),
    "best": HAZE,
    "bestg": dict(HAZE, xGrade=True),
    "best-dark": dict(HAZE, xGlow=True, xWindows=3.0, xFogColor="#c2bec9"),
    "best2": HAZE,
    "best2g": dict(HAZE, xGrade=True),
    "best2-dark": dict(HAZE, xGlow=True, xWindows=3.0, xFogColor="#c2bec9"),
    "best3": dict(HAZE, xGrade=True),
    "best3w": dict(HAZE, xGrade=True),
    # e15: best3 with the reflection's own sky object; best2g with dark stock water.
    "best3o": dict(HAZE, xGrade=True),
    "best2gw": dict(HAZE, xGrade=True),
    "best3t": dict(HAZE, xGrade=True),
    "best3n": dict(HAZE, xGrade=True),
    "best3-dark": dict(HAZE, xGlow=True, xWindows=3.0, xFogColor="#c2bec9"),
    # e12: warm windows that stay below white after tonemapping, and a glow
    # that only picks them up.
    "windows": {"xWindows": 1.6},
    "glow2": {"xGlow": True, "xGlowBloom": 0.0, "xGlowMin": 1.2, "xWindows": 1.6},
    "best4-dark": dict(HAZE, xGlow=True, xGlowBloom=0.0, xGlowMin=1.2, xWindows=1.6,
                       xFogColor="#c2bec9"),
    # e12: even thresholded, the glow turns the x1.6 windows white (14.8k
    # white pixels at the approved moment); without it they stay warm.
    "best5-dark": dict(HAZE, xWindows=1.6, xFogColor="#c2bec9"),
}


def apply(texts, sub, root):
    props = "\n".join([
        "    // Exploration toggles (explore/surroundings/patches/atmosphere.py).",
        "    property bool xFogMatched: false",
        "    property real xFogNear: 45",
        "    property real xFogFar: 180",
        "    property real xFogDensity: 0.35",
        "    property real xFogCurve: 1.0",
        # Horizon of the authored probes, linear radiance -> sRGB.
        "    readonly property color xHorizon: dark ? \"#b8c4d8\" : \"#d8dddc\"",
        "    property real xAoStrength: 0",
        "    property real xAoDistance: 1.5",
        "    property real xAoSoftness: 40",
        "    property int xAoSampleRate: 3",
        "    property bool xSsr: false",
        "    property bool xSsgi: false",
        "    property bool xGlow: false",
        "    property real xWindows: 0",
        "    property real xWaterRoughness: -1",
        "    property bool xGrade: false",
        "    property string xFogColor: \"\"",
        "    property real xGlowBloom: 0.15",
        "    property real xGlowMin: 1.0",
    ])
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n" + props + "\n")
    sub(texts, SCENE,
        "                depthNear: 45\n"
        "                depthFar: 180\n"
        "                density: 0.35\n"
        "                color: RowingStyle.fog\n",
        "                depthNear: RowingStyle.xFogNear\n"
        "                depthFar: RowingStyle.xFogFar\n"
        "                depthCurve: RowingStyle.xFogCurve\n"
        "                density: RowingStyle.xFogDensity\n"
        "                color: RowingStyle.xFogColor !== \"\" ? RowingStyle.xFogColor\n"
        "                       : (RowingStyle.xFogMatched ? RowingStyle.xHorizon : RowingStyle.fog)\n")
    sub(texts, SCENE,
        "            exposure: 1.0\n            lightProbe: Texture { id: skyProbe }\n",
        "            exposure: 1.0\n"
        "            aoStrength: RowingStyle.xAoStrength\n"
        "            aoDistance: RowingStyle.xAoDistance\n"
        "            aoSoftness: RowingStyle.xAoSoftness\n"
        "            aoSampleRate: RowingStyle.xAoSampleRate\n"
        "            aoDither: true\n"
        "            aoEnabled: RowingStyle.xAoStrength > 0\n"
        "            ssrEnabled: RowingStyle.xSsr\n"
        "            ssgiEnabled: RowingStyle.xSsgi\n"
        "            glowEnabled: RowingStyle.xGlow\n"
        "            glowIntensity: 1.0\n"
        "            glowBloom: RowingStyle.xGlowBloom\n"
        "            glowStrength: 1.0\n"
        "            glowHDRMinimumValue: RowingStyle.xGlowMin\n"
        "            glowHDRMaximumValue: 12\n"
        "            glowHDRScale: 2.0\n"
        "            glowBlendMode: ExtendedSceneEnvironment.GlowBlendMode.Additive\n"
        "            colorAdjustmentsEnabled: RowingStyle.xGrade\n"
        "            adjustmentContrast: 1.10\n"
        "            adjustmentSaturation: 1.15\n"
        "            adjustmentBrightness: 1.0\n"
        "            lightProbe: Texture { id: skyProbe }\n")
    sub(texts, DRESSING,
        "        id: glassMaterial\n"
        "        baseColor: RowingStyle.dressingTint\n"
        "        vertexColorsEnabled: true\n",
        "        id: glassMaterial\n"
        "        baseColor: RowingStyle.dressingTint\n"
        "        vertexColorsEnabled: true\n"
        "        emissiveFactor: RowingStyle.dark && RowingStyle.xWindows > 0\n"
        "            ? Qt.vector3d(1.0 * RowingStyle.xWindows, 0.7 * RowingStyle.xWindows,\n"
        "                          0.38 * RowingStyle.xWindows)\n"
        "            : Qt.vector3d(0, 0, 0)\n")
    sub(texts, WATER,
        "        roughness: water.tier === 0 ? 0.38 : 0.32\n",
        "        roughness: RowingStyle.xWaterRoughness >= 0 ? RowingStyle.xWaterRoughness\n"
        "                   : (water.tier === 0 ? 0.38 : 0.32)\n")
