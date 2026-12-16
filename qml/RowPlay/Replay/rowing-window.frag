// SPDX-License-Identifier: GPL-3.0-or-later
// Interior mapping: the view ray goes through the pane into a box, and the
// shader colours the wall, the floor or the ceiling that it meets (J. van
// Dongen, "Interior Mapping", CGI 2008). The boxes are cells of the texture
// coordinates, thus a window has one or more rooms. Qt lights the pane itself,
// thus the sky reflects in the glass.
VARYING vec2 paneAt;

float paneRandom(vec2 cell, float salt)
{
    return fract(sin(dot(cell, vec2(12.9898, 78.233)) + salt) * 43758.5453);
}

void MAIN()
{
    vec3 normal = normalize(NORMAL);
    vec3 view = normalize(VAR_WORLD_POSITION - CAMERA_POSITION);
    // The axes of the pane. Each wall is vertical, thus v is the world y and
    // u is level.
    vec3 up = vec3(0.0, 1.0, 0.0);
    vec3 along = normalize(cross(up, normal));
    vec3 ray = vec3(dot(view, along), view.y, max(-dot(view, normal), 0.02));

    vec2 cell = floor(paneAt / room.xy);
    vec3 from = vec3(paneAt - cell * room.xy, 0.0);
    vec3 ahead = vec3(greaterThan(ray, vec3(0.0)));
    vec3 far = vec3(ahead.xy * room.xy, room.z);
    // The offset has the sign of the wall that the ray goes toward, thus a
    // ray along a wall leaves the room far ahead, never behind the pane.
    vec3 t = (far - from) / (ray + (ahead * 2.0 - 1.0) * 1.0e-5);
    float hit = min(t.x, min(t.y, t.z));
    vec3 at = from + ray * hit;

    // Plaster walls in a few colours, a timber floor and a white ceiling.
    float kind = paneRandom(cell, 0.0);
    vec3 wall = mix(vec3(0.62, 0.58, 0.50), vec3(0.42, 0.50, 0.53), step(0.6, kind));
    vec3 colour = wall;
    float lamp = 0.0;
    if (hit == t.y) {
        colour = ray.y > 0.0 ? vec3(0.75) : vec3(0.30, 0.20, 0.12);
        // Two strip lights along the room.
        float strip = min(abs(at.x - room.x * 0.3), abs(at.x - room.x * 0.7));
        lamp = ray.y > 0.0 ? (1.0 - smoothstep(0.06, 0.10, strip)) * step(0.5, at.z) * step(at.z, room.z - 0.5) : 0.0;
    } else if (hit == t.z) {
        // Cupboards along the back wall, and a picture or a board over them.
        float board = step(abs(at.x - room.x * (0.3 + 0.4 * kind)), 0.55) * step(abs(at.y - 1.65), 0.38);
        colour = mix(wall, vec3(0.10, 0.16, 0.22), board);
        colour = mix(colour, vec3(0.24, 0.17, 0.11), step(at.y, 0.9));
    }
    // The corners are darker, and daylight falls off with the depth.
    vec3 gap = min(at, room - at);
    float corner = hit == t.x ? min(gap.y, gap.z) : hit == t.y ? min(gap.x, gap.z) : min(gap.x, gap.y);
    colour *= mix(0.55, 1.0, smoothstep(0.0, 0.6, corner));
    float depth = at.z / room.z;

    // At blue hour the light is on in three rooms of four.
    float on = step(paneRandom(cell, 3.7), 0.75);
    vec3 lit = lamps * on * mix(1.0, 0.6, depth) * (colour * 1.1 + lamp * 1.5);
    vec3 day = vec3(daylight) * mix(1.0, 0.25, depth) * colour;

    float facing = clamp(-dot(view, normal), 0.0, 1.0);
    float through = 1.0 - (0.04 + 0.96 * pow(1.0 - facing, 5.0));
    EMISSIVE_COLOR = (lit + day) * through * 0.85;
    BASE_COLOR = vec4(0.012, 0.016, 0.017, 1.0);
    METALNESS = 0.0;
    ROUGHNESS = 0.06;
    SPECULAR_AMOUNT = 1.0;
}
