#include "words.hlsli"

uint streamAddress(uint header, uint vertexIndex)
{
    uint stride = (header >> 3u) & 60u;
    uint offset = (header >> 7u) & 0x01fffffcu;
    return stride * vertexIndex + offset;
}

uint textureSlot(uint word)
{
    return min(word & 0x07ffffffu, 606782u);
}

// Addresses are bytes. Only combine adjacent words when the entire vector
// is inside the translated address clamp. At the limit, each word clamps
// separately and offset arithmetic still wraps in 32 bits.
uint2 read2(ByteAddressBuffer src, uint base, uint offset)
{
    const uint limit = 0x7fffffc0u - base;
    [branch] if (offset <= limit && limit - offset >= 4u)
        return src.Load2(base + offset);
    return uint2(src.Load(base + min(offset, limit)),
                 src.Load(base + min(offset + 4u, limit)));
}

uint3 read3(ByteAddressBuffer src, uint base, uint offset)
{
    const uint limit = 0x7fffffc0u - base;
    [branch] if (offset <= limit && limit - offset >= 8u)
        return src.Load3(base + offset);
    return uint3(src.Load(base + min(offset, limit)),
                 src.Load(base + min(offset + 4u, limit)),
                 src.Load(base + min(offset + 8u, limit)));
}

uint4 read4(ByteAddressBuffer src, uint base, uint offset)
{
    const uint limit = 0x7fffffc0u - base;
    [branch] if (offset <= limit && limit - offset >= 12u)
        return src.Load4(base + offset);
    return uint4(src.Load(base + min(offset, limit)),
                 src.Load(base + min(offset + 4u, limit)),
                 src.Load(base + min(offset + 8u, limit)),
                 src.Load(base + min(offset + 12u, limit)));
}

uint4 dimensions(Texture2D<float4> tex)
{
    uint4 size = 0;
    tex.GetDimensions(0, size.x, size.y, size.w);
    return size;
}

uint4 dimensions(ByteAddressBuffer src)
{
    uint4 size = 0;
    src.GetDimensions(size.x);
    return size;
}

uint4 dimensions(Texture1D<float4> tex)
{
    uint4 size = 0;
    tex.GetDimensions(0, size.x, size.w);
    return size;
}

// Preserve rounding of both products, then restore the sign bit. The
// most negative signed short and -32767 both map to the same endpoint.
float unpackSigned(uint value)
{
    int i = asint(value);
    float magnitude = float(abs(i));
    precise float scaled = magnitude * 3.0517578e-05f + magnitude * 9.31351e-10f;
    return i <= -32767 ? -1.0f : i >= 32767 ? 1.0f : (i < 0 ? -scaled : scaled);
}

// The three seven-bit indices are consecutive. The translated program
// expands them to ten bits, then tests both the count and the 128 limit.
// A malformed triangle must still be emitted, with all indices zero.
uint3 triangleIndices(uint word, uint count)
{
    uint3 t = (word >> uint3(0, 7, 14)) & 127u;
    return all(t < count) ? t : uint3(0, 0, 0);
}

// t255 contains the byte stride per heap slot. Keep narrow views on
// individual word reads even when their addresses are in range.
uint3 readRow(ByteAddressBuffer strides, ByteAddressBuffer src, uint slot, uint base, uint offset)
{
    uint stride = strides.Load(slot * 4) & 0x3fffffffu;
    uint limit = 0x7fffffc0u - base;
    [branch] if ((stride == 0 || stride >= 12) && offset <= limit && limit - offset >= 8)
        return src.Load3(base + offset);
    return uint3(src.Load(base + min(offset, limit)),
                 src.Load(base + min(offset + 4, limit)),
                 src.Load(base + min(offset + 8, limit)));
}

// The array detail passes offset their taps without moving the footprint.
// Lane 1 minus 0 and lane 2 minus 0 are the two coarse derivatives.
float detailOffset(float cell)
{
    float phase = mad(0.4774648f, cell, -trunc(0.4774648f * cell));
    return sin((phase - round(phase)) * 6.2831855f);
}

float3 arrayDetail(Texture2DArray<float4> detailMap, SamplerState detailSampler,
                   Texture2DArray<float4> noiseMap, SamplerState noiseSampler,
                   float2 uv, float slice, float jitter)
{
    if (jitter == 0.0f)
        return detailMap.Sample(detailSampler, float3(uv, slice)).xyz;

    float2 dx = ddx_coarse(uv);
    float2 dy = ddy_coarse(uv);
    float phase = 8.0f * noiseMap.SampleLevel(noiseSampler, float3(0.02f * uv, 0), 0).x;
    float weight = frac(phase);
    weight = weight >= 1.0f ? 0.99999994f : weight;
    float cell = floor(phase);
    float3 a = detailMap.SampleGrad(detailSampler, float3(detailOffset(cell) + uv, slice), dx, dy).xyz;
    float3 b = detailMap.SampleGrad(detailSampler, float3(detailOffset(1.0f + cell) + uv, slice), dx, dy).xyz;
    float difference = ((((a.x + a.z) + a.y) - b.z) - b.x) - b.y;
    return mad(b - a, saturate(mad(-0.1f, difference, weight)), a);
}
