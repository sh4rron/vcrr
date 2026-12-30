use super::{LiveExposure, SceneHandle, scene};
pub const STEP1_FLAG_HAS_OCT_NORMALS: u32 = 1;
pub const STEP1_FLAG_HAS_HALF_RES: u32 = 2;
pub const STEP1_FLAG_HAS_TILE_REJECT: u32 = 4;
pub const STEP1_FLAG_HAS_DIFFUSE_OUT: u32 = 8;
pub const STEP1_FLAG_HAS_TRANSLUCENT_OUT: u32 = 16;
pub const STEP1_FLAG_USE_CAM_LINEAR_Z: u32 = 128;
pub const STEP1_FLAG_HAS_ALBEDO: u32 = 256;

pub const STEP1_STAT_DISPATCHES: usize = 0;
pub const STEP1_STAT_SIGNED_DEPTH_PIXELS: usize = 1;
pub const STEP1_STAT_BIT2_PIXELS: usize = 2;
pub const STEP1_STAT_BIT2_RAYS: usize = 3;
pub const STEP1_STAT_BIT2_HITS: usize = 4;
pub const STEP1_STAT_BIT2_MISSES: usize = 5;
pub const STEP1_STAT_BIT2_IC_FALLBACK: usize = 6;
pub const STEP1_STAT_TRANSLUCENT_PIXELS: usize = 7;
pub const STEP1_STAT_HALF_RES_PIXELS: usize = 8;
pub const STEP1_STAT_REJECTED_OR_SKY: usize = 9;
pub const STEP1_STAT_ROUGHNESS_BINS: usize = 10;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step1Params {
    pub cam_num: f32,
    pub cam_bias: f32,
    pub clear_depth: f32,
    pub flags: u32,
    pub tile_reject_enable: u32,
    pub half_width: u32,
    pub half_height: u32,
    pub pad0: u32,
}

const _: () = assert!(std::mem::size_of::<Step1Params>() == 32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step1Error {
    NoContext,
    Surface,
    Format,
    Layout,
    Scene,
    Exposure,
    IrradianceCache,
    NoReservoirs,
    Pipeline,
    Dispatch,
}

pub struct ProbeStep1Input {
    pub viewport: u32,
    pub render_id: u64,
    pub size: [u32; 2],
    pub half_size: Option<[u32; 2]>,
    pub read_ids: [usize; 5],
    pub write_ids: [usize; 8],
    pub history_parities: [usize; 2],
    pub scene: SceneHandle,
    pub hit_scene: Option<scene::PinnedHitScene>,
    pub camera: super::Camera,
    pub jitter: [f32; 2],
    pub sun: Option<[f32; 3]>,
    pub sun_radiance: Option<[f32; 3]>,
    pub exposure: LiveExposure,
    pub cam_linear: Option<[f32; 3]>,
    pub tile_reject_enable: bool,
}

use crate::render::{
    hooks,
    passes::{Is, turn},
    recorder::Renderer,
    textures::Tex,
    views::Views,
};
use std::sync::Arc;
use windows::Win32::Graphics::{Direct3D12::*, Dxgi::Common::*};

const OUTPUTS: [DXGI_FORMAT; 8] = [
    DXGI_FORMAT_R16_FLOAT,
    DXGI_FORMAT_R8_UINT,
    DXGI_FORMAT_R8G8_UNORM,
    DXGI_FORMAT_R32_UINT,
    DXGI_FORMAT_R11G11B10_FLOAT,
    DXGI_FORMAT_R32_UINT,
    DXGI_FORMAT_R32_UINT,
    DXGI_FORMAT_R16_UINT,
];

pub fn cancel_reuse(viewport: Option<u32>) {
    super::gpu::cancel(viewport)
}

fn writable(r: &Renderer, id: usize, size: [u32; 2], format: DXGI_FORMAT) -> Result<Arc<Tex>, Step1Error> {
    let t = super::texture(r, id, true, size).map_err(|_| Step1Error::Surface)?;
    if t.depth()
        || t.flags & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 as u32 == 0
        || t.view_format(format.0 as u32, true, 0) != Some(format.0 as u32)
    {
        return Err(Step1Error::Format);
    }
    Ok(t)
}

pub fn clear_stock_histories(
    command: usize,
    size: [u32; 2],
    half_size: Option<[u32; 2]>,
    far: f32,
    ids: [usize; 6],
) -> Result<(), Step1Error> {
    if !super::owns_indirect() || !far.is_finite() || !(1.0..=65504.0).contains(&far) {
        return Err(Step1Error::Surface);
    }
    let mut result = Err(Step1Error::NoContext);
    hooks::recording(command, |rec| {
        result = (|| {
            let r = rec.renderer();
            let first = Views::ring_slot(r.views.blocks.take(), 0);
            let mut used = Vec::new();
            let mut targets = Vec::new();
            for (i, idx) in [0, 1, 2, 5, 6, 7].into_iter().enumerate() {
                if ids[i] == 0 && (i == 2 || i == 5 && half_size.is_none()) {
                    continue;
                }
                let extent = if i == 5 {
                    half_size.ok_or(Step1Error::Surface)?
                } else {
                    size
                };
                let t = writable(&r, ids[i], extent, OUTPUTS[idx])?;
                if used.iter().any(|other: &Arc<Tex>| other.id == t.id) {
                    return Err(Step1Error::Layout);
                }
                let slot = first + i as u32;
                for handle in [r.views.place(slot), r.views.pt_plain(slot)] {
                    super::gpu::write_uav(&r.device, &t.resource, OUTPUTS[idx], handle);
                }
                used.push(t.clone());
                targets.push((idx, slot, t));
            }
            // SAFETY: both handles describe the same live UAV throughout this list.
            unsafe {
                rec.aside(&used, |list| {
                    list.SetDescriptorHeaps(&r.views.heaps());
                    for (idx, slot, t) in targets {
                        turn(list, &t.resource, Is::Home, Is::Written);
                        let (gpu, cpu) = (r.views.card(slot), r.views.pt_plain(slot));
                        match idx {
                            0 | 2 => list.ClearUnorderedAccessViewFloat(
                                gpu,
                                cpu,
                                &t.resource,
                                &[if idx == 0 { far } else { 0. }; 4],
                                &[],
                            ),
                            _ => list.ClearUnorderedAccessViewUint(gpu, cpu, &t.resource, &[0; 4], &[]),
                        }
                        turn(list, &t.resource, Is::Written, Is::Home);
                    }
                })
            }
            .then_some(())
            .ok_or(Step1Error::Dispatch)
        })()
    });
    result
}

pub(super) struct Targets {
    pub params: Step1Params,
    pub reads: Vec<Arc<Tex>>,
    pub writes: Vec<Arc<Tex>>,
    pub first: u32,
}

fn targets(r: &Renderer, input: &ProbeStep1Input, lens: super::camera::Lens) -> Result<Targets, Step1Error> {
    let first = Views::ring_slot(r.views.blocks.take(), 0);
    let mut flags = STEP1_FLAG_HAS_DIFFUSE_OUT | STEP1_FLAG_HAS_TRANSLUCENT_OUT | STEP1_FLAG_USE_CAM_LINEAR_Z;
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let device = &r.device;
    for (i, id) in input.read_ids.into_iter().enumerate() {
        let cpu = r.views.place(first + i as u32);
        if i >= 3 && id == 0 {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: if i == 3 {
                    DXGI_FORMAT_R8_UINT
                } else {
                    DXGI_FORMAT_R8G8B8A8_UNORM
                },
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV {
                        MipLevels: 1,
                        ..Default::default()
                    },
                },
            };
            unsafe {
                device.CreateShaderResourceView(None, Some(&desc), cpu);
            }
            continue;
        }
        let extent = if i == 3 {
            input.size.map(|v| v.div_ceil(16))
        } else {
            input.size
        };
        let t = super::texture(r, id, false, extent).map_err(|_| Step1Error::Surface)?;
        let plane = u32::from(i == 2);
        let kind = match i {
            0 => 21,
            1 | 4 => 28,
            2 if t.planes == 2 => {
                if t.format == 44 {
                    47
                } else {
                    22
                }
            }
            3 => 62,
            _ => return Err(Step1Error::Format),
        };
        if t.view_format(kind, false, plane) != Some(kind) {
            return Err(Step1Error::Format);
        }
        super::gpu::write_srv_plane(
            device,
            &t.resource,
            DXGI_FORMAT(kind as i32),
            plane,
            D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            cpu,
        );
        if i == 3 {
            flags |= STEP1_FLAG_HAS_TILE_REJECT;
        }
        if i == 4 {
            flags |= STEP1_FLAG_HAS_ALBEDO;
        }
        if !reads.iter().any(|other: &Arc<Tex>| other.id == t.id) {
            reads.push(t);
        }
    }
    for (i, id) in input.write_ids.into_iter().enumerate() {
        let cpu = r.views.place(first + 5 + i as u32);
        let format = OUTPUTS[i];
        if id == 0 && (i == 2 || i == 7 && input.half_size.is_none()) {
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                ..Default::default()
            };
            unsafe {
                device.CreateUnorderedAccessView(None, None, Some(&desc), cpu);
            }
            continue;
        }
        let extent = if i == 7 {
            input.half_size.ok_or(Step1Error::Surface)?
        } else {
            input.size
        };
        let t = writable(r, id, extent, format)?;
        if reads.iter().chain(&writes).any(|other| other.id == t.id) {
            return Err(Step1Error::Layout);
        }
        super::gpu::write_uav(device, &t.resource, format, cpu);
        if i == 2 {
            flags |= STEP1_FLAG_HAS_OCT_NORMALS;
        }
        if i == 7 {
            flags |= STEP1_FLAG_HAS_HALF_RES;
        }
        writes.push(t);
    }
    let [half_width, half_height] = input.half_size.unwrap_or_default();
    let [cam_num, cam_bias, clear_depth] = input.cam_linear.unwrap_or([
        -lens.depth[0],
        -1. - lens.depth[2],
        input.camera.far.max(input.camera.near).clamp(1., 65504.),
    ]);
    if ![cam_num, cam_bias, clear_depth].iter().all(|v| v.is_finite()) {
        return Err(Step1Error::Scene);
    }
    let params = Step1Params {
        cam_num,
        cam_bias,
        clear_depth,
        flags,
        tile_reject_enable: u32::from(input.tile_reject_enable && flags & STEP1_FLAG_HAS_TILE_REJECT != 0),
        half_width,
        half_height,
        pad0: 0,
    };
    Ok(Targets {
        params,
        reads,
        writes,
        first,
    })
}

pub fn dispatch_title(command: usize, input: ProbeStep1Input) -> Result<(), Step1Error> {
    if !super::current_view(input.viewport, input.render_id)
        || input.history_parities.iter().any(|&p| p > 1)
        || input
            .half_size
            .is_some_and(|s| s != super::camera::trace_size(input.size))
    {
        return Err(Step1Error::Surface);
    }
    let owner = super::indirect_owner().ok_or(Step1Error::NoContext)?;
    let params = super::config::current(crate::render::frames::now(), owner);
    if !super::retire_probe_resolve_requested()
        || !super::real_bounce_enabled()
        || !params.bounces()
        || !super::pt_reservoirs_enabled()
        || !super::pt_radiance_cache_enabled()
        || !super::pt_bounce_full_estimator_enabled()
        || super::hit_probe_enabled()
    {
        return Err(Step1Error::NoReservoirs);
    }
    let lens = input.camera.lens(input.size, input.jitter).ok_or(Step1Error::Scene)?;
    let mut result = Err(Step1Error::NoContext);
    hooks::recording(command, |rec| {
        result = (|| {
            let r = rec.renderer();
            let mut targets = targets(&r, &input, lens)?;
            let mut all = targets.reads.clone();
            all.extend_from_slice(&targets.writes);
            let surface_count = all.len();
            let live = super::sun::for_depth(&r, targets.reads[0].id, &mut all);
            targets.reads.extend_from_slice(&all[surface_count..]);
            let frame = super::Frame {
                lane: super::Lane::Indirect,
                lens,
                size: input.size,
                to_sun: input
                    .sun
                    .filter(|d| (0.98..1.02).contains(&d.iter().map(|x| x * x).sum::<f32>()))
                    .unwrap_or_default(),
                sun_color: input
                    .sun_radiance
                    .filter(|c| c.iter().all(|v| v.is_finite() && *v >= 0.))
                    .unwrap_or_default(),
                bound: super::camera::FAR_BOUND,
                index: input.render_id as u32,
                seconds: super::seconds(),
                params: &params,
                shifts: Default::default(),
                near_radius: input.scene.near_radius,
                eye: Some(std::array::from_fn(|i| input.camera.matrix[3][i])),
                standalone: None,
            };
            let mut issued = Err(Step1Error::Dispatch);
            // SAFETY: all surfaces and optional descriptors are validated before any GPU write.
            unsafe {
                rec.aside(&all, |list| {
                    issued = super::gpu::probe(&r, list, &frame, &input, live, &targets)
                })
            };
            issued
        })()
    });
    result
}
