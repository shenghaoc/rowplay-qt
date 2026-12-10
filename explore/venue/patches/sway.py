# SPDX-License-Identifier: GPL-3.0-or-later
"""Wind sway on the instanced plants, over the remodel variant's assets.

The tree, shrub and reed variants take a CustomMaterial whose vertex shader
bends them in a gusting wind (patches/files/rowing-sway.vert); the woodland
land part keeps the PrincipledMaterial canopy (it is not instanced).
SWAY_SCALE=0 builds the same material standing still, to check that it draws
as the PrincipledMaterial did; SWAY_ASSETS names the variant whose assets it
goes over (default remodel)."""
import importlib.util
import os
from pathlib import Path

_spec = importlib.util.spec_from_file_location("assets_swap", Path(__file__).with_name("assets_swap.py"))
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)

FILES_DIR = Path(__file__).with_name("files")
SCALE = float(os.environ.get("SWAY_SCALE", "1.0"))
# SWAY_CLOCK=0 holds windTime at 0 and drops the clock: the custom material
# without a per-frame property change, to time the material and the clock
# apart.
CLOCK = os.environ.get("SWAY_CLOCK", "1") != "0"
VARIANT = os.environ.get("SWAY_ASSETS", "remodel")
SWAPS = dict(_mod.swaps(VARIANT))
SWAPS["qml/RowPlay/Replay/rowing-sway.vert"] = FILES_DIR / "rowing-sway.vert"
SWAPS["qml/RowPlay/Replay/rowing-sway.frag"] = FILES_DIR / "rowing-sway.frag"

QRC = "qml/rowplay.qrc"
ENV = "qml/RowPlay/Replay/RowingEnvironment.qml"
BUILD = "crates/rowplay-app/build.rs"
FILES = [QRC, ENV, BUILD]

MATERIALS = '''
    // Exploration: wind sway (patches/sway.py).
    FrameAnimation { id: windClock; running: true }
    component SwayMaterial: CustomMaterial {
        shadingMode: CustomMaterial.Shaded
        vertexShader: "rowing-sway.vert"
        fragmentShader: "rowing-sway.frag"
        property color tint: RowingStyle.foliageTint
        property real windTime: windClock.elapsedTime
        property real bendAmount: 0.0
        property real flutterAmount: 0.0
        property real flutterFloor: 1.5
        property real bladePhase: 0.0
        property real surfaceRoughness: 0.85
        property real surfaceSpecular: 0.25
    }
    SwayMaterial {
        id: swayCanopy
        bendAmount: 0.0016 * SCALE
        flutterAmount: 0.03 * SCALE
    }
    SwayMaterial {
        id: swayReeds
        bendAmount: 0.07 * SCALE
        flutterAmount: 0.0
        flutterFloor: 0.3
        bladePhase: 1.0
        surfaceRoughness: 0.8
        cullMode: Material.NoCulling
    }
'''


def materials():
    text = MATERIALS.replace("SCALE", repr(SCALE))
    if not CLOCK:
        text = text.replace("    FrameAnimation { id: windClock; running: true }" + chr(10), "")
        text = text.replace("windClock.elapsedTime", "0.0")
    return text


def apply(texts, sub, root):
    sub(texts, ENV, "import QtQuick3D" + chr(10), "import QtQuick" + chr(10) + "import QtQuick3D" + chr(10))
    sub(texts, QRC, "        <file>RowPlay/Replay/rowing-land.frag</file>\n",
        "        <file>RowPlay/Replay/rowing-land.frag</file>\n"
        "        <file>RowPlay/Replay/rowing-sway.vert</file>\n"
        "        <file>RowPlay/Replay/rowing-sway.frag</file>\n")
    sub(texts, ENV, "    // Reed blades are single triangles: drawn from both sides.\n",
        materials() + "    // Reed blades are single triangles: drawn from both sides.\n")
    sub(texts, ENV, "        reeds: reedMaterial\n",
        "        reeds: reedMaterial\n        sway: swayCanopy\n        swayReeds: swayReeds\n")
    for name in ("tree-broadleaf-a", "tree-broadleaf-b", "tree-conifer", "tree-poplar", "shrub"):
        sub(texts, BUILD, f'        ("{name}", "canopy"),\n', f'        ("{name}", "sway"),\n')
    sub(texts, BUILD, '        ("reeds", "reeds"),\n', '        ("reeds", "swayReeds"),\n')
    BS, NL = chr(92), chr(10)
    hook = "required property Material reeds" + BS + "n" + BS + NL
    sub(texts, BUILD, hook, hook + "         " + BS + "x20   required property Material sway" + BS + "n"
        "    required property Material swayReeds" + BS + "n" + BS + NL)
