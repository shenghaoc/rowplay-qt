// SPDX-License-Identifier: GPL-3.0-or-later
// Knit fabric: high roughness, weak specular, a soft wrap (cloth scatters)
// and a grazing-angle sheen applied to all diffuse light, the probe's
// included, so edges lighten as on a real jersey.
SHARED_VARS {
    float facing;
};

void MAIN()
{
    BASE_COLOR = vec4(uBaseColor.rgb * VAR_COLOR.rgb, 1.0);
    METALNESS = 0.0;
    ROUGHNESS = uRoughness;
    SPECULAR_AMOUNT = 0.25;
    vec3 v = normalize(CAMERA_POSITION - VAR_WORLD_POSITION);
    SHARED.facing = max(0.0, dot(normalize(NORMAL), v));
}

void DIRECTIONAL_LIGHT()
{
    vec3 N = normalize(NORMAL);
    float wrapped = clamp((dot(N, TO_LIGHT_DIR) + 0.25) / 1.25, 0.0, 1.0);
    DIFFUSE += BASE_COLOR.rgb * LIGHT_COLOR * SHADOW_CONTRIB * wrapped;
}

void POST_PROCESS()
{
    float edge = pow(1.0 - SHARED.facing, 3.0);
    COLOR_SUM = vec4(DIFFUSE.rgb * (1.0 + uSheen * edge) + SPECULAR + EMISSIVE, DIFFUSE.a);
}
