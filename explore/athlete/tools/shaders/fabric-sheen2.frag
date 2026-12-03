// SPDX-License-Identifier: GPL-3.0-or-later
// Knit fabric without shared variables (Qt 6.11.2 fails to compile
// SHARED_VARS in a custom material once SSAO is on): high roughness, weak
// specular, a soft wrap and a grazing sheen on the direct light only.
void MAIN()
{
    BASE_COLOR = vec4(uBaseColor.rgb * VAR_COLOR.rgb, 1.0);
    METALNESS = 0.0;
    ROUGHNESS = uRoughness;
    SPECULAR_AMOUNT = 0.25;
}

void DIRECTIONAL_LIGHT()
{
    vec3 N = normalize(NORMAL);
    float wrapped = clamp((dot(N, TO_LIGHT_DIR) + 0.25) / 1.25, 0.0, 1.0);
    float edge = pow(1.0 - max(0.0, dot(N, VIEW_VECTOR)), 3.0);
    DIFFUSE += BASE_COLOR.rgb * LIGHT_COLOR * SHADOW_CONTRIB * wrapped * (1.0 + uSheen * edge);
}
