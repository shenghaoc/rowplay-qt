// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing land (RowingLandMaterial.qml). It puts the tint of the scheme
// on the vertex colours of the mesh, and a wet band at the water. Wet ground
// is darker and smoother. The band fades out `wetHeight` metres above the
// water plane (y = 0).
//
// The uniforms are the properties of RowingLandMaterial.qml. The colours are
// linear.

void MAIN()
{
    float wet = 1.0 - smoothstep(0.0, wetHeight, VAR_WORLD_POSITION.y);
    // The name VAR_COLOR makes Qt bind the colours of the mesh. Qt multiplies
    // them into BASE_COLOR after MAIN (docs/qt-bridges-notes.md). Thus MAIN
    // passes only their alpha.
    BASE_COLOR = vec4(tint.rgb * mix(1.0, wetShade, wet), VAR_COLOR.a);
    METALNESS = 0.0;
    ROUGHNESS = mix(dryRoughness, wetRoughness, wet);
    SPECULAR_AMOUNT = mix(drySpecular, wetSpecular, wet);
}
