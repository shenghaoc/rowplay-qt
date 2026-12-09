# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E6: impostor tree cards on the woodland ring and the far bank.

Reads build/impostors/cards.json and atlas.png (tools/impostors.py) and adds
one instanced #Rectangle model per tree variant: alpha-masked, lit, fogged,
facing the basin centre. Four draw calls in all.
"""

import json
from pathlib import Path

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/ReplayScene.qml",
]
STYLE, SCENE = FILES
BUILD = Path(__file__).resolve().parents[1] / "build/impostors"

DEFAULTS = {"xCards": 0}
VARIANTS = {"base": {}, "cards": {"xCards": 2}, "cards-far": {"xCards": 1},
            "best2": {"xCards": 2}, "best2g": {"xCards": 2}, "best2-dark": {"xCards": 2},
            "best3": {"xCards": 2}, "best3n": {"xCards": 2}, "best3-dark": {"xCards": 2}, "best4-dark": {"xCards": 2}, "best5-dark": {"xCards": 2}, "best3w": {"xCards": 2},
            "best3o": {"xCards": 2}, "best2gw": {"xCards": 2}, "best3t": {"xCards": 2}}


def apply(texts, sub, root):
    data = json.loads((BUILD / "cards.json").read_text())
    atlas = BUILD / "atlas.png"
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n"
        "    property int xCards: 0\n")
    blocks = []
    for ring, level in (("far", 1), ("woodland", 2)):
        for i, cell in enumerate(data["cells"]):
            cards = [c for c in data["cards"] if c["variant"] == i and c["ring"] == ring]
            if not cards:
                continue
            entries = []
            for c in cards:
                x, y, z = c["position"]
                r, g, b = c["color"]
                entries.append(
                    f"InstanceListEntry {{ position: Qt.vector3d({x}, {round(y + c['h'] / 2, 3)}, {z}); "
                    f"eulerRotation: Qt.vector3d(0, {c['yaw']}, 0); "
                    f"scale: Qt.vector3d({round(c['w'] / 100, 4)}, {round(c['h'] / 100, 4)}, 1); "
                    f"color: Qt.rgba({r}, {g}, {b}, 1) }}")
            blocks.append(f'''        Model {{
            visible: RowingStyle.xCards >= {level} && Replay.sportIndex === 0
            source: "#Rectangle"
            castsShadows: false
            receivesShadows: false
            instancing: InstanceList {{ instances: [
                {(",\n                ").join(entries)}
            ] }}
            materials: PrincipledMaterial {{
                baseColor: RowingStyle.foliageTint
                baseColorMap: Texture {{
                    source: "file://{atlas}"
                    scaleU: {round(cell["u1"] - cell["u0"], 6)}; positionU: {round(cell["u0"], 6)}
                    scaleV: {round(cell["v1"] - cell["v0"], 6)}; positionV: {round(cell["v0"], 6)}
                    generateMipmaps: true; mipFilter: Texture.Linear
                }}
                alphaMode: PrincipledMaterial.Mask
                alphaCutoff: 0.45
                cullMode: Material.NoCulling
                roughness: 0.9
                specularAmount: 0.1
            }}
        }}
''')
    sub(texts, SCENE,
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality }\n",
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality }\n"
        + "".join(blocks))
