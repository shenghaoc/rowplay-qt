// SPDX-License-Identifier: GPL-3.0-or-later
// The vertex stage of MapMaterial.qml: the position and the normal in the
// space of the mesh, for a part that moves, and the texture coordinates, for
// a building (map-surface.frag).
VARYING vec3 mapMeshPosition;
VARYING vec3 mapMeshNormal;
// The texture coordinates. They are zero for a mesh that has none.
VARYING vec2 mapMeshUv;

void MAIN()
{
    mapMeshPosition = VERTEX;
    mapMeshNormal = NORMAL;
    mapMeshUv = UV0;
}
