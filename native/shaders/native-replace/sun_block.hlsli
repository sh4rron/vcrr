// The sun's full-rate shadow kernels trace 8x4 pixels in a group, but keep their flags and the width of the penumbra for 8x8: two groups write
// the same texel, each from its own half, and the last one wins (blocks of black or hard shadow). With VCRR_SUN_BLOCK a group traces both halves,
// one after the other, folds what it would have written for each and writes it once; the group of the lower half has nothing left to do.
// Only the native renderer's pack is compiled so (crates/vcrr-pack/build.rs): without the define the kernels are what they were.
// After upstream Native v0.1.2 (MochaMishu, commit 513e6b7), GPL-3.0-or-later.
#ifndef VCRR_SUN_BLOCK_INCLUDED
#define VCRR_SUN_BLOCK_INCLUDED
#ifdef VCRR_SUN_BLOCK

#include "view_heap_layout.hlsli"

struct SunBlock
{
    uint2 xy;
    uint any_bits;
    uint all_bits;
    float lo;
    float hi;
    float width;
};
static SunBlock sun_block;

void sun_block_start()
{
    sun_block = (SunBlock)0;
    sun_block.all_bits = 32u | 128u | 16u;
    sun_block.lo = 1.0f;
}

// A pixel of the sky: no flags for the block, and nothing said of the width.
void sun_block_clear(uint2 xy)
{
    sun_block.xy = xy;
    sun_block.any_bits |= 1u;
    sun_block.all_bits = 0u;
}

// A pixel with its half's flags (2: one of them, the others: all of them), its light and its width as it is where the light is not the same all over.
void sun_block_add(uint2 xy, uint flags, float light, float width)
{
    sun_block.xy = xy;
    sun_block.any_bits |= 4u | (flags & 2u);
    sun_block.all_bits &= flags;
    sun_block.lo = min(sun_block.lo, light);
    sun_block.hi = max(sun_block.hi, light);
    sun_block.width = max(sun_block.width, width);
}

uint sun_block_slot(uint address)
{
    return min(table_lists.Load(min((address >> 5u) << 2u, 2147483584u)), NULL_SLOT);
}

// `width_address`: where the table has the width's view; that of the flags is the next one.
void sun_block_store(uint width_address)
{
    uint any_bits = WaveActiveBitOr(sun_block.any_bits);
    uint flags = WaveActiveBitAnd(sun_block.all_bits) | (any_bits & 2u);
    // (All pixels that say anything are of one block; the others have nought.)
    uint2 xy = WaveActiveMax(sun_block.xy);
    float lo = WaveActiveMin(sun_block.lo);
    float hi = WaveActiveMax(sun_block.hi);
    float width = WaveActiveMax(sun_block.width);
    if (WaveIsFirstLane() && any_bits != 0u)
    {
        heap_RWTexture2D_float4(sun_block_slot(width_address + 32u))[xy] = asfloat(flags).xxxx;
        if ((any_bits & 4u) != 0u)
        {
            // Two halves that are each the same all over can still differ from each other.
            float w = lo == hi ? 0.0f : width;
            heap_RWTexture2D_float4(sun_block_slot(width_address))[xy] = float4(w, lo == hi ? 0.0f : 1.0f, w, w);
        }
    }
}

#endif
#endif
