//! The responsivity mask for Ray Reconstruction (`VCRR_RR_RESPONSIVITY`, off by default): where a
//! smooth, reflective surface's reflection has just changed, how far Ray Reconstruction should
//! trust this frame over its history. 0 everywhere else, never more than 0.5, and 0 where the
//! last upscaling is not known (the first after a reset, a resize or a camera of another view).
//!
//! A pixel's reflection has changed when, at the place its motion vectors lead to in the last
//! upscaling, there was no surface at its expected distance (newly in view), its normal turned
//! by more than eight degrees (rain on a puddle), or its reflection ray's hit distance more than
//! doubled or halved (or a hit became a miss). Each upscaling keeps its own distances, normals
//! and hit distances for the next one (two textures in turn).

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Camera, KeptTexture, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;

/// The mask's format: one half float a pixel, 0 to 0.5.
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;
/// The history's: hit distance, view distance (0: no surface), octahedral normal.
const HISTORY_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
/// The conversion's normals with roughness, and its specular albedo.
const GUIDE_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

pub(crate) const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=28, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0, numDescriptors=2))"
#define finite(x) ((asuint(x) & 0x7f800000u) != 0x7f800000u)
// The reflection motion pass's constants (`specular_motion.rs`), its roughness range taken for
// whether the history is the last upscaling's.
cbuffer Constants : register(b0) {
    uint2 size;
    float2 motion_scale;
    float2 jitter;
    float depth_bias;
    float depth_scale;
    float2 projection_scale;
    uint known;
    uint unused;
    row_major float4x4 clip_to_previous;
};
Texture2D<float> depth_in : register(t0);
Texture2D<float2> motion_in : register(t1);
Texture2D<float> hit_in : register(t2);
Texture2D<float4> normal_in : register(t3);
Texture2D<float4> specular_in : register(t4);
Texture2D<float4> history_in : register(t5);
RWTexture2D<float> respond_out : register(u0);
RWTexture2D<float4> history_out : register(u1);
static const float2 ndc_to_uv = float2(0.5, -0.5);
static const float FAR = 65504.0;
static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);

float2 oct_encode(float3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    float2 e = n.xy;
    if (n.z < 0.0) {
        e = (1.0 - abs(n.yx)) * float2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
    }
    return e;
}

float3 oct_decode(float2 e) {
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x -= n.x >= 0.0 ? t : -t;
    n.y -= n.y >= 0.0 ? t : -t;
    return normalize(n);
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= size)) {
        return;
    }
    uint2 p = id.xy;
    float4 nr = normal_in[p];
    float3 n = nr.xyz;
    float length_squared = dot(n, n);
    float d = depth_in[p];
    float z = depth_scale / (d + depth_bias);
    bool surface = length_squared > 0.25 && d >= 0.0 && d <= 1.0 && finite(z) && z > 0.0 && z < FAR;
    n = surface ? n * rsqrt(length_squared) : float3(0.0, 0.0, 1.0);
    float roughness = saturate(nr.w);
    float hit = hit_in[p];
    hit = finite(hit) && hit > 0.0 ? min(hit, FAR) : 0.0;
    history_out[p] = surface ? float4(hit, z, oct_encode(n)) : float4(0.0, 0.0, 0.0, 0.0);

    // How far the mask may respond: smooth (fully below a roughness of 0.2, not from 0.5 up)
    // and reflective (fully from a specular albedo of 0.04 up).
    float reflective = 0.0;
    if (surface) {
        float3 specular = specular_in[p].rgb;
        float s = finite(dot(specular, LUMA)) ? dot(specular, LUMA) : 0.0;
        reflective = saturate((0.5 - roughness) / 0.3) * saturate(s / 0.04);
    }
    float result = 0.0;
    [branch] if (known != 0u && reflective > 0.0) {
        float2 mv = motion_in[p];
        mv = all(finite(mv)) ? mv : float2(0.0, 0.0);
        float2 at = float2(p) + 0.5 + mv * motion_scale * float2(size);
        // Where the point was, had it kept its place: its distance then, and whether it moves
        // by itself (its motion vectors lead elsewhere than the camera's).
        float2 ndc = ((float2(p) + 0.5) / float2(size) - 0.5) / ndc_to_uv + jitter;
        float4 previous = mul(float4(ndc * z, depth_scale - depth_bias * z, z), clip_to_previous);
        bool predicted = all(finite(previous)) && previous.w > 1e-4;
        float expected = predicted ? previous.w : z;
        float2 still_at = predicted ? float2(p) + 0.5 + (previous.xy / previous.w - ndc) * ndc_to_uv * float2(size) : at;
        float2 apart = still_at - at;
        bool moving = !predicted || dot(apart, apart) > 1.0;
        float tolerance = expected * (moving ? 0.1 : 0.03) + 0.05;
        bool on_screen = all(at >= 0.0) && all(at < float2(size));
        if (on_screen) {
            bool same = false;
            float facing = -1.0;
            float past_hit = 0.0;
            float nearest = 1e30;
            int2 centre = int2(floor(at));
            [unroll] for (int y = -1; y <= 1; ++y) {
                [unroll] for (int x = -1; x <= 1; ++x) {
                    int2 q = clamp(centre + int2(x, y), int2(0, 0), int2(size) - 1);
                    float4 h = history_in.Load(int3(q, 0));
                    if (!(h.y > 0.0) || !(abs(h.y - expected) <= tolerance)) {
                        continue;
                    }
                    same = true;
                    float cosine = dot(oct_decode(h.zw), n);
                    facing = max(facing, cosine);
                    if (cosine >= 0.8 && h.x > 0.0) {
                        float2 off = float2(q) + 0.5 - at;
                        float away = dot(off, off);
                        if (away < nearest) {
                            nearest = away;
                            past_hit = h.x;
                        }
                    }
                }
            }
            float mirror = saturate((0.3 - roughness) / 0.2);
            float change = 1.0;
            if (same) {
                float ripple = saturate((0.99 - facing) / 0.04) * mirror;
                float jump = 0.0;
                if (hit > 0.0 && past_hit > 0.0) {
                    bool was_miss = past_hit >= FAR;
                    bool is_miss = hit >= FAR;
                    float ratio = abs(log2(max(hit, 1e-3) / max(past_hit, 1e-3)));
                    jump = was_miss != is_miss ? 1.0 : (was_miss ? 0.0 : saturate((ratio - 1.0) / 2.0));
                    jump *= mirror;
                }
                change = max(ripple, jump);
            }
            result = 0.5 * reflective * change;
        }
    }
    respond_out[p] = result;
}
"#;

/// The env switch: on only when set to 1, on or true.
// 0 follows the launch environment, 1 is off, 2 is on.
static OVERRIDE: AtomicU8 = AtomicU8::new(0);

pub(super) fn set_override(on: Option<bool>) {
    OVERRIDE.store(on.map_or(0, |on| 1 + u8::from(on)), Relaxed);
}

pub(crate) fn on() -> bool {
    match OVERRIDE.load(Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        matches!(
            std::env::var("VCRR_RR_RESPONSIVITY").as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
            Ok("1" | "on" | "true")
        )
    })
}

static TARGET: Mutex<Option<KeptTexture>> = Mutex::new(None);

/// The two history textures, the one written last, and the upscaling it was written at.
struct History {
    size: [u32; 2],
    textures: [ID3D12Resource; 2],
    last: usize,
    written_at: u64,
}
// SAFETY: D3D12 resources are free-threaded; reached under the cell's lock.
unsafe impl Send for History {}

static HISTORY: Mutex<Option<History>> = Mutex::new(None);

pub(crate) fn release() {
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *HISTORY.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, SOURCE, "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the responsivity pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The history to read and the one to write at upscaling `seq`, and whether the one read is the
/// last upscaling's (`prior`: the camera before is that upscaling's and nothing was reset).
fn history(device: &ID3D12Device, render: [u32; 2], seq: u64, prior: bool) -> Result<(ID3D12Resource, ID3D12Resource, bool), String> {
    let mut kept = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    if kept.as_ref().is_none_or(|h| h.size != render) {
        *kept = None;
        let make = || super::texture(device, render, HISTORY_FORMAT).map_err(|e| format!("responsivity history {}x{}: {e}", render[0], render[1]));
        let textures = [make()?, make()?];
        tracing::info!(size = ?render, "Ray Reconstruction guides: responsivity history textures made");
        *kept = Some(History { size: render, textures, last: 0, written_at: 0 });
    }
    let Some(h) = kept.as_mut() else { return Err("no responsivity history".into()) };
    let known = prior && h.written_at != 0 && h.written_at + 1 == seq;
    let read = h.textures[h.last].clone();
    h.last ^= 1;
    h.written_at = seq;
    Ok((read, h.textures[h.last].clone(), known))
}

/// Records the render-sized mask from the upscaling's depth and motion, the hit distance and the
/// conversion's normals with roughness and specular albedo (all in shader-resource state); the
/// mask, in shader-resource state. `seq`: this upscaling's number (`super::record`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    seq: u64,
    depth: &ID3D12Resource,
    motion: &ID3D12Resource,
    hit_distance: &ID3D12Resource,
    normal_roughness: &ID3D12Resource,
    specular: &ID3D12Resource,
    current: &Camera,
    previous: Option<&Camera>,
    motion_scale: [f32; 2],
) -> Result<ID3D12Resource, String> {
    let mut words = super::specular_motion::constants(render, current, previous.unwrap_or(current), motion_scale)?;
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    // SAFETY: live textures.
    let [depth_desc, motion_desc, hit_desc, normal_desc, specular_desc] =
        [depth, motion, hit_distance, normal_roughness, specular].map(|t| unsafe { t.GetDesc() });
    if [depth_desc, motion_desc, hit_desc].iter().any(|d| {
        d.Width < u64::from(render[0])
            || d.Height < render[1]
            || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
            || d.DepthOrArraySize != 1
            || d.SampleDesc.Count != 1
    }) {
        return Err("the responsivity mask needs render-sized inputs".into());
    }
    let depth_format = super::depth_view_format(depth_desc.Format).ok_or("the responsivity mask needs a readable depth")?;
    if !matches!(motion_desc.Format, DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R32G32_FLOAT)
        || !matches!(hit_desc.Format, DXGI_FORMAT_R16_FLOAT | DXGI_FORMAT_R32_FLOAT)
    {
        return Err(format!("unexpected motion ({}) or hit distance ({}) format", motion_desc.Format.0, hit_desc.Format.0));
    }
    if [normal_desc, specular_desc]
        .iter()
        .any(|d| d.Format != GUIDE_FORMAT || d.Width != u64::from(render[0]) || d.Height != render[1])
    {
        return Err("the responsivity mask needs the conversion's render-sized normals and specular albedo".into());
    }
    let (history_in, history_out, known) = history(device, render, seq, previous.is_some())?;
    words[10] = u32::from(known);
    words[11] = 0;
    let output = super::kept_texture(&TARGET, render, FORMAT, "responsivity")?;
    let heap = super::view_heap(list, device, 8)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        device.CreateShaderResourceView(depth, Some(&srv(depth_format)), at(0));
        device.CreateShaderResourceView(motion, Some(&srv(motion_desc.Format)), at(1));
        device.CreateShaderResourceView(hit_distance, Some(&srv(hit_desc.Format)), at(2));
        device.CreateShaderResourceView(normal_roughness, Some(&srv(GUIDE_FORMAT)), at(3));
        device.CreateShaderResourceView(specular, Some(&srv(GUIDE_FORMAT)), at(4));
        device.CreateShaderResourceView(&history_in, Some(&srv(HISTORY_FORMAT)), at(5));
        device.CreateUnorderedAccessView(&output, None, None, at(6));
        device.CreateUnorderedAccessView(&history_out, None, None, at(7));
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    list.keep(&output);
    list.keep(&history_in);
    list.keep(&history_out);
    let [out_uav, out_srv] = srv_to_uav_around(&output);
    let [history_uav, history_srv] = srv_to_uav_around(&history_out);
    list.note_gpu_work();
    record_textures7(&list.list7, &[out_uav, history_uav]);
    // SAFETY: an open list; the heap and textures are kept by it; our root signature and
    // pipeline live as long as the process.
    unsafe {
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
    }
    record_textures7(&list.list7, &[out_srv, history_srv]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn the_pass_compiles() {
        let code = super::super::super::raw::compile_cs(super::SOURCE, "main").expect("the responsivity pass compiles");
        assert!(!code.is_empty());
    }
}
