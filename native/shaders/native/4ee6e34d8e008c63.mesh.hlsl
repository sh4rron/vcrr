// 4ee6e34d8e008c63 | Direct material table, mesh
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
// Form 0 only, expected_binds = 6ff622d7dfe76b91
// Build: dxc -T ms_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo 4ee6e34d8e008c63.mesh.dxil shaders/native/4ee6e34d8e008c63.mesh.hlsl
// Build step 2: restore_mad on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).

#define GBUFFER_DIRECT 1
#include "layered_mesh.hlsli"
