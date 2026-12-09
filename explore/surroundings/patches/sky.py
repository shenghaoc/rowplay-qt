# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E3: a high-resolution background cubemap apart from the IBL probe.

xSkySource: a CubeMapTexture "%p" source (file URL) drawn as the background
with SceneEnvironment.SkyBoxCubeMap; "" keeps main's probe-as-skybox.
xProbeSource: a replacement IBL KTX (file URL); "" keeps the committed one.
Variant values are filled in from the environment (XSKY_DIR) because the
faces live under the gitignored build directory.
"""

import os

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/ReplayScene.qml",
]
STYLE, SCENE = FILES

SKY = os.environ.get("XSKY_DIR", "")
SCHEME = os.environ.get("XSKY_SCHEME", "light")
NAME = "overcast" if SCHEME == "light" else "blue-hour"

DEFAULTS = {"xSkySource": "", "xProbeSource": ""}
VARIANTS = {
    "base": {},
    "skydebug": {"xSkySource": f"file://{SKY}/debug/debug_%p.png"},
    "sky": {"xSkySource": f"file://{SKY}/{NAME}/{NAME}_%p.png"},
    "skyprobe": {"xSkySource": f"file://{SKY}/{NAME}/{NAME}_%p.png",
                 "xProbeSource": f"file://{SKY}/{NAME}/{NAME}.ktx"},
}
for _best in ("best", "bestg", "best-dark", "best2", "best2g", "best2-dark", "best3", "best3n", "best3-dark", "best4-dark", "best5-dark", "best3w", "best3o", "best2gw", "best3t"):
    VARIANTS[_best] = dict(VARIANTS["skyprobe"])


def apply(texts, sub, root):
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n"
        "    property string xSkySource: \"\"\n"
        "    property string xProbeSource: \"\"\n")
    sub(texts, SCENE,
        "            backgroundMode: SceneEnvironment.SkyBox\n",
        "            backgroundMode: RowingStyle.xSkySource !== \"\" && Replay.sportIndex === 0\n"
        "                            ? SceneEnvironment.SkyBoxCubeMap : SceneEnvironment.SkyBox\n"
        "            skyBoxCubeMap: CubeMapTexture { source: RowingStyle.xSkySource }\n")
    sub(texts, SCENE,
        "                                         + Replay.sportIndex + Replay.schemeDark\n",
        "                                         + Replay.sportIndex + Replay.schemeDark\n"
        "                                         + RowingStyle.xProbeSource\n")
    sub(texts, SCENE,
        "                skyProbe.source = \"qrc:/qt/qml/RowPlay/Environments/authored/\"\n"
        "                        + (Replay.schemeDark ? \"blue-hour.ktx\" : \"overcast.ktx\")\n",
        "                skyProbe.source = RowingStyle.xProbeSource !== \"\" ? RowingStyle.xProbeSource\n"
        "                        : \"qrc:/qt/qml/RowPlay/Environments/authored/\"\n"
        "                        + (Replay.schemeDark ? \"blue-hour.ktx\" : \"overcast.ktx\")\n")
