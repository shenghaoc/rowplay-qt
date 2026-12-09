// SPDX-License-Identifier: GPL-3.0-or-later
// The water's surface (RowingWater.qml, ADR 0016), with the player's and the
// rival's cockpits left open: a real single's floor lies under the
// waterline, so the water must not cover it.
//
// Without a mirror image (`mirrorOn` false, the Low tier) Qt shades it like
// the PrincipledMaterial it replaces. With one, it is a dark body under what
// the water reflects: `mirrorTexture` is the scene drawn from the camera
// mirrored in the water plane (ReplayScene.qml's second view), and Fresnel's
// law shares the light between the two. Seen steeply the water shows its
// body, toward the horizon it shows the banks and the sky.
//
// The uniforms are RowingWater.qml's properties; colours arrive linear.

// The hull's half-width at station z and height y in its own frame, inset
// by `inset`: the section law the shell carries (shell.py `hull_sections`,
// RowingHullSections). The half-beam at the sheer is a polynomial in the
// span's normalised station; under the water the section is a superellipse
// to the keel, over it the flare to the sheer; the inset narrows it and
// raises its bottom. rowing_shell::HullSections::half_width is the same law.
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

// Whether a point of the surface lies inside a cockpit's opening, given the
// hull frame's origin and its x (athlete's right), y (up) and z (stern)
// axes: in the hull's own frame, so the bob, roll and pitch of the boat
// move the opening with the hull, and the cut follows the hull's section
// at the height the water meets it, half the skin inside its outer face.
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

    // Qt's normal map: the tangent-space normal, its slope scaled by the
    // strength, into the surface's frame.
    vec3 n = texture(normalTexture, UV0 * tiling).xyz * 2.0 - 1.0;
    n.xy *= normalStrength;
    NORMAL = normalize(mat3(TANGENT, BINORMAL, NORMAL) * n);
    ROUGHNESS = roughness;

    if (!mirrorOn) {
        BASE_COLOR = waterColor;
        METALNESS = metalness;
        SPECULAR_AMOUNT = specularAmount;
    } else {
        // For a point on the water, the mirrored camera's image is the main
        // view's upside down: the same column and the opposite row. The
        // mirror view's texture has its first row at the top with every
        // graphics API, and this fragment's row counts from the bottom where
        // the framebuffer's y points up (OpenGL). The waves push the sample
        // sideways.
        vec2 at = FRAGCOORD.xy / viewSize;
        float row = FRAMEBUFFER_Y_UP > 0.0 ? at.y : 1.0 - at.y;
        vec2 uv = vec2(at.x, row) + n.xy * ripple;
        vec3 image = texture(mirrorTexture, clamp(uv, vec2(0.002), vec2(0.998))).rgb;
        // The mirror view writes sRGB with Qt's approximation of the curve
        // (TonemapModeLinear, tonemapping.glsllib); this is that curve's
        // inverse, so the main view tonemaps the reflected light once.
        image = image * (image * (image * 0.305306011 + 0.682171111) + 0.012522878);

        float facing = clamp(dot(NORMAL, VIEW_VECTOR), 0.0, 1.0);
        float fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
        // Light reflected at the surface does not also enter the water.
        BASE_COLOR = vec4(waterColor.rgb * (1.0 - fresnel), 1.0);
        EMISSIVE_COLOR = image * fresnel * mirrorStrength;
        METALNESS = 0.0;
        SPECULAR_AMOUNT = 0.12;
    }
}
