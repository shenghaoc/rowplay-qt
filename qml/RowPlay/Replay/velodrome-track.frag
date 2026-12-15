// SPDX-License-Identifier: GPL-3.0-or-later
// The surface of the velodrome (VelodromeTrack.qml): the safety zone, the
// blue band, the timber and its lines, from the texture coordinates of the
// track mesh. u is the lap in metres along the measuring line, v the
// distance across the track from its inner edge, in metres
// (tools/blender/export_velodrome.py). glTF stores 1 - v (its texture
// origin is the top left, Blender's the bottom left) and balsam turns it
// back, thus UV0 is Blender's. The paint and the boards fade out by their
// size on the screen, thus they do not shimmer in the distance.

// The coverage of a band of half width `halfWidth` around `centre`: the part
// of the footprint `pixel` of one pixel that the band covers. A band narrower
// than one pixel covers at most its width, thus a far line fades out.
float band(float x, float centre, float halfWidth, float pixel)
{
    float edge = clamp((halfWidth - abs(x - centre)) / pixel + 0.5, 0.0, 1.0);
    return min(edge, 2.0 * halfWidth / pixel);
}

// The distance along the lap, the shorter way round.
float lapDistance(float u, float at)
{
    float d = abs(u - at);
    return min(d, max(lap, 1.0) - d);
}

float hash(float n)
{
    return fract(sin(n * 12.9898) * 43758.5453);
}

void MAIN()
{
    // The vertex colour of the track is the baked light of the hall
    // (BikeCourse.qml). The name VAR_COLOR makes Qt bind it, and Qt
    // multiplies it into BASE_COLOR after MAIN. The shader names it one
    // time only (docs/qt-bridges-notes.md).
    vec4 baked = VAR_COLOR;
    vec2 uv = UV0;
    vec2 pixel = max(fwidth(uv), vec2(1e-5));
    float u = uv.x;
    float v = uv.y;

    // The surfaces across the track: the safety zone, the blue band, then
    // the timber, with soft edges of one pixel.
    float inBand = clamp((v + blueBandWidth) / pixel.y + 0.5, 0.0, 1.0);
    float onTimber = clamp(v / pixel.y + 0.5, 0.0, 1.0);
    vec3 colour = mix(safetyColor.rgb, blueBandColor.rgb, inBand);

    // The boards run along the lap, boardWidth wide, with joints every few
    // metres. Each board has its own shade. The pattern fades out where a
    // board is less than three pixels wide.
    float boardSize = max(boardWidth, 0.001);
    float board = floor(v / boardSize);
    float boardFade = (1.0 - smoothstep(boardSize / 3.0, boardSize, pixel.y)) * detail;
    float shade = (hash(board) - 0.5) * 0.12;
    float joint = floor((u + hash(board + 7.0) * 5.0) / 5.0);
    shade += (hash(board * 31.0 + joint) - 0.5) * 0.06;
    float seam = 1.0 - band(fract(v / boardSize), 0.0, 0.04, pixel.y / boardSize) * 0.25;
    vec3 timber = timberColor.rgb * (1.0 + shade * boardFade) * mix(1.0, seam, boardFade);
    colour = mix(colour, timber, onTimber);

    // The lines along the lap: their inner edge is at the UCI distance.
    float lineHalf = paintLine * 0.5;
    float black = band(v, measuringLine + lineHalf, lineHalf, pixel.y);
    float red = band(v, sprintersLine + lineHalf, lineHalf, pixel.y);
    float blue = band(v, stayersLine + lineHalf, lineHalf, pixel.y);
    // The lines across: the finish line on its white band, the 200 m line
    // and the pursuit lines (half the track width).
    float across = acrossWidth * 0.5;
    float onTrack = onTimber * clamp((trackWidth - v) / pixel.y + 0.5, 0.0, 1.0);
    float finishBand = band(lapDistance(u, finishLap), 0.0, finishBandWidth * 0.5, pixel.x) * onTrack;
    float finish = band(lapDistance(u, finishLap), 0.0, across, pixel.x) * onTrack;
    float twoHundred = band(lapDistance(u, twoHundredLap), 0.0, across, pixel.x) * onTrack;
    float halfTrack = clamp((trackWidth * 0.5 - v) / pixel.y + 0.5, 0.0, 1.0);
    float pursuit = max(band(lapDistance(u, pursuitLaps.x), 0.0, across, pixel.x),
                        band(lapDistance(u, pursuitLaps.y), 0.0, across, pixel.x)) * onTrack * halfTrack;

    colour = mix(colour, whiteColor.rgb, max(finishBand, twoHundred));
    colour = mix(colour, blackColor.rgb, max(black * onTimber, finish));
    colour = mix(colour, redColor.rgb, max(red, pursuit));
    colour = mix(colour, blueColor.rgb, blue);

    // Lacquered timber has a sheen near the camera. Far away the sheen of
    // many boards averages out, thus the roughness rises and no highlight
    // sparkles. The distance decides, not the footprint of the texture
    // coordinates: u bends round the lap, thus its derivatives change from
    // one triangle to the next and would draw the triangles in the sheen.
    float far = smoothstep(12.0, 45.0, length(VAR_WORLD_POSITION - CAMERA_POSITION));
    BASE_COLOR = vec4(colour, baked.a);
    ROUGHNESS = mix(mix(0.62, 0.42, onTimber), 0.7, far);
    METALNESS = 0.0;
    SPECULAR_AMOUNT = mix(0.5, 0.25, far);
}
