// Shared by the two masked TL_PS layouts. Slot offsets use the t3
// bias pair. The atlas width is an integer, separate from the light grid.
// Each shadow tile is either a constant or an index into the 8x8 atlas.
// Packed tiles store two adjacent 4-bit samples per byte.
float readShadow(uint id, uint2 pixel, uint shifts, ByteAddressBuffer settings, uint base)
{
    uint bias = (shifts >> 22) & 12u;
    int2 offset = asint(shadowSlots.Load2((id << 3) + bias) + pixel);
    uint code = shadowTiles.Load(int3(offset / 8, 0)).x;
    uint packed = settings.Load(base + 136u) & 1u;
    if (code <= 255u)
    {
        precise float inv = 1.0f / (packed != 0u ? 15.0f : 255.0f);
        return float(code) * inv;
    }

    // The source implements unsigned division with a reciprocal estimate,
    // two high products and two corrections. The other divisor is 1 or 2.
    uint columns = settings.Load(base + 80u);
    uint index = code - 256u;
    uint row = index / max(columns, 1u);
    // Degenerate width: the saturated reciprocal is UINT_MAX, giving
    // mul_hi(index, UINT_MAX) followed by two unconditional increments.
    if (columns == 0u) row = max(index, 1u) + 1u;
    uint column = index - row * columns;
    uint2 uv = uint2((column << (3u - packed)) + ((pixel.x & 7u) >> packed),
                      (row << 3) | (pixel.y & 7u));
    uint sampleBits = shadowAtlas.Load(int3(uv, 0)).x;
    if (packed != 0u)
        return float((sampleBits >> ((pixel.x & 1u) << 2)) & 15u) * asfloat(0x3d888889u);
    return float(sampleBits) * asfloat(0x3b808081u);
}
