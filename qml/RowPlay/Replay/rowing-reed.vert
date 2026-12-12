// SPDX-License-Identifier: GPL-3.0-or-later
// The wind sway of the reeds (RowingReedMaterial.qml). The bend increases
// with the square of the height above the root of the blade. Two sine waves
// make the gusts. The root position of each instance sets the phase, thus
// adjacent clumps do not move together. All instances bend in the same
// world direction.

void MAIN()
{
    float height = max(VERTEX.y, 0.0);
    vec3 root = INSTANCE_MODEL_MATRIX[3].xyz;
    float t = windTime * windSpeed + dot(root.xz, vec2(0.41, 0.27));
    float gust = 0.75 * sin(t) + 0.25 * sin(2.7 * t + 1.3);
    // The world direction in the frame of the instance. The instance scale
    // is uniform, thus the transpose removes the rotation.
    mat3 frame = mat3(INSTANCE_MODEL_MATRIX);
    vec3 wind = transpose(frame) * vec3(windDirection.x, 0.0, windDirection.y);
    wind /= length(frame[0]);
    VERTEX += wind * (windSway * gust * height * height);
}
