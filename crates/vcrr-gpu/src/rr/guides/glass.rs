//! The guides of glass. The title draws its glass after the G-buffer pass, so at a window Ray
//! Reconstruction is given the room behind the pane: the wall's normal and roughness, and no hit
//! distance, with the reflections' motion that of the room. The alpha reflection resolve
//! (`1069ceb574bc92ca`) reads the glass layer the alpha ray pre-pass traces from: the scene
//! table's dword 936, two words a pixel (an octahedral normal in 12:12 bits of the first word's
//! three low bytes, the roughness in its top byte's low five bits as `n / 31`, the glass depth as
//! the second word), the glass ray's distance at its own table's dword 16 (x; below 0 for a ray
//! that left the scene) and the rays' words at dword 40.
//!
//! Where the glass is in front of the upscaling's depth, the pass below gives normal and roughness
//! of the glass, a specular albedo of F0 0.04 and the glass ray's distance, darkens the diffuse
//! albedo of the room behind a reflecting pane, and writes the glass depth into the reflector
//! depth the reflections' motion starts from. `VCRR_RR_GUIDE_GLASS=0` turns it off;
//! `VCRR_RR_GLASS_ALBEDO=0` leaves the diffuse albedo as it is.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Camera, KeptTexture, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;

/// The reflector depth: the upscaling's depth, the glass depth where the glass is in front.
pub(crate) const REFLECTOR_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32_FLOAT;

/// The latest alpha resolve: the frame it ran in, the glass layer, the glass ray's distance and
/// the rays' words (title resources).
#[derive(Clone, Copy)]
struct Noted {
    frame: u64,
    layer: usize,
    distance: usize,
    owner: Option<usize>,
}

static LATEST: Mutex<Option<Noted>> = Mutex::new(None);
static REFLECTOR: Mutex<Option<KeptTexture>> = Mutex::new(None);

/// At an alpha resolve: its glass layer, the glass ray's distance and the rays' words.
pub(crate) fn note(layer: usize, distance: usize, owner: Option<usize>) {
    let frame = crate::queue::presented() + 1;
    if LATEST.lock().unwrap_or_else(|e| e.into_inner()).replace(Noted { frame, layer, distance, owner }).is_none() {
        tracing::info!("Ray Reconstruction guides: glass resolve inputs noted");
    }
}

pub(crate) fn release() {
    *REFLECTOR.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The glass layer of this frame's alpha resolve at a `render`-sized upscaling (its host copy,
/// two words a pixel as the head of this file has them), for the glass smudge layer
/// ([`super::smudge`]): none without a resolve of this frame or with a layer of another size.
pub(crate) fn layer(list: &HostList, render: [u32; 2]) -> Option<ID3D12Resource> {
    let now = crate::queue::presented() + 1;
    let noted = (*LATEST.lock().unwrap_or_else(|e| e.into_inner()))?;
    if !(now.saturating_sub(super::FRESH_FRAMES)..=now.saturating_add(2)).contains(&noted.frame) {
        return None;
    }
    let layer = super::noted_texture(list, noted.layer)?;
    // SAFETY: a live texture.
    let desc = unsafe { layer.GetDesc() };
    let words = matches!(desc.Format, DXGI_FORMAT_R32G32_UINT | DXGI_FORMAT_R32G32_TYPELESS);
    (words && [desc.Width as u32, desc.Height] == render).then_some(layer)
}

/// Whether the room's diffuse albedo is darkened behind a reflecting pane (`VCRR_RR_GLASS_ALBEDO`).
fn albedo_attenuated() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var("VCRR_RR_GLASS_ALBEDO").as_deref().map(str::trim), Ok("0" | "off" | "false")))
}

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=20, b0), DescriptorTable(SRV(t0, numDescriptors=4), UAV(u0, numDescriptors=5))"
cbuffer Constants : register(b0) {
    uint width;
    uint height;
    uint camera;
    float depth_bias;
    float3 right;
    float scale_x;
    float3 up;
    float scale_y;
    float3 back;
    float depth_scale;
    uint distance_width;
    uint distance_height;
    uint has_owner;
    uint guide_flags;
};
Texture2D<uint2> layer_in : register(t0);
Texture2D<float> depth_in : register(t1);
Texture2D<float2> distance_in : register(t2);
Texture2D<uint> owner_in : register(t3);
RWTexture2D<float4> specular_out : register(u0);
RWTexture2D<float4> normals_out : register(u1);
RWTexture2D<float> hit_out : register(u2);
RWTexture2D<float> reflector_out : register(u3);
RWTexture2D<float4> albedo_out : register(u4);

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

float3 layer_normal(uint word) {
    uint p = word & 0xffffff;
    float2 e = float2((float)(p & 0xfff), (float)((p >> 12) & 0xfff)) / 2047.5 - 1.0;
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x -= n.x >= 0.0 ? t : -t;
    n.y -= n.y >= 0.0 ? t : -t;
    return normalize(n);
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    uint2 layer = layer_in[id.xy];
    float glass_depth = asfloat(layer.y);
    float depth = depth_in[id.xy];
    reflector_out[id.xy] = depth;
    // Inverted depth: the glass is in front of or at the upscaling's surface.
    if ((layer.x & 0xffffff) == 0 || !(glass_depth > 0.0) || glass_depth < depth * 0.999) {
        return;
    }
    float3 n = layer_normal(layer.x);
    float roughness = (float)((layer.x >> 24) & 31) / 31.0;
    float2 ndc = float2(((float)id.x + 0.5) / width * 2.0 - 1.0, 1.0 - ((float)id.y + 0.5) / height * 2.0);
    float n_dot_v = 0.5;
    if (camera != 0) {
        float3 ray = ndc.x / scale_x * right + ndc.y / scale_y * up - back;
        n_dot_v = saturate(dot(n, -normalize(ray)));
    }
    uint2 grid = uint2(distance_width, distance_height);
    int2 center = int2(min(id.xy * grid / uint2(width, height), grid - 1));
    float distance = distance_in[center].x;
    bool center_traced = has_owner != 0u
        ? (owner_in[center] != 0xffffffffu && (owner_in[center] & 0xa0000000u) == 0x80000000u)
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
            if (any(sp < 0) || any(sp >= int2(grid))) {
                continue;
            }
            if (has_owner != 0u) {
                uint ow = owner_in[sp];
                if (ow == 0xffffffffu || (ow & 0xa0000000u) != 0x80000000u) {
                    continue;
                }
            }
            float d = distance_in[sp].x;
            if (d == 0.0 || !isfinite(d)) {
                continue;
            }
            int2 lp = int2(id.xy) + offsets[i];
            if (any(lp < 0) || any(lp >= int2(width, height))) {
                continue;
            }
            uint2 nlayer = layer_in[lp];
            float ngdepth = asfloat(nlayer.y);
            if ((nlayer.x & 0xffffff) == 0 || !(ngdepth > 0.0)) {
                continue;
            }
            float sep = dot(float2(offsets[i]), float2(offsets[i]));
            if (sep < best_sep && dot(n, layer_normal(nlayer.x)) > 0.95) {
                distance = d;
                best_sep = sep;
            }
        }
    }
    float3 spec = EnvBRDFApprox2(0.04, roughness * roughness, n_dot_v);
    specular_out[id.xy] = float4(spec, 1.0);
    normals_out[id.xy] = float4(n, roughness);
    hit_out[id.xy] = distance > 0.0 ? distance : (distance == 0.0 ? 0.0 : 65504.0);
    reflector_out[id.xy] = glass_depth;
    if ((guide_flags & 1u) != 0u) {
        // The room's diffuse albedo behind a reflecting pane, darkened, so the room's edges are
        // less likely to be rebuilt over the reflection.
        float fresnel = saturate(max(spec.r, max(spec.g, spec.b)));
        float keep = saturate(1.0 - saturate(fresnel * 2.5 + 0.35 * (1.0 - roughness)));
        float4 a = albedo_out[id.xy];
        albedo_out[id.xy] = float4(a.rgb * keep, a.a);
    }
}
"#;

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, SOURCE, "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the glass pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The pass's constants: render size, the camera's axes, scale and depth terms, the distance
/// grid, whether the rays' words are bound and the flags (bit 0: the diffuse albedo is darkened).
fn constants(render: [u32; 2], camera: &Camera, grid: [u32; 2], owner: bool, albedo: bool) -> [u32; 20] {
    let mut words = [0u32; 20];
    words[..2].copy_from_slice(&render);
    words[16..18].copy_from_slice(&grid);
    words[18] = u32::from(owner);
    words[19] = u32::from(albedo);
    if camera.scale[0] > 0.0 && camera.scale[1] > 0.0 && camera.projection[3][2] != 0.0 {
        words[2] = 1;
        words[3] = camera.projection[2][2].to_bits();
        for (row, axis) in camera.view_to_world.iter().take(3).enumerate() {
            words[4 + row * 4..7 + row * 4].copy_from_slice(&[axis[0], axis[1], axis[2]].map(f32::to_bits));
        }
        (words[7], words[11], words[15]) = (camera.scale[0].to_bits(), camera.scale[1].to_bits(), camera.projection[3][2].to_bits());
    }
    words
}

/// Records the pass into `list` where an alpha resolve of this frame ran: over the conversion's
/// diffuse `albedo`, `specular` albedo and `normals` and the guides' `hit` distance, all four in
/// shader-resource state before and after. `depth`: the upscaling's depth. The reflector depth it
/// wrote, in shader-resource state; none where no resolve ran.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    depth: &ID3D12Resource,
    camera: &Camera,
    albedo: &ID3D12Resource,
    specular: &ID3D12Resource,
    normals: &ID3D12Resource,
    hit: &ID3D12Resource,
) -> Result<Option<ID3D12Resource>, String> {
    let now = crate::queue::presented() + 1;
    let Some(noted) = *LATEST.lock().unwrap_or_else(|e| e.into_inner()) else { return Ok(None) };
    if !(now.saturating_sub(super::FRESH_FRAMES)..=now.saturating_add(2)).contains(&noted.frame) {
        return Ok(None);
    }
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let copy = |title: usize| super::noted_texture(list, title);
    let layer = copy(noted.layer).ok_or("the glass layer has no host copy")?;
    let distance = copy(noted.distance).ok_or("the glass rays' distance has no host copy")?;
    // SAFETY: live textures.
    let [of_layer, of_distance] = [&layer, &distance].map(|t| unsafe { t.GetDesc() });
    let (DXGI_FORMAT_R32G32_UINT | DXGI_FORMAT_R32G32_TYPELESS, DXGI_FORMAT_R16G16_FLOAT) = (of_layer.Format, of_distance.Format) else {
        return Err(format!("unexpected glass formats {:?}", (of_layer.Format.0, of_distance.Format.0)));
    };
    if [of_layer.Width as u32, of_layer.Height] != render {
        return Err(format!("the glass layer is {}x{}, not the render size", of_layer.Width, of_layer.Height));
    }
    let owner = noted.owner.and_then(copy).filter(|t| {
        // SAFETY: a live texture.
        let d = unsafe { t.GetDesc() };
        d.Format == DXGI_FORMAT_R32_UINT && d.Width == of_distance.Width && d.Height == of_distance.Height
    });
    let reflector = super::kept_texture(&REFLECTOR, render, REFLECTOR_FORMAT, "reflector depth")?;
    let heap = super::view_heap(list, device, 9)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        device.CreateShaderResourceView(&layer, Some(&srv(DXGI_FORMAT_R32G32_UINT)), at(0));
        device.CreateShaderResourceView(depth, Some(&srv(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS)), at(1));
        device.CreateShaderResourceView(&distance, Some(&srv(DXGI_FORMAT_R16G16_FLOAT)), at(2));
        // (none bound: a null view, which the shader leaves unread)
        device.CreateShaderResourceView(owner.as_ref(), Some(&srv(DXGI_FORMAT_R32_UINT)), at(3));
        let targets = [
            (specular, DXGI_FORMAT_R16G16B16A16_FLOAT),
            (normals, DXGI_FORMAT_R16G16B16A16_FLOAT),
            (hit, DXGI_FORMAT_R16_FLOAT),
            (&reflector, REFLECTOR_FORMAT),
            (albedo, DXGI_FORMAT_R16G16B16A16_FLOAT),
        ];
        for (i, (texture, format)) in targets.into_iter().enumerate() {
            let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            device.CreateUnorderedAccessView(texture, None, Some(&uav), at(4 + i));
        }
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    let words = constants(render, camera, [of_distance.Width as u32, of_distance.Height], owner.is_some(), albedo_attenuated());
    for kept in [&layer, &distance, &reflector] {
        list.keep(kept);
    }
    if let Some(owner) = &owner {
        list.keep(owner);
    }
    let around = [specular, normals, hit, &reflector, albedo].map(srv_to_uav_around);
    list.note_gpu_work();
    record_textures7(&list.list7, &around.each_ref().map(|[to_uav, _]| *to_uav));
    // SAFETY: an open list; the heap and textures are kept by it; our root signature and pipeline
    // live as long as the process. The title's textures are read as the upscaling reads its inputs
    // (`crate::dlss::input_resource`).
    unsafe {
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, 20, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
    }
    record_textures7(&list.list7, &around.each_ref().map(|[_, to_srv]| *to_srv));
    Ok(Some(reflector))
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
        camera.projection[2][2] = 0.25;
        camera.projection[3][2] = 0.1;
        let words = constants([1920, 1080], &camera, [960, 540], true, true);
        assert_eq!(words[..3], [1920, 1080, 1]);
        assert_eq!(f32::from_bits(words[3]), 0.25);
        assert_eq!(f32::from_bits(words[7]), 1.5);
        assert_eq!(f32::from_bits(words[11]), 2.5);
        assert_eq!(f32::from_bits(words[15]), 0.1);
        assert_eq!(words[16..], [960, 540, 1, 1]);
        camera.projection[3][2] = 0.0;
        assert_eq!(constants([8, 8], &camera, [4, 4], false, false)[2], 0);
    }

    #[cfg(windows)]
    #[test]
    fn the_pass_compiles() {
        let code = super::super::super::raw::compile_cs(SOURCE, "main").expect("the glass pass compiles");
        assert!(!code.is_empty());
    }
}
