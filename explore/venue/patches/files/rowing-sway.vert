// SPDX-License-Identifier: GPL-3.0-or-later
// Wind sway for the instanced plants (exploration, explore/venue): each plant
// bends about its base, more toward the top, in a world-space wind that gusts;
// each instance's phase comes from where it stands, and the leaves flutter
// along their normals. The plants are turned about +Y and scaled uniformly
// (the instance contract), so the wind's world direction maps into model
// space through the transposed upper 3x3.
//
// Uniforms are the material's properties: windTime (s), bendAmount (1/m),
// flutterAmount (m), flutterFloor (m), bladePhase (0 for trees, 1 for reeds).

void MAIN()
{
    vec3 origin = INSTANCE_MODEL_MATRIX[3].xyz;
    float phase = dot(origin.xz, vec2(0.173, 0.291));
    float h = max(VERTEX.y, 0.0);
    // Per blade, not per clump, for reeds: their blades fan out from one origin.
    phase += bladePhase * dot(VERTEX.xz, vec2(2.3, 1.7));
    mat3 m = mat3(INSTANCE_MODEL_MATRIX);
    vec3 along = normalize(transpose(m) * vec3(0.94, 0.0, 0.34));
    vec3 across = normalize(transpose(m) * vec3(-0.34, 0.0, 0.94));
    float t = windTime;
    float gust = 0.55 + 0.45 * sin(t * 0.37 + phase * 0.21) * sin(t * 0.23 + 1.3);
    float sway = (0.45 + 0.55 * sin(t * 1.21 + phase)) * gust;
    float side = 0.35 * sin(t * 0.97 + phase * 1.63) * gust;
    float bend = bendAmount * h * h;
    VERTEX += (along * sway + across * side) * bend;
    float lift = smoothstep(flutterFloor, flutterFloor + 2.0, h);
    VERTEX += NORMAL * flutterAmount * lift * gust
        * sin(t * 4.7 + dot(VERTEX, vec3(1.9, 2.7, 1.3)) + phase);
}
