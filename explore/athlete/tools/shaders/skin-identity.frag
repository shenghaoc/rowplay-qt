// SPDX-License-Identifier: GPL-3.0-or-later
// Control: PrincipledMaterial's own direct-light terms (Qt 6.11.2 Burley
// diffuse, default specular and IBL), written as a shaded CustomMaterial.
// If this matches the baseline pixels, the variants below change only
// what they claim to change.
void MAIN()
{
    BASE_COLOR = vec4(uBaseColor.rgb * VAR_COLOR.rgb, uBaseColor.a * VAR_COLOR.a);
    METALNESS = 0.0;
    ROUGHNESS = uRoughness;
    SPECULAR_AMOUNT = uSpecular;
}

void DIRECTIONAL_LIGHT()
{
    vec3 N = normalize(NORMAL);
    vec3 L = TO_LIGHT_DIR;
    vec3 V = VIEW_VECTOR;
    vec3 H = normalize(V + L);
    float cLdotH = max(0.0, dot(L, H));
    float cNdotV = max(0.0, dot(N, V));
    float cNdotL = max(0.0, dot(N, L));
    float fl = pow(1.0 - cNdotL, 5.0);
    float fv = pow(1.0 - cNdotV, 5.0);
    float fd90 = 0.5 + 2.0 * cLdotH * cLdotH * ROUGHNESS;
    float fd = mix(1.0, fd90, fl) * mix(1.0, fd90, fv);
    DIFFUSE += BASE_COLOR.rgb * (1.0 - METALNESS) * SHADOW_CONTRIB * fd * cNdotL * LIGHT_COLOR;
}
