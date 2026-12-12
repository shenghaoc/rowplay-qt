// SPDX-License-Identifier: GPL-3.0-or-later
// The sky of the rowing venue (ADR 0016), which the SkyMaterial of
// RowingSky.qml draws. It is an overcast cloud deck by day and a clear dusk
// sky at blue hour. Qt renders it into a cube one time for each scheme. Qt
// shows that cube as the background and filters it into the image-based
// lighting. Thus the light comes from the sky on the screen.
//
// The directions are those of Qt: +y is up. The uniforms are the properties
// of RowingSky.qml. The colours are linear. The sky is a function of the
// direction only: it does not move and it has no animation.

// A lattice hash of multiply and xor-shift steps on the cell coordinates.
// The multipliers are odd words from the binary digits of the golden ratio.
uint scramble(uint v)
{
    v ^= v >> 16;
    v *= 0x9E3779B9u;
    v ^= v >> 15;
    v *= 0x7F4A7C15u;
    v ^= v >> 16;
    return v;
}

// One pseudo-random gradient for each lattice cell, components in [-1, 1].
vec3 gradient(ivec3 cell)
{
    uint h = scramble(uint(cell.x) + scramble(uint(cell.y) + scramble(uint(cell.z))));
    return vec3(float(h & 1023u), float((h >> 10) & 1023u), float((h >> 20) & 1023u)) / 511.5 - 1.0;
}

// Gradient noise with a quintic fade, approximately in [-1, 1].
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
    return 0.5 + cloudContrast * sum / total;
}

void MAIN()
{
    vec3 d = normalize(qt_eyeDir);
    float up = d.y;
    // The cloud deck is a plane above the venue. Its coordinates are the
    // horizontal direction divided by the elevation, with a limit at the
    // horizon.
    vec2 deck = vec2(d.x, -d.z) / (max(up, 0.0) + 0.09);
    // 1 in the direction of the key light, 0 opposite to it.
    float toward = 0.5 + 0.5 * dot(normalize(d.xz + vec2(1.0e-6)), normalize(keyOffset.xz));
    // Below approximately 13 degrees the clouds change into haze.
    float aloft = smoothstep(0.0, 0.22, up);

    vec3 sky;
    if (dusk < 0.5) {
        vec3 base = mix(horizon.rgb, zenith.rgb, smoothstep(0.0, 1.0, up));
        // Stratocumulus: the thick bases are darker, the thin parts lighter.
        vec3 q = vec3(deck * 1.1, 3.0);
        q.xy += 0.35 * vec2(gradientNoise(q + vec3(13.5, 7.2, 3.1)),
                            gradientNoise(q + vec3(5.3, 21.7, 9.4)));
        float fine = cloudNoise(q, 8, 0.58);
        float broad = cloudNoise(vec3(deck * 0.28, 54.5), 3, 0.5);
        float cover = smoothstep(0.34, 0.66, fine + (broad - 0.5) * 0.6);
        vec3 clouds = mix(base * cloudThin, base * cloudThick, cover);
        // A wide bright area where the sun is behind the deck.
        clouds = mix(clouds, base * 1.25, 0.18 * pow(toward, 6.0));
        sky = mix(base, clouds, aloft);
    } else {
        float away = (1.0 - toward) * (1.0 - toward);
        vec3 base = mix(horizon.rgb, zenith.rgb, smoothstep(0.0, 0.85, up));
        // The afterglow, low and in the direction of the key light.
        base = mix(base, afterglow.rgb, 0.85 * pow(toward, 3.0) * (1.0 - smoothstep(0.0, 0.32, up)));
        // The belt of Venus, and the shadow of the earth below it, opposite.
        float belt = smoothstep(0.05, 0.16, up) * (1.0 - smoothstep(0.2, 0.42, up)) * away;
        base = mix(base, beltOfVenus.rgb, 0.55 * belt);
        base = mix(base, earthShadow.rgb, 0.6 * (1.0 - smoothstep(0.0, 0.07, up)) * away);
        // Thin high cloud in streaks: warm near the key light, slate opposite.
        vec3 q = vec3(deck * vec2(0.55, 1.9) * 0.9, 11.0);
        q.xy += 0.25 * vec2(gradientNoise(q + vec3(13.5, 7.2, 3.1)),
                            gradientNoise(q + vec3(5.3, 21.7, 9.4)));
        float cover = 0.85 * smoothstep(0.52, 0.74, cloudNoise(q, 7, 0.62));
        vec3 clouds = mix(base, mix(cloudShade.rgb, cloudLit.rgb, toward), cover);
        sky = mix(base, clouds, aloft);
    }
    // Below the horizon the lighting gets the tone of the water and the land.
    vec3 below = mix(ground.rgb, horizon.rgb, smoothstep(-1.0, 0.0, up));
    FRAGCOLOR = vec4(mix(below, sky, smoothstep(-0.02, 0.01, up)) * radiance, 1.0);
}
