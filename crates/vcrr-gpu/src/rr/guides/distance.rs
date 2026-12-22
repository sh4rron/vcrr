//! The hit distance of each pixel's own reflection ray ([`super::hit`]), at the render size.
//!
//! On the full grid each pixel's traced distance is its own; a pixel the trace left out (its ray
//! budgeted away) or whose ray found nothing takes a traced neighbour's on the same surface
//! (depth within 1 % / N·V, normals within 18 degrees, the nearest of 24). On the half grid each
//! pixel takes the nearest of the nine rays around it whose owner pixel is on its surface. The
//! sky and far hits are 65504. Everything is 0 where the trace's stamp is not of this frame and
//! jitter: the trace ran for another camera.

use std::sync::Mutex;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Camera, KeptTexture, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;

/// The hit distance's format: R16F, whose largest value 65504 is the far hit.
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;

pub(crate) const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=20, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0))"
cbuffer Constants : register(b0) {
    uint width;
    uint height;
    // 1: the trace's ray words; 2: its traced bit (0x80000000) is set on each traced texel.
    uint hit;
    uint unused;
    float3 right;
    float scale_x;
    float3 up;
    float scale_y;
    float3 back;
    float depth_scale;
    float depth_bias;
    float2 jitter;
    uint unused2;
};
// The G-buffer conversion's normals (world, unit; zero where no G-buffer shader wrote).
Texture2D<float4> normals_in : register(t0);
Texture2D<float2> hit_in : register(t1);
Texture2D<uint> owner_in : register(t2);
Texture2D<float> depth_in : register(t3);
Buffer<uint> tile_stamp : register(t4);
Buffer<uint> present_stamp : register(t5);
RWTexture2D<float> hit_out : register(u0);

#define finite(x) ((asuint(x) & 0x7f800000u) != 0x7f800000u)

bool traced_word(uint packed_owner) {
    return (hit & 2u) != 0
        ? (packed_owner & 0x80000000) != 0 && (packed_owner & 0x20000000) == 0 && packed_owner != 0xffffffff
        : (packed_owner & 0x20000000) == 0;
}

groupshared uint tile_need_halo;
groupshared float sm_hit[144];
groupshared float sm_z[144];
groupshared float3 sm_n[144];

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID, uint3 id : SV_DispatchThreadID) {
    uint flat = gtid.y * 8u + gtid.x;
    if (flat == 0u) {
        tile_need_halo = 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    bool in_bounds = id.x < width && id.y < height;
    bool is_unwritten = false;
    float3 n = float3(0.0, 0.0, 1.0);
    float depth_tol = 0.1;
    float z = 0.0;
    float hit_distance = 0.0;
    bool hit_valid = false;
    bool full = false;
    bool need_halo = false;
    uint2 grid = uint2(0, 0);

    if (in_bounds) {
        float3 normal = normals_in[id.xy].xyz;
        float length_squared = dot(normal, normal);
        is_unwritten = !(length_squared > 0.25);
        if (!is_unwritten) {
            n = normal * rsqrt(length_squared);
            float2 ndc = float2(((float)id.x + 0.5) / width * 2.0 - 1.0, 1.0 - ((float)id.y + 0.5) / height * 2.0);
            float3 ray = normalize(ndc.x / scale_x * right + ndc.y / scale_y * up - back);
            float n_dot_v = saturate(dot(n, -ray));
            depth_tol = 0.01 / max(n_dot_v, 0.1);
            hit_valid = hit != 0 && tile_stamp[1] == 1 && tile_stamp[0] == present_stamp[0]
                && all(abs(float2(asfloat(tile_stamp[2]), asfloat(tile_stamp[3])) - jitter) < 0.015);
            if (hit_valid) {
                hit_in.GetDimensions(grid.x, grid.y);
                full = all(grid == uint2(width, height));
                z = depth_scale / (depth_in[id.xy] + depth_bias);
                if (full && finite(z) && z > 0.0) {
                    uint packed_owner = owner_in[id.xy];
                    bool budgeted_full = (hit & 2u) != 0
                        && packed_owner != 0xffffffff && (packed_owner & 0xa0000000) == 0xa0000000;
                    if (traced_word(packed_owner)) {
                        float distance = hit_in[id.xy].x;
                        bool far_hit = (hit & 2u) != 0 && distance < 0.0;
                        if (far_hit) {
                            hit_distance = 65504.0;
                        } else if (finite(distance) && distance > 0.0 && distance < 65504.0) {
                            hit_distance = distance;
                        } else {
                            need_halo = true;
                        }
                    } else if (budgeted_full) {
                        need_halo = true;
                    }
                }
            }
        }
    }

    if (need_halo) {
        tile_need_halo = 1u;
    }
    GroupMemoryBarrierWithGroupSync();

    // Full-grid tiles with a pixel to fill keep the 12x12 halo of traced distances, linear depths
    // and unit normals in group memory.
    if (tile_need_halo != 0u) {
        int2 tile_base = int2(gid.xy) * 8 - 2;
        for (uint idx = flat; idx < 144u; idx += 64u) {
            uint ty = idx / 12u;
            uint tx = idx - ty * 12u;
            int2 at = tile_base + int2(tx, ty);
            float sh = 0.0;
            float sz = 0.0;
            float3 sn = 0.0;
            if (at.x >= 0 && at.y >= 0 && at.x < int(width) && at.y < int(height)) {
                uint po = owner_in[at];
                if (traced_word(po)) {
                    float d = hit_in[at].x;
                    bool fh = (hit & 2u) != 0 && d < 0.0;
                    if (fh || (finite(d) && d > 0.0 && d < 65504.0)) {
                        float oz = depth_scale / (depth_in[at] + depth_bias);
                        float3 on = normals_in[at].xyz;
                        float ol = dot(on, on);
                        if (finite(oz) && oz > 0.0 && ol > 0.25) {
                            sh = fh ? 65504.0 : d;
                            sz = oz;
                            sn = on * rsqrt(ol);
                        }
                    }
                }
            }
            sm_hit[ty * 12u + tx] = sh;
            sm_z[ty * 12u + tx] = sz;
            sm_n[ty * 12u + tx] = sn;
        }
        GroupMemoryBarrierWithGroupSync();
    }

    if (!in_bounds) {
        return;
    }
    if (is_unwritten) {
        hit_out[id.xy] = 65504.0;
        return;
    }

    if (need_halo) {
        const int2 offsets[24] = {
            int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1),
            int2(-1, -1), int2(-1, 1), int2(1, -1), int2(1, 1),
            int2(-2, 0), int2(2, 0), int2(0, -2), int2(0, 2),
            int2(-2, -1), int2(-2, 1), int2(2, -1), int2(2, 1),
            int2(-1, -2), int2(1, -2), int2(-1, 2), int2(1, 2),
            int2(-2, -2), int2(-2, 2), int2(2, -2), int2(2, 2)
        };
        float best = 32.0;
        int2 local = int2(gtid.xy) + int2(2, 2);
        [loop]
        for (uint i = 0u; i < 24u; ++i) {
            if (i == 8u && hit_distance > 0.0) {
                break;
            }
            int2 at = local + offsets[i];
            float sh = sm_hit[at.y * 12u + at.x];
            if (!(sh > 0.0)) {
                continue;
            }
            float2 delta = float2(offsets[i]);
            float separation = dot(delta, delta);
            float oz = sm_z[at.y * 12u + at.x];
            if (separation >= best || abs(z - oz) > depth_tol * min(z, oz)) {
                continue;
            }
            if (dot(n, sm_n[at.y * 12u + at.x]) > 0.95) {
                hit_distance = sh;
                best = separation;
            }
        }
    } else if (hit_valid && !full && finite(z) && z > 0.0) {
        const int2 offsets[9] = {
            int2(0, 0),
            int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1),
            int2(-1, -1), int2(-1, 1), int2(1, -1), int2(1, 1)
        };
        float best = 32.0;
        [loop]
        for (uint i = 0u; i < 9u; ++i) {
            int2 sample_pos = int2(id.xy / 2) + offsets[i];
            if (any(sample_pos < 0) || any(sample_pos >= int2(grid))) {
                continue;
            }
            float distance = hit_in[sample_pos].x;
            uint packed_owner = owner_in[sample_pos];
            uint2 owner = uint2(sample_pos * 2) + ((packed_owner >> uint2(24, 25)) & 1);
            bool traced = (packed_owner & 0x20000000) == 0;
            if (!traced || any(owner >= uint2(width, height))
                    || !finite(distance) || distance <= 0.0 || distance >= 65504.0) {
                continue;
            }
            float2 delta = float2(owner) - float2(id.xy);
            float separation = dot(delta, delta);
            float owner_z = depth_scale / (depth_in[owner] + depth_bias);
            if (separation >= best || !finite(owner_z) || owner_z <= 0.0
                    || abs(z - owner_z) > depth_tol * min(z, owner_z)) {
                continue;
            }
            float3 owner_n = normals_in[owner].xyz;
            float owner_length = dot(owner_n, owner_n);
            if (owner_length > 0.25 && dot(n, owner_n) > 0.95 * sqrt(owner_length)) {
                hit_distance = distance;
                best = separation;
                if (i == 0u) {
                    break;
                }
            }
        }
    }
    hit_out[id.xy] = hit_distance;
}
"#;

/// The pass's constants: the size, the ray word flags, the camera's right, up and back axes in
/// world space (the rows of `view_to_world`) each followed by a scale or the depth's, the
/// depth's bias and the upscaling's jitter in pixels.
pub(crate) fn constants(render: [u32; 2], camera: &Camera, jitter: [f32; 2]) -> [u32; 20] {
    let mut words = [0; 20];
    words[..4].copy_from_slice(&[render[0], render[1], 3, 0]);
    for (row, axis) in camera.view_to_world.iter().take(3).enumerate() {
        words[4 + row * 4..7 + row * 4].copy_from_slice(&[axis[0], axis[1], axis[2]].map(f32::to_bits));
    }
    words[7] = camera.scale[0].to_bits();
    words[11] = camera.scale[1].to_bits();
    words[15] = camera.projection[3][2].to_bits();
    words[16] = camera.projection[2][2].to_bits();
    words[17..19].copy_from_slice(&jitter.map(f32::to_bits));
    words
}

static TARGET: Mutex<Option<KeptTexture>> = Mutex::new(None);

pub(crate) fn release() {
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, SOURCE, "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the hit distance pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Records the pass into `list` for the tile `tile`; `depth`: the upscaling's depth, `normals`:
/// the conversion's normals, both in shader-resource state. The hit distance, in shader-resource
/// state.
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    tile: &super::hit::Matched,
    depth: &ID3D12Resource,
    normals: &ID3D12Resource,
    camera: &Camera,
) -> Result<ID3D12Resource, String> {
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let [distance_title, owners_title] = [tile.resources[0].get(), tile.resources[1].get()];
    let distance = crate::dlss::input_resource(list, distance_title).ok_or("the trace's distances have no host copy")?.clone();
    let owners = crate::dlss::input_resource(list, owners_title).ok_or("the trace's ray words have no host copy")?.clone();
    // SAFETY: live textures.
    let [distance_desc, owners_desc, depth_desc] = [&distance, &owners, depth].map(|t| unsafe { t.GetDesc() });
    let half = render.map(|pixels| pixels.div_ceil(2));
    let grid = [distance_desc.Width as u32, distance_desc.Height];
    if distance_desc.Format != DXGI_FORMAT_R16G16_FLOAT
        || owners_desc.Format != DXGI_FORMAT_R32_UINT
        || (grid != render && grid != half)
        || [owners_desc.Width as u32, owners_desc.Height] != grid
    {
        return Err(format!(
            "unexpected trace textures: {}x{} format {}, {}x{} format {}",
            distance_desc.Width, distance_desc.Height, distance_desc.Format.0, owners_desc.Width, owners_desc.Height, owners_desc.Format.0
        ));
    }
    if depth_desc.Format != DXGI_FORMAT_R32G8X24_TYPELESS || depth_desc.Width < u64::from(render[0]) || depth_desc.Height < render[1] {
        return Err(format!("unexpected depth: {}x{} format {}", depth_desc.Width, depth_desc.Height, depth_desc.Format.0));
    }
    let output = super::kept_texture(&TARGET, render, FORMAT, "hit distance")?;
    let heap = super::view_heap(list, device, 7)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        device.CreateShaderResourceView(normals, Some(&srv(DXGI_FORMAT_R16G16B16A16_FLOAT)), at(0));
        device.CreateShaderResourceView(&distance, Some(&srv(DXGI_FORMAT_R16G16_FLOAT)), at(1));
        device.CreateShaderResourceView(&owners, Some(&srv(DXGI_FORMAT_R32_UINT)), at(2));
        device.CreateShaderResourceView(depth, Some(&srv(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS)), at(3));
        for (i, buffer) in tile.stamp.iter().enumerate() {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R32_UINT,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D12_BUFFER_SRV { NumElements: 4, ..Default::default() } },
            };
            device.CreateShaderResourceView(buffer, Some(&desc), at(4 + i));
        }
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: FORMAT,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
        };
        device.CreateUnorderedAccessView(&output, None, Some(&uav), at(6));
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    let words = constants(render, camera, camera.jitter_pixels(render));
    for kept in [&distance, &owners, &output] {
        list.keep(kept);
    }
    for buffer in &tile.stamp {
        list.keep(buffer);
    }
    let [to_uav, to_srv] = srv_to_uav_around(&output);
    let common = D3D12_RESOURCE_STATE_COMMON;
    let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    list.note_gpu_work();
    record_textures7(&list.list7, &[to_uav]);
    // SAFETY: an open list; the heap, textures and buffers are kept by it; our root signature and
    // pipeline live as long as the process. The trace's textures are read as the upscaling reads
    // its inputs (`crate::dlss::input_resource`); the stamps rest in common.
    unsafe {
        let [a, b] = tile.stamp.each_ref().map(|buffer| crate::host::transition(buffer, common, read));
        list.list.ResourceBarrier(&[a, b]);
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, 20, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
        let [a, b] = tile.stamp.each_ref().map(|buffer| crate::host::transition(buffer, read, common));
        list.list.ResourceBarrier(&[a, b]);
    }
    record_textures7(&list.list7, &[to_srv]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_land_where_the_shader_reads_them() {
        let mut camera = super::super::Camera {
            world_to_view: super::super::IDENTITY,
            view_to_world: super::super::IDENTITY,
            position: [0.0; 3],
            scale: [1.5, 2.5],
            jitter: [0.0; 2],
            projection: super::super::IDENTITY,
            inverse_projection: super::super::IDENTITY,
        };
        camera.projection[3][2] = 0.1;
        camera.projection[2][2] = 0.0;
        let words = constants([1920, 1080], &camera, [0.25, -0.5]);
        assert_eq!(words[..4], [1920, 1080, 3, 0]);
        assert_eq!(f32::from_bits(words[7]), 1.5);
        assert_eq!(f32::from_bits(words[11]), 2.5);
        assert_eq!(f32::from_bits(words[15]), 0.1);
        assert_eq!(words[17..19], [0.25f32.to_bits(), (-0.5f32).to_bits()]);
    }

    #[cfg(windows)]
    #[test]
    fn the_pass_compiles() {
        let code = super::super::super::raw::compile_cs(SOURCE, "main").expect("the hit distance pass compiles");
        assert!(!code.is_empty());
    }
}
