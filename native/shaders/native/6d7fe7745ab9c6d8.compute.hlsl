// BINDS: 4578591f03f95d4e
// RaytraceVBuffer_RayBinning. build_wave21.py specializes the read-only
// reference into the temporary include below. Its seven query sites, cap
// checks, flags, commits, [WaveSize(32)] and [numthreads(32,1,1)] stay intact.

// Both searches start at row 0 and advance one 16-byte row per iteration
// with a 4096-iteration watchdog. Even the final address is below 0x7fffffc0.
float4 binTransform(ByteAddressBuffer scene, uint shift, uint row)
{
    return asfloat(scene.Load4(shift + 1588u + (row << 4u)));
}

uint2 binDimensions(ByteAddressBuffer scene, uint shift)
{
    return scene.Load2(shift + 1420u);
}

// A hit record is 116 bytes. Keep only the extra flag bit live across the
// conditional alpha path of sites 4, 5 and 6.
uint2 hitFlags(ByteAddressBuffer records, uint at)
{
    return records.Load2(at);
}

#include "ray_binning_body.hlsli"
