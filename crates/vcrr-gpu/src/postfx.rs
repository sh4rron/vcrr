//! Native D3D12 Post-FX pipeline implementing LarpSandwich's depth-free
//! `ViceCityEvolved.fx` and `RealCam_Bodycam.fx` presets (`F10 -> Post FX`).
//!
//! Modes:
//! - `0` = Off (default; allocates zero GPU resources)
//! - `1` = ViceCityEvolved (AMD CAS, Inverse-HDR, 4-level Dual-Kawase bloom + Kodak halation,
//!         AgX filmic curve, local contrast, Miami palette, subtle vignette)
//! - `2` = RealCam (optical zoom/barrel distortion, subtle breathing sway, iris auto-exposure,
//!         NVE clarity/vibrance, optical halation, edge CA, vignette, CMOS ISO grain)
//! - `3` = RealCam + ViceCityEvolved (RealCam.ini combined preset: VCE followed by RealCam)

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::{Host, HostList, transition};

pub const OFF: u32 = 0;
pub const VICE_CITY_EVOLVED: u32 = 1;
pub const REAL_CAM: u32 = 2;
pub const COMBINED: u32 = 3;

static MODE: AtomicU32 = AtomicU32::new(OFF);
static FAILED: AtomicBool = AtomicBool::new(false);
static START: OnceLock<Instant> = OnceLock::new();
static LAST_TICK: Mutex<Option<Instant>> = Mutex::new(None);
static FRAME_COUNT: AtomicU32 = AtomicU32::new(0);

pub fn set_mode(mode: u32) {
    let m = mode.min(COMBINED);
    if MODE.swap(m, Relaxed) != m {
        let name = match m {
            OFF => "off",
            VICE_CITY_EVOLVED => "ViceCityEvolved",
            REAL_CAM => "RealCam",
            _ => "RealCam + ViceCityEvolved",
        };
        tracing::info!(mode = name, "postfx: preset updated (F10)");
        if m == OFF {
            *TARGETS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

pub fn mode() -> u32 {
    MODE.load(Relaxed)
}

const SOURCE: &str = r"
cbuffer Params : register(b0) {
    uint width;
    uint height;
    uint frame_count;
    uint is_linear;
    float time_sec;
    float dt_sec;
    float vce_vignette;
    float rc_zoom;
    float rc_lens_curve;
    float rc_sway;
    float rc_vibrance;
    float rc_saturation;
    float rc_clarity;
    float rc_contrast;
    float rc_exposure;
    float rc_auto_exp;
    float rc_halation;
    float rc_veiling;
    float rc_sky_tint;
    float rc_hi_clip;
    float rc_sh_lift;
    float rc_warmth;
    float rc_ca;
    float rc_edge_soft;
    float rc_vignette;
    float rc_grain;
    float rc_chroma_noise;
    float rc_dyn_vig;
};

Texture2D<float4> src_tex : register(t0);
Texture2D<float4> aux_tex0 : register(t1);
Texture2D<float4> aux_tex1 : register(t2);
Texture2D<float4> aux_tex2 : register(t3);
Texture2D<float4> aux_tex3 : register(t4);
Texture2D<float4> aux_tex4 : register(t5);
RWTexture2D<float4> dst_tex : register(u0);
SamplerState lin_clamp : register(s0);

float3 to_srgb_work(float3 c) {
    return (is_linear != 0u) ? pow(max(c, 0.0), 1.0 / 2.2) : saturate(c);
}

float3 from_srgb_work(float3 c) {
    return (is_linear != 0u) ? pow(max(c, 0.0), 2.2) : saturate(c);
}

float3 sample_src(float2 uv) {
    return to_srgb_work(src_tex.SampleLevel(lin_clamp, saturate(uv), 0).rgb);
}

float3 SRGBToLinear(float3 c) { return pow(max(c, 0.0), 2.2); }
float3 LinearToSRGB(float3 c) { return pow(max(c, 0.0), 1.0 / 2.2); }

float3 InverseTonemap(float3 lin, float strength) {
    float luma = dot(lin, float3(0.2126, 0.7152, 0.0722));
    float k = 0.88 * strength;
    float invScale = 1.0 / max(1.0 - luma * k, 0.08);
    float emitterBoost = 1.0 + smoothstep(0.78, 0.99, luma) * (1.8 * strength);
    return lin * invScale * emitterBoost;
}

float3 AgXDefaultContrastApprox(float3 x) {
    float3 x2 = x * x;
    float3 x4 = x2 * x2;
    return + 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

float3 ApplyAgX(float3 hdrLinear) {
    static const float3x3 agx_mat = float3x3(
        0.842479062253094, 0.0784335999999992, 0.0792237451477643,
        0.0423282422610123, 0.878468636469772, 0.0791661274605434,
        0.0423756549057051, 0.0784336, 0.879142973793104
    );
    static const float3x3 agx_mat_inv = float3x3(
         1.19687900512017, -0.0980208811401368, -0.0990297440797205,
        -0.0528968517574562, 1.15190312990417, -0.0989611768448433,
        -0.0529716355144438, -0.0980434501171241, 1.15107367264116
    );
    float3 val = max(hdrLinear * 0.72, 1e-6);
    val = mul(agx_mat, val);
    val = clamp(log2(max(val, 1e-6)), -12.47393, 4.026069);
    val = (val + 12.47393) / (4.026069 + 12.47393);
    val = AgXDefaultContrastApprox(val);
    float luma = dot(val, float3(0.2126, 0.7152, 0.0722));
    val = pow(max(val, 0.0), 1.12);
    val = luma + 1.14 * (val - luma);
    return saturate(mul(agx_mat_inv, max(val, 0.0)));
}

float3 RGBtoHSV(float3 c) {
    float4 K = float4(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    float4 p = lerp(float4(c.bg, K.wz), float4(c.gb, K.xy), step(c.b, c.g));
    float4 q = lerp(float4(p.xyw, c.r), float4(c.r, p.yzx), step(p.x, c.r));
    float d = q.x - min(q.w, q.y);
    float e = 1.0e-6;
    return float3(abs(q.z + (q.w - q.y) / (6.0 * d + e)), d / (q.x + e), q.x);
}

float3 HSVtoRGB(float3 c) {
    float4 K = float4(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    float3 p = abs(frac(c.xxx + K.xyz) * 6.0 - K.www);
    return c.z * lerp(K.xxx, saturate(p - K.xxx), c.y);
}

float HueWeight(float h, float centerHue, float width) {
    float d = abs(h - centerHue);
    d = min(d, 1.0 - d);
    return smoothstep(width, 0.0, d);
}

float Hash12(float2 p) {
    float3 p3 = frac(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}

[numthreads(1, 1, 1)]
void meter_update(uint3 id : SV_DispatchThreadID) {
    float2 prev = aux_tex0.Load(int3(0, 0, 0)).rg;
    float prevLuma = (prev.r > 0.001) ? prev.r : 0.42;
    float sumLuma = 0.0;
    float sumBright = 0.0;
    float sumW = 0.0;
    for (int y = 0; y < 4; y++) {
        for (int x = 0; x < 4; x++) {
            float2 suv = float2((x + 0.5) * 0.25, (y + 0.5) * 0.25);
            float3 sc = sample_src(suv);
            float sl = dot(sc, float3(0.2126, 0.7152, 0.0722));
            float w = 1.0 - length(suv - 0.5) * 0.75;
            sumLuma += sl * w;
            sumBright += smoothstep(0.62, 1.0, sl);
            sumW += w;
        }
    }
    float sceneLuma = clamp(sumLuma / max(sumW, 0.001), 0.06, 0.95);
    float brightFrac = sumBright / 16.0;
    float speed = (sceneLuma > prevLuma) ? 1.85 : 1.15;
    float adapted = lerp(prevLuma, sceneLuma, saturate(dt_sec * speed));
    float glare = lerp(prev.g, brightFrac, saturate(dt_sec * 3.0));
    dst_tex[uint2(0, 0)] = float4(adapted, glare, 0.0, 1.0);
}

float3 kawase_down_src(float2 uv, float2 hp) {
    float3 s = sample_src(uv) * 4.0;
    s += sample_src(uv - hp) + sample_src(uv + hp);
    s += sample_src(uv + float2(hp.x, -hp.y)) + sample_src(uv - float2(hp.x, -hp.y));
    return s * 0.125;
}

float3 kawase_down_aux(float2 uv, float2 hp) {
    float3 s = aux_tex0.SampleLevel(lin_clamp, saturate(uv), 0).rgb * 4.0;
    s += aux_tex0.SampleLevel(lin_clamp, saturate(uv - hp), 0).rgb;
    s += aux_tex0.SampleLevel(lin_clamp, saturate(uv + hp), 0).rgb;
    s += aux_tex0.SampleLevel(lin_clamp, saturate(uv + float2(hp.x, -hp.y)), 0).rgb;
    s += aux_tex0.SampleLevel(lin_clamp, saturate(uv - float2(hp.x, -hp.y)), 0).rgb;
    return s * 0.125;
}

[numthreads(8, 8, 1)]
void vce_mip1(uint3 id : SV_DispatchThreadID) {
    uint mw = max(width / 2, 1u), mh = max(height / 2, 1u);
    if (id.x >= mw || id.y >= mh) return;
    float2 uv = (float2(id.xy) + 0.5) / float2(mw, mh);
    float2 px = 1.0 / float2(width, height);
    float3 lin = SRGBToLinear(kawase_down_src(uv, px));
    float3 hdr = InverseTonemap(lin, 0.78);
    float mask = smoothstep(1.35, 3.80, dot(hdr, float3(0.2126, 0.7152, 0.0722)));
    dst_tex[id.xy] = float4(min(hdr * mask, 10.0), 1.0);
}

[numthreads(8, 8, 1)]
void vce_mip_down(uint3 id : SV_DispatchThreadID) {
    uint mw = max(width, 1u), mh = max(height, 1u);
    if (id.x >= mw || id.y >= mh) return;
    float2 uv = (float2(id.xy) + 0.5) / float2(mw, mh);
    float2 hp = float2(dt_sec, dt_sec) / float2(mw, mh);
    dst_tex[id.xy] = float4(kawase_down_aux(uv, hp), 1.0);
}

[numthreads(8, 8, 1)]
void vce_local_h(uint3 id : SV_DispatchThreadID) {
    uint lw = max(width / 4, 1u), lh = max(height / 4, 1u);
    if (id.x >= lw || id.y >= lh) return;
    static const float w[5] = { 0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216 };
    float2 uv = (float2(id.xy) + 0.5) / float2(lw, lh);
    float stepX = (5.0 / float(width));
    float sum = dot(sample_src(uv), float3(0.2126, 0.7152, 0.0722)) * w[0];
    for (int i = 1; i < 5; i++) {
        float l1 = dot(sample_src(uv + float2(stepX * i, 0.0)), float3(0.2126, 0.7152, 0.0722));
        float l2 = dot(sample_src(uv - float2(stepX * i, 0.0)), float3(0.2126, 0.7152, 0.0722));
        sum += (l1 + l2) * w[i];
    }
    dst_tex[id.xy] = float4(sum, 0.0, 0.0, 1.0);
}

[numthreads(8, 8, 1)]
void vce_local_v(uint3 id : SV_DispatchThreadID) {
    uint lw = max(width / 4, 1u), lh = max(height / 4, 1u);
    if (id.x >= lw || id.y >= lh) return;
    static const float w[5] = { 0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216 };
    float2 uv = (float2(id.xy) + 0.5) / float2(lw, lh);
    float stepY = (5.0 / float(height));
    float sum = aux_tex0.SampleLevel(lin_clamp, uv, 0).r * w[0];
    for (int i = 1; i < 5; i++) {
        float l1 = aux_tex0.SampleLevel(lin_clamp, saturate(uv + float2(0.0, stepY * i)), 0).r;
        float l2 = aux_tex0.SampleLevel(lin_clamp, saturate(uv - float2(0.0, stepY * i)), 0).r;
        sum += (l1 + l2) * w[i];
    }
    dst_tex[id.xy] = float4(sum, 0.0, 0.0, 1.0);
}

[numthreads(8, 8, 1)]
void vce_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    float2 uv = (float2(id.xy) + 0.5) / float2(width, height);
    float2 px = 1.0 / float2(width, height);
    float2 fromCenter = uv - 0.5;
    float dist2 = dot(fromCenter, fromCenter);

    float avgLuma = aux_tex0.Load(int3(0, 0, 0)).r;
    if (avgLuma <= 0.001) avgLuma = 0.42;
    float dayFactor = smoothstep(0.14, 0.36, avgLuma);

    // 1. AMD FidelityFX CAS (0.48)
    float3 b = sample_src(uv + float2(0.0, -px.y));
    float3 d = sample_src(uv + float2(-px.x, 0.0));
    float3 e = sample_src(uv);
    float3 f = sample_src(uv + float2(px.x, 0.0));
    float3 h = sample_src(uv + float2(0.0, px.y));
    float3 mn = min(min(min(d, e), min(f, b)), h);
    float3 mx = max(max(max(d, e), max(f, b)), h);
    float3 amp = sqrt(saturate(min(mn, 1.0 - mx) * rcp(max(mx, 1e-4))));
    float3 casW = amp * (-rcp(lerp(8.0, 5.0, 0.48)));
    float3 col = saturate(((b + d + f + h) * casW + e) * rcp(1.0 + 4.0 * casW));

    // 2. Local contrast (0.28)
    float localAvg = aux_tex1.SampleLevel(lin_clamp, uv, 0).r;
    float pixLuma = dot(col, float3(0.2126, 0.7152, 0.0722));
    float midMask = smoothstep(0.06, 0.28, pixLuma) * (1.0 - smoothstep(0.66, 0.90, pixLuma));
    float detail = clamp(pixLuma - localAvg, -0.18, 0.18);
    col = saturate(col * (1.0 + detail * (0.28 * 1.45 * midMask)));

    // 3. Shadow detail protection (0.12)
    float luma0 = dot(col, float3(0.2126, 0.7152, 0.0722));
    float deepShadow = pow(saturate(1.0 - luma0), 2.6);
    col = saturate(col + (col * 0.9 + 0.045) * (0.12 * lerp(1.6, 1.0, dayFactor) * deepShadow));

    // 4. Inverse-HDR + 4-level Solaris bloom + Kodak halation
    float3 hdr = InverseTonemap(SRGBToLinear(col), 0.78);
    float3 m1 = aux_tex2.SampleLevel(lin_clamp, uv, 0).rgb;
    float3 m2 = aux_tex3.SampleLevel(lin_clamp, uv, 0).rgb;
    float3 m3 = aux_tex4.SampleLevel(lin_clamp, uv, 0).rgb;
    hdr += (m1 * 0.46 + m2 * 0.34 + m3 * 0.20) * (0.36 * lerp(0.18, 0.09, dayFactor));
    hdr += (m2 * 0.55 + m3 * 0.45) * float3(1.25, 0.82, 0.58) * (0.34 * lerp(0.11, 0.06, dayFactor));

    // 5. Miami warmth (0.45) + exposure (1.04) + AgX (0.82)
    float hdrLuma = dot(hdr, float3(0.2126, 0.7152, 0.0722));
    float hiW = smoothstep(0.22, 1.40, hdrLuma);
    float shW = smoothstep(0.35, 0.02, hdrLuma);
    float3 warmSun = lerp(float3(1.09, 0.99, 0.90), float3(1.11, 1.02, 0.89), dayFactor);
    float3 coolSky = lerp(float3(0.92, 0.97, 1.09), float3(0.94, 0.99, 1.07), dayFactor);
    hdr *= lerp(float3(1.0, 1.0, 1.0), warmSun, hiW * 0.45 * 0.65);
    hdr *= lerp(float3(1.0, 1.0, 1.0), coolSky, shW * 0.45 * 0.45);
    hdr *= 1.04;
    col = lerp(LinearToSRGB(hdr / (1.0 + hdr * 0.35)), ApplyAgX(hdr), 0.82);

    // 6. Miami palette (0.55)
    float3 hsv = RGBtoHSV(saturate(col));
    float satGate = smoothstep(0.08, 0.22, hsv.y);
    float skySatGate = smoothstep(0.28, 0.50, hsv.y);
    float wAqua = HueWeight(hsv.x, 0.49, 0.11) * satGate;
    hsv.x = lerp(hsv.x, 0.505, wAqua * 0.55 * 0.32);
    hsv.y = saturate(hsv.y + wAqua * 0.55 * 0.22 * (1.0 - hsv.y * 0.65));
    float wSky = HueWeight(hsv.x, 0.61, 0.10) * skySatGate;
    hsv.x = lerp(hsv.x, 0.585, wSky * 0.55 * 0.26);
    hsv.y = saturate(hsv.y + wSky * 0.55 * 0.18 * (1.0 - hsv.y * 0.55));
    float wLeaf = HueWeight(hsv.x, 0.27, 0.11) * satGate;
    hsv.x = lerp(hsv.x, 0.31, wLeaf * 0.55 * 0.22);
    hsv.y = saturate(hsv.y + wLeaf * 0.55 * 0.18 * (1.0 - hsv.y * 0.60));
    float wNeon = max(HueWeight(hsv.x, 0.96, 0.11), HueWeight(hsv.x, 0.04, 0.06)) * smoothstep(0.14, 0.34, hsv.y);
    hsv.y = saturate(hsv.y + wNeon * 0.55 * 0.16 * (1.0 - hsv.y * 0.65));
    col = HSVtoRGB(hsv);

    if (vce_vignette > 0.001) {
        col *= 1.0 - smoothstep(0.30, 1.18, dist2 * 2.1) * vce_vignette;
    }
    dst_tex[id.xy] = float4(from_srgb_work(saturate(col)), 1.0);
}

[numthreads(8, 8, 1)]
void realcam_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    float2 texcoord = (float2(id.xy) + 0.5) / float2(width, height);
    float aspect = float(width) / max(float(height), 1.0);

    float2 sway = float2(0.0, 0.0);
    float rollRad = 0.0;
    if (rc_sway > 0.001) {
        float sx = sin(time_sec * 0.65) * 0.65 + sin(time_sec * 1.15 + 1.4) * 0.35;
        float sy = sin(time_sec * 0.95 + 0.7) * 0.70 + cos(time_sec * 1.45 + 2.1) * 0.30;
        sway = float2(sx, sy) * (rc_sway * 0.0038);
        rollRad = sin(time_sec * 0.55 + 0.5) * (rc_sway * 0.0022);
    }

    float2 p = (texcoord - 0.5) * 2.0;
    if (abs(rollRad) > 0.0001) {
        float sr = sin(rollRad), cr = cos(rollRad);
        float2 paR = float2(p.x * aspect, p.y);
        p = float2((paR.x * cr - paR.y * sr) / aspect, paR.x * sr + paR.y * cr);
    }
    float2 pa = float2(p.x * aspect, p.y);
    float r2 = dot(pa, pa);
    float maxR2 = (rc_lens_curve >= 0.0) ? (aspect * aspect + 1.0) : 0.0;
    float norm = 1.0 + rc_lens_curve * maxR2;
    float scale = (1.0 + rc_lens_curve * r2) / max(norm * rc_zoom * 1.018, 0.01);
    float2 uv = (p * scale) * 0.5 + 0.5 + sway;

    float2 fromCenter = uv - 0.5;
    float dist2 = dot(fromCenter, fromCenter);
    float edgeMask = saturate(dist2 * 3.2);

    float2 caShift = fromCenter * (rc_ca * 0.0032 * edgeMask);
    float3 col = float3(
        sample_src(uv + caShift).r,
        sample_src(uv).g,
        sample_src(uv - caShift).b
    );

    if (rc_clarity > 0.001 || rc_edge_soft > 0.001) {
        float2 px = (2.2 / float2(width, height));
        float3 localAvg = (
            sample_src(uv + float2(px.x, px.y)) + sample_src(uv + float2(-px.x, px.y)) +
            sample_src(uv + float2(px.x, -px.y)) + sample_src(uv + float2(-px.x, -px.y))
        ) * 0.25;
        if (rc_clarity > 0.001) {
            float lumaC = dot(col, float3(0.2126, 0.7152, 0.0722));
            float midMask = 1.0 - abs(lumaC * 2.0 - 1.0);
            col += clamp(col - localAvg, -0.15, 0.15) * (rc_clarity * (0.55 + 0.45 * midMask) * (1.0 - edgeMask * 0.5));
        }
        if (rc_edge_soft > 0.001) {
            col = lerp(col, localAvg, rc_edge_soft * edgeMask * 0.85);
        }
    }

    if (rc_halation > 0.001) {
        float2 hp1 = 5.5 / float2(width, height);
        float2 hp2 = 11.0 / float2(width, height);
        float3 halo = float3(0.0, 0.0, 0.0);
        float3 s0 = sample_src(uv + float2(hp1.x, 0.0));
        float3 s1 = sample_src(uv + float2(-hp1.x, 0.0));
        float3 s2 = sample_src(uv + float2(0.0, hp1.y));
        float3 s3 = sample_src(uv + float2(0.0, -hp1.y));
        float3 s4 = sample_src(uv + float2(hp2.x, hp2.y));
        float3 s5 = sample_src(uv + float2(-hp2.x, hp2.y));
        float3 s6 = sample_src(uv + float2(hp2.x, -hp2.y));
        float3 s7 = sample_src(uv + float2(-hp2.x, -hp2.y));
        halo += s0 * smoothstep(0.66, 1.02, dot(s0, float3(0.2126, 0.7152, 0.0722)));
        halo += s1 * smoothstep(0.66, 1.02, dot(s1, float3(0.2126, 0.7152, 0.0722)));
        halo += s2 * smoothstep(0.66, 1.02, dot(s2, float3(0.2126, 0.7152, 0.0722)));
        halo += s3 * smoothstep(0.66, 1.02, dot(s3, float3(0.2126, 0.7152, 0.0722)));
        halo += s4 * smoothstep(0.66, 1.02, dot(s4, float3(0.2126, 0.7152, 0.0722))) * 0.75;
        halo += s5 * smoothstep(0.66, 1.02, dot(s5, float3(0.2126, 0.7152, 0.0722))) * 0.75;
        halo += s6 * smoothstep(0.66, 1.02, dot(s6, float3(0.2126, 0.7152, 0.0722))) * 0.75;
        halo += s7 * smoothstep(0.66, 1.02, dot(s7, float3(0.2126, 0.7152, 0.0722))) * 0.75;
        col += (halo / 7.0) * float3(1.04, 0.99, 0.94) * (rc_halation * 0.42);
    }

    float2 ae = aux_tex0.Load(int3(0, 0, 0)).rg;
    float adaptedLuma = (ae.r > 0.001) ? ae.r : 0.42;
    float aeGain = clamp(0.40 / max(adaptedLuma, 0.12), 0.76, 1.38);
    col *= rc_exposure * lerp(1.0, aeGain, rc_auto_exp);

    if (rc_veiling > 0.001 && ae.g > 0.01) {
        float glareMask = 0.55 + 0.45 * (1.0 - saturate(dist2 * 1.4));
        col += float3(0.055, 0.058, 0.064) * (rc_veiling * ae.g * glareMask);
    }

    if (rc_sh_lift > 0.001 || rc_sky_tint > 0.001) {
        float lumaS = dot(col, float3(0.2126, 0.7152, 0.0722));
        float shadowMask = pow(saturate(1.0 - lumaS), 2.8);
        if (rc_sh_lift > 0.001) col += col * (rc_sh_lift * 1.6 * shadowMask) + (rc_sh_lift * 0.12 * shadowMask);
        if (rc_sky_tint > 0.001) col *= lerp(float3(1.0, 1.0, 1.0), float3(0.93, 0.97, 1.08), rc_sky_tint * shadowMask);
    }
    col = saturate((col - 0.5) * rc_contrast + 0.5);

    if (rc_hi_clip > 0.001) {
        float luma = dot(col, float3(0.2126, 0.7152, 0.0722));
        float hi = smoothstep(0.65, 1.12, luma);
        col = lerp(col, col + hi * rc_hi_clip * float3(0.36, 0.36, 0.34), rc_hi_clip);
        float lumaHi = dot(col, float3(0.2126, 0.7152, 0.0722));
        col = lerp(col, float3(lumaHi, lumaHi, lumaHi), saturate(hi * (0.45 + rc_hi_clip * 0.95)) * 0.62);
        col = col / (1.0 + max(col - 0.84, 0.0) * 0.35);
    }

    float lumaV = dot(col, float3(0.2126, 0.7152, 0.0722));
    if (abs(rc_vibrance) > 0.001 || abs(rc_saturation - 1.0) > 0.001) {
        float curSat = max(col.r, max(col.g, col.b)) - min(col.r, min(col.g, col.b));
        col = lerp(float3(lumaV, lumaV, lumaV), col, rc_saturation * (1.0 + rc_vibrance * (1.0 - saturate(curSat * 1.35))));
    }
    if (abs(rc_warmth) > 0.0005) {
        col.r *= (1.0 + rc_warmth);
        col.b *= (1.0 - rc_warmth);
    }
    if (rc_vignette > 0.001) {
        float2 vigOffset = sway * (3.2 * rc_dyn_vig);
        float2 vigCoord = (texcoord - 0.5) - vigOffset;
        col *= 1.0 - smoothstep(0.22, 1.16, dot(vigCoord, vigCoord) * 2.25) * rc_vignette;
    }
    if (rc_grain > 0.0005) {
        float seed = frac(float(frame_count) * 0.137) * 512.0;
        float nL = Hash12(float2(id.xy) + seed) - 0.5;
        float lowLight = pow(saturate(1.0 - lumaV), 1.8);
        float isoBoost = lerp(1.65, 0.85, saturate(adaptedLuma * 2.2));
        col += nL * rc_grain * lerp(0.18, 1.35, lowLight) * isoBoost;
        if (rc_chroma_noise > 0.001 && lowLight > 0.15) {
            float nR = Hash12(float2(id.xy) + seed + 17.3) - 0.5;
            float nB = Hash12(float2(id.xy) + seed + 53.7) - 0.5;
            col += float3(nR, -0.5 * (nR + nB), nB) * (rc_grain * rc_chroma_noise * 1.45 * lowLight * isoBoost);
        }
    }
    dst_tex[id.xy] = float4(from_srgb_work(saturate(col)), 1.0);
}
";

#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    width: u32,
    height: u32,
    frame_count: u32,
    is_linear: u32,
    time_sec: f32,
    dt_sec: f32,
    vce_vignette: f32,
    rc_zoom: f32,
    rc_lens_curve: f32,
    rc_sway: f32,
    rc_vibrance: f32,
    rc_saturation: f32,
    rc_clarity: f32,
    rc_contrast: f32,
    rc_exposure: f32,
    rc_auto_exp: f32,
    rc_halation: f32,
    rc_veiling: f32,
    rc_sky_tint: f32,
    rc_hi_clip: f32,
    rc_sh_lift: f32,
    rc_warmth: f32,
    rc_ca: f32,
    rc_edge_soft: f32,
    rc_vignette: f32,
    rc_grain: f32,
    rc_chroma_noise: f32,
    rc_dyn_vig: f32,
}

struct Pass {
    root: ID3D12RootSignature,
    meter_update: ID3D12PipelineState,
    vce_mip1: ID3D12PipelineState,
    vce_mip_down: ID3D12PipelineState,
    vce_local_h: ID3D12PipelineState,
    vce_local_v: ID3D12PipelineState,
    vce_main: ID3D12PipelineState,
    realcam_main: ID3D12PipelineState,
}

unsafe impl Send for Pass {}
unsafe impl Sync for Pass {}

struct Targets {
    width: u32,
    height: u32,
    format: DXGI_FORMAT,
    src: ID3D12Resource,
    dst: ID3D12Resource,
    meter: [ID3D12Resource; 2],
    meter_idx: usize,
    mip1: ID3D12Resource,
    mip2: ID3D12Resource,
    mip3: ID3D12Resource,
    local_a: ID3D12Resource,
    local_b: ID3D12Resource,
    heap: ID3D12DescriptorHeap,
    step: u32,
}

unsafe impl Send for Targets {}
unsafe impl Sync for Targets {}

static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
static TARGETS: Mutex<Option<Targets>> = Mutex::new(None);

fn view_formats(format: DXGI_FORMAT) -> Option<(DXGI_FORMAT, DXGI_FORMAT, bool)> {
    match format {
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => {
            Some((DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, false))
        }
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => {
            Some((DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM, false))
        }
        DXGI_FORMAT_R10G10B10A2_UNORM => {
            Some((DXGI_FORMAT_R10G10B10A2_TYPELESS, DXGI_FORMAT_R10G10B10A2_UNORM, false))
        }
        DXGI_FORMAT_R16G16B16A16_FLOAT => {
            Some((DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R16G16B16A16_FLOAT, true))
        }
        _ => None,
    }
}

fn compile_pso(device: &ID3D12Device, root: &ID3D12RootSignature, entry: windows::core::PCSTR) -> Result<ID3D12PipelineState, String> {
    let code = crate::host::compile(SOURCE, entry, windows::core::s!("cs_5_1"))
        .map_err(|e| format!("postfx compile error: {e}"))?;
    unsafe {
        device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
            .map_err(|e| format!("postfx pso error: {e}"))
    }
}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    let res = PASS.get_or_init(|| {
        let ranges = [
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 6,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 0,
            },
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                NumDescriptors: 1,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 6,
            },
        ];
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: (std::mem::size_of::<Params>() / 4) as u32,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let root: ID3D12RootSignature = unsafe {
            let mut blob = None;
            let mut err = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1_0, &mut blob, Some(&mut err))
                .map_err(|e| format!("postfx root serialize: {e}"))?;
            let blob = blob.ok_or_else(|| "postfx root blob missing".to_owned())?;
            device
                .CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))
                .map_err(|e| format!("postfx create root: {e}"))?
        };
        Ok(Pass {
            meter_update: compile_pso(device, &root, windows::core::s!("meter_update"))?,
            vce_mip1: compile_pso(device, &root, windows::core::s!("vce_mip1"))?,
            vce_mip_down: compile_pso(device, &root, windows::core::s!("vce_mip_down"))?,
            vce_local_h: compile_pso(device, &root, windows::core::s!("vce_local_h"))?,
            vce_local_v: compile_pso(device, &root, windows::core::s!("vce_local_v"))?,
            vce_main: compile_pso(device, &root, windows::core::s!("vce_main"))?,
            realcam_main: compile_pso(device, &root, windows::core::s!("realcam_main"))?,
            root,
        })
    });
    match res {
        Ok(p) => Ok(p),
        Err(e) => {
            if !FAILED.swap(true, Relaxed) {
                tracing::warn!("postfx disabled: {e}");
            }
            Err(e.clone())
        }
    }
}

fn make_tex(device: &ID3D12Device, w: u32, h: u32, format: DXGI_FORMAT, uav: bool) -> Result<ID3D12Resource, String> {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let flags = if uav { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(w.max(1)),
        Height: h.max(1),
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: flags,
        ..Default::default()
    };
    let mut res: Option<ID3D12Resource> = None;
    unsafe {
        device
            .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut res)
            .map_err(|e| format!("postfx texture {w}x{h}: {e}"))?;
    }
    res.ok_or_else(|| "postfx texture missing".to_owned())
}

fn ensure_targets<'a>(
    guard: &'a mut Option<Targets>,
    device: &ID3D12Device,
    width: u32,
    height: u32,
    format: DXGI_FORMAT,
    typeless: DXGI_FORMAT,
) -> Result<&'a mut Targets, String> {
    let matches = guard.as_ref().is_some_and(|t| t.width == width && t.height == height && t.format == format);
    if !matches {
        let src = make_tex(device, width, height, typeless, false)?;
        let dst = make_tex(device, width, height, typeless, true)?;
        let meter = [
            make_tex(device, 1, 1, DXGI_FORMAT_R16G16_FLOAT, true)?,
            make_tex(device, 1, 1, DXGI_FORMAT_R16G16_FLOAT, true)?,
        ];
        let mip1 = make_tex(device, (width / 2).max(1), (height / 2).max(1), DXGI_FORMAT_R16G16B16A16_FLOAT, true)?;
        let mip2 = make_tex(device, (width / 4).max(1), (height / 4).max(1), DXGI_FORMAT_R16G16B16A16_FLOAT, true)?;
        let mip3 = make_tex(device, (width / 8).max(1), (height / 8).max(1), DXGI_FORMAT_R16G16B16A16_FLOAT, true)?;
        let local_a = make_tex(device, (width / 4).max(1), (height / 4).max(1), DXGI_FORMAT_R16_FLOAT, true)?;
        let local_b = make_tex(device, (width / 4).max(1), (height / 4).max(1), DXGI_FORMAT_R16_FLOAT, true)?;
        // 8 slots * 7 descriptors = 56 shader-visible descriptors per frame dispatch
        let heap: ID3D12DescriptorHeap = unsafe {
            device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 56,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(|e| format!("postfx heap: {e}"))?
        };
        let step = unsafe { device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) };
        *guard = Some(Targets {
            width,
            height,
            format,
            src,
            dst,
            meter,
            meter_idx: 0,
            mip1,
            mip2,
            mip3,
            local_a,
            local_b,
            heap,
            step,
        });
    }
    Ok(guard.as_mut().unwrap())
}

fn write_srv(device: &ID3D12Device, dst: D3D12_CPU_DESCRIPTOR_HANDLE, res: &ID3D12Resource, fmt: DXGI_FORMAT) {
    let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: fmt,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
        },
    };
    unsafe { device.CreateShaderResourceView(res, Some(&desc), dst) };
}

fn write_uav(device: &ID3D12Device, dst: D3D12_CPU_DESCRIPTOR_HANDLE, res: &ID3D12Resource, fmt: DXGI_FORMAT) {
    let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: fmt,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
    };
    unsafe { device.CreateUnorderedAccessView(res, None, Some(&desc), dst) };
}

pub(crate) fn record(
    host: &Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    width: u32,
    height: u32,
    state: &mut D3D12_RESOURCE_STATES,
) {
    let mode = mode();
    if mode == OFF || FAILED.load(Relaxed) || width == 0 || height == 0 {
        return;
    }
    let Some((typeless, view_fmt, is_linear)) = view_formats(format) else { return };
    let Ok(p) = pass(&host.device) else { return };
    let mut guard = TARGETS.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(t) = ensure_targets(&mut guard, &host.device, width, height, format, typeless) else { return };

    let now = Instant::now();
    let start = *START.get_or_init(|| now);
    let dt = {
        let mut last = LAST_TICK.lock().unwrap_or_else(|e| e.into_inner());
        let dt = last.map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f32().clamp(0.001, 0.1));
        *last = Some(now);
        dt
    };
    let frame_count = FRAME_COUNT.fetch_add(1, Relaxed);
    let combined = mode == COMBINED;
    let mut params = Params {
        width,
        height,
        frame_count,
        is_linear: u32::from(is_linear),
        time_sec: now.duration_since(start).as_secs_f32(),
        dt_sec: dt,
        vce_vignette: if combined { 0.0 } else { 0.14 },
        rc_zoom: if combined { 1.04 } else { 1.05 },
        rc_lens_curve: if combined { 0.032 } else { 0.045 },
        rc_sway: if combined { 0.65 } else { 0.75 },
        rc_vibrance: if combined { 0.0 } else { 0.26 },
        rc_saturation: if combined { 1.0 } else { 0.94 },
        rc_clarity: if combined { 0.0 } else { 0.28 },
        rc_contrast: if combined { 1.0 } else { 1.02 },
        rc_exposure: if combined { 1.0 } else { 1.09 },
        rc_auto_exp: if combined { 0.0 } else { 0.55 },
        rc_halation: if combined { 0.0 } else { 0.38 },
        rc_veiling: if combined { 0.0 } else { 0.22 },
        rc_sky_tint: if combined { 0.0 } else { 0.20 },
        rc_hi_clip: if combined { 0.0 } else { 0.30 },
        rc_sh_lift: if combined { 0.0 } else { 0.14 },
        rc_warmth: if combined { 0.0 } else { -0.015 },
        rc_ca: if combined { 0.08 } else { 0.40 },
        rc_edge_soft: if combined { 0.04 } else { 0.18 },
        rc_vignette: if combined { 0.12 } else { 0.24 },
        rc_grain: if combined { 0.007 } else { 0.022 },
        rc_chroma_noise: if combined { 0.15 } else { 0.40 },
        rc_dyn_vig: if combined { 0.40 } else { 0.45 },
    };

    let meter_prev = &t.meter[t.meter_idx];
    let meter_curr = &t.meter[1 - t.meter_idx];
    t.meter_idx = 1 - t.meter_idx;

    let cpu_base = unsafe { t.heap.GetCPUDescriptorHandleForHeapStart() };
    let gpu_base = unsafe { t.heap.GetGPUDescriptorHandleForHeapStart() };
    let slot_cpu = |pass_idx: usize, reg: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
        ptr: cpu_base.ptr + ((pass_idx * 7 + reg) as u32 * t.step) as usize,
    };
    let slot_gpu = |pass_idx: usize| D3D12_GPU_DESCRIPTOR_HANDLE {
        ptr: gpu_base.ptr + ((pass_idx * 7) as u32 * t.step) as u64,
    };

    let srv_res = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    let uav_res = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

    unsafe {
        if *state != D3D12_RESOURCE_STATE_COPY_SOURCE {
            list.ResourceBarrier(&[transition(back, *state, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            *state = D3D12_RESOURCE_STATE_COPY_SOURCE;
        }
        list.ResourceBarrier(&[transition(&t.src, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]);
        list.CopyResource(&t.src, back);
        list.ResourceBarrier(&[transition(&t.src, D3D12_RESOURCE_STATE_COPY_DEST, srv_res)]);

        list.SetDescriptorHeaps(&[Some(t.heap.clone())]);
        list.SetComputeRootSignature(&p.root);

        let consts_len = (std::mem::size_of::<Params>() / 4) as u32;
        let bind_and_run = |pass_idx: usize, pso: &ID3D12PipelineState, p_ref: &Params, gx: u32, gy: u32| {
            list.SetPipelineState(pso);
            list.SetComputeRoot32BitConstants(0, consts_len, (p_ref as *const Params).cast(), 0);
            list.SetComputeRootDescriptorTable(1, slot_gpu(pass_idx));
            list.Dispatch(gx, gy, 1);
        };

        // Pass 0: meter_update
        write_srv(&host.device, slot_cpu(0, 0), &t.src, view_fmt);
        write_srv(&host.device, slot_cpu(0, 1), meter_prev, DXGI_FORMAT_R16G16_FLOAT);
        write_uav(&host.device, slot_cpu(0, 6), meter_curr, DXGI_FORMAT_R16G16_FLOAT);
        list.ResourceBarrier(&[
            transition(meter_prev, D3D12_RESOURCE_STATE_COMMON, srv_res),
            transition(meter_curr, D3D12_RESOURCE_STATE_COMMON, uav_res),
        ]);
        bind_and_run(0, &p.meter_update, &params, 1, 1);
        list.ResourceBarrier(&[
            transition(meter_curr, uav_res, srv_res),
            transition(meter_prev, srv_res, D3D12_RESOURCE_STATE_COMMON),
        ]);

        let run_vce = mode == VICE_CITY_EVOLVED || mode == COMBINED;
        let run_rc = mode == REAL_CAM || mode == COMBINED;

        if run_vce {
            // Pass 1: mip1 (w/2, h/2)
            let (w1, h1) = ((width / 2).max(1), (height / 2).max(1));
            let (w2, h2) = ((width / 4).max(1), (height / 4).max(1));
            let (w3, h3) = ((width / 8).max(1), (height / 8).max(1));
            write_srv(&host.device, slot_cpu(1, 0), &t.src, view_fmt);
            write_uav(&host.device, slot_cpu(1, 6), &t.mip1, DXGI_FORMAT_R16G16B16A16_FLOAT);
            list.ResourceBarrier(&[transition(&t.mip1, D3D12_RESOURCE_STATE_COMMON, uav_res)]);
            bind_and_run(1, &p.vce_mip1, &params, w1.div_ceil(8), h1.div_ceil(8));
            list.ResourceBarrier(&[
                transition(&t.mip1, uav_res, srv_res),
                transition(&t.mip2, D3D12_RESOURCE_STATE_COMMON, uav_res),
            ]);

            // Pass 2: mip2 (w/4, h/4)
            let mut p2 = params;
            p2.width = w2;
            p2.height = h2;
            p2.dt_sec = 2.5;
            write_srv(&host.device, slot_cpu(2, 1), &t.mip1, DXGI_FORMAT_R16G16B16A16_FLOAT);
            write_uav(&host.device, slot_cpu(2, 6), &t.mip2, DXGI_FORMAT_R16G16B16A16_FLOAT);
            bind_and_run(2, &p.vce_mip_down, &p2, w2.div_ceil(8), h2.div_ceil(8));
            list.ResourceBarrier(&[
                transition(&t.mip2, uav_res, srv_res),
                transition(&t.mip3, D3D12_RESOURCE_STATE_COMMON, uav_res),
            ]);

            // Pass 3: mip3 (w/8, h/8)
            let mut p3 = params;
            p3.width = w3;
            p3.height = h3;
            p3.dt_sec = 5.0;
            write_srv(&host.device, slot_cpu(3, 1), &t.mip2, DXGI_FORMAT_R16G16B16A16_FLOAT);
            write_uav(&host.device, slot_cpu(3, 6), &t.mip3, DXGI_FORMAT_R16G16B16A16_FLOAT);
            bind_and_run(3, &p.vce_mip_down, &p3, w3.div_ceil(8), h3.div_ceil(8));
            list.ResourceBarrier(&[
                transition(&t.mip3, uav_res, srv_res),
                transition(&t.local_a, D3D12_RESOURCE_STATE_COMMON, uav_res),
            ]);

            // Pass 4: local_h
            write_srv(&host.device, slot_cpu(4, 0), &t.src, view_fmt);
            write_uav(&host.device, slot_cpu(4, 6), &t.local_a, DXGI_FORMAT_R16_FLOAT);
            bind_and_run(4, &p.vce_local_h, &params, w2.div_ceil(8), h2.div_ceil(8));
            list.ResourceBarrier(&[
                transition(&t.local_a, uav_res, srv_res),
                transition(&t.local_b, D3D12_RESOURCE_STATE_COMMON, uav_res),
            ]);

            // Pass 5: local_v
            write_srv(&host.device, slot_cpu(5, 1), &t.local_a, DXGI_FORMAT_R16_FLOAT);
            write_uav(&host.device, slot_cpu(5, 6), &t.local_b, DXGI_FORMAT_R16_FLOAT);
            bind_and_run(5, &p.vce_local_v, &params, w2.div_ceil(8), h2.div_ceil(8));
            list.ResourceBarrier(&[
                transition(&t.local_b, uav_res, srv_res),
                transition(&t.dst, D3D12_RESOURCE_STATE_COMMON, uav_res),
            ]);

            // Pass 6: vce_main -> dst
            write_srv(&host.device, slot_cpu(6, 0), &t.src, view_fmt);
            write_srv(&host.device, slot_cpu(6, 1), meter_curr, DXGI_FORMAT_R16G16_FLOAT);
            write_srv(&host.device, slot_cpu(6, 2), &t.local_b, DXGI_FORMAT_R16_FLOAT);
            write_srv(&host.device, slot_cpu(6, 3), &t.mip1, DXGI_FORMAT_R16G16B16A16_FLOAT);
            write_srv(&host.device, slot_cpu(6, 4), &t.mip2, DXGI_FORMAT_R16G16B16A16_FLOAT);
            write_srv(&host.device, slot_cpu(6, 5), &t.mip3, DXGI_FORMAT_R16G16B16A16_FLOAT);
            write_uav(&host.device, slot_cpu(6, 6), &t.dst, view_fmt);
            bind_and_run(6, &p.vce_main, &params, width.div_ceil(8), height.div_ceil(8));

            list.ResourceBarrier(&[
                transition(&t.mip1, srv_res, D3D12_RESOURCE_STATE_COMMON),
                transition(&t.mip2, srv_res, D3D12_RESOURCE_STATE_COMMON),
                transition(&t.mip3, srv_res, D3D12_RESOURCE_STATE_COMMON),
                transition(&t.local_a, srv_res, D3D12_RESOURCE_STATE_COMMON),
                transition(&t.local_b, srv_res, D3D12_RESOURCE_STATE_COMMON),
            ]);

            if run_rc {
                // Copy dst -> src so RealCam reads VCE output
                list.ResourceBarrier(&[
                    transition(&t.dst, uav_res, D3D12_RESOURCE_STATE_COPY_SOURCE),
                    transition(&t.src, srv_res, D3D12_RESOURCE_STATE_COPY_DEST),
                ]);
                list.CopyResource(&t.src, &t.dst);
                list.ResourceBarrier(&[
                    transition(&t.src, D3D12_RESOURCE_STATE_COPY_DEST, srv_res),
                    transition(&t.dst, D3D12_RESOURCE_STATE_COPY_SOURCE, uav_res),
                ]);
            }
        } else {
            list.ResourceBarrier(&[transition(&t.dst, D3D12_RESOURCE_STATE_COMMON, uav_res)]);
        }

        if run_rc {
            // Pass 7: realcam_main -> dst
            write_srv(&host.device, slot_cpu(7, 0), &t.src, view_fmt);
            write_srv(&host.device, slot_cpu(7, 1), meter_curr, DXGI_FORMAT_R16G16_FLOAT);
            write_uav(&host.device, slot_cpu(7, 6), &t.dst, view_fmt);
            bind_and_run(7, &p.realcam_main, &params, width.div_ceil(8), height.div_ceil(8));
        }

        list.ResourceBarrier(&[
            transition(meter_curr, srv_res, D3D12_RESOURCE_STATE_COMMON),
            transition(&t.src, srv_res, D3D12_RESOURCE_STATE_COMMON),
            transition(&t.dst, uav_res, D3D12_RESOURCE_STATE_COPY_SOURCE),
            transition(back, *state, D3D12_RESOURCE_STATE_COPY_DEST),
        ]);
        *state = D3D12_RESOURCE_STATE_COPY_DEST;
        list.CopyResource(back, &t.dst);
        list.ResourceBarrier(&[transition(&t.dst, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON)]);
    }
    let _ = &mut params;
}
