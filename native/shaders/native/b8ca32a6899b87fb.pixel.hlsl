// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo b8ca32a6899b87fb.pixel.dxil shaders/native/b8ca32a6899b87fb.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -D QUAD_MASK=1 -Fo b8ca32a6899b87fb.quad-mask-pixel.dxil shaders/native/b8ca32a6899b87fb.pixel.hlsl
// Build step 2: restore_mad and surface_barycentrics on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).
#ifndef QUAD_MASK
// BINDS: 1dfd52153e507035
#else
// BINDS: 529db6e87b8570ad
#endif
#define EXTENDED_VARYINGS
#include "surface_gbuffer.hlsli"
