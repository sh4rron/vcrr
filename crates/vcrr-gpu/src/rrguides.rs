//! Advanced Ray Reconstruction guide pass (`VCRR_RR_GUIDES`, default on; `0` disables):
//! runs right after `crate::rrdecode` to synthesize two high-impact DLSS-D guides from
//! depth, primary motion vectors, decoded normals/roughness, specular albedo, hit distance,
//! and previous-frame camera + surface history:
//!
//! - `GBuffer.SpecularMvec` (`R32G32_FLOAT`): virtual reflection point motion vectors
//!   reprojected through `clip_to_previous` for glossy/mirror surfaces (blending smoothly
//!   back to primary motion over roughness `0.45..0.65`), eliminating reflection smear on
//!   wet roads, vehicles, and glass while moving.
//! - `DLSSD.ResponsivityMask` (`R16_FLOAT`): temporal responsiveness mask (`0.0..0.5`)
//!   marking disoccluded pixels, normal turns (>8 deg), and hit-distance jumps (>2x) on
//!   reflective surfaces so fresh reflection and decal detail resolves without ghosting.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

const GROUP: u32 = 8;
const HEAPS: usize = 16;
const VIEWS: u32 = 9; // 6 SRVs + 3 UAVs

const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(
    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0,
);

const ROOT: &str = "RootConstants(num32BitConstants=28, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0, numDescriptors=3))";

const SOURCE: &str = r#"
cbuffer Constants : register(b0)
{
    uint2 size;
    float2 motion_scale;
    float2 jitter;
    float near_plane;
    float far_plane;
    float2 projection_scale;
    // bit 0: previous frame history & camera valid; bit 1: depth inverted (1 near); bit 2: hit distance valid
    uint flags;
    uint pad;
    row_major float4x4 clip_to_previous;
};

Texture2D<float> depth_in : register(t0);
Texture2D<float2> motion_in : register(t1);
Texture2D<float> hit_in : register(t2);
Texture2D<float4> normal_in : register(t3);
Texture2D<float4> specular_in : register(t4);
Texture2D<float4> history_in : register(t5);

RWTexture2D<float2> spec_mv_out : register(u0);
RWTexture2D<float> respond_out : register(u1);
RWTexture2D<float4> history_out : register(u2);

static const float2 NDC_TO_UV = float2(0.5, -0.5);
static const float FAR_Z = 65504.0;
static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);

float linear_depth(float d)
{
    float rz = (flags & 2u) != 0u ? d : 1.0 - d;
    if (!(rz > 1e-6) || !isfinite(rz))
        return 0.0;
    return (near_plane * far_plane) / (near_plane + rz * (far_plane - near_plane));
}

float2 oct_encode(float3 n)
{
    n /= (abs(n.x) + abs(n.y) + abs(n.z) + 1e-6);
    float2 e = n.xy;
    if (n.z < 0.0)
    {
        e = (1.0 - abs(n.yx)) * float2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
    }
    return e;
}

float3 oct_decode(float2 e)
{
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x += n.x >= 0.0 ? -t : t;
    n.y += n.y >= 0.0 ? -t : t;
    return normalize(n);
}

[RootSignature(VCRR_RR_GUIDES_ROOT)]
[numthreads(8, 8, 1)]
void vcrr_rr_guides(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= size.x || id.y >= size.y)
        return;

    uint2 p = id.xy;
    float2 primary_mv = motion_in[p];
    primary_mv = all(isfinite(primary_mv)) ? primary_mv : float2(0.0, 0.0);

    float4 nr = normal_in[p];
    float3 n = nr.xyz;
    float len2 = dot(n, n);
    float hw_d = depth_in[p];
    float z = linear_depth(hw_d);
    bool surface = len2 > 0.25 && hw_d >= 0.0 && hw_d <= 1.0 && isfinite(z) && z > 0.0 && z < FAR_Z;
    n = surface ? (n * rsqrt(len2)) : float3(0.0, 0.0, 1.0);
    float roughness = saturate(nr.w);

    float hit = ((flags & 4u) != 0u) ? hit_in[p] : 0.0;
    hit = (isfinite(hit) && hit > 0.0 && hit < 63.5) ? hit : 0.0;

    // Store current frame geometry summary for next frame's responsivity comparison.
    history_out[p] = surface ? float4(hit, z, oct_encode(n)) : float4(0.0, 0.0, 0.0, 0.0);

    bool known = (flags & 1u) != 0u;
    float2 mscale = float2(motion_scale.x == 0.0 ? 1.0 : motion_scale.x, motion_scale.y == 0.0 ? 1.0 : motion_scale.y);
    float2 ndc = ((float2(p) + 0.5) / float2(size) - 0.5) / NDC_TO_UV + jitter;

    // 1. Virtual reflection point motion vector (GBuffer.SpecularMvec).
    float2 spec_mv = primary_mv;
    if (known && surface && hit > 0.0 && roughness < 0.65 && projection_scale.x > 1e-4 && projection_scale.y > 1e-4)
    {
        float ray_len = length(float3(ndc / projection_scale, 1.0));
        float virtual_z = z + hit / max(ray_len, 1e-4);
        float4 clip = float4(ndc * virtual_z, hw_d * virtual_z, virtual_z);
        float4 prev = mul(clip, clip_to_previous);
        if (all(isfinite(prev)) && prev.w > 1e-4)
        {
            float2 delta = prev.xy / prev.w - ndc;
            float2 vmv = delta * NDC_TO_UV / mscale;
            if (all(isfinite(vmv)))
            {
                float glossy = saturate((0.65 - roughness) / 0.20);
                spec_mv = lerp(primary_mv, vmv, glossy);
            }
        }
    }
    spec_mv_out[p] = spec_mv;

    // 2. Reflection responsivity mask (DLSSD.ResponsivityMask, 0..0.5).
    float resp = 0.0;
    if (known && surface)
    {
        float3 spec_alb = specular_in[p].rgb;
        float s_luma = isfinite(dot(spec_alb, LUMA)) ? dot(spec_alb, LUMA) : 0.0;
        float reflective = saturate((0.50 - roughness) / 0.30) * saturate(s_luma / 0.04);
        if (reflective > 0.0)
        {
            float2 prev_px = float2(p) + 0.5 + primary_mv * mscale * float2(size);
            bool on_screen = all(prev_px >= 0.0) && all(prev_px < float2(size));
            if (!on_screen)
            {
                resp = 0.5 * reflective;
            }
            else
            {
                int2 centre = int2(floor(prev_px));
                float tol = z * 0.08 + 0.06;
                bool matched = false;
                float best_cos = -1.0;
                float best_hit = 0.0;
                float best_dist2 = 1e30;
                [unroll] for (int dy = -1; dy <= 1; ++dy)
                {
                    [unroll] for (int dx = -1; dx <= 1; ++dx)
                    {
                        int2 q = clamp(centre + int2(dx, dy), int2(0, 0), int2(size) - 1);
                        float4 h = history_in.Load(int3(q, 0));
                        if (!(h.y > 0.0) || abs(h.y - z) > tol)
                            continue;
                        matched = true;
                        float c = dot(oct_decode(h.zw), n);
                        best_cos = max(best_cos, c);
                        if (c >= 0.80 && h.x > 0.0)
                        {
                            float2 off = float2(q) + 0.5 - prev_px;
                            float d2 = dot(off, off);
                            if (d2 < best_dist2)
                            {
                                best_dist2 = d2;
                                best_hit = h.x;
                            }
                        }
                    }
                }
                if (!matched)
                {
                    resp = 0.5 * reflective;
                }
                else
                {
                    // cos(8 deg) ~= 0.99027
                    float turn = saturate((0.99027 - best_cos) / 0.08);
                    float jump = 0.0;
                    if (hit > 0.0 && best_hit > 0.0)
                    {
                        float ratio = max(hit / best_hit, best_hit / hit);
                        jump = saturate((ratio - 2.0) / 2.0);
                    }
                    else if ((hit > 0.0) != (best_hit > 0.0))
                    {
                        jump = 0.6;
                    }
                    resp = clamp(max(turn, jump) * 0.5 * reflective, 0.0, 0.5);
                }
            }
        }
    }
    respond_out[p] = resp;
}
"#;

fn source() -> String {
    format!("#define VCRR_RR_GUIDES_ROOT \"{ROOT}\"\n{SOURCE}")
}

fn env_enabled(name: &str) -> bool {
    vcrr_core::switch::on_unless_off(name)
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_enabled("VCRR_RR_GUIDES"))
}

pub(crate) fn specular_mv_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    enabled() && *ON.get_or_init(|| env_enabled("VCRR_RR_SPECULAR_MV"))
}

pub(crate) fn responsivity_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    enabled() && *ON.get_or_init(|| env_enabled("VCRR_RR_RESPONSIVITY"))
}

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}
unsafe impl Send for Pass {}
unsafe impl Sync for Pass {}

static MADE: OnceLock<Option<Pass>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);

fn pass() -> Option<&'static Pass> {
    if let Some(made) = MADE.get() {
        return made.as_ref();
    }
    if !STARTED.swap(true, Ordering::AcqRel) {
        let spawned = std::thread::Builder::new()
            .name("vcrr-rr-guides-compile".into())
            .spawn(|| {
                let _ = MADE.set(make());
            });
        if spawned.is_err() {
            let _ = MADE.set(None);
        }
    }
    None
}

pub(crate) fn prepare() {
    if enabled() {
        let _ = pass();
    }
}

fn make() -> Option<Pass> {
    let host = crate::host::host()?;
    let code = match crate::host::compile(&source(), s!("vcrr_rr_guides"), s!("cs_5_1")) {
        Ok(code) => code,
        Err(e) => {
            tracing::warn!(error = %e, "DLSS Ray Reconstruction: specular/responsivity guide shader did not compile");
            return None;
        }
    };
    let made = unsafe {
        host.device
            .CreateRootSignature::<ID3D12RootSignature>(0, &code)
            .and_then(|root| {
                let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                };
                let pso = host.device.CreateComputePipelineState::<ID3D12PipelineState>(&desc)?;
                Ok(Pass { root, pso })
            })
    };
    match made {
        Ok(pass) => {
            tracing::info!(
                specular_mv = specular_mv_enabled(),
                responsivity = responsivity_enabled(),
                "DLSS Ray Reconstruction: specular motion + responsivity guide pass is ready (VCRR_RR_GUIDES=0 disables)"
            );
            Some(pass)
        }
        Err(e) => {
            tracing::warn!(error = %e, "DLSS Ray Reconstruction: specular/responsivity guide pass was not made");
            None
        }
    }
}

pub(crate) struct Outputs {
    pub specular_mv: ID3D12Resource,
    pub responsivity: ID3D12Resource,
}
unsafe impl Send for Outputs {}
unsafe impl Sync for Outputs {}

struct State {
    size: [u32; 2],
    specular_mv: ID3D12Resource,
    responsivity: ID3D12Resource,
    history: [ID3D12Resource; 2],
    phase: usize,
    prev_vp: Option<[[f32; 4]; 4]>,
}
unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);
struct Heaps(Vec<ID3D12DescriptorHeap>);
unsafe impl Send for Heaps {}
static HEAP_LIST: Mutex<Heaps> = Mutex::new(Heaps(Vec::new()));
static NEXT_HEAP: AtomicUsize = AtomicUsize::new(0);

/// Retires the guide state at a frame reset so old-resolution committed
/// textures are freed before the next preset's allocations and temporal
/// history restarts cleanly.
pub(crate) fn clear() {
    let old = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(old) = old {
        crate::host::retire(old);
    }
}

fn tex(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Result<ID3D12Resource, &'static str> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, READ, None, &mut made) }
        .map_err(|_| "no texture for RR specular/responsivity guides")?;
    let made = made.ok_or("no texture for RR specular/responsivity guides")?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
    Ok(made)
}

fn depth_srv_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format {
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_D24_UNORM_S8_UINT => DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
        DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_UNORM => DXGI_FORMAT_R16_UNORM,
        _ => return None,
    })
}

fn mat_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    out
}

fn mat_inv(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut aug = [[0.0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            aug[r][c] = f64::from(m[r][c]);
            aug[r][4 + c] = if r == c { 1.0 } else { 0.0 };
        }
    }
    for col in 0..4 {
        let mut pivot = col;
        let mut best = aug[col][col].abs();
        for (r, row) in aug.iter().enumerate().skip(col + 1) {
            if row[col].abs() > best {
                best = row[col].abs();
                pivot = r;
            }
        }
        if !best.is_finite() || best < 1e-12 {
            return None;
        }
        aug.swap(col, pivot);
        let div = aug[col][col];
        for c in 0..8 {
            aug[col][c] /= div;
        }
        for r in 0..4 {
            if r == col {
                continue;
            }
            let f = aug[r][col];
            for c in 0..8 {
                aug[r][c] -= f * aug[col][c];
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            let v = aug[r][4 + c] as f32;
            if !v.is_finite() {
                return None;
            }
            out[r][c] = v;
        }
    }
    Some(out)
}

fn clip_to_previous(cur_vp: &[[f32; 4]; 4], prev_vp: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let inv = mat_inv(cur_vp)?;
    let rel = mat_mul(&inv, prev_vp);
    if rel.iter().flatten().all(|v| v.is_finite()) {
        Some(rel)
    } else {
        None
    }
}

pub(crate) struct Inputs<'a> {
    pub size: [u32; 2],
    pub depth: &'a ID3D12Resource,
    pub motion: &'a ID3D12Resource,
    pub decoded: &'a crate::rrdecode::Outputs,
    pub has_hit: bool,
    pub motion_scale: [f32; 2],
    pub jitter: [f32; 2],
    pub planes: [f32; 2],
    pub depth_inverted: bool,
    pub camera: &'a [[[f32; 4]; 4]; 2],
    pub reset: bool,
}

/// Records the specular motion + responsivity pass when compiled and inputs are valid.
/// Returns `None` gracefully while compiling or if disabled.
pub(crate) fn record(list: &crate::host::HostList, input: &Inputs<'_>) -> Option<Outputs> {
    if !enabled() {
        return None;
    }
    let pass = pass()?;
    let host = crate::host::host()?;
    let device = &host.device;

    let (depth_fmt, motion_fmt) = unsafe {
        let dd = input.depth.GetDesc();
        let md = input.motion.GetDesc();
        if dd.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
            || md.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
            || dd.Width < u64::from(input.size[0])
            || dd.Height < input.size[1]
            || md.Width < u64::from(input.size[0])
            || md.Height < input.size[1]
            || (dd.Flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE) != D3D12_RESOURCE_FLAG_NONE
            || (md.Flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE) != D3D12_RESOURCE_FLAG_NONE
        {
            return None;
        }
        (depth_srv_format(dd.Format)?, md.Format)
    };

    let cur_vp = mat_mul(&input.camera[0], &input.camera[1]);
    let mut retired_state = None;
    let (spec_mv, resp, hist_in, hist_out, clip_prev) = {
        let mut slot = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let needs_new = slot.as_ref().is_none_or(|s| s.size != input.size);
        if needs_new {
            retired_state = slot.take();
            let made = State {
                size: input.size,
                specular_mv: tex(device, input.size, DXGI_FORMAT_R32G32_FLOAT).ok()?,
                responsivity: tex(device, input.size, DXGI_FORMAT_R16_FLOAT).ok()?,
                history: [
                    tex(device, input.size, DXGI_FORMAT_R16G16B16A16_FLOAT).ok()?,
                    tex(device, input.size, DXGI_FORMAT_R16G16B16A16_FLOAT).ok()?,
                ],
                phase: 0,
                prev_vp: None,
            };
            *slot = Some(made);
        }
        let s = slot.as_mut()?;
        let prev = if input.reset { None } else { s.prev_vp };
        let clip_prev = prev.and_then(|p| clip_to_previous(&cur_vp, &p));
        let in_idx = s.phase;
        let out_idx = 1 - s.phase;
        s.phase = out_idx;
        s.prev_vp = Some(cur_vp);
        (
            s.specular_mv.clone(),
            s.responsivity.clone(),
            s.history[in_idx].clone(),
            s.history[out_idx].clone(),
            clip_prev,
        )
    };
    if let Some(old) = retired_state {
        crate::host::retire(old);
    }

    let heap = {
        let mut heaps = HEAP_LIST.lock().unwrap_or_else(|e| e.into_inner());
        while heaps.0.len() < HEAPS {
            let made = unsafe {
                device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: VIEWS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
            };
            heaps.0.push(made.ok()?);
        }
        heaps.0[NEXT_HEAP.fetch_add(1, Ordering::Relaxed) % HEAPS].clone()
    };

    let known = clip_prev.is_some();
    let mat = clip_prev.unwrap_or([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);
    let flags = u32::from(known) | (u32::from(input.depth_inverted) << 1) | (u32::from(input.has_hit) << 2);
    let mut words = [0u32; 28];
    words[..12].copy_from_slice(&[
        input.size[0],
        input.size[1],
        input.motion_scale[0].to_bits(),
        input.motion_scale[1].to_bits(),
        input.jitter[0].to_bits(),
        input.jitter[1].to_bits(),
        input.planes[0].to_bits(),
        input.planes[1].to_bits(),
        input.camera[1][0][0].abs().to_bits(),
        input.camera[1][1][1].abs().to_bits(),
        flags,
        0,
    ]);
    for r in 0..4 {
        for c in 0..4 {
            words[12 + r * 4 + c] = mat[r][c].to_bits();
        }
    }

    let l = &list.list;
    unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + i * step };
        let srv = |format: DXGI_FORMAT| D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
            },
        };
        let uav = |format: DXGI_FORMAT| D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 },
            },
        };
        device.CreateShaderResourceView(Some(input.depth), Some(&srv(depth_fmt)), at(0));
        device.CreateShaderResourceView(Some(input.motion), Some(&srv(motion_fmt)), at(1));
        device.CreateShaderResourceView(Some(&input.decoded.hit_distance), Some(&srv(DXGI_FORMAT_R16_FLOAT)), at(2));
        device.CreateShaderResourceView(Some(&input.decoded.normal_roughness), Some(&srv(DXGI_FORMAT_R16G16B16A16_FLOAT)), at(3));
        device.CreateShaderResourceView(Some(&input.decoded.specular), Some(&srv(DXGI_FORMAT_R16G16B16A16_FLOAT)), at(4));
        device.CreateShaderResourceView(Some(&hist_in), Some(&srv(DXGI_FORMAT_R16G16B16A16_FLOAT)), at(5));

        device.CreateUnorderedAccessView(Some(&spec_mv), None::<&ID3D12Resource>, Some(&uav(DXGI_FORMAT_R32G32_FLOAT)), at(6));
        device.CreateUnorderedAccessView(Some(&resp), None::<&ID3D12Resource>, Some(&uav(DXGI_FORMAT_R16_FLOAT)), at(7));
        device.CreateUnorderedAccessView(Some(&hist_out), None::<&ID3D12Resource>, Some(&uav(DXGI_FORMAT_R16G16B16A16_FLOAT)), at(8));

        let uav_state = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let outs = [&spec_mv, &resp, &hist_out];
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, READ, uav_state)));
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(input.size[0].div_ceil(GROUP), input.size[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, uav_state, READ)));
    }
    list.keep(&spec_mv);
    list.keep(&resp);
    list.keep(&hist_in);
    list.keep(&hist_out);
    Some(Outputs { specular_mv: spec_mv, responsivity: resp })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rr_guides_shader_compiles() {
        let code = crate::host::compile(&source(), s!("vcrr_rr_guides"), s!("cs_5_1"))
            .expect("vcrr_rr_guides HLSL must compile");
        assert!(!code.is_empty());
    }

    #[test]
    fn clip_to_previous_is_identity_for_stationary_camera() {
        let vp = [
            [1.2, 0.1, 0.0, 0.0],
            [-0.1, 1.8, 0.0, 0.0],
            [0.0, 0.0, 0.001, 1.0],
            [3.0, -2.0, 0.1, 0.0],
        ];
        let rel = clip_to_previous(&vp, &vp).expect("invertible");
        for r in 0..4 {
            for c in 0..4 {
                let want = if r == c { 1.0 } else { 0.0 };
                assert!((rel[r][c] - want).abs() < 1e-4, "at ({r},{c}): {}", rel[r][c]);
            }
        }
    }

    #[test]
    fn frame_reset_clears_rr_caches_without_device() {
        crate::dlss::resetting();
        assert!(STATE.lock().unwrap_or_else(|e| e.into_inner()).is_none());
        assert!(crate::rrhit::newest().is_none());
    }
}
