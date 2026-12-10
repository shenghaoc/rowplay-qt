// SPDX-License-Identifier: GPL-3.0-or-later
// The plants' surface, as the canopy and reed PrincipledMaterials draw it: the
// scheme's tint over the mesh's colours (Qt multiplies VAR_COLOR into
// BASE_COLOR itself, as in rowing-land.frag), rough and faintly specular.
// One difference, measured: with culling off, PrincipledMaterial lights a
// reed blade's back face from its own side and this material does not, so
// back-facing blades draw darker (writing NORMAL here changed every blade).

void MAIN()
{
    BASE_COLOR = vec4(tint.rgb, VAR_COLOR.a);
    METALNESS = 0.0;
    ROUGHNESS = surfaceRoughness;
    SPECULAR_AMOUNT = surfaceSpecular;
}
