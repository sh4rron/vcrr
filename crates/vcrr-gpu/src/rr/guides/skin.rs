//! Where the title's skin lighting changed the picture, for Ray Reconstruction
//! (`DLSSD.ScreenSpaceSubsurfaceScatteringGuide`): given it, the denoiser knows which of the
//! picture's softness on faces and hands is the title's own blur of the light under the skin
//! and keeps the detail there. `VCRR_RR_GUIDE_SKIN=0` turns it off.
//!
//! The title resolves that light with a run of tile draws into the scene's colour (pixel
//! programs [`RESOLVES`]). The guide is the picture's brightness after the run less its
//! brightness before it, `(r + 2g + b) / 4` in one half-float channel:
//!
//! - before the run's first draw the colour's brightness is stored ([`before`]);
//! - before the next other draw into that colour, or where the list closes, the stored
//!   brightness is taken from the colour's brightness then ([`after`]), in place;
//! - the upscaling takes the newest such texture of its render size ([`take`]).
//!
//! Both passes run in the title's list between its draws (`crate::draw::State::skin_guide`),
//! which then sets its own state again. A frame without such draws (the title's subsurface
//! scattering off, nobody in view) gives no guide, and Ray Reconstruction runs as without one.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Pass, said_once};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;
use crate::object::This;

/// The pixel programs of the title's skin light resolve.
const RESOLVES: [&str; 2] = ["e070816c3b889df0", "3fda18401a281695"];

/// Whether a pipeline of these stages is the skin light resolve (asked once, where the pipeline
/// is made).
pub(crate) fn resolves(stages: &[crate::pipeline::host::Stage]) -> bool {
    stages.iter().any(|stage| RESOLVES.iter().any(|hash| stage.shader.hash == *hash))
}

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;

/// The textures the guide goes round: one is written by a frame's run while the upscaling of
/// the frame before may still read another.
const RING: usize = 4;

/// A change of brightness below this is none.
const LEAST: f32 = 1e-6;

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=4, b0), DescriptorTable(SRV(t0), UAV(u0))"
cbuffer Constants : register(b0) {
    uint width;
    uint height;
    // 0: the picture's brightness is stored; 1: the stored one is taken from the picture's now.
    uint after;
    float least;
};
Texture2D<float4> picture : register(t0);
RWTexture2D<float> guide : register(u0);

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    float3 colour = picture[id.xy].rgb;
    float brightness = (colour.r + 2.0 * colour.g + colour.b) * 0.25;
    brightness = isfinite(brightness) ? clamp(brightness, -65504.0, 65504.0) : 0.0;
    if (after == 0u) {
        guide[id.xy] = brightness;
        return;
    }
    // As the half float stored it: a pixel the skin light left alone gives exactly 0.
    float change = f16tof32(f32tof16(brightness)) - guide[id.xy];
    guide[id.xy] = (isfinite(change) && abs(change) > least) ? change : 0.0;
}
"#;

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, SOURCE, "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the skin pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Sizes with a ring of their own at once. The title draws its skin light into colour textures
/// of more than one size in a frame (the scene's at the render size, one padded a few pixels
/// wider, a mirror's): one ring per size, so that taking turns between them makes nothing new.
/// With one ring for all, it was made again at every change of size, up to 60 times a second, and
/// the finished guides kept every set made alive: 4 GB of card memory in a few minutes.
const MOST_SIZES: usize = 3;

/// Frames a ring may go unused before its textures go.
const IDLE_FRAMES: u64 = 600;

/// A ring of `T` (a texture) at one size.
struct Ring<T> {
    size: [u32; 2],
    items: Vec<T>,
    next: usize,
    /// The frame it was last used in.
    used: u64,
}

/// The rings by size: at most [`MOST_SIZES`], the one unused longest going first, and none
/// kept past [`IDLE_FRAMES`] unused.
struct Rings<T> {
    rings: Vec<Ring<T>>,
}

impl<T: Clone> Rings<T> {
    const fn new() -> Self {
        Self { rings: Vec::new() }
    }

    /// The next item of the ring of `size` at frame `now`, the ring made by `make` where there is
    /// none. Whether one was made comes back too.
    fn next<E>(&mut self, size: [u32; 2], now: u64, make: impl FnOnce() -> Result<Vec<T>, E>) -> Result<(T, bool), E> {
        self.rings.retain(|r| r.size == size || now.saturating_sub(r.used) <= IDLE_FRAMES);
        let made = match self.rings.iter().position(|r| r.size == size) {
            Some(_) => false,
            None => {
                let items = make()?;
                if self.rings.len() >= MOST_SIZES
                    && let Some(oldest) = self.rings.iter().enumerate().min_by_key(|(_, r)| r.used).map(|(i, _)| i)
                {
                    self.rings.swap_remove(oldest);
                }
                self.rings.push(Ring { size, items, next: 0, used: now });
                true
            }
        };
        let ring = self.rings.iter_mut().find(|r| r.size == size).expect("the ring of this size is there");
        ring.used = now;
        ring.next = (ring.next + 1) % ring.items.len().max(1);
        Ok((ring.items[ring.next].clone(), made))
    }

    fn clear(&mut self) {
        self.rings.clear();
    }
}

/// The skin guide's textures.
struct Textures(Rings<ID3D12Resource>);
// SAFETY: D3D12 resources are free-threaded; reached under the rings' lock.
unsafe impl Send for Textures {}

static TEXTURES: Mutex<Textures> = Mutex::new(Textures(Rings::new()));

/// The next texture of the ring of `size`.
fn next_texture(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, String> {
    let now = crate::queue::presented() + 1;
    let mut rings = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    let (texture, made) = rings.0.next(size, now, || {
        (0..RING)
            .map(|_| super::texture(device, size, FORMAT))
            .collect::<windows::core::Result<Vec<_>>>()
            .map_err(|e| format!("skin guide textures {}x{}: {e}", size[0], size[1]))
    })?;
    if made {
        tracing::info!(?size, rings = rings.0.rings.len(), "Ray Reconstruction guides: skin guide textures made");
    }
    Ok(texture)
}

/// A run of the skin light's draws under way in a list: the stored brightness waits for its end.
pub(crate) struct Pending {
    /// The title's colour texture the run draws into.
    pub target: usize,
    texture: ID3D12Resource,
    size: [u32; 2],
    frame: u64,
}
// SAFETY: a free-threaded D3D12 resource and plain numbers.
unsafe impl Send for Pending {}

/// A finished guide: its frame, size and texture.
struct Finished {
    at: Note,
    texture: ID3D12Resource,
}
// SAFETY: as [`Pending`].
unsafe impl Send for Finished {}

/// What tells the finished guides apart.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    /// The order they were finished in.
    seq: u64,
    frame: u64,
    size: [u32; 2],
}

/// The finished guides, the newest last: those still fresh, at most as many as the rings hold
/// ([`trim`]).
static FINISHED: Mutex<Vec<Finished>> = Mutex::new(Vec::new());
static SEQ: AtomicU64 = AtomicU64::new(0);

/// The most finished guides kept.
const MOST_FINISHED: usize = RING * MOST_SIZES;

/// Drops from `finished` (the newest last) the guides no upscaling can take any more at frame
/// `now` ([`pick`]'s freshness), then the oldest past [`MOST_FINISHED`]. A guide kept here keeps
/// its texture alive, so this list is what bounds the guide's memory.
fn trim<T>(finished: &mut Vec<T>, note: impl Fn(&T) -> Note, now: u64) {
    finished.retain(|f| now.saturating_sub(note(f).frame) <= super::FRESH_FRAMES);
    let extra = finished.len().saturating_sub(MOST_FINISHED);
    finished.drain(..extra);
}

/// The guide an upscaling of `render` at frame `now` takes, of those in `notes`: of its size
/// and no older than [`super::FRESH_FRAMES`]; of these its own frame's, else the newest.
fn pick(notes: &[Note], render: [u32; 2], now: u64) -> Option<usize> {
    notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.size == render && n.frame <= now + 1 && now.saturating_sub(n.frame) <= super::FRESH_FRAMES)
        .max_by_key(|(_, n)| (n.frame == now, n.seq))
        .map(|(i, _)| i)
}

/// Records one of the two passes into `list`: the brightness of the title's colour `target`
/// into `guide` (`after` false), or the guide taken from it (`after` true).
fn record(list: &HostList, target: usize, guide: &ID3D12Resource, size: [u32; 2], after: bool) -> Result<(), String> {
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let colour = crate::resource::host_resource(target as This).ok_or("the colour has no host copy")?;
    // SAFETY: a live texture.
    let desc = unsafe { colour.GetDesc() };
    let view_format = match desc.Format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R11G11B10_FLOAT => DXGI_FORMAT_R11G11B10_FLOAT,
        other => return Err(format!("unexpected colour format {}", other.0)),
    };
    if [desc.Width as u32, desc.Height] != size || desc.SampleDesc.Count != 1 {
        return Err(format!("the colour is {}x{} with {} samples, the guide {}x{}", desc.Width, desc.Height, desc.SampleDesc.Count, size[0], size[1]));
    }
    // The colour is a target of the draws around this pass: read here, a target again at the
    // next draw (`crate::draw::State::targets_used`).
    crate::list::uses(list, target as This, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 as u32);
    let heap = super::view_heap(list, device, 2)?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        device.CreateShaderResourceView(colour, Some(&super::texture_srv(view_format)), at(0));
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: FORMAT,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
        };
        device.CreateUnorderedAccessView(guide, None, Some(&uav), at(1));
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    list.keep(guide);
    let words = [size[0], size[1], u32::from(after), LEAST.to_bits()];
    let [to_uav, to_srv] = srv_to_uav_around(guide);
    list.note_gpu_work();
    record_textures7(&list.list7, &[to_uav]);
    // SAFETY: an open list; the heap and the guide are kept by it, the colour by the title's
    // own use of it in this list; our root signature and pipeline live as long as the process.
    unsafe {
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
    }
    record_textures7(&list.list7, &[to_srv]);
    Ok(())
}

/// Before the first draw of a run into the title's colour `target`: its brightness stored.
/// `None` where it could not be (said once); the list's state is the pass's own after `Some`.
pub(crate) fn before(list: &HostList, target: usize) -> Option<Pending> {
    let stored = (|| {
        let device = &crate::host::host().ok_or("no host device")?.device;
        let colour = crate::resource::host_resource(target as This).ok_or("the colour has no host copy")?;
        // SAFETY: a live texture.
        let desc = unsafe { colour.GetDesc() };
        let size = [desc.Width as u32, desc.Height];
        let texture = next_texture(device, size)?;
        record(list, target, &texture, size, false)?;
        Ok::<_, String>(Pending { target, texture, size, frame: crate::queue::presented() + 1 })
    })();
    match stored {
        Ok(pending) => Some(pending),
        Err(why) => {
            said_once!(warn, "Ray Reconstruction guides: no skin guide: {why}");
            None
        }
    }
}

/// After the run's last draw: the stored brightness taken from the colour's, and the guide
/// noted for the upscaling. True if the pass was recorded (the list's state is then its own).
pub(crate) fn after(list: &HostList, pending: Pending) -> bool {
    if let Err(why) = record(list, pending.target, &pending.texture, pending.size, true) {
        said_once!(warn, "Ray Reconstruction guides: a skin guide left unfinished: {why}");
        return false;
    }
    let at = Note { seq: SEQ.fetch_add(1, Relaxed) + 1, frame: pending.frame, size: pending.size };
    let mut finished = FINISHED.lock().unwrap_or_else(|e| e.into_inner());
    // (One texture, one note: a texture the ring gave out again is the newer guide's.)
    finished.retain(|f| f.texture != pending.texture);
    finished.push(Finished { at, texture: pending.texture });
    trim(&mut finished, |f| f.at, crate::queue::presented() + 1);
    said_once!(info, size = ?at.size, "Ray Reconstruction guides: the skin light's change is taken");
    true
}

/// The guide for an upscaling of `render` recorded into `list`, in shader-resource state and
/// kept by the list.
pub(crate) fn take(list: &HostList, render: [u32; 2]) -> Option<ID3D12Resource> {
    let now = crate::queue::presented() + 1;
    let finished = FINISHED.lock().unwrap_or_else(|e| e.into_inner());
    let notes: Vec<Note> = finished.iter().map(|f| f.at).collect();
    let texture = finished[pick(&notes, render, now)?].texture.clone();
    drop(finished);
    list.keep(&texture);
    said_once!(info, "Ray Reconstruction guides: the skin guide is given");
    Some(texture)
}

/// The guide's textures go when Ray Reconstruction is turned off.
pub(crate) fn release() {
    FINISHED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    TEXTURES.lock().unwrap_or_else(|e| e.into_inner()).0.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(seq: u64, frame: u64, size: [u32; 2]) -> Note {
        Note { seq, frame, size }
    }

    #[test]
    fn the_upscaling_takes_its_own_frames_guide_of_its_size() {
        let render = [1712, 960];
        let notes = [note(1, 9, render), note(2, 10, render), note(3, 10, [856, 480]), note(4, 11, render)];
        // Its own frame's, though a newer one (a list recorded ahead) is there.
        assert_eq!(pick(&notes, render, 10), Some(1));
        // None of its frame: the newest of its size.
        assert_eq!(pick(&notes[..1], render, 10), Some(0));
        assert_eq!(pick(&notes, [856, 480], 10), Some(2));
        assert_eq!(pick(&notes, [640, 360], 10), None);
    }

    #[test]
    fn a_stale_guide_is_not_given() {
        let render = [1712, 960];
        let notes = [note(1, 3, render)];
        assert_eq!(pick(&notes, render, 3 + super::super::FRESH_FRAMES), Some(0));
        assert_eq!(pick(&notes, render, 4 + super::super::FRESH_FRAMES), None);
        // Nor one of a frame further ahead than the next.
        assert_eq!(pick(&[note(1, 9, render)], render, 7), None);
    }

    /// Rings of numbers, counting how many were made.
    fn ring_of(made: &mut u32) -> impl FnOnce() -> Result<Vec<u32>, ()> + '_ {
        move || {
            *made += 1;
            Ok((0..RING as u32).map(|i| *made * 100 + i).collect())
        }
    }

    #[test]
    fn sizes_taking_turns_make_one_ring_each() {
        let mut rings = Rings::new();
        let mut made = 0;
        // The two widths of the players' logs, a frame each, for a long while.
        for frame in 0..10_000 {
            let size = if frame % 2 == 0 { [2224, 1248] } else { [2240, 1248] };
            rings.next(size, frame, ring_of(&mut made)).unwrap();
        }
        assert_eq!(made, 2);
        assert_eq!(rings.rings.len(), 2);
    }

    #[test]
    fn a_ring_goes_round_its_textures() {
        let mut rings = Rings::new();
        let mut made = 0;
        let got: Vec<u32> =
            (0..RING as u64 + 1).map(|f| rings.next([8, 8], f, ring_of(&mut made)).unwrap().0).collect();
        assert_eq!(got, [101, 102, 103, 100, 101]);
    }

    #[test]
    fn rings_are_at_most_three_and_the_longest_unused_goes() {
        let mut rings = Rings::new();
        let mut made = 0;
        for (frame, size) in [[1, 1], [2, 2], [3, 3]].into_iter().enumerate() {
            rings.next(size, frame as u64, ring_of(&mut made)).unwrap();
        }
        rings.next([1, 1], 3, ring_of(&mut made)).unwrap();
        rings.next([4, 4], 4, ring_of(&mut made)).unwrap();
        let mut sizes: Vec<_> = rings.rings.iter().map(|r| r.size).collect();
        sizes.sort();
        assert_eq!(sizes, [[1, 1], [3, 3], [4, 4]]);
        assert_eq!(made, 4);
    }

    #[test]
    fn an_idle_ring_goes() {
        let mut rings = Rings::new();
        let mut made = 0;
        rings.next([1, 1], 0, ring_of(&mut made)).unwrap();
        rings.next([2, 2], IDLE_FRAMES, ring_of(&mut made)).unwrap();
        assert_eq!(rings.rings.len(), 2);
        rings.next([2, 2], IDLE_FRAMES + 1, ring_of(&mut made)).unwrap();
        assert_eq!(rings.rings.iter().map(|r| r.size).collect::<Vec<_>>(), [[2, 2]]);
    }

    #[test]
    fn a_failed_make_keeps_the_rings() {
        let mut rings = Rings::new();
        let mut made = 0;
        rings.next([1, 1], 0, ring_of(&mut made)).unwrap();
        assert!(rings.next([2, 2], 1, || Err::<Vec<u32>, _>(())).is_err());
        assert_eq!(rings.rings.len(), 1);
    }

    #[test]
    fn finished_guides_are_bounded() {
        let mut finished = Vec::new();
        for frame in 0..10_000u64 {
            for size in [[2224, 1248], [2240, 1248], [1024, 1024]] {
                finished.push(note(frame * 3, frame, size));
                trim(&mut finished, |n| *n, frame);
            }
        }
        assert!(finished.len() <= MOST_FINISHED);
        // Stale ones go though few.
        let mut one = vec![note(1, 0, [1, 1])];
        trim(&mut one, |n| *n, 1 + super::super::FRESH_FRAMES);
        assert!(one.is_empty());
        // The newest stay.
        let mut many: Vec<Note> = (0..20).map(|s| note(s, 5, [1, 1])).collect();
        trim(&mut many, |n| *n, 5);
        assert_eq!(many.len(), MOST_FINISHED);
        assert_eq!(many.last().unwrap().seq, 19);
    }

    #[test]
    fn two_guides_of_a_frame_give_the_later() {
        let render = [1712, 960];
        let notes = [note(5, 10, render), note(6, 10, render)];
        assert_eq!(pick(&notes, render, 10), Some(1));
    }
}
