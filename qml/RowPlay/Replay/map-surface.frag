// SPDX-License-Identifier: GPL-3.0-or-later
// The one shader of the CC0 material maps (MapMaterial.qml, ADR 0028). Each
// surface that samples a map of assets/replay/materials/ uses this file,
// thus the decode of the maps is in one place.
//
// MAIN gives Qt the base colour, the roughness and the normal. Qt then
// lights the surface as it lights a PrincipledMaterial: the same lights,
// light probe, shadows and fog.
//
// The uniforms are the properties of MapMaterial.qml. The colours are
// linear.

// Qt loads a KTX map as linear data, thus the shader decodes the sRGB
// values of the colour map (IEC 61966-2-1).
// map-surface.vert gives the position and the normal in the space of the
// mesh.
VARYING vec3 mapMeshPosition;
VARYING vec3 mapMeshNormal;
VARYING vec2 mapMeshUv;

vec3 mapSrgbToLinear(vec3 c)
{
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

// The normal map has x in alpha and y in green (BC3). The result is the
// slope in the two axes of the map.
vec2 mapSlope(sampler2D map, vec2 uv)
{
    return texture(map, uv).ag * 2.0 - 1.0;
}

void MAIN()
{
    // The name VAR_COLOR makes Qt bind the colours of the mesh. Qt multiplies
    // them into BASE_COLOR after MAIN. The shader names it one time only
    // (docs/qt-bridges-notes.md).
    vec4 mesh = VAR_COLOR;
    // The wet band is at the water plane (y = 0). `wetHeight` 0 gives none.
    float wet = wetHeight > 0.0 ? 1.0 - smoothstep(0.0, wetHeight, VAR_WORLD_POSITION.y) : 0.0;
    vec3 albedo = vec3(1.0);
    float roughness = dryRoughness;
    if (detail > 0.0) {
        // The maps lie on the ground plane. One tile is `tileSize` metres.
        // The tangent is +x and the bitangent is +z, the axes of `uv`.
        vec2 uv = VAR_WORLD_POSITION.xz / tileSize;
        vec3 tangent = vec3(1.0, 0.0, 0.0);
        vec3 bitangent = vec3(0.0, 0.0, 1.0);
        if (meshMapping > 0.0) {
            // A part that moves: the maps lie on the plane of the mesh that
            // faces the surface most, thus they move with the part.
            vec3 at = mapMeshPosition / tileSize;
            vec3 facing = abs(mapMeshNormal);
            if (facing.x >= facing.y && facing.x >= facing.z) {
                uv = at.zy;
                tangent = vec3(0.0, 0.0, 1.0);
                bitangent = vec3(0.0, 1.0, 0.0);
            } else if (facing.y >= facing.z) {
                uv = at.xz;
            } else {
                uv = at.xy;
                bitangent = vec3(0.0, 1.0, 0.0);
            }
            mat3 turn = mat3(MODEL_MATRIX);
            tangent = normalize(turn * tangent);
            bitangent = normalize(turn * bitangent);
        } else if (uvMapping > 0.0) {
            // A building: the mesh has texture coordinates in metres. Their
            // axes come from the screen derivatives, thus the mesh needs no
            // tangents. `side` corrects the sign where the screen y points
            // down.
            uv = mapMeshUv / tileSize;
            vec3 px = dFdx(VAR_WORLD_POSITION);
            vec3 py = dFdy(VAR_WORLD_POSITION);
            vec2 ux = dFdx(uv);
            vec2 uy = dFdy(uv);
            vec3 cx = cross(NORMAL, px);
            vec3 cy = cross(py, NORMAL);
            float side = dot(px, cy) < 0.0 ? -1.0 : 1.0;
            tangent = side * (cy * ux.x + cx * uy.x);
            bitangent = side * (cy * ux.y + cx * uy.y);
            float size = max(dot(tangent, tangent), dot(bitangent, bitangent));
            float scale = size > 0.0 ? inversesqrt(size) : 0.0;
            tangent *= scale;
            bitangent *= scale;
        }
        // Far ground keeps a part of the detail, thus it does not sparkle.
        float near = 1.0 - smoothstep(nearDistance, farDistance,
                                      distance(CAMERA_POSITION, VAR_WORLD_POSITION));
        float amount = detail * mix(farDetail, 1.0, near);
        // The colour map divided by its mean changes the detail and keeps
        // the colour of the mesh. A second sample at a larger scale hides
        // the repeat of the tile.
        vec3 ratio = vec3(1.0);
        if (colorDetail > 0.0) {
            vec3 fine = mapSrgbToLinear(texture(colorMapInput, uv).rgb) / colorMean;
            vec3 broad = vec3(1.0);
            if (broadMix > 0.0) {
                vec2 wide = mat2(0.8, 0.6, -0.6, 0.8) * uv * 0.173;
                broad = mapSrgbToLinear(texture(colorMapInput, wide).rgb) / colorMean;
            }
            ratio = clamp(fine * mix(vec3(1.0), broad, broadMix), 0.45, 1.7);
            // With `hueOnGreen`, only the green of the mesh gets the hue of
            // the map. Sand and earth get its grain.
            float green = clamp((mesh.g - max(mesh.r, mesh.b)) * 12.0, 0.0, 1.0);
            float grain = dot(ratio, vec3(0.2126, 0.7152, 0.0722));
            ratio = mix(vec3(grain), ratio, max(green, 1.0 - hueOnGreen));
            if (patches > 0.0) {
                // The colour map at 1/29 and 1/83 of its scale: each tuft of
                // the map is a patch of the lawn. Two turns hide the tile.
                vec2 turned = mat2(0.6, 0.8, -0.8, 0.6) * uv;
                float patch1 = texture(colorMapInput, turned * 0.034).g;
                float patch2 = texture(colorMapInput, uv * 0.012).g;
                float dry = smoothstep(0.30, 0.56, 0.55 * patch1 + 0.45 * patch2);
                ratio *= mix(vec3(1.0), mix(vec3(0.74, 0.86, 0.78), vec3(1.26, 1.10, 1.0), dry), patches * green);
            }
        }
        // Red is occlusion and green is roughness.
        vec3 orm = texture(ormMap, uv).rgb;
        // The occlusion divided by its mean keeps the brightness of the
        // surface, thus a surface with maps joins one without.
        float shade = mix(1.0, min(orm.r / occlusionMean, 1.25), occlusion);
        vec2 slope = mapSlope(normalMap, uv) * bump;
        if (soil > 0.0) {
            // The green of the mesh is turf. Below it, the second set gives
            // the earth. The tufts of the grass map make the edge ragged.
            float turf = clamp((mesh.g - max(mesh.r, mesh.b)) / max(mesh.g, 0.001) * 5.0, 0.0, 1.0);
            float tuft = dot(ratio, vec3(0.2126, 0.7152, 0.0722)) * shade;
            float bare = 1.0 - smoothstep(0.30, 0.55, turf + 0.22 * (tuft - 1.0));
            vec2 at = VAR_WORLD_POSITION.xz / soilTile;
            vec3 earth = mapSrgbToLinear(texture(soilColorMap, at).rgb) / soilColorMean;
            ratio = mix(ratio, clamp(earth, 0.35, 2.2), bare);
            shade = mix(shade, 1.0, bare);
            slope = mix(slope, mapSlope(soilNormalMap, at) * bump * 2.0, bare);
        }
        albedo = mix(vec3(1.0), ratio * shade, amount);
        roughness = mix(dryRoughness, mix(orm.g, max(dryRoughness, orm.g), roughFloor), amount);
        slope *= amount;
        NORMAL = normalize(NORMAL + tangent * slope.x + bitangent * slope.y);
    }
    if (ridge > 0.0) {
        // Groomed snow: ridges along a course that is a ring around the
        // origin. Where a ridge is smaller than two pixels, it fades out,
        // thus it does not flicker.
        vec2 fromCentre = VAR_WORLD_POSITION.xz;
        float radius = max(length(fromCentre), 0.001);
        float phase = radius / ridgeSpacing;
        float keep = ridge * (1.0 - smoothstep(0.15, 0.5, fwidth(phase)));
        vec2 outward = fromCentre / radius;
        float wave = cos(6.2831853 * phase);
        NORMAL = normalize(NORMAL + vec3(outward.x, 0.0, outward.y) * wave * keep);
        albedo *= 1.0 - ridgeShade * keep * (0.5 - 0.5 * sin(6.2831853 * phase));
    }
    if (patches > 0.0) {
        // On a strip that is thinner than a pixel, antialiasing takes the
        // colour of the mesh from outside its triangle, and the red can go to
        // zero. The floor is below each colour of the ground. Qt multiplies
        // by the colour of the mesh later, thus the shader divides by it.
        vec3 kept = max(clamp(mesh.rgb, 0.0, 0.3), mesh.g * vec3(0.5, 0.0, 0.2));
        albedo *= kept / (sign(mesh.rgb + 1e-6) * max(abs(mesh.rgb), vec3(1e-4)));
    }
    BASE_COLOR = vec4(tint.rgb * albedo * mix(1.0, wetShade, wet), mesh.a);
    METALNESS = metalness;
    ROUGHNESS = mix(roughness, wetRoughness, wet);
    SPECULAR_AMOUNT = mix(drySpecular, wetSpecular, wet);
}
