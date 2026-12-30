// b36c288fccc767b0 | Descriptor-backed material table, pixel
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo b36c288fccc767b0.pixel.dxil shaders/native/b36c288fccc767b0.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -D QUAD_MASK=1 -Fo b36c288fccc767b0.quad-mask-pixel.dxil shaders/native/b36c288fccc767b0.pixel.hlsl
// Build step 2: restore_mad on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).
#ifndef QUAD_MASK
// BINDS: e8a59a624a5e5615
#else
// BINDS: d689bb90d49978ec
#endif

#include "layered_pixel.hlsli"
