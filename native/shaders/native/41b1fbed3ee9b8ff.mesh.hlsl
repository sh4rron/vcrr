// 41b1fbed3ee9b8ff | Descriptor-backed material table, mesh
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
// Form 0 only, expected_binds = 6ff622d7dfe76b91
// Build: dxc -T ms_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo 41b1fbed3ee9b8ff.mesh.dxil shaders/native/41b1fbed3ee9b8ff.mesh.hlsl
// Build step 2: restore_mad on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).

#include "layered_mesh.hlsli"
