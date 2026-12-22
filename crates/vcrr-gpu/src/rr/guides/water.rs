//! The water surface's guides. The title draws its water after the G-buffer pass, so at the
//! water Ray Reconstruction is given the bed under it: a rough surface (roughness near 1) with no
//! hit distance, and it smears the water's reflection away. The water ray pre-pass
//! (`049459e0c78e0d50`) and its screen-space form (`11276d0c8bbe180a`) read the water surface
//! itself: an RGBA8 target at their table's dword 72 (an octahedral normal in 12:12 bits of red,
//! green and blue, x in the upper bits; roughness `(alpha & 63) / 63` plus the frame constant
//! 0x264 of the scene table's dword 1032), the water depth at dword 24, and they write the
//! reflection ray's distance at dword 120 (x; below 0 for a ray that left the scene). The water
//! resolve (`441c0b3940ddfa2d`) reads the rays' words at its table's dword 40.
//!
//! Where the water is in front of the upscaling's depth, the pass below gives normal and roughness
//! of the water, a specular albedo of F0 0.02 and the water ray's distance; the reflections'
//! motion is then made of them. `VCRR_RR_GUIDE_WATER=0` turns it off.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Camera, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;

/// The byte of the frame constants (the scene table's dword 1032) the roughness bias is at.
pub(crate) const BIAS_AT: u64 = 0x264;

/// The frame's roughness bias: read from title memory, or the frame constants where the card
/// holds them (title memory is stale there; the pass reads the word at [`BIAS_AT`]).
#[derive(Clone)]
pub(crate) enum Bias {
    Value(f32),
    OnCard(crate::rr::raw::BufferSlice),
}

/// The latest water pre-pass: the frame it ran in, its water target, depth and ray distance
/// (title resources), and the roughness bias of that frame.
#[derive(Clone)]
struct Noted {
    frame: u64,
    target: usize,
    depth: usize,
    hit: usize,
    rough_bias: Bias,
}

static LATEST: Mutex<Option<Noted>> = Mutex::new(None);
/// The latest water resolve: the frame and its ray words (a title resource).
static LATEST_OWNER: Mutex<Option<(u64, usize)>> = Mutex::new(None);

/// At a water pre-pass: its water target, water depth and ray distance, and the roughness bias.
pub(crate) fn note(target: usize, depth: usize, hit: usize, rough_bias: Bias) {
    let frame = crate::queue::presented() + 1;
    if LATEST.lock().unwrap_or_else(|e| e.into_inner()).replace(Noted { frame, target, depth, hit, rough_bias }).is_none() {
        tracing::info!("Ray Reconstruction guides: water pre-pass inputs noted");
    }
}

/// At the water resolve: its ray words (`R32_UINT`, a texel's bit 29: not traced this frame).
pub(crate) fn note_owner(owner: usize) {
    let frame = crate::queue::presented() + 1;
    *LATEST_OWNER.lock().unwrap_or_else(|e| e.into_inner()) = Some((frame, owner));
}

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=16, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0, numDescriptors=3))"
cbuffer Constants : register(b0) {
    uint width;
    uint height;
    uint camera;
    float rough_bias;
    float3 right;
    float scale_x;
    float3 up;
    float scale_y;
    float3 back;
    uint flags;
};
Texture2D<float4> water_in : register(t0);
Texture2D<float> water_depth_in : register(t1);
Texture2D<float> depth_in : register(t2);
Texture2D<float2> water_hit_in : register(t3);
Texture2D<uint> water_owner_in : register(t4);
ByteAddressBuffer frame_in : register(t5);
RWTexture2D<float4> specular_out : register(u0);
RWTexture2D<float4> normals_out : register(u1);
RWTexture2D<float> hit_out : register(u2);

float3 EnvBRDFApprox2(float3 SpecularColor, float alpha, float NoV) {
    NoV = abs(NoV);
    float4 X;
    X.x = 1.f;
    X.y = NoV;
    X.z = NoV * NoV;
    X.w = NoV * X.z;
    float4 Y;
    Y.x = 1.f;
    Y.y = alpha;
    Y.z = alpha * alpha;
    Y.w = alpha * Y.z;
    float2x2 M1 = float2x2(0.99044f, -1.28514f, 1.29678f, -0.755907f);
    float3x3 M2 = float3x3(1.f, 2.92338f, 59.4188f, 20.3225f, -27.0302f, 222.592f, 121.563f, 626.13f, 316.627f);
    float2x2 M3 = float2x2(0.0365463f, 3.32707f, 9.0632f, -9.04756f);
    float3x3 M4 = float3x3(1.f, 3.59685f, -1.36772f, 9.04401f, -16.3174f, 9.22949f, 5.56589f, 19.7886f, -20.2123f);
    float bias = dot(mul(M1, X.xy), Y.xy) * rcp(dot(mul(M2, X.xyw), Y.xyw));
    float scale = dot(mul(M3, X.xy), Y.xy) * rcp(dot(mul(M4, X.xzw), Y.xyw));
    bias *= saturate(SpecularColor.g * 50);
    return mad(SpecularColor, max(0, scale), max(0, bias));
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    float4 water = water_in[id.xy];
    float water_depth = water_depth_in[id.xy];
    // Inverted depth: the water is in front of or at the upscaling's surface.
    uint mask = (uint)round(saturate(water.a) * 255.0) & 63;
    if (!any(water.rgb) || mask == 0 || !(water_depth > 0.0) || water_depth < depth_in[id.xy] * 0.999) {
        return;
    }
    uint3 b = (uint3)round(saturate(water.rgb) * 255.0);
    uint p = b.x | (b.y << 8) | (b.z << 16);
#ifdef X_LOW
    float2 e = float2((float)(p & 0xfff), (float)((p >> 12) & 0xfff)) / 2047.5 - 1.0;
#else
    float2 e = float2((float)((p >> 12) & 0xfff), (float)(p & 0xfff)) / 2047.5 - 1.0;
#endif
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x -= n.x >= 0.0 ? t : -t;
    n.y -= n.y >= 0.0 ? t : -t;
    n = normalize(n);
    float bias = (flags & 1u) != 0u ? asfloat(frame_in.Load(BIAS_AT)) : rough_bias;
    bias = isfinite(bias) ? bias : 0.0;
    float roughness = saturate(mask / 63.0 + bias);
    float n_dot_v = 0.5;
    if (camera != 0) {
        float2 ndc = float2(((float)id.x + 0.5) / width * 2.0 - 1.0, 1.0 - ((float)id.y + 0.5) / height * 2.0);
        float3 ray = normalize(ndc.x / scale_x * right + ndc.y / scale_y * up - back);
        n_dot_v = saturate(dot(n, -ray));
    }
    uint hw, hh;
    water_hit_in.GetDimensions(hw, hh);
    int2 grid = int2(hw, hh);
    bool full = hw == width && hh == height;
    int2 step = full ? int2(1, 1) : int2(2, 2);
    int2 center = full ? int2(id.xy) : int2(id.xy >> 1);
    float distance = water_hit_in[center].x;
    bool has_owner = (flags & 2u) != 0u;
    bool center_traced = has_owner
        ? (water_owner_in[center] != 0xffffffffu && (water_owner_in[center] & 0x20000000u) == 0u)
        : (distance != 0.0);
    if (!center_traced || distance == 0.0) {
        distance = 0.0;
        const int2 offsets[24] = {
            int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1),
            int2(-1, -1), int2(1, -1), int2(-1, 1), int2(1, 1),
            int2(-2, 0), int2(2, 0), int2(0, -2), int2(0, 2),
            int2(-2, -1), int2(-2, 1), int2(2, -1), int2(2, 1),
            int2(-1, -2), int2(1, -2), int2(-1, 2), int2(1, 2),
            int2(-2, -2), int2(2, -2), int2(-2, 2), int2(2, 2)
        };
        float best_sep = 16.0;
        [loop]
        for (uint i = 0u; i < 24u; ++i) {
            if (i == 8u && distance != 0.0) {
                break;
            }
            int2 sp = center + offsets[i];
            if (any(sp < 0) || any(sp >= grid)) {
                continue;
            }
            if (has_owner) {
                uint ow = water_owner_in[sp];
                if (ow == 0xffffffffu || (ow & 0x20000000u) != 0u) {
                    continue;
                }
            }
            float d = water_hit_in[sp].x;
            if (d == 0.0 || !isfinite(d)) {
                continue;
            }
            int2 wp = int2(id.xy) + offsets[i] * step;
            if (any(wp < 0) || any(wp >= int2(width, height))) {
                continue;
            }
            float4 nw = water_in[wp];
            uint nmask = (uint)round(saturate(nw.a) * 255.0) & 63;
            if (!any(nw.rgb) || nmask == 0) {
                continue;
            }
            float sep = dot(float2(offsets[i]), float2(offsets[i]));
            if (sep < best_sep) {
                distance = d;
                best_sep = sep;
            }
        }
    }
    specular_out[id.xy] = float4(EnvBRDFApprox2(0.02, roughness * roughness, n_dot_v), 1.0);
    normals_out[id.xy] = float4(n, roughness);
    hit_out[id.xy] = distance < 0.0 ? 65504.0 : (distance > 0.0 ? distance : 0.0);
}
"#;

/// The pass's source: [`SOURCE`] with the bias's place in the frame constants.
fn source() -> String {
    // (`VCRR_RR_NORMALS_LOW`: x in the lower 12 bits, `super::normals_low`)
    let x_low = if super::normals_low() { "#define X_LOW 1\n" } else { "" };
    format!("#define BIAS_AT {BIAS_AT}\n{x_low}{SOURCE}")
}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, &source(), "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the water pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The pass's constants: render size, the camera's axes and scale, the roughness bias and the flags
/// (bit 0: the bias is read from the frame constants bound; bit 1: the ray words are bound).
fn constants(render: [u32; 2], camera: &Camera, rough_bias: &Bias, owner: bool) -> [u32; 16] {
    let mut words = [0u32; 16];
    words[..2].copy_from_slice(&render);
    if let Bias::Value(bias) = rough_bias {
        words[3] = bias.to_bits();
    }
    if camera.scale[0] > 0.0 && camera.scale[1] > 0.0 {
        words[2] = 1;
        for (row, axis) in camera.view_to_world.iter().take(3).enumerate() {
            words[4 + row * 4..7 + row * 4].copy_from_slice(&[axis[0], axis[1], axis[2]].map(f32::to_bits));
        }
        (words[7], words[11]) = (camera.scale[0].to_bits(), camera.scale[1].to_bits());
    }
    words[15] = u32::from(matches!(rough_bias, Bias::OnCard(_))) | (u32::from(owner) << 1);
    words
}

/// Records the pass into `list` where a water pre-pass of this frame ran: over the conversion's
/// `specular` albedo and `normals` and the guides' `hit` distance, all three in shader-resource
/// state before and after. `depth`: the upscaling's depth. Whether it was recorded.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    depth: &ID3D12Resource,
    camera: &Camera,
    specular: &ID3D12Resource,
    normals: &ID3D12Resource,
    hit: &ID3D12Resource,
) -> Result<bool, String> {
    let now = crate::queue::presented() + 1;
    let fresh = |frame: u64| (now.saturating_sub(super::FRESH_FRAMES)..=now.saturating_add(2)).contains(&frame);
    let Some(noted) = LATEST.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return Ok(false) };
    if !fresh(noted.frame) {
        return Ok(false);
    }
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let copy = |title: usize, what: &str| -> Result<ID3D12Resource, String> {
        super::noted_texture(list, title).ok_or_else(|| format!("the water's {what} has no host copy"))
    };
    let target = copy(noted.target, "surface")?;
    let water_depth = copy(noted.depth, "depth")?;
    let water_hit = copy(noted.hit, "ray distance")?;
    // SAFETY: live textures.
    let [of_target, of_depth, of_hit] = [&target, &water_depth, &water_hit].map(|t| unsafe { t.GetDesc() });
    let formats = [of_target.Format, of_depth.Format, of_hit.Format];
    let [DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R16G16_FLOAT] = formats
    else {
        return Err(format!("unexpected water formats {:?}", formats.map(|f| f.0)));
    };
    if [of_target.Width as u32, of_target.Height] != render || [of_depth.Width as u32, of_depth.Height] != render {
        return Err(format!(
            "the water's surface is {}x{} and its depth {}x{}, not the render size",
            of_target.Width, of_target.Height, of_depth.Width, of_depth.Height
        ));
    }
    let owner = LATEST_OWNER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(|(frame, _)| fresh(*frame))
        .and_then(|(_, owner)| super::noted_texture(list, owner))
        .filter(|t| {
            // SAFETY: a live texture.
            let d = unsafe { t.GetDesc() };
            d.Format == DXGI_FORMAT_R32_UINT && d.Width == of_hit.Width && d.Height == of_hit.Height
        });
    let frame_constants = match &noted.rough_bias {
        Bias::OnCard(slice) => Some(slice),
        Bias::Value(_) => None,
    };
    let heap = super::view_heap(list, device, 9)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        device.CreateShaderResourceView(&target, Some(&srv(DXGI_FORMAT_R8G8B8A8_UNORM)), at(0));
        device.CreateShaderResourceView(&water_depth, Some(&srv(DXGI_FORMAT_R32_FLOAT)), at(1));
        device.CreateShaderResourceView(depth, Some(&srv(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS)), at(2));
        device.CreateShaderResourceView(&water_hit, Some(&srv(DXGI_FORMAT_R16G16_FLOAT)), at(3));
        // (none bound: a null view, which the shader leaves unread)
        device.CreateShaderResourceView(owner.as_ref(), Some(&srv(DXGI_FORMAT_R32_UINT)), at(4));
        // (title memory's value in the constants: a null view)
        crate::rr::raw::write_raw_buffer_srv(device, frame_constants, at(5));
        for (i, (texture, format)) in
            [(specular, DXGI_FORMAT_R16G16B16A16_FLOAT), (normals, DXGI_FORMAT_R16G16B16A16_FLOAT), (hit, DXGI_FORMAT_R16_FLOAT)].into_iter().enumerate()
        {
            let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            device.CreateUnorderedAccessView(texture, None, Some(&uav), at(6 + i));
        }
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    let words = constants(render, camera, &noted.rough_bias, owner.is_some());
    for kept in [&target, &water_depth, &water_hit] {
        list.keep(kept);
    }
    if let Some(slice) = frame_constants {
        list.keep(&slice.buffer);
    }
    if let Some(owner) = &owner {
        list.keep(owner);
    }
    let around = [specular, normals, hit].map(srv_to_uav_around);
    list.note_gpu_work();
    record_textures7(&list.list7, &around.each_ref().map(|[to_uav, _]| *to_uav));
    // SAFETY: an open list; the heap and textures are kept by it; our root signature and pipeline
    // live as long as the process. The title's textures are read as the upscaling reads its inputs
    // (`crate::dlss::input_resource`).
    unsafe {
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, 16, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
    }
    record_textures7(&list.list7, &around.each_ref().map(|[_, to_srv]| *to_srv));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_land_where_the_shader_reads_them() {
        let mut camera = Camera {
            world_to_view: super::super::IDENTITY,
            view_to_world: super::super::IDENTITY,
            position: [0.0; 3],
            scale: [1.5, 2.5],
            jitter: [0.0; 2],
            projection: super::super::IDENTITY,
            inverse_projection: super::super::IDENTITY,
        };
        let words = constants([1920, 1080], &camera, &Bias::Value(0.125), true);
        assert_eq!(words[..3], [1920, 1080, 1]);
        assert_eq!(f32::from_bits(words[3]), 0.125);
        assert_eq!(words[4..7], [1.0f32, 0.0, 0.0].map(f32::to_bits));
        assert_eq!(words[12..15], [0.0f32, 0.0, 1.0].map(f32::to_bits));
        assert_eq!(f32::from_bits(words[7]), 1.5);
        assert_eq!(f32::from_bits(words[11]), 2.5);
        assert_eq!(words[15], 2);
        camera.scale = [0.0, 0.0];
        assert_eq!(constants([8, 8], &camera, &Bias::Value(0.0), false)[2], 0);
    }

    #[test]
    fn the_bias_place_reaches_the_shader() {
        let source = source();
        assert!(source.starts_with("#define BIAS_AT 612\n"), "0x264, in the frame constants");
        assert!(source.contains("frame_in.Load(BIAS_AT)"));
    }

    #[cfg(windows)]
    #[test]
    fn the_pass_compiles() {
        let code = super::super::super::raw::compile_cs(&source(), "main").expect("the water pass compiles");
        assert!(!code.is_empty());
    }
}
