// SPDX-License-Identifier: GPL-3.0-or-later
// The ground that meets the rowing water: the banks (RowingEnvironment) and
// the island (RowingDressing). The mesh's vertex colours carry the authored
// albedo and the material colour is the scheme's tint, as before; the
// shader adds the wet band along the waterline.
import QtQuick
import QtQuick3D
import RowPlay.Replay

CustomMaterial {
    shadingMode: CustomMaterial.Shaded
    fragmentShader: "rowing-land.frag"
    // rowing-land.frag's uniforms, by name.
    property color tint: RowingStyle.landTint
    property real wetHeight: 0.45
    property real wetShade: 0.6
    property real dryRoughness: 0.95
    property real wetRoughness: 0.45
    property real drySpecular: 0.2
    property real wetSpecular: 0.5
}
