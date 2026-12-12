// SPDX-License-Identifier: GPL-3.0-or-later
// The surface of the water (RowingWater.qml, ADR 0016). The cockpits of the
// player and the rival stay open, because the floor of a single is below
// the waterline.
//
// Without a mirror image (`mirrorOn` false, the Low tier), Qt shades the
// surface as a PrincipledMaterial. With a mirror image, the surface is a
// dark body below the reflection. `mirrorTexture` is the scene from the
// camera mirrored in the water plane (the second view of ReplayScene.qml).
// The Fresnel law divides the light between the body and the reflection.
//
// The uniforms are the properties of RowingWater.qml. The colours are linear.

// Returns the half-width of the hull at station z and height y in the hull
// frame, made narrower by `inset`. This is the section law of the shell
// (shell.py `hull_sections`, RowingHullSections), the same law as
// rowing_shell::HullSections::half_width. The half-beam at the sheer is a
// polynomial in the normalised station. Below the water the section is a
// superellipse to the keel. Above the water it is the flare to the sheer.
// The inset makes the section narrower and lifts its bottom.
float hullHalfWidth(float z, float y, float inset)
{
    float u = (2.0 * z - hullSpan.x - hullSpan.y) / (hullSpan.y - hullSpan.x);
    float beam = hullBeamLow.x
        + u * (hullBeamLow.y + u * (hullBeamLow.z + u * (hullBeamLow.w + u * (hullBeamHigh.x + u * hullBeamHigh.y))));
    float share = hullBelow.x;
    if (y <= 0.0) {
        float depth = hullBelow.y - inset;
        if (depth <= 0.0 || -y >= depth)
            return 0.0;
        float fullness = hullBelow.z;
        return max(beam * share - inset, 0.0) * pow(max(1.0 - pow(-y / depth, fullness), 0.0), 1.0 / fullness);
    }
    float t = min(y / hullAbove.x, 1.0);
    return max(beam * (share + (1.0 - share) * pow(t, hullAbove.y)) - inset, 0.0);
}

// Returns true if a point of the surface is in the opening of a cockpit.
// The inputs are the origin of the hull frame and its x (right of the
// athlete), y (up) and z (stern) axes. The test is in the hull frame, thus
// the opening moves with the bob, roll and pitch of the boat. The cut
// follows the hull section at the height of the water, half the skin
// thickness inside the outer face.
bool insideCockpit(vec3 at, vec3 origin, vec3 axisX, vec3 axisY, vec3 axisZ)
{
    vec3 p = at - origin;
    float x = dot(p, axisX);
    float y = dot(p, axisY);
    float z = dot(p, axisZ);
    return z > hullSpan.x && z < hullSpan.y && abs(x) < hullHalfWidth(z, y, 0.5 * hullBelow.w);
}

void MAIN()
{
    if (cockpitOpen && insideCockpit(VAR_WORLD_POSITION, cockpitOrigin, cockpitAxisX, cockpitAxisY, cockpitAxisZ))
        discard;
    if (rivalOpen && insideCockpit(VAR_WORLD_POSITION, rivalOrigin, rivalAxisX, rivalAxisY, rivalAxisZ))
        discard;

    // The normal map of Qt: the tangent-space normal, with its slope
    // multiplied by the strength, in the frame of the surface.
    vec3 n = texture(normalTexture, UV0 * tiling).xyz * 2.0 - 1.0;
    n.xy *= normalStrength;
    NORMAL = normalize(mat3(TANGENT, BINORMAL, NORMAL) * n);
    ROUGHNESS = roughness;

    if (!mirrorOn) {
        BASE_COLOR = waterColor;
        METALNESS = metalness;
        SPECULAR_AMOUNT = specularAmount;
    } else {
        // For a point on the water, the image of the mirrored camera is the
        // main view upside down: the same column and the opposite row. The
        // first row of the mirror texture is at the top with each graphics
        // API. The row of this fragment counts from the bottom where the y
        // of the framebuffer points up (OpenGL). The waves move the sample
        // to the side.
        vec2 at = FRAGCOORD.xy / viewSize;
        float row = FRAMEBUFFER_Y_UP > 0.0 ? at.y : 1.0 - at.y;
        vec2 uv = vec2(at.x, row) + n.xy * ripple;
        vec3 image = texture(mirrorTexture, clamp(uv, vec2(0.002), vec2(0.998))).rgb;
        // The mirror view writes sRGB with the curve approximation of Qt
        // (TonemapModeLinear, tonemapping.glsllib). This is the inverse of
        // that curve, thus the main view tonemaps the reflected light one
        // time only.
        image = image * (image * (image * 0.305306011 + 0.682171111) + 0.012522878);

        float facing = clamp(dot(NORMAL, VIEW_VECTOR), 0.0, 1.0);
        float fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
        // The light that the surface reflects does not go into the water.
        BASE_COLOR = vec4(waterColor.rgb * (1.0 - fresnel), 1.0);
        EMISSIVE_COLOR = image * fresnel * mirrorStrength;
        METALNESS = 0.0;
        SPECULAR_AMOUNT = 0.12;
    }
}
