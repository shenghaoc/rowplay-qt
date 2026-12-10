// SPDX-License-Identifier: GPL-3.0-or-later
// The water's surface, shaded by Qt like the PrincipledMaterial it replaces
// (RowingWater.qml), with the player's and the rival's cockpits left open: a
// real single's floor lies under the waterline, so the water must not cover
// it.

// Whether a point of the surface lies inside a cockpit's opening, given the
// hull frame's origin and its x (athlete's right) and z (stern) axes.
bool insideCockpit(vec3 at, vec3 origin, vec3 axisX, vec3 axisZ)
{
    vec3 p = at - origin;
    float x = dot(p, axisX);
    float z = dot(p, axisZ);
    float half_width = cockpitWidth.x + cockpitWidth.y * z + cockpitWidth.z * z * z;
    return z > cockpitSpan.x && z < cockpitSpan.y && abs(x) < half_width;
}

void MAIN()
{
    if (cockpitOpen && insideCockpit(VAR_WORLD_POSITION, cockpitOrigin, cockpitAxisX, cockpitAxisZ))
        discard;
    if (rivalOpen && insideCockpit(VAR_WORLD_POSITION, rivalOrigin, rivalAxisX, rivalAxisZ))
        discard;

    // Qt's normal map: the tangent-space normal, its slope scaled by the
    // strength, into the surface's frame.
    vec3 n = texture(normalTexture, UV0 * tiling).xyz * 2.0 - 1.0;
    n.xy *= normalStrength;
    NORMAL = normalize(mat3(TANGENT, BINORMAL, NORMAL) * n);

    BASE_COLOR = waterColor;
    METALNESS = metalness;
    ROUGHNESS = roughness;
    SPECULAR_AMOUNT = specularAmount;
}
