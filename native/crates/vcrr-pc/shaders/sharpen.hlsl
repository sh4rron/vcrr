// From VCRR's crates/vcrr-gpu/src/sharpen.rs (GPL-3.0-or-later), with upstream's HDR CAS highlight bound.
//
// rcas, rcas_hdr, rcas_hdr_tile, cas, cas_hdr (.dxbc) are made from it by the compiler the classic version uses when it starts, Windows' own
// (`D3DCompile` of d3dcompiler_47.dll, cs_5_1, "main"), with SHARPEN_HDR, SHARPEN_CAS and SHARPEN_RCAS_TILE as 0 or 1 in front. For cas_hdr use
// `fxc /WX /T cs_5_1 /E main /D SHARPEN_HDR=1 /D SHARPEN_CAS=1 /D SHARPEN_RCAS_TILE=0 /Fo cas_hdr.dxbc sharpen.hlsl`. dxc's programs
// (cs_6_0) round a few numbers in a hundred thousand the other way (`the_picture_is_the_classic_versions`).
//
// AMD FidelityFX Robust Contrast Adaptive Sharpening (RCAS, ffx_fsr1.h) and
// Contrast Adaptive Sharpening (CAS, ffx_cas.h):
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

#ifndef SHARPEN_RCAS_TILE
#define SHARPEN_RCAS_TILE 0
#endif
cbuffer Params : register(b0) {
    uint g_width;
    uint g_height;
    float g_strength;
    uint g_pad;
};

Texture2D<float4> g_src : register(t0);
RWTexture2D<float4> g_dst : register(u0);

float3 sanitize(float3 c) {
    return float3(
        (c.r > 0.0) ? min(c.r, 65504.0) : 0.0,
        (c.g > 0.0) ? min(c.g, 65504.0) : 0.0,
        (c.b > 0.0) ? min(c.b, 65504.0) : 0.0
    );
}

float max3(float3 v) {
    return max(v.r, max(v.g, v.b));
}

float4 load_clamped(int2 p) {
    int2 max_coord = max(int2((int)g_width - 1, (int)g_height - 1), int2(0, 0));
    int2 q = clamp(p, int2(0, 0), max_coord);
    return g_src.Load(int3(q, 0));
}

#if SHARPEN_HDR
// Map the full finite FP16 range into [0, 1) without losing highlight
// headroom to an inverse asymptote. Return hue-preserving work-space RGB along
// with `m = max3(c)` so tiled linear HDR RCAS reuses both across neighbors.
float4 to_work_hdr_and_max(float3 raw_rgb) {
    float3 c = sanitize(raw_rgb);
    float m = max3(c);
    float tm = sqrt(log2(1.0 + m) * (1.0 / 16.0));
    float3 w = (m > 0.0) ? c * (tm / m) : float3(0.0, 0.0, 0.0);
    return float4(w, m);
}
#endif

float3 to_work(float3 c) {
#if SHARPEN_HDR
    return to_work_hdr_and_max(c).rgb;
#else
    return saturate(sanitize(c));
#endif
}

float3 from_work(float3 t, float max_linear) {
#if SHARPEN_HDR
    t = max(t, 0.0);
    float tm = max(t.r, max(t.g, t.b));
    float u = min(tm, 1.0);
    float m = exp2(u * u * 16.0) - 1.0;
    // Limit overshoot both locally and at the FP16 storage boundary.
#if SHARPEN_CAS
    m = min(m, max_linear); // CAS supplies the combined bound in linear light.
#else
    m = min(m, max_linear * 1.25 + 0.25);
#endif
    m = min(m, 65504.0);
    return tm > 1e-7 ? t * (m / max(tm, 1e-7)) : 0.0;
#else
    return saturate(t);
#endif
}

float fast_luma(float3 c) {
    return 0.25 * c.r + 0.5 * c.g + 0.25 * c.b;
}

#if !SHARPEN_CAS
float3 rcas_filter(float3 b, float3 d, float3 e, float3 f, float3 h, float s) {
    // AMD FidelityFX RCAS (Robust Contrast Adaptive Sharpening) with single-
    // pixel denoise damping and analytical anti-ringing lobe bounds.
    float bL = fast_luma(b);
    float dL = fast_luma(d);
    float eL = fast_luma(e);
    float fL = fast_luma(f);
    float hL = fast_luma(h);

    float nz = 0.25 * (bL + dL + fL + hL) - eL;
    float maxL = max(max(max(bL, dL), max(fL, hL)), eL);
    float minL = min(min(min(bL, dL), min(fL, hL)), eL);
    nz = saturate(abs(nz) * rcp(max(maxL - minL, 1e-5)));
    nz = -0.5 * nz + 1.0;

    float3 mn4 = min(min(b, d), min(f, h));
    float3 mx4 = max(max(b, d), max(f, h));

    float3 hitMin = min(mn4, e) * rcp(max(4.0 * mx4, 1e-5));
    float3 hitMax = (1.0 - max(mx4, e)) * rcp(min(4.0 * mn4 - 4.0, -1e-5));
    float3 lobeRGB = max(-hitMin, hitMax);

    // RCAS limit: 0.25 - 1/16 = 0.1875.
    float lobe = max(-0.1875, min(max3(lobeRGB), 0.0)) * s * nz;
    return (lobe * (b + d + f + h) + e) * rcp(4.0 * lobe + 1.0);
}
#endif

#if SHARPEN_RCAS_TILE && SHARPEN_HDR && !SHARPEN_CAS
// 10x10 work-space tile for an 8x8 threadgroup plus its 1-pixel cross halo.
// Each cell stores full-precision float4(to_work(rgb), max3(sanitize(rgb))).
// The 4 diagonal corners (0,0), (9,0), (0,9), (9,9) are never read by RCAS.
groupshared float4 g_tile[10][10];

[numthreads(8, 8, 1)]
void main(
    uint3 tid : SV_DispatchThreadID,
    uint3 gid : SV_GroupID,
    uint3 gtid : SV_GroupThreadID,
    uint gi : SV_GroupIndex
) {
    int2 group_origin = int2(gid.xy * 8u);
    int2 pos = int2(tid.xy);

    // Every thread in the 8x8 group (including out-of-bounds edge threads)
    // loads its clamped interior pixel so neighboring in-bounds edge threads
    // observe the exact same clamped boundary values and all 64 threads reach
    // GroupMemoryBarrierWithGroupSync() unconditionally.
    float4 center = load_clamped(pos);
    float4 e_tap = to_work_hdr_and_max(center.rgb);
    g_tile[gtid.y + 1u][gtid.x + 1u] = e_tap;

    // Warp 0 (gi 0..31) loads the 32 cross-neighborhood halo pixels:
    //   gi  0.. 7 -> top    (lane + 1, 0), offset (lane, -1)
    //   gi  8..15 -> bottom (lane + 1, 9), offset (lane,  8)
    //   gi 16..23 -> left   (0, lane + 1), offset (-1, lane)
    //   gi 24..31 -> right  (9, lane + 1), offset ( 8, lane)
    if (gi < 32u) {
        uint is_vertical = (gi >> 4u) & 1u;
        uint is_far = (gi >> 3u) & 1u;
        uint lane = gi & 7u;
        uint side = is_far * 9u;
        uint2 tile_xy = (is_vertical != 0u) ? uint2(side, lane + 1u) : uint2(lane + 1u, side);
        int2 halo_offset = int2(tile_xy) - int2(1, 1);
        g_tile[tile_xy.y][tile_xy.x] = to_work_hdr_and_max(load_clamped(group_origin + halo_offset).rgb);
    }

    GroupMemoryBarrierWithGroupSync();

    if (tid.x >= g_width || tid.y >= g_height) {
        return;
    }

    float4 b_tap = g_tile[gtid.y     ][gtid.x + 1u];
    float4 d_tap = g_tile[gtid.y + 1u][gtid.x     ];
    float4 f_tap = g_tile[gtid.y + 1u][gtid.x + 2u];
    float4 h_tap = g_tile[gtid.y + 2u][gtid.x + 1u];

    float max_lin = max(max(max(b_tap.w, d_tap.w), max(f_tap.w, h_tap.w)), e_tap.w);
    float s = saturate(g_strength);
    float3 outRGB = rcas_filter(b_tap.rgb, d_tap.rgb, e_tap.rgb, f_tap.rgb, h_tap.rgb, s);

    g_dst[pos] = float4(from_work(outRGB, max_lin), center.a);
}
#else
[numthreads(8, 8, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    if (tid.x >= g_width || tid.y >= g_height) {
        return;
    }
    int2 pos = int2(tid.xy);
    float4 center = load_clamped(pos);
    float3 b_lin = sanitize(load_clamped(pos + int2( 0, -1)).rgb);
    float3 d_lin = sanitize(load_clamped(pos + int2(-1,  0)).rgb);
    float3 e_lin = sanitize(center.rgb);
    float3 f_lin = sanitize(load_clamped(pos + int2( 1,  0)).rgb);
    float3 h_lin = sanitize(load_clamped(pos + int2( 0,  1)).rgb);

    float3 b = to_work(b_lin);
    float3 d = to_work(d_lin);
    float3 e = to_work(e_lin);
    float3 f = to_work(f_lin);
    float3 h = to_work(h_lin);

    float max_lin = max(max(max(max3(b_lin), max3(d_lin)), max(max3(f_lin), max3(h_lin))), max3(e_lin));
    float s = saturate(g_strength);

#if SHARPEN_CAS
    // AMD FidelityFX CAS (Contrast Adaptive Sharpening) with 3x3 soft min/max.
    float3 a_lin = sanitize(load_clamped(pos + int2(-1, -1)).rgb);
    float3 c_lin = sanitize(load_clamped(pos + int2( 1, -1)).rgb);
    float3 g_lin = sanitize(load_clamped(pos + int2(-1,  1)).rgb);
    float3 i_lin = sanitize(load_clamped(pos + int2( 1,  1)).rgb);
    float3 a = to_work(a_lin);
    float3 c = to_work(c_lin);
    float3 g = to_work(g_lin);
    float3 i = to_work(i_lin);
#if SHARPEN_HDR
    // upstream b71ed85, shaders/cas.hlsl (GPL-3.0-or-later). Only the five cross
    // taps contribute to the sharpened colour. A bright diagonal must not allow
    // a white dot. Apply the 5/3 bound in linear light alongside VCRR's
    // existing limit, keeping the full FP16 range and the result's hue.
    float cross_limit = max_lin * (5.0 / 3.0);
    float peak = max(max_lin, max(max(max3(a_lin), max3(c_lin)), max(max3(g_lin), max3(i_lin))));
    max_lin = min(cross_limit, peak * 1.25 + 0.25);
#endif

    float3 mnRGB = min(min(min(d, e), min(f, b)), h);
    float3 mnRGB2 = min(mnRGB, min(min(a, c), min(g, i)));
    mnRGB += mnRGB2;

    float3 mxRGB = max(max(max(d, e), max(f, b)), h);
    float3 mxRGB2 = max(mxRGB, max(max(a, c), max(g, i)));
    mxRGB += mxRGB2;

    float3 rcpMRGB = rcp(max(mxRGB, 1e-5));
    float3 ampRGB = sqrt(saturate(min(mnRGB, 2.0 - mxRGB) * rcpMRGB));

    // Scale linearly from 0.0 (off) to 1.0 (full official CAS peak -1/5) so
    // low values (0.1..0.3) are genuinely subtle instead of jumping straight
    // to -1/8.
    float3 wRGB = ampRGB * (-0.2 * s);
    float3 rcpWeightRGB = rcp(1.0 + 4.0 * wRGB);
    float3 outRGB = (b * wRGB + d * wRGB + f * wRGB + h * wRGB + e) * rcpWeightRGB;
#else
    float3 outRGB = rcas_filter(b, d, e, f, h, s);
#endif

    g_dst[pos] = float4(from_work(outRGB, max_lin), center.a);
}
#endif
