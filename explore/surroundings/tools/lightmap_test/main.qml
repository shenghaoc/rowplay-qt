// SPDX-License-Identifier: GPL-3.0-or-later
// E5 probe: does Qt 6.11's lightmapper let instanced models cast into a
// baked lightmap? A ground plane is lightmapped; a plain cube (green) and an
// instanced pair (red) both set usedInBakedLighting. Bake, then render.
//   cd explore/surroundings/build/lightmap && \
//   QT_QUICK3D_BAKE_LIGHTMAPS=1 ~/Qt/6.11.2/macos/bin/qml <this file> -- bake
//   ~/Qt/6.11.2/macos/bin/qml <this file>
// Control: the same scene with real-time shadow mapping and no lightmap.
//   ~/Qt/6.11.2/macos/bin/qml <this file> -- realtime   (writes shot-realtime.png)
import QtQuick
import QtQuick3D

Window {
    width: 960; height: 540; visible: true
    id: win
    readonly property bool baking: Qt.application.arguments.indexOf("bake") >= 0
    readonly property bool realtime: Qt.application.arguments.indexOf("realtime") >= 0
    View3D {
        id: view
        anchors.fill: parent
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.Color
            clearColor: "#8899aa"
            lightmapper: win.realtime ? null : bakeSettings
        }
        Lightmapper { id: bakeSettings; source: "file:lightmaps.bin"; samples: 64; bounces: 1 }
        PerspectiveCamera { position: Qt.vector3d(0, 700, 900); eulerRotation.x: -38 }
        DirectionalLight {
            bakeMode: win.realtime ? Light.BakeModeDisabled : Light.BakeModeAll
            eulerRotation.x: -55; eulerRotation.y: 35
            castsShadow: true
            brightness: 1.0
        }
        Model {
            source: "#Rectangle"; scale: Qt.vector3d(12, 12, 1); eulerRotation.x: -90
            usedInBakedLighting: true
            bakedLightmap: BakedLightmap { enabled: !win.realtime; key: "ground" }
            materials: PrincipledMaterial { baseColor: "#c8c8c8" }
        }
        Model {
            source: "#Cube"; usedInBakedLighting: true
            instancing: InstanceList {
                instances: [
                    InstanceListEntry { position: Qt.vector3d(-250, 50, 0) },
                    InstanceListEntry { position: Qt.vector3d(250, 50, 0) }
                ]
            }
            materials: PrincipledMaterial { baseColor: "#cc4444" }
        }
        Model {
            source: "#Cube"; position: Qt.vector3d(0, 50, 250); usedInBakedLighting: true
            materials: PrincipledMaterial { baseColor: "#44cc44" }
        }
    }
    Timer {
        interval: 2000; running: !baking
        onTriggered: view.grabToImage(function(r) { r.saveToFile(win.realtime ? "shot-realtime.png" : "shot.png"); Qt.quit() })
    }
}
