// 818a9a0ec6a53abb | Extended vertex layout, pixel
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
#ifndef QUAD_MASK
// BINDS: 8fcd60a1bda1886a
#else
// BINDS: 65f56a38d4efb1b6
#endif

#define GBUFFER_EXTENDED 1
#include "layered_pixel.hlsli"
