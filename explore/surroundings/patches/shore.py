# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E7: a wet band and waterline lip on the banks and the island.

Swaps the land and island-ground materials for a shaded CustomMaterial
(shaders/land.vert, land.frag) when xWetBand is set. Shader files load from
file URLs, so nothing is added to the qrc.
"""

from pathlib import Path

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/RowingEnvironment.qml",
    "qml/RowPlay/Replay/RowingDressing.qml",
]
STYLE, ENV, DRESSING = FILES
SHADERS = Path(__file__).resolve().parents[1] / "shaders"

DEFAULTS = {"xWetBand": False, "xWetWidth": 0.45, "xVcGamma": 1.0, "xLandMode": 0, "xRefMode": 0}
VARIANTS = {"base": {}, "shore": {"xWetBand": True},
            "shore-parity": {"xWetBand": True, "xWetWidth": 0.0},
            "shore-g22": {"xWetBand": True, "xWetWidth": 0.0, "xVcGamma": 2.2},
            "shore-thin": {"xWetBand": True, "xWetWidth": 0.15},
            "best": {"xWetBand": True},
            "bestg": {"xWetBand": True}, "best-dark": {"xWetBand": True},
            "best2": {"xWetBand": True}, "best2g": {"xWetBand": True}, "best2-dark": {"xWetBand": True},
            "best3": {"xWetBand": True}, "best3n": {"xWetBand": True}, "best3-dark": {"xWetBand": True},
            "best4-dark": {"xWetBand": True},
            "best5-dark": {"xWetBand": True},
            "best3w": {"xWetBand": True},
            "best3o": {"xWetBand": True}, "best2gw": {"xWetBand": True}, "best3t": {"xWetBand": True},
            # Diagnosis: custom (c) against Principled (p) with the same inputs.
            # 1 = tint only, 2 = vertex colour only, 3 = white.
            "diag-c0": {"xWetBand": True, "xWetWidth": 0.0},
            "diag-c1": {"xWetBand": True, "xWetWidth": 0.0, "xLandMode": 1},
            "diag-c2": {"xWetBand": True, "xWetWidth": 0.0, "xLandMode": 2},
            "diag-c3": {"xWetBand": True, "xWetWidth": 0.0, "xLandMode": 3},
            "diag-p1": {"xRefMode": 1}, "diag-p2": {"xRefMode": 2}, "diag-p3": {"xRefMode": 3}}

CUSTOM = '''    CustomMaterial {{
        id: {id}
        shadingMode: CustomMaterial.Shaded
        vertexShader: "file://{vert}"
        fragmentShader: "file://{frag}"
        property color tint: RowingStyle.landTint
        property real band: RowingStyle.xWetWidth
        property real vcGamma: RowingStyle.xVcGamma
        property int mode: RowingStyle.xLandMode
    }}
'''


def apply(texts, sub, root):
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n"
        "    property bool xWetBand: false\n"
        "    property real xWetWidth: 0.45\n"
        "    property real xVcGamma: 1.0\n"
        "    property int xLandMode: 0\n"
        "    property int xRefMode: 0\n")
    for path, mid in ((ENV, "landMaterial"), (DRESSING, "groundMaterial")):
        sub(texts, path,
            f"        id: {mid}\n        baseColor: RowingStyle.landTint\n        vertexColorsEnabled: true\n",
            f"        id: {mid}\n"
            "        baseColor: RowingStyle.xRefMode >= 2 ? \"#ffffff\" : RowingStyle.landTint\n"
            "        vertexColorsEnabled: RowingStyle.xRefMode === 0 || RowingStyle.xRefMode === 3\n")
    # CustomMaterial's color property needs the QtQuick value types.
    sub(texts, ENV, "import QtQuick3D\n", "import QtQuick\nimport QtQuick3D\n")
    sub(texts, DRESSING, "import QtQuick3D\n", "import QtQuick\nimport QtQuick3D\n")
    custom = CUSTOM.format(id="{id}", vert=SHADERS / "land.vert", frag=SHADERS / "land.frag")
    sub(texts, ENV, "    EnvironmentScene {\n",
        custom.replace("{id}", "xLandWet") + "\n    EnvironmentScene {\n")
    sub(texts, ENV, "        land: landMaterial\n",
        "        land: RowingStyle.xWetBand ? xLandWet : landMaterial\n")
    sub(texts, DRESSING, "    DressingScene {\n",
        custom.replace("{id}", "xGroundWet") + "\n    DressingScene {\n")
    sub(texts, DRESSING, "        groundMaterial: groundMaterial\n",
        "        groundMaterial: RowingStyle.xWetBand ? xGroundWet : groundMaterial\n")
