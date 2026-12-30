#ifndef QUAD_MASK
// BINDS: 4d93db00c20d3b89
#else
// BINDS: 51f4f822aafab98d
#endif
#ifdef QUAD_MASK
#include "a9a0b814cd938ec0.quad.hlsli"
#else
#define SCATTER_LAYER
#include "tiled_sun.hlsli"
#endif
