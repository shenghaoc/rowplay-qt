// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing land (RowingLandMaterial.qml): the scheme's tint over the
// mesh's vertex colours, and a wet band where the ground meets the water.
// Wet ground is darker and smoother; the band fades out `wetHeight` metres
// above the water plane (y = 0).
//
// The uniforms are RowingLandMaterial.qml's properties; colours arrive linear.

void MAIN()
{
    float wet = 1.0 - smoothstep(0.0, wetHeight, VAR_WORLD_POSITION.y);
    // Naming VAR_COLOR is what makes Qt bind the mesh's colours, and Qt then
    // multiplies them into BASE_COLOR itself, after MAIN (qt-bridges-notes):
    // the albedo is not multiplied in here, only its alpha is passed on.
    BASE_COLOR = vec4(tint.rgb * mix(1.0, wetShade, wet), VAR_COLOR.a);
    METALNESS = 0.0;
    ROUGHNESS = mix(dryRoughness, wetRoughness, wet);
    SPECULAR_AMOUNT = mix(drySpecular, wetSpecular, wet);
}
