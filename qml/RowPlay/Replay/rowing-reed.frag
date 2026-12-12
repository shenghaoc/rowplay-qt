// SPDX-License-Identifier: GPL-3.0-or-later
// The reeds (RowingReedMaterial.qml): the tint of the scheme on the vertex
// colours of the mesh. The name VAR_COLOR makes Qt bind the colours, and Qt
// multiplies them into BASE_COLOR after MAIN (docs/qt-bridges-notes.md).

void MAIN()
{
    BASE_COLOR = vec4(tint.rgb, VAR_COLOR.a);
    METALNESS = 0.0;
    ROUGHNESS = roughness;
    SPECULAR_AMOUNT = specular;
}
