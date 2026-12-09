// SPDX-License-Identifier: GPL-3.0-or-later
// E3b: Qt 6.12 SkyMaterial against the Qt 6.11 approach (skybox cubemap +
// baked probe), in a scratch scene run with Qt 6.12's own qml tool. The sky
// shader is a GLSL port of tools/sky.py's overcast (gradient, cloud plane,
// value-noise fBm); it is representative for cost, not identical in look.
// Modes: cube (static sky, Cubemap mode: rendered once, sampled after),
// screen (static, ScreenSpaceHalf), cubebox (Qt 6.11's way: skybox faces and
// a baked probe), cubeanim and screenanim (clouds drifting: the sky, and its
// IBL, regenerate every frame; screenanim spreads the IBL over 8 frames).
//   python3 run.py   (or, for one mode:)
//   QSG_RHI_BACKEND=metal QSG_RENDER_TIMING=1 QSG_RHI_PROFILE=1 \
//   ~/Qt/6.12.0/macos/bin/qml main.qml -- <mode> <faces %p url> <probe url> <out.png>
import QtQuick
import QtQuick3D

Window {
    id: win
    width: 960; height: 540; visible: true
    readonly property var args: Qt.application.arguments
    readonly property string mode: ["screenanim", "cubeanim", "screen", "cubebox", "cube"]
                                    .find(m => args.indexOf(m) >= 0) || "cube"
    readonly property bool animated: mode.endsWith("anim")
    readonly property string faces: args.length >= 3 ? args[args.length - 3] : ""
    readonly property string probe: args.length >= 2 ? args[args.length - 2] : ""
    readonly property string shot: args[args.length - 1]

    View3D {
        id: view
        anchors.fill: parent
        environment: SceneEnvironment {
            backgroundMode: win.mode === "cubebox" ? SceneEnvironment.SkyBoxCubeMap
                                                   : SceneEnvironment.SkyMaterial
            skyMaterial: win.mode === "cubebox" ? null : sky
            skyBoxCubeMap: CubeMapTexture { source: win.mode === "cubebox" ? win.faces : "" }
            lightProbe: win.mode === "cubebox" ? probeTexture : null
            tonemapMode: SceneEnvironment.TonemapModeFilmic
            antialiasingMode: SceneEnvironment.MSAA
            antialiasingQuality: SceneEnvironment.Medium
        }
        Texture { id: probeTexture; source: win.mode === "cubebox" ? win.probe : "" }

        SkyMaterial {
            id: sky
            skyboxMode: win.mode.startsWith("screen") ? SkyMaterial.ScreenSpaceHalf : SkyMaterial.Cubemap
            radianceMapSize: win.mode.startsWith("screen") ? 256 : 1024
            iblSampleCount: 32
            iblRenderFrames: win.mode === "screenanim" ? 8 : 0
            property real drift: 0
            NumberAnimation on drift {
                running: win.animated; from: 0; to: 100; duration: 200000; loops: Animation.Infinite
            }
            property color zenith: "#e1e7eb"
            property color horizon: "#ccd0cf"
            property color ground: "#747d7c"
            property real strength: 1.15
            fragmentShaderCode: "
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int k = 0; k < 6; ++k) { s += a * vnoise(p); p = p * 2.03 + 17.1; a *= 0.55; }
    return s / 0.97;
}
void MAIN()
{
    vec3 d = normalize(qt_eyeDir);
    float e = d.y;
    vec3 base = mix(horizon.rgb, zenith.rgb, smoothstep(0.0, 1.0, e));
    vec2 p = d.xz / (max(e, 0.0) + 0.09) + vec2(drift, 0.0);
    float n1 = fbm(p * 1.1), n2 = fbm(p * 0.28 + 3.7);
    float dens = smoothstep(0.34, 0.66, n1 + (n2 - 0.5) * 0.6);
    vec3 clouds = mix(base * 1.12, base * 0.80, dens);
    vec3 skyc = mix(base, clouds, smoothstep(0.0, 0.22, e));
    vec3 below = mix(ground.rgb, horizon.rgb, smoothstep(-1.0, 0.0, e));
    FRAGCOLOR = vec4(mix(below, skyc, smoothstep(-0.02, 0.01, e)) * strength, 1.0);
}"
        }

        PerspectiveCamera {
            id: camera
            position: Qt.vector3d(0, 1.78, 0)
            fieldOfView: 40
            clipNear: 0.1; clipFar: 1000
            NumberAnimation on eulerRotation.y { from: 0; to: 360; duration: 24000; loops: Animation.Infinite }
        }
        DirectionalLight { eulerRotation.x: -35; eulerRotation.y: -58; brightness: 0.85 }
        Model {
            source: "#Rectangle"; scale: Qt.vector3d(40, 40, 1); eulerRotation.x: -90
            materials: PrincipledMaterial { baseColor: "#809296"; metalness: 0.15; roughness: 0.32 }
        }
        Repeater3D {
            model: 24
            Model {
                source: "#Cube"
                readonly property real a: index / 24 * Math.PI * 2
                position: Qt.vector3d(Math.sin(a) * 40, 2, Math.cos(a) * 40)
                scale: Qt.vector3d(0.06, 0.04, 0.06)
                materials: PrincipledMaterial { baseColor: "#e8e8e4"; roughness: 0.6 }
            }
        }
        Model {
            source: "#Sphere"; position: Qt.vector3d(0, 1.5, -8); scale: Qt.vector3d(0.03, 0.03, 0.03)
            materials: PrincipledMaterial { baseColor: "#ffffff"; metalness: 1.0; roughness: 0.15 }
        }
    }
    Timer {
        interval: 4000; running: true
        onTriggered: view.grabToImage(function(r) { r.saveToFile(win.shot); console.log("XSHOT", win.shot) })
    }
    Timer { interval: 12000; running: true; onTriggered: { console.log("XDONE"); Qt.quit() } }
}
