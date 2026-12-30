// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo 59b1ba494f18c894.pixel.dxil shaders/native/59b1ba494f18c894.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -D QUAD_MASK=1 -Fo 59b1ba494f18c894.quad-mask-pixel.dxil shaders/native/59b1ba494f18c894.pixel.hlsl
// Build step 2: restore_mad and surface_barycentrics on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).
#ifndef QUAD_MASK
// BINDS: 48147ecfac45a228
#else
// BINDS: 7e6f96ca65c68795
#endif
#include "surface_gbuffer.hlsli"
