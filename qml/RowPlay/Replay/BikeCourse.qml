// SPDX-License-Identifier: GPL-3.0-or-later
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick3D
import RowPlay

// The BikeErg velodrome: a 250 m indoor track and its hall, modelled in
// Blender (assets/replay/authored/velodrome.blend, ADR 0029). build.rs
// converts velodrome.glb. The colours are in rowplay_core::replay::theme
// (TrackPalette).
//
// The light of the hall is baked: each mesh but the lamps has the light of
// the floodlights as its vertex colour, a grey level that is 1.0 where the
// timber is brightest (tools/blender/velodrome.md, step 22). The hall
// materials are unlit and draw their colour times that level, thus one
// bake serves the light and the dark scheme and the hall costs no light in
// the frame. The track and the infield also take the key light: the riders
// cast their shadows on them. No mesh of the hall casts a shadow.
Node {
    id: course
    required property int tier

    readonly property var colors: Replay.trackColors
    readonly property string meshes: "qrc:/qt/qml/RowPlay/ReplayAssets/velodrome/meshes/"

    // An sRGB colour (a string from the palette) in linear light. Black
    // until the palette arrives.
    function linearColor(value) {
        function linear(c) {
            return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
        }
        if (!value) return Qt.vector3d(0, 0, 0)
        var c = Qt.color(value)
        return Qt.vector3d(linear(c.r), linear(c.g), linear(c.b))
    }

    // A surface of the hall: its colour times the baked light.
    component Baked: PrincipledMaterial {
        lighting: PrincipledMaterial.NoLighting
        vertexColorsEnabled: true
    }
    // A mesh of the hall. It casts and receives no shadow, and it is not
    // a receiver of the hall probe: an unlit material reflects nothing.
    component Part: Model {
        required property string part
        objectName: "velodrome:" + part
        source: course.meshes + "velodrome_" + part + "_mesh.mesh"
        castsShadows: false
        receivesShadows: false
        receivesReflections: false
    }

    VelodromeTrack { id: track; boards: course.tier >= 1 }
    // From Medium up, the infield has the surface of Poly Haven "Concrete
    // Floor Painted" (assets/replay/materials/README.md), at 512 px: the
    // worn paint and the patches of the floor. The scheme gives the colour
    // in both schemes.
    MapMaterial {
        id: infield
        set: "concrete_floor_painted"
        resolution: "512"
        maps: course.tier >= 1
        colorMap: true
        detail: maps ? 0.6 : 0.0
        broadMix: 0.85
        bump: 0.1
        colorMean: Qt.vector3d(0.0924, 0.0754, 0.0533)
        occlusionMean: 0.4803
        tileSize: 3.0
        tint: course.colors.infield
        dryRoughness: 0.8
        nearDistance: 12
        farDistance: 60
        farDetail: 0.4
    }
    Baked { id: wall; baseColor: course.colors.wall }
    Baked { id: concrete; baseColor: course.colors.concrete }
    // A seat is one quad: it shows both of its sides.
    Baked { id: seats; baseColor: course.colors.seats; cullMode: Material.NoCulling }
    Baked { id: shell; baseColor: course.colors.shell }
    Baked { id: steel; baseColor: course.colors.steel; cullMode: Material.NoCulling }
    Baked { id: cases; baseColor: course.colors.cases }
    // The lenses of the floodlights are the light sources of the hall probe
    // (`hall::lamp_emission`). An unlit material draws its base colour, at
    // most 1, thus the material is lit, black and without a specular term,
    // and its colour is its emission.
    PrincipledMaterial {
        id: lamp
        baseColor: "black"
        specularAmount: 0
        emissiveFactor: {
            var emission = Number(Replay.trackPaint.lampEmission)
            return course.linearColor(course.colors.lamp).times(isFinite(emission) ? emission : 0)
        }
    }

    // The track and the infield are not receivers of the hall probe: a
    // shaded CustomMaterial receiver draws dark into the cube of the probe,
    // and the glossy frame of the bike reflects black (Qt 6.12.1,
    // docs/qt-bridges-notes.md).
    Part { part: "track"; materials: [track]; receivesShadows: true }
    Part { part: "infield"; materials: [infield]; receivesShadows: true }
    Part { part: "wall"; materials: [wall] }
    Part { part: "tiers"; materials: [concrete] }
    Part { part: "seats"; materials: [seats] }
    Part { part: "shell"; materials: [shell] }
    Part { part: "steel"; materials: [steel] }
    Part { part: "cases"; materials: [cases] }
    Part { part: "lamps"; materials: [lamp] }
}
