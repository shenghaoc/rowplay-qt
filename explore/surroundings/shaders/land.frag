// SPDX-License-Identifier: GPL-3.0-or-later
// Exploration E7: the land material as RowingEnvironment's PrincipledMaterial
// (vertex colour x scheme tint, rough, low specular) plus a wet band that
// darkens and glosses the bank within `band` metres above the waterline, and
// a faint pale lip at it. Per pixel, so it does not depend on the terrain's
// vertex spacing (metres between vertices at the shore).
//
// Qt 6.11's shaded CustomMaterial multiplies BASE_COLOR by the mesh's vertex
// colour itself, after MAIN (measured in captures/e7-diag: BASE_COLOR = white
// renders exactly like PrincipledMaterial with vertexColorsEnabled, and
// multiplying VAR_COLOR in again squared it). The documentation does not say
// so. This shader therefore leaves the vertex colour to Qt.
VARYING vec3 vWorld;

void MAIN()
{
    float h = vWorld.y;
    float on = band > 0.03 ? 1.0 : 0.0;
    float wet = on * (1.0 - smoothstep(0.03, max(band, 0.031), h));
    float lip = on * (1.0 - smoothstep(0.0, 0.05, abs(h - 0.035)));
    // mode (diagnosis): 0 and 1 tint, 3 white (both then times Qt's vertex colour)
    vec3 c = mode == 3 ? vec3(1.0) : tint.rgb;
    c *= mix(1.0, 0.58, wet);
    // The lip is a pale silt colour whatever the grass colour: divide out the
    // vertex colour Qt multiplies in afterwards.
    vec3 silt = vec3(0.62, 0.64, 0.60) / max(VAR_COLOR.rgb, vec3(0.05));
    c = mix(c, silt, lip * 0.35);
    BASE_COLOR = vec4(c, 1.0);
    ROUGHNESS = mix(0.95, 0.45, wet);
    METALNESS = 0.0;
    SPECULAR_AMOUNT = mix(0.2, 0.45, wet);
}
