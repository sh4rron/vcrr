//! Raw reflections for Ray Reconstruction (`VCRR_RR_RAW`, on by default on a card with room for a ray a pixel, where Ray
//! Reconstruction runs from the start). With the title's own reflection filters patched out
//! before it runs (`apps/vcrr` `run.rs`), its reflection programs keep every ray they trace and
//! its resolves store each pixel's own sample (`vcrr_shader::emit::rr_raw`); Ray Reconstruction
//! rebuilds the reflections from those. Here: what the translated programs read for it
//! (`crate::draw` `host_word`), and the pass that keeps the reflections' brightness.
//!
//! The title's opaque reflection chain (its spatial filter and temporal resolve)
//! compresses samples with `x / (1 + s * Y(x))`,
//! averages them, and expands the mean with `/(1 - s * Y)`. That equals the weighted mean
//! `sum(w * x) / sum(w)` with `w(x) = 1 / (1 + s * Y(x))`: a bright sample counts less, while a
//! uniform bright surface keeps its level because all weights match.
//!
//! Under Ray Reconstruction the title filters are off and the plain opaque reflection resolve
//! (`4031c6c05fa7ec48`) stores each pixel's raw traced sample. Without weighting, Ray Reconstruction
//! converges to the plain mean, which is about twice as bright as stock DLSS Super Resolution on
//! floors that reflect a bright exterior source.
//!
//! This pass runs right after `4031c6c05fa7ec48` and applies the two-stage weight normalisation
//! directly to each pixel's own sample of the current frame, with no temporal history:
//!
//! 1. Stage 1 (spatial kernel, `s1 = cb[0x190] * exposure * in_scale`): over a small hashed group `G`
//!    of `K` nearby ray pixels with matching normal and roughness, form the weighted luma mean `A`
//!    and mean weight `mean_G(w1)`.
//! 2. Stage 2 (temporal resolve, `s2 = cb[0x90] * exposure * in_scale`): evaluate `w2(A)` and its
//!    mean `mean_W(w2(A))` over a 9x9 window `W` of matching pixels.
//! 3. Scale the pixel's own sample by `(w1(x) / mean_G(w1)) * (w2(A) / mean_W(w2(A)))`.
//!
//! By symmetry across `G`, the mean of the scaled samples matches the two-stage weighted mean
//! `E[A * w2(A)] / E[w2(A)]` while keeping each pixel's own sample independent of its neighbours.
//!
//! On rough surfaces (asphalt, dirt) the pixel gets that mean itself, taken over `W`, in place of its own sample:
//! one ray of so wide a lobe says little, and where the road comes out from under a moving car Ray Reconstruction has
//! no earlier frames to average. Single rays that met the car's dark underside stayed there as black specks. The
//! reflection of such a surface has no detail as small as `W`; smooth ones (chrome, paint, wet road) keep their own.

use std::ffi::CString;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R11G11B10_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32_TYPELESS};
use windows::core::PCSTR;

use crate::host::HostList;

/// Whether the title runs with raw reflections: decided once, before it runs.
pub fn on() -> bool {
    vcrr_shader::emit::rr_raw()
}

static FULL_GRID: AtomicBool = AtomicBool::new(false);

/// Whether the raw reflections trace a ray for every pixel, not one for each four: decided once
/// with [`on`], before the title runs ([`choose_grid`]).
pub fn full_grid() -> bool {
    FULL_GRID.load(Relaxed)
}

/// Decides [`full_grid`] by the card's memory (`crate::cardmem::room_for_full_grid`).
pub fn choose_grid() -> bool {
    let full = crate::cardmem::room_for_full_grid();
    FULL_GRID.store(full, Relaxed);
    full
}

/// Frame counter read by the reflection programs' ray numbers (`USER_REFLECTION_FRAME` dword 0).
pub(crate) fn reflection_sample_frame() -> u32 {
    (crate::queue::presented() + 1) as u32
}

/// Rays a pixel, as the code the reflection programs read (`USER_REFLECTION_FRAME` dword 1):
/// bits 0..=2 the opaque layer, 4..=6 glass, 8..=10 water, `4` every pixel's ray in each layer.
/// The translator takes this count as fixed (`lower.rs`, the ray budget cull).
pub(crate) const KEEP_ALL: u32 = 0x444;

/// Views per dispatch: samples, ray words, material (normal + roughness), exposure, scales, frame, lit target.
const RUN: u32 = 7;
const RUNS: u32 = 256;

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=9, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0))"
cbuffer Set : register(b0) {
    uint flags;
    float cpu_in_scale;
    float cpu_out_scale;
    float cpu_s1_const;
    float cpu_s2_const;
    float cpu_spatial_taps;
    uint win_radius;
    float max_rough_diff;
    float inv_rate;
};
Texture2D<float4> samples : register(t0);
Texture2D<uint> rays : register(t1);
Texture2D<float4> material : register(t2);
Texture2D<float4> exposure : register(t3);
ByteAddressBuffer scales_buf : register(t4);
ByteAddressBuffer frame_buf : register(t5);
RWTexture2D<uint> lit : register(u0);

static const float3 LUMA = float3(0.2125, 0.7154, 0.0721);

groupshared float2 tile_yr[1024];
groupshared uint tile_n[1024];
groupshared uint2 tile_c[1024];
groupshared float w2_tile[576];
groupshared float w1m_tile[256];
groupshared uint tile_has_traced;

uint hash_u32(uint x) {
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    x ^= x >> 16;
    return x;
}

float3 decode_normal(uint p) {
    float2 o = float2(p & 0xfffu, (p >> 12) & 0xfffu) * (2.0 / 4095.0) - 1.0;
    float z = 1.0 - abs(o.x) - abs(o.y);
    float t = saturate(-z);
    o.x += (o.x >= 0.0) ? -t : t;
    o.y += (o.y >= 0.0) ? -t : t;
    return normalize(float3(o.x, o.y, z));
}

// Pack unit normal as 3x10-bit signed [-511..511] in one uint so inner loops compare via integer dot.
uint pack_n10(float3 n) {
    int3 q = int3(round(clamp(n, -1.0, 1.0) * 511.0));
    return (uint(q.x) & 1023u) | ((uint(q.y) & 1023u) << 10) | ((uint(q.z) & 1023u) << 20);
}

int3 unpack_n10(uint p) {
    return int3(int(p << 22) >> 22, int(p << 12) >> 22, int(p << 2) >> 22);
}

// 0.9 * 511 * 511 = 235008.9
static const int NORMAL_DOT_MIN = 235009;

// The roughness from which a pixel starts to take its window's mean, and where it takes nothing else.
static const float WIDE_FROM = 0.35;
static const float WIDE_FULL = 0.6;

// R9G9B9E5.
uint packed(float3 colour) {
    colour = clamp(colour, 0.0, 65408.0);
    float top = max(colour.r, max(colour.g, colour.b));
    int exponent = max(-16, int(floor(log2(max(top, 1e-30))))) + 16;
    float unit = exp2(float(exponent) - 24.0);
    if (floor(top / unit + 0.5) >= 512.0) {
        exponent += 1;
        unit *= 2.0;
    }
    uint3 mantissa = uint3(floor(colour / unit + 0.5));
    return mantissa.r | (mantissa.g << 9) | (mantissa.b << 18) | (uint(exponent) << 27);
}

[RootSignature(RS)]
[numthreads(16, 16, 1)]
void weight_norm(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID, uint3 dtid : SV_DispatchThreadID) {
    uint width, height;
    lit.GetDimensions(width, height);
    uint rays_w, rays_h;
    rays.GetDimensions(rays_w, rays_h);
    bool half_rays = (rays_w != width || rays_h != height);
    int2 dims = int2(width, height);
    int2 base = int2(gid.xy) * 16 - 8;

    float in_scale = (flags & 1u) != 0u ? asfloat(scales_buf.Load(0u)) : cpu_in_scale;
    float out_scale = (flags & 1u) != 0u ? asfloat(scales_buf.Load(4u)) : cpu_out_scale;
    float s1_const = (flags & 2u) != 0u ? asfloat(frame_buf.Load(0x190u)) : cpu_s1_const;
    float s2_const = (flags & 2u) != 0u ? asfloat(frame_buf.Load(0x90u)) : cpu_s2_const;
    float spatial_taps = (flags & 2u) != 0u ? asfloat(frame_buf.Load(0x74u)) : cpu_spatial_taps;

    float exp_v = exposure[uint2(0, 0)].r;
    bool valid_params = isfinite(exp_v) && exp_v > 0.0
        && isfinite(in_scale) && in_scale > 0.0
        && isfinite(out_scale) && out_scale > 0.0
        && isfinite(s1_const) && s1_const >= 0.0
        && isfinite(s2_const) && s2_const > 0.0;
    float s1 = valid_params ? max(s1_const * in_scale * exp_v, 0.0) : 0.0;
    float s2 = valid_params ? max(s2_const * in_scale * exp_v, 0.0) : 0.0;
    float out_mul = valid_params ? (in_scale * out_scale) : 1.0;
    uint group_size = (isfinite(spatial_taps) && spatial_taps >= 1.0)
        ? (1u + min(uint(round(spatial_taps)), 24u))
        : 3u;

    uint tid = gtid.y * 16u + gtid.x;
    if (tid == 0u) {
        tile_has_traced = 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    // Step 1: load 32x32 halo of (luma, roughness) and pre-decoded 10-bit unit normal into group
    // memory. Shifting by (8, 8) mod 32 makes (ox=0, oy=0) land on this thread's own output pixel
    // `dtid.xy`, keeping `own_word` and `own_rgb` in registers for Step 3.
    uint own_word = 0xffffffffu;
    float3 own_rgb = 0.0;
    [unroll]
    for (uint oy = 0; oy < 32; oy += 16) {
        [unroll]
        for (uint ox = 0; ox < 32; ox += 16) {
            uint lx = (gtid.x + 8u + ox) & 31u;
            uint ly = (gtid.y + 8u + oy) & 31u;
            int2 coord = base + int2(lx, ly);
            bool inside = coord.x >= 0 && coord.y >= 0 && coord.x < dims.x && coord.y < dims.y;
            float2 yr = float2(0.0, -1.0);
            uint npack = 0u;
            uint2 cpack = 0u;
            if (inside) {
                uint word = rays[half_rays ? (uint2(coord) >> 1) : uint2(coord)];
                if (ox == 0u && oy == 0u) {
                    own_word = word;
                }
                if (word != 0xffffffffu && (word & 0x20000000u) == 0u) {
                    float3 c = samples[uint2(coord)].rgb;
                    c = isfinite(c) ? max(c, 0.0) : 0.0;
                    if (ox == 0u && oy == 0u) {
                        own_rgb = c;
                        tile_has_traced = 1u;
                    }
                    float4 mat = material[uint2(coord)];
                    uint3 b = uint3(saturate(mat.rgb) * 255.0 + 0.5);
                    yr = float2(dot(c, LUMA), mat.a);
                    cpack = uint2(f32tof16(c.r) | (f32tof16(c.g) << 16), f32tof16(c.b));
                    npack = pack_n10(decode_normal(b.r | (b.g << 8) | (b.b << 16)));
                }
            }
            tile_yr[ly * 32u + lx] = yr;
            tile_n[ly * 32u + lx] = npack;
            tile_c[ly * 32u + lx] = cpack;
        }
    }
    GroupMemoryBarrierWithGroupSync();

    // Early out when the 16x16 output tile has no traced reflection pixels (sky/matte tiles).
    if (tile_has_traced == 0u) {
        if (dtid.x < width && dtid.y < height && own_word != 0xffffffffu && (own_word & 0x20000000u) != 0u) {
            lit[dtid.xy] = 0u;
        }
        return;
    }

    // Step 2: compute w2(A) for the 24x24 inner region and mean_G(w1) for the 16x16 output tile.
    for (uint idx = tid; idx < 576u; idx += 256u) {
        uint wy = idx / 24u;
        uint wx = idx - wy * 24u;
        uint lx = wx + 4u;
        uint ly = wy + 4u;
        float2 yr0 = tile_yr[ly * 32u + lx];
        if (yr0.y < 0.0) {
            w2_tile[wy * 24u + wx] = -1.0;
            continue;
        }
        float y0 = yr0.x;
        float r0 = yr0.y;
        int3 n0 = unpack_n10(tile_n[ly * 32u + lx]);
        float w1_0 = 1.0 / (1.0 + s1 * y0);
        float sum_wy = w1_0 * y0;
        float sum_w1 = w1_0;
        uint cnt = 1u;

        int2 gpos = base + int2(lx, ly);
        uint h0 = hash_u32(uint(gpos.x) * 1973u ^ uint(gpos.y) * 9277u ^ 17u);
        uint start = h0 % 81u;
        uint stride = 11u + 3u * ((h0 >> 8) & 15u);

        uint k = start;
        for (uint step = 0u; step < 81u && cnt < group_size; ++step) {
            if (k != 40u) {
                uint q = (k * 57u) >> 9u;
                int dy = int(q) - 4;
                int dx = int(k - q * 9u) - 4;
                uint nx = uint(int(lx) + dx);
                uint ny = uint(int(ly) + dy);
                float2 yrn = tile_yr[ny * 32u + nx];
                if (yrn.y >= 0.0 && abs(yrn.y - r0) <= max_rough_diff
                    && dot(unpack_n10(tile_n[ny * 32u + nx]), n0) >= NORMAL_DOT_MIN) {
                    float w1n = 1.0 / (1.0 + s1 * yrn.x);
                    sum_wy += w1n * yrn.x;
                    sum_w1 += w1n;
                    cnt += 1u;
                }
            }
            k += stride;
            if (k >= 81u)
                k -= 81u;
        }
        float a = sum_wy / sum_w1;
        w2_tile[wy * 24u + wx] = 1.0 / (1.0 + s2 * a);
        if (wx >= 4u && wx < 20u && wy >= 4u && wy < 20u) {
            w1m_tile[(wy - 4u) * 16u + (wx - 4u)] = sum_w1 / float(cnt);
        }
    }
    GroupMemoryBarrierWithGroupSync();

    // Step 3: average w2 over the matching window and scale this pixel's own sample.
    // Under fixed-rate sparse sub-sampling, untraced pixels (bit 29) write raw zero with no
    // neighbour copying, and traced pixels scale by `inv_rate = 4 / count` for unbiased energy.
    if (dtid.x >= width || dtid.y >= height)
        return;
    uint lx = gtid.x + 8u;
    uint ly = gtid.y + 8u;
    uint wx = gtid.x + 4u;
    uint wy = gtid.y + 4u;
    float2 yr0 = tile_yr[ly * 32u + lx];
    if (yr0.y < 0.0) {
        if (own_word != 0xffffffffu && (own_word & 0x20000000u) != 0u) {
            lit[dtid.xy] = 0u;
        }
        return;
    }
    // Adaptive tiers pass the 2-bit per-pixel rate tag in `own_word` bits 24..25:
    // - flags bit 2 (`adapt_sub`, codes 5..=6): tag 0..3 -> 16x, 8x, 4x, 2x
    // - flags bit 3 (`adapt_hi`, code 7): tag 0..3 -> 4x, 2x, 4/3x, 1x
    // Only hardware-RT pixels (bit 31 set) are sub-sampled by the ray budget cull pass;
    // non-RT SSR/fallback pixels (bit 31 clear) stay at 1.0x.
    uint tag = (own_word >> 24u) & 3u;
    float rt_scale = (flags & 4u) != 0u
        ? exp2(float(4u - tag))
        : ((flags & 8u) != 0u ? (4.0 / float(tag + 1u)) : inv_rate);
    float rate_scale = (own_word & 0x80000000u) != 0u ? rt_scale : 1.0;
    if (!valid_params) {
        if (rate_scale != 1.0) {
            lit[dtid.xy] = packed(own_rgb * rate_scale);
        }
        return;
    }

    float y0 = yr0.x;
    float r0 = yr0.y;
    int3 n0 = unpack_n10(tile_n[ly * 32u + lx]);
    int wr = int(min(win_radius, 4u));
    float sum_w2 = 0.0;
    float cnt_w2 = 0.0;
    float wide = smoothstep(WIDE_FROM, WIDE_FULL, r0);
    float4 mean = 0.0;
    if (wide > 0.0) {
        for (int dy = -wr; dy <= wr; ++dy) {
            uint wrow = uint(int(wy) + dy) * 24u;
            uint lrow = uint(int(ly) + dy) * 32u;
            for (int dx = -wr; dx <= wr; ++dx) {
                float w2n = w2_tile[wrow + uint(int(wx) + dx)];
                if (w2n <= 0.0)
                    continue;
                uint ti = lrow + uint(int(lx) + dx);
                float2 yrn = tile_yr[ti];
                if (abs(yrn.y - r0) > max_rough_diff)
                    continue;
                if (dot(unpack_n10(tile_n[ti]), n0) < NORMAL_DOT_MIN)
                    continue;
                sum_w2 += w2n;
                cnt_w2 += 1.0;
                uint2 cn = tile_c[ti];
                mean += float4(f16tof32(cn.x), f16tof32(cn.x >> 16), f16tof32(cn.y), 1.0) / (1.0 + s1 * yrn.x);
            }
        }
    } else {
        for (int dy = -wr; dy <= wr; ++dy) {
            uint wrow = uint(int(wy) + dy) * 24u;
            uint lrow = uint(int(ly) + dy) * 32u;
            for (int dx = -wr; dx <= wr; ++dx) {
                float w2n = w2_tile[wrow + uint(int(wx) + dx)];
                if (w2n <= 0.0)
                    continue;
                uint ti = lrow + uint(int(lx) + dx);
                if (abs(tile_yr[ti].y - r0) > max_rough_diff)
                    continue;
                if (dot(unpack_n10(tile_n[ti]), n0) < NORMAL_DOT_MIN)
                    continue;
                sum_w2 += w2n;
                cnt_w2 += 1.0;
            }
        }
    }
    float w1_0 = 1.0 / (1.0 + s1 * y0);
    float w1_m = w1m_tile[gtid.y * 16u + gtid.x];
    float w2_0 = w2_tile[wy * 24u + wx];
    float w2_m = cnt_w2 > 0.0 ? (sum_w2 / cnt_w2) : w2_0;
    // Flags bit 4: the pixel's own sample as traced, without the title's brightness weighting
    // (the rate and encoding scales kept).
    float weight = (flags & 16u) != 0u ? 1.0 : (w1_0 / w1_m) * (w2_0 / w2_m);
    float3 colour = own_rgb * weight;
    if (wide > 0.0 && mean.a > 0.0) {
        float3 m = mean.rgb / mean.a;
        // The second stage's mean, sum(A * w2(A)) / sum(w2(A)), with s2 * A = 1 / w2 - 1 (nothing to do on dark ones,
        // whose weights are all 1).
        float y = s2 * dot(m, LUMA);
        if (y > 0.001)
            m *= (cnt_w2 - sum_w2) / (sum_w2 * y);
        colour = lerp(colour, m, wide);
    }
    lit[dtid.xy] = packed(colour * out_mul * rate_scale);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    stage: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}

// SAFETY: immutable, free-threaded D3D12 objects; lists record their uses in the card's order.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

/// Compiles an HLSL compute shader (`cs_5_1`) using the system compiler.
fn compile_cs(source: &str, entry: &str) -> Result<Vec<u8>, String> {
    let name = CString::new(entry).map_err(|e| e.to_string())?;
    crate::host::compile(source, PCSTR(name.as_ptr().cast()), windows::core::s!("cs_5_1")).map_err(|e| e.to_string())
}

fn pass() -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = crate::host::host()?;
        let code = compile_cs(SOURCE, "weight_norm")
            .inspect_err(|error| tracing::warn!(%error, "Ray Reconstruction: reflection weight pass failed to compile"))
            .ok()?;
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: the bytecode outlives both calls; plain creations and queries.
        unsafe {
            let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code).ok()?;
            let stage = host.device.CreateComputePipelineState::<ID3D12PipelineState>(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            }).ok()?;
            let views: ID3D12DescriptorHeap = host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: RUN * RUNS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            }).ok()?;
            Some(Pass {
                root,
                stage,
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: host.device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
            })
        }
    }).as_ref()
}

/// The opaque ray pre-pass's ray words of this frame ([`note_rays`]), for [`apply`].
static RAYS: std::sync::Mutex<Option<std::sync::Arc<crate::resource::HostTexture>>> = std::sync::Mutex::new(None);
static RAN: AtomicU32 = AtomicU32::new(0);
static SKIPPED: AtomicUsize = AtomicUsize::new(0);

/// The opaque ray pre-pass (`fd8393c7f4e0e3da`) wrote its ray words to `rays` (table dword 136).
pub(crate) fn note_rays(rays: usize) {
    let copy = crate::resource::host_copy(rays as crate::object::This);
    *RAYS.lock().unwrap_or_else(|e| e.into_inner()) = copy;
}

/// Drops the noted opaque ray texture at a frame reset so an old alias-pool
/// texture is neither reused at the new render size nor kept pinning its heap.
pub(crate) fn clear() {
    *RAYS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A live GPU buffer range bound as a raw `ByteAddressBuffer` SRV (`t` slot).
#[derive(Clone)]
pub(crate) struct BufferSlice {
    pub buffer: ID3D12Resource,
    pub offset: u64,
    pub size: u32,
}

/// Writes a raw `ByteAddressBuffer` SRV for `slice` (or a null raw buffer view when `None`).
pub(crate) fn write_raw_buffer_srv(device: &ID3D12Device, slice: Option<&BufferSlice>, at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let buffer = |first: u64, count: u32| D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV { FirstElement: first, NumElements: count, Flags: D3D12_BUFFER_SRV_FLAG_RAW, ..Default::default() },
        },
    };
    match slice {
        Some(slice) => crate::byteviews::srv(device, &slice.buffer, &buffer(slice.offset / 4, slice.size / 4), 4, at),
        // SAFETY: a null raw buffer view into a slot of a heap of ours.
        None => unsafe { device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&buffer(0, 1)), at) },
    }
}

/// A UAV barrier for a single host resource.
pub(crate) fn uav_barrier(resource: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                // SAFETY: non-owning pointer valid through the `ResourceBarrier` call.
                pResource: unsafe { std::mem::transmute_copy(resource) },
            }),
        },
    }
}

/// The title's brightness constants for [`apply`]: on the card where the card holds them, else
/// read from title memory.
pub(crate) struct Inputs {
    pub scales_gpu: Option<BufferSlice>,
    pub frame_gpu: Option<BufferSlice>,
    pub in_scale: f32,
    pub out_scale: f32,
    pub s1_const: f32,
    pub s2_const: f32,
    pub spatial_taps: f32,
}

/// What [`apply`] needs of a title texture: its host copy and the layout it is in at this point.
fn texture(list: &HostList, this: usize) -> Option<(std::sync::Arc<crate::resource::HostTexture>, u32)> {
    let copy = crate::resource::host_copy(this as crate::object::This)?;
    let layout = list.layout_now(&copy)?;
    Some((copy, layout))
}

/// Scales the opaque resolve's own samples in `lit` (R32_UINT, RGB9E5) by the title's
/// two-stage brightness weighting (module header), right after the resolve, in `list`.
/// False (nothing recorded) where a texture is not what the pass reads.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply(
    list: &HostList,
    samples: usize,
    material: usize,
    material_words: Option<[u32; 10]>,
    exposure: usize,
    exposure_words: Option<[u32; 10]>,
    lit: usize,
    c: Inputs,
) -> Option<bool> {
    let rays = RAYS.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    if c.scales_gpu.is_none()
        && (!c.in_scale.is_finite() || !c.out_scale.is_finite() || c.in_scale <= 0.0 || c.out_scale <= 0.0)
    {
        return None;
    }
    if c.frame_gpu.is_none() && (!c.s1_const.is_finite() || !c.s2_const.is_finite() || c.s2_const <= 0.0) {
        return None;
    }
    let (Some(pass), Some(host)) = (pass(), crate::host::host()) else { return None };
    let [Some((to, to_layout)), Some((from, from_layout)), Some((mat, mat_layout)), Some((light, light_layout))] =
        [lit, samples, material, exposure].map(|t| texture(list, t))
    else {
        return None;
    };
    let rays_layout = list.layout_now(&rays)?;
    // The target takes unordered access where it is (the resolve just wrote it so).
    if !crate::barriers::unordered_layout(to_layout) {
        if SKIPPED.fetch_add(1, Relaxed) == 0 {
            tracing::info!(layout = to_layout, "Ray Reconstruction: reflection weight pass skipped, its target is not in an unordered access layout");
        }
        return None;
    }
    // SAFETY: live textures' descriptions.
    let [to_desc, from_desc, words_desc, mat_desc] =
        unsafe { [to.texture.GetDesc(), from.texture.GetDesc(), rays.texture.GetDesc(), mat.texture.GetDesc()] };
    let rays_ok = (words_desc.Width, words_desc.Height) == (to_desc.Width, to_desc.Height)
        || (words_desc.Width, words_desc.Height) == (to_desc.Width.div_ceil(2), to_desc.Height.div_ceil(2));
    if to_desc.Format != DXGI_FORMAT_R32_UINT
        || from_desc.Format != DXGI_FORMAT_R11G11B10_FLOAT
        || words_desc.Format != DXGI_FORMAT_R32_UINT
        || !rays_ok
        || [from_desc, mat_desc].iter().any(|d| (d.Width, d.Height) != (to_desc.Width, to_desc.Height))
    {
        if SKIPPED.fetch_add(1, Relaxed) == 0 {
            tracing::warn!(
                target = ?(to_desc.Width, to_desc.Height, to_desc.Format.0),
                samples = ?(from_desc.Width, from_desc.Height, from_desc.Format.0),
                rays = ?(words_desc.Width, words_desc.Height, words_desc.Format.0),
                material = ?(mat_desc.Width, mat_desc.Height, mat_desc.Format.0),
                "Ray Reconstruction: reflection weight pass skipped due to mismatched texture size or format"
            );
        }
        return None;
    }
    let win_radius: u32 = 4;
    // The read textures to a shader resource layout and back where they are not in one already.
    let mut to_read = Vec::new();
    let mut back = Vec::new();
    for (copy, layout) in [(&from, from_layout), (&rays, rays_layout), (&mat, mat_layout), (&light, light_layout)] {
        if !crate::barriers::shader_read_layout(layout) {
            let [there, home] = crate::barriers::around(&copy.texture, crate::barriers::WHOLE, layout, crate::barriers::ACCESS_SHADER_RESOURCE);
            to_read.push(there);
            back.push(home);
        }
    }
    let (base_cpu, base_gpu, step, heaps_kept) = match list.take_bound_ring_run(RUN as usize) {
        Some((cpu, gpu, step)) => (cpu, gpu, step, true),
        None => {
            let first = pass.next.fetch_add(1, Relaxed) % RUNS * RUN;
            let cpu = pass.cpu + (first * pass.step) as usize;
            let gpu = pass.gpu + u64::from(first * pass.step);
            (cpu, gpu, pass.step, false)
        }
    };
    let cpu = |k: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: base_cpu + (k * step) as usize };
    let mat_srv = material_words.map(|w| crate::descriptor::host::srv_desc(&w));
    let exp_srv = exposure_words.map(|w| crate::descriptor::host::srv_desc(&w));
    // Every ray of the opaque layer is traced ([`KEEP_ALL`]): no adaptive rate, no rate scale.
    let flags = u32::from(c.scales_gpu.is_some()) | (u32::from(c.frame_gpu.is_some()) << 1);
    let root_constants: [u32; 9] = [
        flags,
        c.in_scale.to_bits(),
        c.out_scale.to_bits(),
        c.s1_const.to_bits(),
        c.s2_const.to_bits(),
        c.spatial_taps.to_bits(),
        win_radius,
        0.1f32.to_bits(),
        1.0f32.to_bits(),
    ];
    let l = &list.list;
    // SAFETY: an open list; every texture and buffer is live and held by the list below; the
    // views go into either the currently bound title heap's PlaneRing (fence-guarded) or pass.views.
    unsafe {
        host.device.CreateShaderResourceView(&from.texture, None, cpu(0));
        host.device.CreateShaderResourceView(&rays.texture, None, cpu(1));
        host.device.CreateShaderResourceView(&mat.texture, mat_srv.as_ref().map(|d| d as *const _), cpu(2));
        host.device.CreateShaderResourceView(&light.texture, exp_srv.as_ref().map(|d| d as *const _), cpu(3));
        write_raw_buffer_srv(&host.device, c.scales_gpu.as_ref(), cpu(4));
        write_raw_buffer_srv(&host.device, c.frame_gpu.as_ref(), cpu(5));
        host.device.CreateUnorderedAccessView(&to.texture, None, None, cpu(6));
        crate::barriers::record_textures(l, &to_read);
        l.ResourceBarrier(&[uav_barrier(&to.texture)]);
        if !heaps_kept {
            l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        }
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.stage);
        l.SetComputeRoot32BitConstants(0, root_constants.len() as u32, root_constants.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: base_gpu });
        l.Dispatch((to_desc.Width as u32).div_ceil(16), to_desc.Height.div_ceil(16), 1);
        l.ResourceBarrier(&[uav_barrier(&to.texture)]);
        crate::barriers::record_textures(l, &back);
    }
    for copy in [to, from, rays, mat, light] {
        list.hold(Box::new(copy));
    }
    if let Some(slice) = &c.scales_gpu {
        list.keep(&slice.buffer);
    }
    if let Some(slice) = &c.frame_gpu {
        list.keep(&slice.buffer);
    }
    if RAN.fetch_add(1, Relaxed) == 0 {
        tracing::info!(
            size = ?(to_desc.Width, to_desc.Height),
            gpu_scales = c.scales_gpu.is_some(),
            gpu_frame = c.frame_gpu.is_some(),
            heaps_kept,
            win_radius,
            "Ray Reconstruction: raw reflections, two-stage reflection weight normalisation active"
        );
    }
    Some(heaps_kept)
}

#[cfg(all(test, windows))]
mod tests {
    use super::SOURCE;

    #[test]
    fn the_reflection_weight_shader_compiles() {
        let bytecode = super::compile_cs(SOURCE, "weight_norm").expect("weight_norm HLSL must compile");
        assert!(!bytecode.is_empty());
    }

    const SIZE: usize = 64;

    /// The pass over a flat surface of `roughness` where three pixels in four met light and one met the dark underside
    /// of a car, on the default card: the luma of each pixel after it.
    fn weighed(roughness: f32) -> Vec<f32> {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::*;
        use windows::core::Interface;

        let code = super::compile_cs(SOURCE, "weight_norm").unwrap();
        // SAFETY: plain use of a device of the test's own; everything lives until the fence has passed.
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).unwrap();
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            let sample = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
            let buffer = |kind, bytes: usize, state| {
                let mut made: Option<ID3D12Resource> = None;
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: bytes as u64, Height: 1, DepthOrArraySize: 1,
                    MipLevels: 1, SampleDesc: sample, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made).unwrap();
                made.unwrap()
            };
            let place = |resource: &ID3D12Resource, format, size: usize, footprint: bool| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(resource),
                Type: if footprint { D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT } else { D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX },
                Anonymous: if footprint {
                    D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: size as u32, Height: size as u32, Depth: 1, RowPitch: 256 * 4 },
                        },
                    }
                } else {
                    D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 }
                },
            };
            let turn = |resource: &ID3D12Resource, from, to| D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Anonymous: D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::transmute_copy(resource),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: from,
                        StateAfter: to,
                    }),
                },
                ..Default::default()
            };
            let mut keep = Vec::new();
            let mut texture = |format, size: usize, flags, texel: &dyn Fn(usize) -> [u8; 16], bytes: usize| {
                let mut made: Option<ID3D12Resource> = None;
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: size as u64, Height: size as u32, DepthOrArraySize: 1,
                    MipLevels: 1, Format: format, SampleDesc: sample, Flags: flags, ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut made).unwrap();
                let made = made.unwrap();
                let up = buffer(D3D12_HEAP_TYPE_UPLOAD, 1024 * size, D3D12_RESOURCE_STATE_GENERIC_READ);
                let mut at = std::ptr::null_mut();
                up.Map(0, None, Some(&mut at)).unwrap();
                for i in 0..size * size {
                    let to = at.cast::<u8>().add(i / size * 1024 + i % size * bytes);
                    std::ptr::copy_nonoverlapping(texel(i).as_ptr(), to, bytes);
                }
                up.Unmap(0, None);
                list.CopyTextureRegion(&place(&made, format, size, false), 0, 0, 0, &place(&up, format, size, true), None);
                let next = if flags == D3D12_RESOURCE_FLAG_NONE { D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE } else { D3D12_RESOURCE_STATE_UNORDERED_ACCESS };
                list.ResourceBarrier(&[turn(&made, D3D12_RESOURCE_STATE_COPY_DEST, next)]);
                keep.push(up);
                made
            };
            let floats = |v: [f32; 4]| -> [u8; 16] { std::mem::transmute(v) };
            let none = D3D12_RESOURCE_FLAG_NONE;
            let grey = |v: f32| floats([v, v, v, 1.0]);
            // One in four, without a pattern the window could line up with.
            let dark = |i: usize| (i as u32).wrapping_mul(2_654_435_761) >> 30 == 0;
            let samples = texture(DXGI_FORMAT_R32G32B32A32_FLOAT, SIZE, none, &|i| grey(if dark(i) { 0.0 } else { 1.0 }), 16);
            let rays = texture(DXGI_FORMAT_R32_UINT, SIZE, none, &|_| [0; 16], 4);
            let material = texture(DXGI_FORMAT_R32G32B32A32_FLOAT, SIZE, none, &|_| floats([0.5, 0.5, 0.5, roughness]), 16);
            let light = texture(DXGI_FORMAT_R32G32B32A32_FLOAT, 1, none, &|_| grey(1.0), 16);
            let lit = texture(DXGI_FORMAT_R32_UINT, SIZE, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, &|_| [0; 16], 4);

            let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).unwrap();
            let stage: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
                .unwrap();
            let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            let views: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: super::RUN, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 })
                .unwrap();
            let step = device.GetDescriptorHandleIncrementSize(kind) as usize;
            let cpu = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: views.GetCPUDescriptorHandleForHeapStart().ptr + k * step };
            for (k, t) in [&samples, &rays, &material, &light].into_iter().enumerate() {
                device.CreateShaderResourceView(t, None, cpu(k));
            }
            super::write_raw_buffer_srv(&device, None, cpu(4));
            super::write_raw_buffer_srv(&device, None, cpu(5));
            device.CreateUnorderedAccessView(&lit, None, None, cpu(6));
            let constants: [u32; 9] =
                [0, 1f32.to_bits(), 1f32.to_bits(), 1f32.to_bits(), 1f32.to_bits(), 8f32.to_bits(), 4, 0.1f32.to_bits(), 1f32.to_bits()];
            list.SetDescriptorHeaps(&[Some(views.clone())]);
            list.SetComputeRootSignature(&root);
            list.SetPipelineState(&stage);
            list.SetComputeRoot32BitConstants(0, 9, constants.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, views.GetGPUDescriptorHandleForHeapStart());
            list.Dispatch(SIZE.div_ceil(16) as u32, SIZE.div_ceil(16) as u32, 1);
            list.ResourceBarrier(&[turn(&lit, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            let back = buffer(D3D12_HEAP_TYPE_READBACK, 1024 * SIZE, D3D12_RESOURCE_STATE_COPY_DEST);
            list.CopyTextureRegion(&place(&back, DXGI_FORMAT_R32_UINT, SIZE, true), 0, 0, 0, &place(&lit, DXGI_FORMAT_R32_UINT, SIZE, false), None);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            // No event: returns once the fence is there.
            fence.SetEventOnCompletion(1, windows::Win32::Foundation::HANDLE::default()).unwrap();
            let mut at = std::ptr::null_mut();
            back.Map(0, None, Some(&mut at)).unwrap();
            let out = (0..SIZE * SIZE)
                .map(|i| {
                    let word = at.cast::<u8>().add(i / SIZE * 1024 + i % SIZE * 4).cast::<u32>().read_unaligned();
                    (word >> 9 & 0x1ff) as f32 * ((word >> 27) as f32 - 24.0).exp2()
                })
                .collect();
            back.Unmap(0, None);
            out
        }
    }

    /// Single dark rays on rough ground were black specks behind a moving car. The mean stays the one smooth surfaces
    /// have, and those keep each pixel's own ray.
    #[test]
    fn rough_ground_takes_its_neighbours_mean_and_smooth_surfaces_keep_their_own_ray() {
        let [rough, smooth] = [0.8, 0.1].map(weighed);
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let darkest = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min);
        assert_eq!(darkest(&smooth), 0.0);
        assert!(darkest(&rough) > 0.5 * mean(&rough), "{} of {}", darkest(&rough), mean(&rough));
        assert!((mean(&rough) - mean(&smooth)).abs() < 0.05 * mean(&smooth), "{} {}", mean(&rough), mean(&smooth));
    }

    #[test]
    fn every_layer_keeps_all_its_rays() {
        for shift in [0, 4, 8] {
            assert_eq!(super::KEEP_ALL >> shift & 7, 4);
        }
    }
}
