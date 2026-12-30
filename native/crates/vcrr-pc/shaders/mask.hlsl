// Where DLSS is to go by the picture of now and not by those before: the engine's two masks as the one it takes (its guide, 3.15).
// From VCRR's crates/vcrr-gpu/src/dlss/mask_combine.rs, after upstream v0.7.0 (GPL-3.0-or-later).
//
//   dxc -T cs_6_0 -E main -Fo mask.dxil mask.hlsl
cbuffer Constants : register(b0)
{
    uint width;
    uint height;
    uint r_max_x;
    uint r_max_y;
    uint t_max_x;
    uint t_max_y;
    uint flags;
};
static const uint TRANSPARENCY_ALPHA = 1u;
static const uint NO_REACTIVE = 2u;
static const uint NO_TRANSPARENCY = 4u;
Texture2D<float4> reactive_in : register(t0);
Texture2D<float4> transparency_in : register(t1);
RWTexture2D<unorm float> mask_out : register(u0);

float clean_mask(float v)
{
    return isfinite(v) ? saturate(v) : 0.0;
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= width || id.y >= height)
        return;
    uint2 rq = min(id.xy, uint2(r_max_x, r_max_y));
    uint2 tq = min(id.xy, uint2(t_max_x, t_max_y));
    float r = (flags & NO_REACTIVE) != 0u ? 0.0 : clean_mask(reactive_in.Load(int3(rq, 0)).x);
    float4 ts = transparency_in.Load(int3(tq, 0));
    float t = (flags & NO_TRANSPARENCY) != 0u ? 0.0 : clean_mask(ts.x);
    if ((flags & (TRANSPARENCY_ALPHA | NO_TRANSPARENCY)) == TRANSPARENCY_ALPHA)
        t = max(t, clean_mask(ts.w));
    mask_out[id.xy] = max(r, t) >= 0.5 ? 1.0 : 0.0;
}
