// SPDX-License-Identifier: GPL-3.0-or-later
// Draws a glyph of Glyphs.qml in our own content (the sport badges). The caller
// sets `color`, as for a template image.
import QtQuick
import QtQuick.Shapes
import RowPlay

Item {
    id: icon

    /// Glyph key in `Glyphs.paths`.
    property string name: ""
    /// Edge length in pixels. The 16-unit grid scales to it.
    property real size: 16
    property color color: Theme.textPrimary

    implicitWidth: size
    implicitHeight: size
    visible: name.length > 0
    // Decorative: the owning control carries the accessible name.
    Accessible.ignored: true


    readonly property var glyph: Glyphs.paths[name] !== undefined ? Glyphs.paths[name]
                                                                  : { stroke: "", fill: "" }

    Shape {
        id: shape
        width: 16
        height: 16
        scale: icon.size / 16
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            fillColor: icon.color
            strokeColor: "transparent"
            strokeWidth: -1
            PathSvg { path: icon.glyph.fill }
        }
        ShapePath {
            fillColor: "transparent"
            strokeColor: icon.color
            strokeWidth: 1.5
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: icon.glyph.stroke }
        }
    }
}
