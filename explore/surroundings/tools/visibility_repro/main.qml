// SPDX-License-Identifier: GPL-3.0-or-later
// E10 follow-up: does a Model's visible change still reach both View3Ds when
// a second View3D imports the same scene? In the app (e10) the impostor cards
// stayed drawn after xCards 2 -> 0 while the planar reflection view was
// active. Modes:
//   none    - one View3D (control)
//   second  - a second View3D with importScene, visible, under the main one
//   source  - the same, and its texture sampled by a material in the scene
//             (as the planar water samples the reflection view)
// A red plain cube and a green instanced pair are hidden at 1.5 s and shown
// again at 3.0 s; a blue cube moves up by 200 at 1.5 s (a transform change,
// for comparison). Both views are grabbed at 1.0 s (before), 2.5 s (after)
// and 4.0 s (again). Run with Qt 6.11.2's own qml tool:
//   ~/Qt/6.11.2/macos/bin/qml main.qml -- none|second|source <out-prefix>
// and count red, green and blue pixels in <prefix>-{main,second}-{before,after,again}.png.
import QtQuick
import QtQuick3D

Window {
    id: win
    width: 640; height: 360; visible: true
    readonly property var args: Qt.application.arguments
    readonly property string mode: args.indexOf("source") >= 0 ? "source"
                                 : args.indexOf("second") >= 0 ? "second" : "none"
    readonly property string prefix: args[args.length - 1]
    property bool showCubes: true
    property real blueY: 0

    View3D {
        id: second
        width: 160; height: 90
        visible: win.mode !== "none"
        importScene: main.scene
        camera: secondCamera
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.Color
            clearColor: "black"
        }
        PerspectiveCamera {
            id: secondCamera
            position: Qt.vector3d(0, -250, 700); eulerRotation.x: 15
            layers: ContentLayer.Layer0
        }
    }

    View3D {
        id: main
        anchors.fill: parent
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.Color
            clearColor: "#334466"
        }
        PerspectiveCamera {
            id: mainCamera
            position: Qt.vector3d(0, 250, 700); eulerRotation.x: -15
            // The app's camera moves every frame; so does this one, slightly.
            SequentialAnimation on x {
                loops: Animation.Infinite
                NumberAnimation { from: -2; to: 2; duration: 500 }
                NumberAnimation { from: 2; to: -2; duration: 500 }
            }
        }
        DirectionalLight { eulerRotation.x: -40; eulerRotation.y: -30 }
        Model {
            source: "#Cube"; x: -170
            visible: win.showCubes
            materials: PrincipledMaterial { baseColor: "#ff0000"; lighting: PrincipledMaterial.NoLighting }
        }
        Model {
            source: "#Cube"; x: 170
            visible: win.showCubes
            instancing: InstanceList {
                instances: [
                    InstanceListEntry { position: Qt.vector3d(0, 0, 0) },
                    InstanceListEntry { position: Qt.vector3d(0, 130, 0) }
                ]
            }
            materials: PrincipledMaterial { baseColor: "#00ff00"; lighting: PrincipledMaterial.NoLighting }
        }
        Model {
            source: "#Cube"; y: win.blueY; scale: Qt.vector3d(0.5, 0.5, 0.5)
            materials: PrincipledMaterial { baseColor: "#0000ff"; lighting: PrincipledMaterial.NoLighting }
        }
        // The "water": samples the second view in the source mode.
        Model {
            source: "#Rectangle"; y: -120; eulerRotation.x: -90
            scale: Qt.vector3d(8, 8, 1)
            layers: ContentLayer.Layer1
            materials: PrincipledMaterial {
                lighting: PrincipledMaterial.NoLighting
                baseColor: "#808080"
                baseColorMap: win.mode === "source" ? sourceTexture : null
            }
        }
        Texture { id: sourceTexture; sourceItem: win.mode === "source" ? second : null }
    }

    function grabBoth(when) {
        main.grabToImage(function(r) { r.saveToFile(win.prefix + "-main-" + when + ".png") })
        if (win.mode !== "none")
            second.grabToImage(function(r) { r.saveToFile(win.prefix + "-second-" + when + ".png") })
        console.log("XREPRO grabbed", when)
    }
    Timer { interval: 1000; running: true; onTriggered: win.grabBoth("before") }
    Timer {
        interval: 1500; running: true
        onTriggered: { win.showCubes = false; win.blueY = 200; console.log("XREPRO hidden, blue moved") }
    }
    Timer { interval: 2500; running: true; onTriggered: win.grabBoth("after") }
    Timer { interval: 3000; running: true; onTriggered: { win.showCubes = true; console.log("XREPRO shown") } }
    Timer { interval: 4000; running: true; onTriggered: win.grabBoth("again") }
    Timer { interval: 4600; running: true; onTriggered: Qt.quit() }
}
