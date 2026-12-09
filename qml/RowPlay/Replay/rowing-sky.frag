// SPDX-License-Identifier: GPL-3.0-or-later
// The rowing venue's sky (ADR 0016), drawn by RowingSky.qml's SkyMaterial:
// an overcast cloud deck by day and a clearing dusk sky at blue hour. Qt
// renders it into a cube once per scheme, shows that cube as the background
// and filters it into the scene's image-based lighting, so the light always
// comes from the sky that is on screen.
//
// Directions are Qt's: +y is up. The uniforms are RowingSky.qml's properties;
// colours arrive linear. Everything is a function of the direction alone:
// the sky is fixed in the world and never animates.

// A lattice hash: multiply and xor-shift rounds over the cell's coordinates.
// The multipliers are odd words of the golden ratio's binary expansion.
uint scramble(uint v)
{
    v ^= v >> 16;
    v *= 0x9E3779B9u;
    v ^= v >> 15;
    v *= 0x7F4A7C15u;
    v ^= v >> 16;
    return v;
}

// One pseudo-random gradient per lattice cell, components in [-1, 1].
vec3 gradient(ivec3 cell)
{
    uint h = scramble(uint(cell.x) + scramble(uint(cell.y) + scramble(uint(cell.z))));
    return vec3(float(h & 1023u), float((h >> 10) & 1023u), float((h >> 20) & 1023u)) / 511.5 - 1.0;
}

// Gradient noise, about [-1, 1], with a quintic fade.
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

// Fractal noise in about [0, 1]: `octaves` layers, each `gain` times the
// one before and twice as fine.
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
    return 0.5 + cloudContrast * sum / total;
}

void MAIN()
{
    vec3 d = normalize(qt_eyeDir);
    float up = d.y;
    // The cloud deck is a plane overhead: its coordinates are the horizontal
    // direction over the elevation, bounded where the deck meets the horizon.
    vec2 deck = vec2(d.x, -d.z) / (max(up, 0.0) + 0.09);
    // 1 toward the key light's bearing, 0 away from it.
    float toward = 0.5 + 0.5 * dot(normalize(d.xz + vec2(1.0e-6)), normalize(keyOffset.xz));
    // Clouds dissolve into haze below about 13 degrees.
    float aloft = smoothstep(0.0, 0.22, up);

    vec3 sky;
    if (dusk < 0.5) {
        vec3 base = mix(horizon.rgb, zenith.rgb, smoothstep(0.0, 1.0, up));
        // Stratocumulus: the thick bases are darker, the thin parts brighter.
        vec3 q = vec3(deck * 1.1, 3.0);
        q.xy += 0.35 * vec2(gradientNoise(q + vec3(13.5, 7.2, 3.1)),
                            gradientNoise(q + vec3(5.3, 21.7, 9.4)));
        float fine = cloudNoise(q, 8, 0.58);
        float broad = cloudNoise(vec3(deck * 0.28, 54.5), 3, 0.5);
        float cover = smoothstep(0.34, 0.66, fine + (broad - 0.5) * 0.6);
        vec3 clouds = mix(base * cloudThin, base * cloudThick, cover);
        // A broad brightening where the sun sits behind the deck.
        clouds = mix(clouds, base * 1.25, 0.18 * pow(toward, 6.0));
        sky = mix(base, clouds, aloft);
    } else {
        float away = (1.0 - toward) * (1.0 - toward);
        vec3 base = mix(horizon.rgb, zenith.rgb, smoothstep(0.0, 0.85, up));
        // The afterglow, low and toward the key light.
        base = mix(base, afterglow.rgb, 0.85 * pow(toward, 3.0) * (1.0 - smoothstep(0.0, 0.32, up)));
        // The belt of Venus and the earth's shadow under it, opposite.
        float belt = smoothstep(0.05, 0.16, up) * (1.0 - smoothstep(0.2, 0.42, up)) * away;
        base = mix(base, beltOfVenus.rgb, 0.55 * belt);
        base = mix(base, earthShadow.rgb, 0.6 * (1.0 - smoothstep(0.0, 0.07, up)) * away);
        // Sparse high cloud in streaks: lit warm toward the key, slate away.
        vec3 q = vec3(deck * vec2(0.55, 1.9) * 0.9, 11.0);
        q.xy += 0.25 * vec2(gradientNoise(q + vec3(13.5, 7.2, 3.1)),
                            gradientNoise(q + vec3(5.3, 21.7, 9.4)));
        float cover = 0.85 * smoothstep(0.52, 0.74, cloudNoise(q, 7, 0.62));
        vec3 clouds = mix(base, mix(cloudShade.rgb, cloudLit.rgb, toward), cover);
        sky = mix(base, clouds, aloft);
    }
    // Below the horizon the lighting sees the water and the land's tone.
    vec3 below = mix(ground.rgb, horizon.rgb, smoothstep(-1.0, 0.0, up));
    FRAGCOLOR = vec4(mix(below, sky, smoothstep(-0.02, 0.01, up)) * radiance, 1.0);
}
