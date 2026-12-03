// SPDX-License-Identifier: GPL-3.0-or-later
// Skin without subsurface scattering in the renderer: a per-channel wrap
// term softens the terminator, red more than blue, and the shadow
// penumbra lets more red through. The specular lobe is weaker (skin's
// reflectance is lower than the 4 % default) and widened where the normal
// changes fast (specular anti-aliasing), which removes the "wet" streaks
// that small anatomical relief makes at a mid roughness.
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
    float ndl = dot(N, TO_LIGHT_DIR);
    vec3 wrapped = clamp((vec3(ndl) + uWrap) / (vec3(1.0) + uWrap), 0.0, 1.0);
    vec3 shadow = pow(vec3(clamp(SHADOW_CONTRIB, 0.0, 1.0)), uBleed);
    DIFFUSE += BASE_COLOR.rgb * LIGHT_COLOR * wrapped * shadow;
}
