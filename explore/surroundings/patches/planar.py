# SPDX-License-Identifier: GPL-3.0-or-later
"""Experiment E9: planar water reflection without C++ (Qt 6.11 QML only).

A second View3D renders the same scene (importScene) from the chase camera
mirrored in the water plane (y = 0), at half resolution, under the main view.
The water goes to ContentLayer.Layer1 and the mirrored camera renders Layer0
only, so the water never samples its own target. The water's CustomMaterial
(shaders/water.frag) samples that texture in screen space, flipped
vertically (for points on the plane the mirrored camera's image is the main
view's vertical mirror), distorts it with the committed normal map and
weights it with Schlick Fresnel.

Touches the camera only by reading it: applyFrame() copies the chase camera
into the mirrored one after it has been set. Production would emit the
mirrored pose from Rust with the frame (AGENTS.md: no per-frame arithmetic
in QML).
"""

from pathlib import Path

FILES = [
    "qml/RowPlay/Replay/RowingStyle.qml",
    "qml/RowPlay/Replay/ReplayScene.qml",
    "qml/RowPlay/Replay/RowingWater.qml",
]
STYLE, SCENE, WATER = FILES
SHADERS = Path(__file__).resolve().parents[1] / "shaders"

DEFAULTS = {"xPlanar": False, "xPlanarFlip": False, "xPlanarStrength": 1.0,
            "xPlanarDistort": 0.035, "xPlanarScale": 0.5, "xStats": False,
            "xPlanarConserve": False, "xWaterTint": "", "xReflOwnSky": False,
            "xReflTonemap": 0}
VARIANTS = {
    # Order matters. Until e13c, xcap.py ran variants in this order; it now
    # runs them in the order --variants gives. The first planar run (e9)
    # showed the half-size view drawn into a smaller texture until a later
    # variant resized it, so e9b starts at quarter size.
    "base": {},
    "planar-quarter": {"xPlanar": True, "xPlanarScale": 0.25},
    "planar-qcalm": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012,
                     "xPlanarStrength": 0.85},
    "planar": {"xPlanar": True},
    "planar-full": {"xPlanar": True, "xPlanarScale": 1.0},
    "planar-flip": {"xPlanar": True, "xPlanarFlip": True},
    "planar-calm": {"xPlanar": True, "xPlanarDistort": 0.012},
    "planar-qcons": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True},
    # Combined with the other patches (atmosphere, sky, shore, impostors).
    "best3": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True},
    # e14: best3 with the style frames' water body colour (#33464a against
    # RowingStyle.water #809296): the style frames sit far darker below the horizon.
    "best3w": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True,
               "xWaterTint": "#33464a"},
    "best3n": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85},
    # e15: the light scheme's sky came out brighter when its source was set in
    # the same step as the reflection view came on (e14, e14c), while the
    # reflection environment shared the main one's CubeMapTexture object.
    # best3o gives the reflection its own CubeMapTexture with the same source.
    "best3o": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True,
               "xReflOwnSky": True},
    # e15: the style frames' water colour on the committed water material,
    # without the reflection (the set Qt 6.11.2 could ship).
    "water-dark": {"xWaterTint": "#33464a"},
    # e16: best3o did not avoid it. Is it the reflection's tonemap mode (None
    # against the main view's Filmic)? best3t renders the reflection with Filmic.
    "best3t": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True,
               "xReflTonemap": 1},
    "best2gw": {"xWaterTint": "#33464a"},
    "best3-dark": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True},
    "best4-dark": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True},
    "best5-dark": {"xPlanar": True, "xPlanarScale": 0.25, "xPlanarDistort": 0.012, "xPlanarStrength": 0.85, "xPlanarConserve": True},
    # e9c: does the reflection view render every frame, and what does it add
    # on the CPU? Logs both views' RenderStats once a second (XSTATS lines).
    # e9c found that a View3D used as a Texture.sourceItem renders every frame
    # even with visible: false, so every variant of e9 and e9b paid for the
    # reflection; since e9d the water gets the view only when xPlanar is on.
    "stats-base": {"xStats": True},
    "stats-quarter": {"xPlanar": True, "xPlanarScale": 0.25, "xStats": True},
    "stats-full": {"xPlanar": True, "xPlanarScale": 1.0, "xStats": True},
}


def apply(texts, sub, root):
    sub(texts, STYLE, "    readonly property bool dark: Replay.schemeDark\n",
        "    readonly property bool dark: Replay.schemeDark\n"
        "    property bool xPlanar: false\n"
        "    property bool xPlanarFlip: false\n"
        "    property real xPlanarStrength: 1.0\n"
        "    property real xPlanarDistort: 0.035\n"
        "    property real xPlanarScale: 0.5\n"
        "    property bool xStats: false\n"
        "    property bool xPlanarConserve: false\n"
        "    property string xWaterTint: \"\"\n"
        "    property bool xReflOwnSky: false\n"
        "    property int xReflTonemap: 0\n")

    # The reflection view: under the main View3D (declared before it), so it
    # renders every frame but is never seen directly.
    sub(texts, SCENE, "    View3D {\n        id: scene\n",
        "    Timer {\n"
        "        interval: 1000; repeat: true; running: RowingStyle.xStats\n"
        "        onTriggered: {\n"
        "            scene.renderStats.extendedDataCollectionEnabled = true\n"
        "            xReflView.renderStats.extendedDataCollectionEnabled = true\n"
        "            var a = scene.renderStats, b = xReflView.renderStats\n"
        "            console.log(\"XSTATS main fps \" + a.fps + \" render \" + a.renderTime.toFixed(3)\n"
        "                        + \" prepare \" + a.renderPrepareTime.toFixed(3) + \" draws \" + a.drawCallCount\n"
        "                        + \" passes \" + a.renderPassCount + \" | refl visible \" + xReflView.visible\n"
        "                        + \" fps \" + b.fps + \" render \" + b.renderTime.toFixed(3)\n"
        "                        + \" prepare \" + b.renderPrepareTime.toFixed(3) + \" draws \" + b.drawCallCount\n"
        "                        + \" passes \" + b.renderPassCount + \" size \" + xReflView.width + \"x\" + xReflView.height)\n"
        "        }\n"
        "    }\n"
        "    View3D {\n"
        "        id: xReflView\n"
        "        visible: RowingStyle.xPlanar && Replay.sportIndex === 0\n"
        "        width: Math.round(scene.width * RowingStyle.xPlanarScale)\n"
        "        height: Math.round(scene.height * RowingStyle.xPlanarScale)\n"
        "        importScene: scene.scene\n"
        "        camera: xReflCam\n"
        "        environment: SceneEnvironment {\n"
        "            backgroundMode: scene.environment.backgroundMode\n"
        "            skyBoxCubeMap: RowingStyle.xReflOwnSky ? xReflSky : scene.environment.skyBoxCubeMap\n"
        "            lightProbe: scene.environment.lightProbe\n"
        "            fog: scene.environment.fog\n"
        "            tonemapMode: RowingStyle.xReflTonemap === 1 ? SceneEnvironment.TonemapModeFilmic\n"
        "                                                       : SceneEnvironment.TonemapModeNone\n"
        "            antialiasingMode: SceneEnvironment.NoAA\n"
        "        }\n"
        "        CubeMapTexture {\n"
        "            id: xReflSky\n"
        "            source: RowingStyle.xReflOwnSky && scene.environment.skyBoxCubeMap\n"
        "                    ? scene.environment.skyBoxCubeMap.source : \"\"\n"
        "        }\n"
        "        PerspectiveCamera {\n"
        "            id: xReflCam\n"
        "            clipNear: 0.1; clipFar: 1000\n"
        "            layers: ContentLayer.Layer0\n"
        "        }\n"
        "    }\n"
        "    View3D {\n        id: scene\n")
    sub(texts, SCENE, "        camera.fieldOfView = f[fl.cameraFov]\n",
        "        camera.fieldOfView = f[fl.cameraFov]\n"
        "        if (RowingStyle.xPlanar) {\n"
        "            var xcp = camera.position, xaim = vec3FromFrame(f, fl.cameraAim)\n"
        "            xReflCam.position = Qt.vector3d(xcp.x, -xcp.y, xcp.z)\n"
        "            xReflCam.lookAt(Qt.vector3d(xaim.x, -xaim.y, xaim.z))\n"
        "            xReflCam.fieldOfView = camera.fieldOfView\n"
        "        }\n")
    sub(texts, SCENE,
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality }\n",
        "        RowingWater { visible: Replay.sportIndex === 0; tier: Replay.effectiveQuality\n"
        "                      layers: ContentLayer.Layer1\n"
        "                      reflectionItem: RowingStyle.xPlanar ? xReflView : null }\n")

    # The water: the committed PrincipledMaterial, or the planar CustomMaterial
    # (its color and Item properties need the QtQuick value types).
    sub(texts, WATER, "import QtQuick3D\n", "import QtQuick\nimport QtQuick3D\n")
    sub(texts, WATER, "    required property int tier\n",
        "    required property int tier\n"
        "    property Item reflectionItem: null\n"
        "    CustomMaterial {\n"
        "        id: xPlanarMaterial\n"
        "        shadingMode: CustomMaterial.Shaded\n"
        f"        fragmentShader: \"file://{SHADERS / 'water.frag'}\"\n"
        "        property color tint: RowingStyle.xWaterTint !== \"\" ? RowingStyle.xWaterTint : RowingStyle.water\n"
        "        property real normalStrength: water.tier === 0 ? 0.18 : 0.28\n"
        "        property real roughnessValue: water.tier === 0 ? 0.38 : 0.32\n"
        "        property real strength: RowingStyle.xPlanarStrength\n"
        "        property real distort: RowingStyle.xPlanarDistort\n"
        "        property real scaleFactor: RowingStyle.xPlanarScale\n"
        "        property bool flipV: RowingStyle.xPlanarFlip\n"
        "        property bool conserve: RowingStyle.xPlanarConserve\n"
        "        property TextureInput normalTex: TextureInput {\n"
        "            texture: Texture {\n"
        "                source: \"qrc:/qt/qml/RowPlay/Environments/authored/water-normal.png\"\n"
        "                tilingModeHorizontal: Texture.Repeat\n"
        "                tilingModeVertical: Texture.Repeat\n"
        "                generateMipmaps: true\n"
        "                mipFilter: Texture.Linear\n"
        "            }\n"
        "        }\n"
        "        property TextureInput reflection: TextureInput {\n"
        "            texture: Texture { sourceItem: water.reflectionItem }\n"
        "        }\n"
        "    }\n")
    sub(texts, WATER, "        baseColor: RowingStyle.water\n",
        "        baseColor: RowingStyle.xWaterTint !== \"\" ? RowingStyle.xWaterTint : RowingStyle.water\n")
    sub(texts, WATER, "    materials: PrincipledMaterial {\n",
        "    materials: RowingStyle.xPlanar && water.reflectionItem ? xPlanarMaterial : xStockMaterial\n"
        "    PrincipledMaterial {\n        id: xStockMaterial\n")
