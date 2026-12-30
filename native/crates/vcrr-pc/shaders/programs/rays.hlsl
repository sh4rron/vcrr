// dxc -T cs_6_6 -E corners4 -Fo rays_corners4.dxil rays.hlsl
// Tight eight-byte corners only. The recorder checks alignment and the full
// input extent. Reuse the original bindings, constants and root signature.
#include "../rays.hlsl"

uint3 decodeCorner(uint2 packed, uint4 origin, float3 step)
{
    uint low = packed.x, high = packed.y;
    float3 p = float3(low >> 8, ((high & 0xffff) << 8) + (low & 0xff), high >> 16) * step + asfloat(origin.xyz);
    uint3 bits = asuint(origin.w == 0 ? p.zyx : origin.w == 1 ? p.yzx : p);
    return any((bits & 0x7fffffff) > 0x501502f9) ? 0x7fc00000 : bits;
}

[RootSignature(ROOT)]
[numthreads(64, 1, 1)]
void corners4(uint3 id : SV_DispatchThreadID)
{
    uint first = 4 * id.x;
    if (first >= count) return;
    uint4 origin = from.Load4(0);
    float3 step = asfloat(from.Load3(16));
    uint src = 32 + 8 * first, dst = 12 * first;
    if (count - first >= 4)
    {
        // Each lane owns 32 aligned input bytes and exactly 48 output bytes.
        uint4 ab = from.Load4(src), cd = from.Load4(src + 16);
        uint3 a = decodeCorner(ab.xy, origin, step), b = decodeCorner(ab.zw, origin, step);
        uint3 c = decodeCorner(cd.xy, origin, step), d = decodeCorner(cd.zw, origin, step);
        to.Store4(dst, uint4(a, b.x));
        to.Store4(dst + 16, uint4(b.yz, c.xy));
        to.Store4(dst + 32, uint4(c.z, d));
    }
    else
    {
        // A root SRV has no implicit bounds check. Never fetch a missing pair.
        for (uint i = 0; i < count - first; ++i)
            to.Store3(dst + 12 * i, decodeCorner(from.Load2(src + 8 * i), origin, step));
    }
}
