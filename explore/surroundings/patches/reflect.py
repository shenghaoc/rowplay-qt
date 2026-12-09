# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E2b: water reflections from a static ReflectionProbe.

One probe over the basin centre, box-projected (parallaxCorrection) to a box
that holds the banks, refreshed every frame one face at a time (a FirstFrame probe created
hidden never rendered in the first run, so this measures the steady cost). The water opts
in with receivesReflections. xWaterRoughness comes from atmosphere.py; this
patch must be applied after it.
"""

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/ReplayScene.qml",
    "qml/RowPlay/Replay/RowingWater.qml",
]
STYLE, SCENE, WATER = FILES

DEFAULTS = {"xProbe": 0}
VARIANTS = {
    "base": {},
    "probe": {"xProbe": 1},
    "probe-gloss": {"xProbe": 1, "xWaterRoughness": 0.12},
    "ssr-gloss": {"xSsr": True, "xWaterRoughness": 0.12},
    "probe-ssr-gloss": {"xProbe": 1, "xSsr": True, "xWaterRoughness": 0.12},
    "probe-mirror": {"xProbe": 1, "xWaterRoughness": 0.04},
}


def apply(texts, sub, root):
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n"
        "    property int xProbe: 0\n")
    sub(texts, SCENE,
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality }\n",
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality }\n"
        "        ReflectionProbe {\n"
        "            visible: RowingStyle.xProbe > 0 && Replay.sportIndex === 0\n"
        "            position: Qt.vector3d(0, 8, 0)\n"
        "            boxSize: Qt.vector3d(520, 80, 520)\n"
        "            boxOffset: Qt.vector3d(0, 32, 0)\n"
        "            parallaxCorrection: true\n"
        "            quality: ReflectionProbe.High\n"
        "            refreshMode: ReflectionProbe.EveryFrame\n"
        "            timeSlicing: ReflectionProbe.IndividualFaces\n"
        "            clearColor: RowingStyle.fog\n"
        "            debugView: false\n"
        "        }\n")
    sub(texts, WATER, "    castsShadows: false\n",
        "    castsShadows: false\n"
        "    receivesReflections: RowingStyle.xProbe > 0\n")
