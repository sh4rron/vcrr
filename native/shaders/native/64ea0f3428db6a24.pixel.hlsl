// 64ea0f3428db6a24, pixel: deferred prop foliage behind adc5c689b0552cc2.
// BINDS: 2c31cb2df531d714
// This mesh uses different source slots for camera and jitter. In both
// packed forms those are b129 space1 and t4 space2, with the same shifts.
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Fo 64ea0f3428db6a24.pixel.dxil shaders/native/64ea0f3428db6a24.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -D QUAD_MASK=1 -Fo 64ea0f3428db6a24.quad-mask-pixel.dxil shaders/native/64ea0f3428db6a24.pixel.hlsl
#include "6539386abadf88c7.pixel.hlsl"
