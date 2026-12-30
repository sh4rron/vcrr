// BINDS: fd70db8732cb4dcb
// TAA_Utilities / CS_ReconstructSurfaces, 11bbed94ee7a3243.
// Table 1 entry 2 alternates between a float copy and a uint atomic
// target. Keep the heap lookup and type the UAV inside each mode.
#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0) { uint4 ud[2]; };
cbuffer Parameters : register(b128, space1)
{
    float4 viewport;
    uint copyDepth;
};
ByteAddressBuffer tables : register(t252, space1);
Texture2D<float4> depth : register(t0, space2);
Texture2D<float4> velocity : register(t1, space2);

[WaveSize(32)]
[numthreads(8, 8, 1)]
void main(uint2 pixel : SV_DispatchThreadID)
{
    float2 v = velocity.Load(int3(pixel, 0)).xy;
    // Both sentinel comparisons are independent. One branch rejects
    // stationary pixels and missing motion before looking up the UAV.
    if (or(all(abs(v) <= 0.01f), all(v == -10000.0f)))
        return;

    float2 uv = viewport.zw * v;
    float speed = sqrt(mad(uv.x, uv.x, uv.y * uv.y));
    if (or(speed == 0.0f, speed > 0.2f))
        return;

    // The host supplies eight times the byte offset of a dword-aligned list.
    uint entry = tables.Load((ud[1].y >> 3) + 8);
    uint index = min(entry & 0x0fffffffu, NULL_SLOT);
    bool copy = copyDepth != 0;
    float d = depth.Load(int3(pixel, 0)).x;
    if (copy)
    {
        RWTexture2D<float4> dst = ResourceDescriptorHeap[index];
        dst[pixel] = d.xxxx;
        return;
    }

    RWTexture2D<uint> dst = ResourceDescriptorHeap[index];
    uint bits = asuint(d);
    float2 pos = mad(viewport.xy, viewport.zw * ((float2(pixel) + 0.5f) + v), -0.5f);

    // A negative subpixel coordinate can round frac up to one.
    float2 f = frac(pos);
    f = select(f >= 1, asfloat(0x3f7fffff), f);

    // Form both unsigned bounds masks before the strict bilinear tests.
    // Keep the same ceil, floor and product rounding at partial edges.
    uint2 p = uint2(int2(floor(pos)));
    uint2 size = uint2(ceil(viewport.xy));
    bool2 a = p < size;
    bool2 b = p + 1u < size;
    float2 inv = 1.0f - f;
    float2 wx = float2(inv.x, f.x);
    bool2 top = and(wx * inv.y > 0.1f, bool2(a.x, b.x));
    bool2 bottom = and(wx * f.y > 0.1f, bool2(a.x, b.x));
    if (and(top.x, a.y)) InterlockedMax(dst[p], bits);
    if (and(top.y, a.y)) InterlockedMax(dst[p + uint2(1, 0)], bits);
    if (and(bottom.x, b.y)) InterlockedMax(dst[p + uint2(0, 1)], bits);
    if (and(bottom.y, b.y)) InterlockedMax(dst[p + 1u], bits);
}
