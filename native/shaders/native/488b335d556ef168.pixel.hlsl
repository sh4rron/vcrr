// 488b335d556ef168, pixel. The two form-0 programs match d3bf7d8dc468a3d7
// byte for byte. The binding records are specific to this material.
// BINDS: da0336e6bc753d99
// Compile with -DQUAD_MASK for the quad variant (binding digest 8b0a24977a5f5db1).
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Fo 488b335d556ef168.pixel.dxil shaders/native/488b335d556ef168.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -D QUAD_MASK=1 -Fo 488b335d556ef168.quad-mask-pixel.dxil shaders/native/488b335d556ef168.pixel.hlsl
#include "d3bf7d8dc468a3d7.pixel.hlsl"
