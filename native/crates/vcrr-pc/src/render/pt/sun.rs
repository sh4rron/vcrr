pub fn needed() -> bool {
    super::switches::pt_sun_enabled()
}

pub const MAIN_DEPTH_ENTRY: u32 = 37;

const HASHES: [u64; 28] = [
    0x1250dc0656b3c091,
    0x17829ac71aab4e8d,
    0x221925bf9ed4e06e,
    0x22f3f0f74693bff9,
    0x43ce3255529b200a,
    0x534b3645dd344ab2,
    0x693d1d787d4a22eb,
    0x7ec122fc9eedf367,
    0x813783478ebb80e6,
    0x881646f629ed5b13,
    0x9701445db7a7e2f9,
    0x9ad3577822ed8af2,
    0xa0544eac81df1fc8,
    0xa1b20bc47e3c9597,
    0xa41f0b553a07e79d,
    0xa96bb7e19625fc8d,
    0xafeea48bbb9913ad,
    0xb1e1f8b58b12a8bb,
    0xba263b6ab4b6d619,
    0xc2d3fdeffa839418,
    0xd4c32d1ea3b676be,
    0xd50c03da6d935d87,
    0xe8c962358d862e3f,
    0xe9c39e7efe3c508d,
    0xf656e96a62bb116b,
    0xfb515ca95d694c18,
    0xff6a098566877642,
    0xffd9788ba9fec033,
];

pub fn trace(hash: &str) -> Option<&str> {
    let key = u64::from_str_radix(hash, 16).ok()?;
    HASHES.binary_search(&key).ok().map(|_| hash)
}

use crate::render::{
    engine::Pipe,
    frames, hooks,
    recorder::{Recorder, Renderer},
    records::Says,
    textures::Tex,
};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, Copy)]
pub(super) struct Inputs {
    pub buffers: [(u64, u64); 4],
    pub textures: [u32; 3],
    pub bounce: [u32; 10],
}
static INPUTS: Mutex<[Option<(u32, u64, Inputs)>; 2]> = Mutex::new([None; 2]);
static IC: Mutex<Option<(u64, [u32; 4])>> = Mutex::new(None);

/// Capture only the verified compute programs. Never alter the title dispatch.
/// # Safety
/// Immediately after the dispatch on its recording thread, like Recorder::says.
pub(in crate::render) unsafe fn capture(rec: &mut Recorder, pipe: Pipe) {
    let Some(hash) = rec.hashes()[0] else { return };
    let cache = hash == 0xb957ea3d24638c72;
    if !cache && HASHES.binary_search(&hash).is_err() {
        return;
    }
    if !super::hit_scene_needed() {
        return;
    }
    let r = rec.renderer();
    let slot = |rec: &mut Recorder, entry| {
        // SAFETY: the current table remains valid for this call.
        unsafe { rec.record_at(pipe, 0, entry) }
            .and_then(hooks::pt_slot)
            .map(|s| r.views.of(s))
            .unwrap_or_default()
    };
    if cache {
        let slots = [20, 22, 8, 65].map(|entry| slot(rec, entry));
        *IC.lock().unwrap_or_else(|e| e.into_inner()) = Some((frames::now(), slots));
        return;
    }
    let Some(Says::Shader { resource, .. }) = (unsafe { rec.says(pipe, 0, MAIN_DEPTH_ENTRY) }) else {
        return;
    };
    let Some(depth) = r.textures.get(resource.object) else {
        return;
    };
    let mut inputs = Inputs::default();
    for (i, entry) in [70, 10, 1, 21].into_iter().enumerate() {
        if let Some((address, bytes)) = unsafe { rec.bytes_at(pipe, 0, entry) } {
            inputs.buffers[i] = (address, bytes);
        }
    }
    inputs.textures = [45, 43, 25].map(|entry| slot(rec, entry));
    let mut slots = INPUTS.lock().unwrap_or_else(|e| e.into_inner());
    let at = slots
        .iter()
        .position(|x| x.is_some_and(|(id, _, _)| id == depth.id))
        .unwrap_or_else(|| usize::from(slots[1].map(|s| s.1) < slots[0].map(|s| s.1)));
    slots[at] = Some((depth.id, frames::now(), inputs));
}

pub(super) fn for_depth(r: &Renderer, depth: u32, used: &mut Vec<Arc<Tex>>) -> Inputs {
    let now = frames::now();
    let mut live = INPUTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .flatten()
        .find(|(id, frame, _)| *id == depth && now.abs_diff(*frame) <= 1)
        .map(|v| v.2)
        .unwrap_or_default();
    if let Some((frame, ic)) = *IC.lock().unwrap_or_else(|e| e.into_inner())
        && now.abs_diff(frame) <= 4
    {
        live.bounce[..4].copy_from_slice(&ic);
    }
    let surfaces = used.len();
    for slot in live.textures.iter_mut().chain([&mut live.bounce[3]]) {
        if *slot == 0 {
            continue;
        }
        let Some((_, _, tex)) = r.views.texture_shown(*slot) else {
            *slot = 0;
            continue;
        };
        if let Some(tex) = tex {
            if used.iter().take(surfaces).any(|t| t.id == tex.id) {
                *slot = 0;
                continue;
            }
            if !used.iter().any(|t| t.id == tex.id) {
                used.push(tex);
            }
        }
    }
    live
}

pub fn has_cache() -> bool {
    IC.lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|(f, slots)| frames::now().abs_diff(f) <= 4 && !slots.contains(&0))
}

pub(super) fn reset() {
    *INPUTS.lock().unwrap_or_else(|e| e.into_inner()) = [None; 2];
    *IC.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
