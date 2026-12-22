//! The glass smudge layer. A forward glass pixel program adds the pane's own lit surface (its
//! dirt and dust) and the ray-traced reflection in it to the HDR colour together. The two move
//! differently, the reflection with the reflected scene and the smudges with the pane, and Ray
//! Reconstruction is given one motion for the pixel: it blurs the reflection wherever smudges
//! cover the glass.
//!
//! With this part of the guides on, the translator's glass programs
//! (`vcrr_shader::emit::rr_smudge`) leave the smudges out of the colour and blend them into a
//! render-size texture of ours instead, for the draws given a slot of it ([`word`]). The
//! texture stays in unordered-access state for good, so the title's lists write it from any
//! worker without barriers of their own. At the upscaling one pass ([`record`]) takes it over
//! into `DLSS.TransparencyLayer`, clears it for the next frame, drops what an opaque surface
//! in front hides (the glass layer against the upscaling's depth) and gives the pane's own
//! motion in `DLSS.TransparencyLayerMvecs`. Ray Reconstruction lays the layer over what it
//! reconstructs.
//!
//! A draw is given a slot only while the pass ran at the upscaling before, so a run that
//! stops reconstructing (or never did) draws its glass as the title does, smudges included.
//! The same holds while the upscaling before had no glass layer of its size from the alpha
//! reflection resolve (reflections in glass turned off, or traced at another size): nothing
//! then says which smudges a wall hides.
//!
//! The title draws its glass twice a frame into the upscaling's colour: once under the scene's
//! depth and, after it has drawn its water over that, once more under a depth of the water
//! surface, which only the glass in front of water passes. A program that writes a texture runs
//! for every pixel of a pane whatever the depth says, so only the first pass may write the
//! layer; the second leaves its smudges out as well and writes them nowhere (a 1x1 texture,
//! [`State::sink`]: every other pixel is outside it, where a write is dropped).
//! `VCRR_RR_GUIDE_SMUDGE=0` turns the part off; `VCRR_RR_SMUDGE_COVER=0` keeps the smudges'
//! cover in the glass's transmittance (the layer is then added, not laid over).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use vcrr_shader::emit::{GLASS_SMUDGE_FULL_BIT, GLASS_SMUDGE_SLOT_MASK};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::{Camera, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;
use crate::object::This;

const LAYER_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
const MOTION_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
/// Frames a texture a size change retired is kept for the lists still in flight.
const RETIRED_FRAMES: u64 = 8;

/// Whether the smudges' cover is taken out of the glass's transmittance and given as the
/// layer's alpha (`VCRR_RR_SMUDGE_COVER`, on unless 0).
fn cover() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var("VCRR_RR_SMUDGE_COVER").as_deref().map(str::trim), Ok("0" | "off" | "false")))
}

struct State {
    size: [u32; 2],
    /// What the glass draws write: in unordered-access state for good.
    raw: Option<ID3D12Resource>,
    /// Counts the textures made, so a slot of an earlier one is written again.
    generation: u64,
    /// Whether the card has cleared `raw` once.
    cleared: bool,
    /// Whether `layer` may hold smudges of an earlier frame.
    dirty: bool,
    /// What the second glass pass of a frame writes: one pixel, never read.
    sink: Option<ID3D12Resource>,
    /// The slot of `raw` (or of `sink`: the flag) in each view heap a glass draw was bound
    /// with: the title's heap, its host heap, the slot and the generation its view shows.
    slots: Vec<(usize, usize, u32, u64, bool)>,
    /// `DLSS.TransparencyLayer` and `DLSS.TransparencyLayerMvecs`, resting in shader-resource state.
    layer: Option<ID3D12Resource>,
    motion: Option<ID3D12Resource>,
    /// Textures of an earlier size, with the frame they were retired in.
    retired: Vec<(u64, ID3D12Resource)>,
    /// Whether the first slot was said.
    said: bool,
}

// SAFETY: COM pointers and descriptor indices, used under the lock.
unsafe impl Send for State {}

static STATE: Mutex<State> = Mutex::new(State {
    size: [0, 0],
    raw: None,
    generation: 0,
    cleared: false,
    dirty: true,
    sink: None,
    slots: Vec::new(),
    layer: None,
    motion: None,
    retired: Vec::new(),
    said: false,
});

/// The frame (`presented() + 1`) of the last glass draw given a slot: without one in this
/// frame or the one before, the pass has nothing to take.
static LAST_WRITE: AtomicU64 = AtomicU64::new(0);
/// The frame of the last upscaling the pass ran at.
static LAST_RECORD: AtomicU64 = AtomicU64::new(0);
/// The colour of that upscaling (its host copy's address): a glass draw into another colour
/// keeps its smudges.
static COLOUR: AtomicUsize = AtomicUsize::new(0);
/// The title's depth texture of that upscaling (its object): the glass pass under it writes
/// the layer.
static DEPTH: AtomicUsize = AtomicUsize::new(0);
/// The frame of the last glass draw under that depth: a glass draw under another depth leaves
/// its smudges out only while such a pass writes them (this frame or the one before).
static LAST_MAIN: AtomicU64 = AtomicU64::new(0);
/// The frame of the last upscaling that had a glass layer of its size to mask the smudges by.
static GLASS_SEEN: AtomicU64 = AtomicU64::new(0);
/// The camera of the upscaling before, with its frame.
static LAST_CAMERA: Mutex<Option<(u64, Camera)>> = Mutex::new(None);

pub(crate) fn release() {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::queue::presented() + 1;
    if let Some(raw) = state.raw.take() {
        state.retired.push((now, raw));
    }
    state.size = [0, 0];
    state.cleared = false;
    state.layer = None;
    state.motion = None;
    COLOUR.store(0, Relaxed);
    DEPTH.store(0, Relaxed);
    GLASS_SEEN.store(0, Relaxed);
}

/// Frames the presentation count may move on between two upscalings that follow each other.
/// The count is the queue's, not the upscalings': with frame generation and a busy card it
/// moves on by 2 between two upscalings in a run of frames (2 to 17 % of them on 0.13), and
/// with a step of 1 each of those frames was taken for a gap, cleared the smudges its glass
/// draws had left to the layer and showed those panes without theirs: they flickered. A real
/// gap (a menu, a loading screen) is hundreds of frames.
const FOLLOW_SLACK: u64 = 3;

/// Whether a draw of frame `now` may leave its smudges to the layer: only while the pass ran
/// at the upscaling before ([`FOLLOW_SLACK`]; or of this frame, with more than one a frame).
fn following(now: u64, recorded: u64) -> bool {
    recorded != 0 && now >= recorded && now - recorded <= FOLLOW_SLACK
}

/// The `USER_GLASS_SMUDGE` word of a glass draw into the colour `targets` under `depth` (the
/// title's objects) with the title's view heap `view_heap` bound: the slot of the smudge
/// texture in that heap (of the sink for the pass under another depth than the upscaling's),
/// or 0 where the draw keeps its smudges (the part off, the pass not running, no glass layer,
/// another colour than the upscaling's, or no pass under the upscaling's depth to write them).
pub(crate) fn word(targets: &[usize], depth: usize, view_heap: usize) -> u32 {
    if !super::smudge_on() || targets.len() != 1 || view_heap == 0 || super::blink_off() {
        return 0;
    }
    let now = crate::queue::presented() + 1;
    if !following(now, LAST_RECORD.load(Relaxed)) || !following(now, GLASS_SEEN.load(Relaxed)) {
        return 0;
    }
    let colour = COLOUR.load(Relaxed);
    if colour == 0 || crate::resource::host_resource(targets[0] as This).map(|r| r.as_raw() as usize) != Some(colour) {
        return 0;
    }
    let main = depth != 0 && depth == DEPTH.load(Relaxed);
    if !main && !following(now, LAST_MAIN.load(Relaxed)) {
        return 0;
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if !state.cleared {
        return 0;
    }
    let Some(raw) = (if main { state.raw.clone() } else { state.sink.clone() }) else { return 0 };
    let Some(host) = crate::host::host() else { return 0 };
    let Some(heap) = crate::descriptor::heap(view_heap as This).host() else { return 0 };
    let host_heap = heap.heap.as_raw() as usize;
    // (The sink is made once and never again.)
    let generation = if main { state.generation } else { 0 };
    let known = state.slots.iter().position(|&(title, ours, _, _, sink)| title == view_heap && ours == host_heap && sink != main);
    let slot = match known {
        Some(at) if state.slots[at].3 == generation => state.slots[at].2,
        other => {
            // A new slot for a new texture: lists in flight may still draw through the slot of
            // the texture before, which is kept for them ([`RETIRED_FRAMES`]) and then left
            // (one of the heap's 2^17 single slots a size change).
            let Some(slot) = heap.dynamic(1) else { return 0 };
            let view = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: LAYER_FORMAT,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            // SAFETY: a live texture of ours and a dynamic slot of this heap that is ours.
            unsafe { host.device.CreateUnorderedAccessView(&raw, None, Some(&view), heap.cpu(slot)) };
            match other {
                Some(at) => state.slots[at] = (view_heap, host_heap, slot, generation, !main),
                None => state.slots.push((view_heap, host_heap, slot, generation, !main)),
            }
            if main && !std::mem::replace(&mut state.said, true) {
                tracing::info!(slot, size = format_args!("{}x{}", state.size[0], state.size[1]), "Ray Reconstruction guides: glass draws write their smudges to the layer");
            }
            slot
        }
    };
    if slot == 0 || slot & !GLASS_SMUDGE_SLOT_MASK != 0 {
        return 0;
    }
    if main {
        LAST_WRITE.store(now, Relaxed);
        LAST_MAIN.store(now, Relaxed);
    }
    slot | if cover() { GLASS_SMUDGE_FULL_BIT } else { 0 }
}

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=28, b0), DescriptorTable(SRV(t0, numDescriptors=3), UAV(u0, numDescriptors=3))"
cbuffer Constants : register(b0) {
    uint2 size;
    float2 motion_scale;
    float2 jitter;
    float depth_bias;
    float depth_scale;
    uint has_glass;
    uint has_previous;
    // 0: take the smudges over, mask them and clear; 1: clear the smudges only; 2: clear the layer only.
    uint pass_mode;
    // The diagnostic's green square in the top left corner (`super::blink`).
    uint marker;
    row_major float4x4 clip_to_previous;
};
Texture2D<uint2> glass_in : register(t0);
Texture2D<float> depth_in : register(t1);
Texture2D<float2> motion_in : register(t2);
RWTexture2D<float4> smudges : register(u0);
RWTexture2D<float4> layer_out : register(u1);
RWTexture2D<float2> motion_out : register(u2);

static const float2 ndc_to_uv = float2(0.5, -0.5);

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    if (pass_mode == 1u) {
        smudges[id.xy] = float4(0.0, 0.0, 0.0, 0.0);
        return;
    }
    if (pass_mode == 2u) {
        layer_out[id.xy] = float4(0.0, 0.0, 0.0, 0.0);
        return;
    }
    float4 smudge = smudges[id.xy];
    bool marked = marker != 0u && id.x >= 16u && id.x < 40u && id.y >= 16u && id.y < 40u;
    // Most of a frame has no glass: nothing to clear, to mask or to move.
    if (all(smudge == 0.0)) {
        layer_out[id.xy] = marked ? float4(0.0, 1.0, 0.0, 1.0) : float4(0.0, 0.0, 0.0, 0.0);
        motion_out[id.xy] = motion_in[id.xy];
        return;
    }
    smudges[id.xy] = float4(0.0, 0.0, 0.0, 0.0);
    // Inverted depth: the glass is in front of or at the upscaling's surface. A glass program
    // without an early depth test also writes where an opaque surface hides it.
    bool is_glass = false;
    float glass_depth = 0.0;
    if (has_glass != 0u) {
        uint2 glass = glass_in[id.xy];
        glass_depth = asfloat(glass.y);
        is_glass = (glass.x & 0xffffffu) != 0u && glass_depth > 0.0 && glass_depth >= depth_in[id.xy] * 0.999;
    }
    if (!all(isfinite(smudge))) {
        smudge = float4(0.0, 0.0, 0.0, 0.0);
    }
    layer_out[id.xy] = is_glass ? float4(max(smudge.rgb, 0.0), saturate(smudge.a)) : float4(0.0, 0.0, 0.0, 0.0);
    if (marked) {
        layer_out[id.xy] = float4(0.0, 1.0, 0.0, 1.0);
    }

    // The pane's own motion under the camera, where the camera of the frame before is known.
    float2 motion = motion_in[id.xy];
    if (is_glass && has_previous != 0u) {
        float2 ndc = ((float2(id.xy) + 0.5) / float2(size) - 0.5) / ndc_to_uv + jitter;
        float z = depth_scale / (glass_depth + depth_bias);
        if (isfinite(z) && z > 0.0) {
            float4 clip = float4(ndc * z, depth_scale - depth_bias * z, z);
            float4 previous = mul(clip, clip_to_previous);
            if (all(isfinite(previous)) && previous.w > 1e-6) {
                float2 moved = (previous.xy / previous.w - ndc) * ndc_to_uv / motion_scale;
                if (all(isfinite(moved))) {
                    motion = moved;
                }
            }
        }
    }
    motion_out[id.xy] = motion;
}
"#;

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| Pass::new(device, SOURCE, "main", None)).as_ref().map_err(Clone::clone)
}

/// A texture the glass draws write, made in unordered-access state.
fn raw_texture(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, String> {
    const DEFAULT_HEAP: D3D12_HEAP_PROPERTIES = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_UNKNOWN,
        MemoryPoolPreference: D3D12_MEMORY_POOL_UNKNOWN,
        CreationNodeMask: 0,
        VisibleNodeMask: 0,
    };
    let mut texture: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation of a texture of ours.
    unsafe {
        device
            .CreateCommittedResource(
                &DEFAULT_HEAP,
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: u64::from(size[0]),
                    Height: size[1],
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: LAYER_FORMAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                    ..Default::default()
                },
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                None,
                &mut texture,
            )
            .map_err(|e| format!("the smudge texture: {e}"))?;
    }
    let texture = texture.ok_or("the smudge texture was not made")?;
    crate::hostmem::committed(crate::hostmem::Pool::RayReconstruction, &DEFAULT_HEAP, &texture);
    Ok(texture)
}

/// A wait for the unordered writes to `texture` before and after a pass that reads them.
fn uav_barrier(texture: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                // SAFETY: a copy of the pointer without a count of its own, used only while the
                // barrier is recorded, during which the caller holds the texture.
                pResource: unsafe { std::mem::transmute_copy(texture) },
            }),
        },
    }
}

/// What the pass does at an upscaling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The smudges of this frame's glass draws become the layer.
    Take,
    /// The card clears the smudge texture: before its first use and after a gap in the
    /// upscalings, when draws without a pass after them may have left smudges in it.
    ClearSmudges,
    /// No glass draw wrote this frame and the layer still holds an earlier frame's.
    ClearLayer,
    /// Nothing to do: the layer is clear.
    Idle,
}

fn step(cleared: bool, followed: bool, wrote: bool, dirty: bool) -> Step {
    if !cleared || !followed {
        Step::ClearSmudges
    } else if wrote {
        Step::Take
    } else if dirty {
        Step::ClearLayer
    } else {
        Step::Idle
    }
}

/// The pass's constants: the size, the motion's scale, the camera's jitter and depth terms,
/// and the matrix to the camera before, where both are sound.
fn constants(render: [u32; 2], step: Step, glass: bool, cameras: Option<(&Camera, Option<&Camera>)>, motion_scale: [f32; 2]) -> [u32; 28] {
    let mut words = [0u32; 28];
    // (the diagnostic's square: its parts are on)
    words[11] = u32::from(super::blink() == Some(true));
    words[..2].copy_from_slice(&render);
    words[2..4].copy_from_slice(&motion_scale.map(f32::to_bits));
    words[8] = u32::from(glass);
    words[10] = match step {
        Step::ClearSmudges => 1,
        Step::ClearLayer => 2,
        Step::Take | Step::Idle => 0,
    };
    let Some((current, previous)) = cameras else { return words };
    words[4..6].copy_from_slice(&current.jitter.map(f32::to_bits));
    words[6] = current.projection[2][2].to_bits();
    words[7] = current.projection[3][2].to_bits();
    let matrix = previous.map(|previous| current.clip_to_previous(previous));
    let sound = matrix.is_some_and(|m| m.iter().flatten().all(|v| v.is_finite()))
        && motion_scale.iter().all(|v| v.is_finite() && *v != 0.0)
        && current.jitter.iter().all(|v| v.is_finite())
        && current.projection[2][2].is_finite()
        && current.projection[3][2].is_finite()
        && current.projection[3][2] != 0.0;
    if let Some(matrix) = matrix.filter(|_| sound) {
        words[9] = 1;
        for (word, value) in words[12..].iter_mut().zip(matrix.into_iter().flatten()) {
            *word = value.to_bits();
        }
    }
    words
}

/// What an upscaling is given.
pub(crate) struct Layer {
    pub layer: ID3D12Resource,
    /// The pane's motion where smudges are, the upscaling's own elsewhere.
    pub motion: ID3D12Resource,
}

/// Records the pass into `list` at a `render`-sized upscaling of the colour `colour` (its host
/// copy's address) with `frame`'s depth and motion; `camera`: the upscaling's, where known.
/// The layer for Ray Reconstruction, none while there is nothing to give (the first frames,
/// after a gap, or with a pass that could not be made).
pub(crate) fn record(list: &HostList, render: [u32; 2], frame: &super::Frame<'_>, camera: Option<&Camera>, colour: usize) -> Option<Layer> {
    match record_checked(list, render, frame, camera, colour) {
        Ok(layer) => layer,
        Err(why) => {
            super::said_once!(warn, "Ray Reconstruction guides: no glass smudge layer: {why}");
            // Nothing takes the smudges over: the glass draws keep theirs from the next frame on.
            LAST_RECORD.store(0, Relaxed);
            None
        }
    }
}

fn record_checked(list: &HostList, render: [u32; 2], frame: &super::Frame<'_>, camera: Option<&Camera>, colour: usize) -> Result<Option<Layer>, String> {
    if render.contains(&0) {
        return Err("an upscaling without a size".into());
    }
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let now = crate::queue::presented() + 1;
    let followed = following(now, LAST_RECORD.load(Relaxed));
    // (A list of this frame recorded before the frame before was presented carries its number.
    // With the diagnostic's parts on, the pass runs for its square too.)
    let wrote = following(now, LAST_WRITE.load(Relaxed)) || super::blink() == Some(true);
    {
        static PHASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
        let phase = match super::blink() {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        if PHASE.swap(phase, Relaxed) != phase && phase != 0 {
            tracing::info!(on = phase == 1, frame = now, "Ray Reconstruction guides: the diagnostic switches glass, skin and smudges");
        }
    }
    let previous = {
        let mut last = LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner());
        let previous = last.filter(|(at, _)| following(now, *at) && !frame.reset).map(|(_, camera)| camera);
        *last = camera.map(|camera| (now, *camera));
        previous
    };
    let (raw, layer, motion, step) = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        state.retired.retain(|(at, _)| now.saturating_sub(*at) <= RETIRED_FRAMES);
        if state.size != render || state.raw.is_none() || state.layer.is_none() || state.motion.is_none() {
            let raw = raw_texture(device, render)?;
            let layer = super::texture(device, render, LAYER_FORMAT).map_err(|e| format!("the layer: {e}"))?;
            let motion = super::texture(device, render, MOTION_FORMAT).map_err(|e| format!("the layer's motion: {e}"))?;
            if let Some(old) = state.raw.replace(raw) {
                state.retired.push((now, old));
            }
            if state.sink.is_none() {
                state.sink = Some(raw_texture(device, [1, 1])?);
            }
            state.size = render;
            state.generation += 1;
            state.cleared = false;
            state.dirty = true;
            state.layer = Some(layer);
            state.motion = Some(motion);
        }
        let step = step(state.cleared, followed, wrote, state.dirty);
        match step {
            Step::ClearSmudges => {
                state.cleared = true;
                state.dirty = true;
            }
            Step::Take => state.dirty = true,
            Step::ClearLayer => state.dirty = false,
            Step::Idle => {}
        }
        let textures = (state.raw.clone(), state.layer.clone(), state.motion.clone());
        let (Some(raw), Some(layer), Some(motion)) = textures else { return Err("no textures".into()) };
        (raw, layer, motion, step)
    };
    // The glass layer of this frame's alpha resolve: what is glass and how far it is. The glass
    // draws of the next frame are given a slot only with one here (a frame's smudges without
    // one are not shown: a wall may hide them).
    let glass = super::glass::layer(list, render);
    match &glass {
        Some(_) => GLASS_SEEN.store(now, Relaxed),
        None => super::said_once!(info, "Ray Reconstruction guides: the glass smudge layer waits for a glass layer of the upscaling's size"),
    }
    let glass = glass.filter(|_| step == Step::Take);
    // The glass draws of the next frame are given a slot from here on.
    COLOUR.store(colour, Relaxed);
    DEPTH.store(frame.depth_title, Relaxed);
    LAST_RECORD.store(now, Relaxed);
    if step == Step::Idle {
        list.keep(&layer);
        list.keep(frame.motion);
        return Ok(Some(Layer { layer, motion: frame.motion.clone() }));
    }
    // SAFETY: live textures.
    let of_motion = unsafe { frame.motion.GetDesc() };
    let (DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R32G32_FLOAT) = of_motion.Format else {
        return Err(format!("unexpected motion format {}", of_motion.Format.0));
    };
    // SAFETY: a live texture.
    let depth_view = super::depth_view_format(unsafe { frame.depth.GetDesc() }.Format).ok_or("unexpected depth format")?;
    let motion_scale = [0, 1].map(|i| {
        let scale = if frame.motion_scale[i] == 0.0 { 1.0 } else { frame.motion_scale[i] };
        scale / render[i] as f32
    });
    let words = constants(render, step, glass.is_some(), camera.map(|camera| (camera, previous.as_ref())), motion_scale);
    let heap = super::view_heap(list, device, 6)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        // (none bound: a null view, which the shader leaves unread)
        device.CreateShaderResourceView(glass.as_ref(), Some(&srv(DXGI_FORMAT_R32G32_UINT)), at(0));
        device.CreateShaderResourceView(frame.depth, Some(&srv(depth_view)), at(1));
        device.CreateShaderResourceView(frame.motion, Some(&srv(of_motion.Format)), at(2));
        for (i, (texture, format)) in [(&raw, LAYER_FORMAT), (&layer, LAYER_FORMAT), (&motion, MOTION_FORMAT)].into_iter().enumerate() {
            let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            device.CreateUnorderedAccessView(texture, None, Some(&uav), at(3 + i));
        }
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    for kept in [&raw, &layer, &motion, frame.depth, frame.motion] {
        list.keep(kept);
    }
    if let Some(glass) = &glass {
        list.keep(glass);
    }
    let around = [&layer, &motion].map(srv_to_uav_around);
    crate::cardzones::own(list, "layer: RR guides, glass smudges");
    list.note_gpu_work();
    // SAFETY: an open list; the heap and textures are kept by it; our root signature and pipeline
    // live as long as the process. The title's textures are read as the upscaling reads its inputs
    // (`crate::dlss::input_resource`).
    unsafe {
        list.list.ResourceBarrier(&[uav_barrier(&raw)]);
        record_textures7(&list.list7, &around.each_ref().map(|[to_uav, _]| *to_uav));
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
        record_textures7(&list.list7, &around.each_ref().map(|[_, to_srv]| *to_srv));
        list.list.ResourceBarrier(&[uav_barrier(&raw)]);
    }
    Ok(match step {
        Step::Take => {
            super::said_once!(info, "Ray Reconstruction guides: the glass smudge layer is given");
            Some(Layer { layer, motion })
        }
        // A cleared layer under the upscaling's own motion.
        Step::ClearLayer => Some(Layer { layer, motion: frame.motion.clone() }),
        // The layer may hold an earlier frame's: nothing is given until the next frame.
        Step::ClearSmudges | Step::Idle => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_follows_only_the_upscaling_before() {
        assert!(!following(10, 0), "no pass yet");
        assert!(following(10, 9));
        assert!(following(10, 10), "a second upscaling in one frame");
        assert!(following(10, 8), "the presentation count moved on by 2: no gap");
        assert!(following(10, 7));
        assert!(!following(10, 6), "a gap: the draws keep their smudges");
        assert!(!following(10, 11));
    }

    #[test]
    fn the_pass_clears_before_it_takes() {
        // A new texture, or a gap in the upscalings: the smudges are cleared first.
        assert_eq!(step(false, true, true, true), Step::ClearSmudges);
        assert_eq!(step(true, false, true, false), Step::ClearSmudges);
        assert_eq!(step(true, true, true, false), Step::Take);
        // No glass in the frame: the layer is cleared once and then left.
        assert_eq!(step(true, true, false, true), Step::ClearLayer);
        assert_eq!(step(true, true, false, false), Step::Idle);
    }

    #[test]
    fn the_constants_land_where_the_shader_reads_them() {
        let camera = Camera {
            world_to_view: super::super::IDENTITY,
            view_to_world: super::super::IDENTITY,
            position: [0.0; 3],
            scale: [1.5, 2.5],
            jitter: [0.25, -0.5],
            projection: [[1.5, 0.0, 0.0, 0.0], [0.0, 2.5, 0.0, 0.0], [0.0, 0.0, 0.5, -1.0], [0.0, 0.0, 0.1, 0.0]],
            inverse_projection: super::super::invert(&[[1.5, 0.0, 0.0, 0.0], [0.0, 2.5, 0.0, 0.0], [0.0, 0.0, 0.5, -1.0], [0.0, 0.0, 0.1, 0.0]]).unwrap(),
        };
        let words = constants([1712, 960], Step::Take, true, Some((&camera, Some(&camera))), [0.001, 0.002]);
        assert_eq!(&words[..2], &[1712, 960]);
        assert_eq!(f32::from_bits(words[2]), 0.001);
        assert_eq!([words[4], words[5]].map(f32::from_bits), [0.25, -0.5]);
        assert_eq!([words[6], words[7]].map(f32::from_bits), [0.5, 0.1]);
        assert_eq!((words[8], words[9], words[10]), (1, 1, 0));
        // The same camera twice: a point stays where it is.
        let matrix: Vec<f32> = words[12..].iter().map(|w| f32::from_bits(*w)).collect();
        for (i, value) in matrix.iter().enumerate() {
            let expected = if i % 5 == 0 { 1.0 } else { 0.0 };
            assert!((value - expected).abs() < 1e-4, "{i}: {value}");
        }
        // Without a camera before, or without one at all, the pane's motion is not made.
        assert_eq!(constants([1712, 960], Step::Take, true, Some((&camera, None)), [0.001, 0.002])[9], 0);
        assert_eq!(constants([1712, 960], Step::Take, false, None, [0.001, 0.002])[8..11], [0, 0, 0]);
        assert_eq!(constants([8, 8], Step::ClearSmudges, false, None, [1.0, 1.0])[10], 1);
        assert_eq!(constants([8, 8], Step::ClearLayer, false, None, [1.0, 1.0])[10], 2);
    }

    #[test]
    fn the_pass_compiles() {
        crate::rr::raw::compile_cs(SOURCE, "main").expect("the glass smudge pass compiles");
    }
}
