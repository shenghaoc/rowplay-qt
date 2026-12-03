// SPDX-License-Identifier: GPL-3.0-or-later
// Qt's own Burley diffuse (as PrincipledMaterial draws it), plus a
// colour-weighted scatter term in the terminator band only: the light that
// a wrap term would add, mostly in red. Form and luminance stay close to
// the baseline; the terminator and the penumbra warm. Specular as in
// skin-wrap.frag (amount, anti-aliased lobe).
void MAIN()
{
    BASE_COLOR = vec4(uBaseColor.rgb * VAR_COLOR.rgb, 1.0);
    METALNESS = 0.0;
    vec3 n = normalize(NORMAL);
    vec3 dndx = dFdx(n);
    vec3 dndy = dFdy(n);
    float variance = 0.25 * (dot(dndx, dndx) + dot(dndy, dndy));
    float r2 = uRoughness * uRoughness;
    ROUGHNESS = sqrt(clamp(r2 + min(2.0 * variance, 0.18), 0.0, 1.0));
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
    float ndl = dot(N, L);
    float cNdotL = max(0.0, ndl);
    float fd90 = 0.5 + 2.0 * cLdotH * cLdotH * uRoughness;
    float fd = mix(1.0, fd90, pow(1.0 - cNdotL, 5.0)) * mix(1.0, fd90, pow(1.0 - cNdotV, 5.0));
    float shadow = clamp(SHADOW_CONTRIB, 0.0, 1.0);
    float band = clamp((ndl + uWrap) / (1.0 + uWrap), 0.0, 1.0) - cNdotL;
    vec3 bleed = pow(vec3(shadow), uBleed);
    DIFFUSE += BASE_COLOR.rgb * LIGHT_COLOR * (fd * cNdotL * shadow + uScatter * band * bleed
                                               + uScatter * (bleed - vec3(shadow)) * cNdotL);
}
