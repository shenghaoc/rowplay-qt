// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: 2022 The Qt Company Ltd.
// The sky of the SkiErg venue (ADR 0016), which the SkyMaterial of SkiSky.qml
// draws. It is a clear winter sky with a sun and scattered fair-weather
// cloud. Qt renders it into a cube one time for each scheme. Qt shows that
// cube as the background and filters it into the image-based lighting.
//
// The directions are those of Qt: +y is up. The uniforms are the properties
// of SkiSky.qml. The colours are linear. The sky is a function of the
// direction only: it does not move and it has no animation.
//
// The gradient, the sun disc and the glow use the formula and the defaults
// of `ProceduralSkyTextureData` (Qt Quick 3D 6.12,
// `src/helpers/proceduralskytexturedata.cpp`, LicenseRef-Qt-Commercial OR
// GPL-3.0-only). As a port of that formula this file is GPL-3.0-only, as
// `tools/blender/sport_skies.py` is (ADR 0016).

const float PI = 3.14159265359;
const float HALF_PI = PI * 0.5;

// The defaults of ProceduralSkyTextureData.
const float SKY_CURVE = 0.09;
const float SUN_ANGLE_MIN = 1.0;
const float SUN_ANGLE_MAX = 100.0;
const float SUN_CURVE = 0.05;

// The `ease` of ProceduralSkyTextureData for 0 < c < 1, the only case that
// its defaults use.
float ease(float x, float c)
{
    return 1.0 - pow(1.0 - clamp(x, 0.0, 1.0), 1.0 / c);
}

// The lattice hash and the gradient noise of rowing-sky.frag.
uint scramble(uint v)
{
    v ^= v >> 16;
    v *= 0x9E3779B9u;
    v ^= v >> 15;
    v *= 0x7F4A7C15u;
    v ^= v >> 16;
    return v;
}

vec3 gradient(ivec3 cell)
{
    uint h = scramble(uint(cell.x) + scramble(uint(cell.y) + scramble(uint(cell.z))));
    return vec3(float(h & 1023u), float((h >> 10) & 1023u), float((h >> 20) & 1023u)) / 511.5 - 1.0;
}

float gradientNoise(vec3 p)
{
    ivec3 i = ivec3(floor(p));
    vec3 f = fract(p);
    vec3 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float n000 = dot(gradient(i), f);
    float n100 = dot(gradient(i + ivec3(1, 0, 0)), f - vec3(1.0, 0.0, 0.0));
    float n010 = dot(gradient(i + ivec3(0, 1, 0)), f - vec3(0.0, 1.0, 0.0));
    float n110 = dot(gradient(i + ivec3(1, 1, 0)), f - vec3(1.0, 1.0, 0.0));
    float n001 = dot(gradient(i + ivec3(0, 0, 1)), f - vec3(0.0, 0.0, 1.0));
    float n101 = dot(gradient(i + ivec3(1, 0, 1)), f - vec3(1.0, 0.0, 1.0));
    float n011 = dot(gradient(i + ivec3(0, 1, 1)), f - vec3(0.0, 1.0, 1.0));
    float n111 = dot(gradient(i + ivec3(1, 1, 1)), f - vec3(1.0, 1.0, 1.0));
    return mix(mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
               mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y), u.z);
}

// Fractal noise, approximately in [0, 1]. Each of the `octaves` layers has
// `gain` times the weight and 2 times the frequency of the layer before.
float cloudNoise(vec3 p, int octaves, float gain)
{
    float sum = 0.0;
    float weight = 1.0;
    float total = 0.0;
    for (int k = 0; k < octaves; ++k) {
        sum += weight * gradientNoise(p);
        total += weight;
        weight *= gain;
        p = p * 2.0 + vec3(31.7, 17.3, 5.1);
    }
    return 0.5 + sum / total;
}

void MAIN()
{
    vec3 d = normalize(qt_eyeDir);
    vec3 s = normalize(toSun);
    float up = d.y;

    // The gradient from the horizon to the zenith.
    float vAngle = acos(clamp(up, -1.0, 1.0));
    vec3 base = mix(horizon.rgb, zenith.rgb, ease(1.0 - vAngle / HALF_PI, SKY_CURVE));

    // The cloud deck is a plane above the venue. Its coordinates are the
    // horizontal direction divided by the elevation, with a limit at the
    // horizon. Below approximately 13 degrees the clouds thin out into the
    // haze of the horizon.
    vec2 deck = vec2(d.x, -d.z) / (max(up, 0.0) + 0.09);
    float aloft = smoothstep(0.0, 0.22, up);
    float sunAngle = degrees(acos(clamp(dot(s, d), -1.0, 1.0)));
    vec3 q = vec3(deck * 0.9, 7.0);
    q.xy += 0.4 * vec2(gradientNoise(q + vec3(13.5, 7.2, 3.1)),
                       gradientNoise(q + vec3(5.3, 21.7, 9.4)));
    float density = cloudNoise(q, 7, 0.55);
    // Scattered cloud: approximately an eighth of the sky between 3 and 35
    // degrees. The sky overhead and within 30 degrees of the sun stays clear,
    // thus the sun that lights the venue is in view. The clouds are low and
    // few because they also light the scene: this cover changes the light on
    // the snow and the athlete by 1.5 % to 4 % against the clear sky.
    float cover = smoothstep(0.52, 0.66, density) * aloft * smoothstep(30.0, 40.0, sunAngle)
                  * (1.0 - smoothstep(0.4, 0.65, up));
    // The lit side has the colour of the sun; the thick bases are darker.
    vec3 tint = sun.rgb / max(max(sun.r, sun.g), max(sun.b, 1.0e-4));
    vec3 lit = horizon.rgb * tint * (0.95 + 0.1 * max(dot(d, s), 0.0));
    vec3 shade = mix(horizon.rgb, zenith.rgb, 0.35) * 0.92;
    vec3 cloud = mix(lit, shade, smoothstep(0.7, 0.95, density));
    vec3 sky = mix(base, cloud, cover);

    // The sun disc and its glow.
    if (sunAngle < SUN_ANGLE_MIN)
        sky = sun.rgb;
    else if (sunAngle < SUN_ANGLE_MAX)
        sky = mix(sun.rgb, sky, ease((sunAngle - SUN_ANGLE_MIN) / (SUN_ANGLE_MAX - SUN_ANGLE_MIN),
                                     SUN_CURVE));

    // Below the horizon the lighting gets the tone of the snow.
    FRAGCOLOR = vec4(up < 0.0 ? ground.rgb : sky, 1.0);
}
