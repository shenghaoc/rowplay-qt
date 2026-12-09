// SPDX-License-Identifier: GPL-3.0-or-later
// Exploration E9: water with a planar reflection (patches/planar.py).
// The committed water is PrincipledMaterial (metalness 0.15, roughness 0.32,
// specular 0.65, the 8 m normal tile, which reflects only the IBL probe).
// Here the reflection comes from a mirrored-camera View3D rendered at
// `scaleFactor` of the main view's size, sampled in screen space and
// mirrored vertically, distorted by the same normal tile and weighted by
// Schlick Fresnel (F0 = 0.02, water). Specular is kept low so the probe's
// blurred sky does not add on top of the planar reflection.

void MAIN()
{
    // The 6000 m #Rectangle: UV0 spans it once; the committed tile is 8 m.
    vec2 uv = UV0 * 750.0;
    vec3 n = texture(normalTex, uv).rgb * 2.0 - 1.0;
    n.xy *= normalStrength;
    // The plane is rotated -90 degrees about X: local +X is world +X, local
    // +Y is world -Z, the normal is world +Y.
    vec3 N = normalize(vec3(n.x, max(n.z, 0.2), -n.y));
    NORMAL = N;

    vec2 size = vec2(textureSize(reflection, 0)) / scaleFactor;
    vec2 s = FRAGCOORD.xy / size;
    vec2 r = vec2(s.x, flipV ? s.y : 1.0 - s.y) + n.xy * distort;
    vec3 mirrored = texture(reflection, clamp(r, vec2(0.001), vec2(0.999))).rgb;

    float cosT = clamp(dot(N, VIEW_VECTOR), 0.0, 1.0);
    float fresnel = 0.02 + 0.98 * pow(1.0 - cosT, 5.0);

    // conserve: light reflected at the surface does not also enter the
    // water, so the body colour is weighted by (1 - F); near water, seen
    // more steeply, then shows more body colour and less sky.
    BASE_COLOR = vec4(conserve ? tint.rgb * (1.0 - fresnel) : tint.rgb, 1.0);
    EMISSIVE_COLOR = mirrored * fresnel * strength;
    METALNESS = 0.0;
    ROUGHNESS = roughnessValue;
    SPECULAR_AMOUNT = 0.12;
}
