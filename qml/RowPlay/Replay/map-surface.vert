// SPDX-License-Identifier: GPL-3.0-or-later
// The vertex stage of MapMaterial.qml: the position and the normal in the
// space of the mesh, for a part that moves (map-surface.frag).
VARYING vec3 mapMeshPosition;
VARYING vec3 mapMeshNormal;

void MAIN()
{
    mapMeshPosition = VERTEX;
    mapMeshNormal = NORMAL;
}
