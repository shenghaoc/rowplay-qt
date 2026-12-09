// SPDX-License-Identifier: GPL-3.0-or-later
// Exploration E7: pass the world position to land.frag.
VARYING vec3 vWorld;

void MAIN()
{
    vWorld = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
