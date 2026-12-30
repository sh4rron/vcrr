//! Sample the same ring as the consumer at +0x16f0430. Do not replace the
//! consumer or bind title VAs as host GPU addresses.
//! Adapted from upstream v0.9.0, GPL-3.0-or-later

use super::{PinnedHitScene, Scene, global, read, runtime, sites::*};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static GENERATION: AtomicU64 = AtomicU64::new(1);
const RECORD_BYTES: u64 = 116;

impl PinnedHitScene {
    pub(super) fn valid_for(&self, roots: [u64; 2], epoch: u64) -> bool {
        self.reset_epoch == epoch
            && self.tlas_roots == roots
            && !roots.contains(&0)
            && self.ring_index < 16
            && self.material_table_title_va != 0
            && self.hit_records_title_va != 0
            && self.hit_record_count > 0
            && self.hit_records_bytes >= u64::from(self.hit_record_count) * RECORD_BYTES
            && self
                .hit_records_title_va
                .checked_add(self.hit_records_bytes)
                .is_some()
    }
}

pub(super) fn partition_pair(
    count: u32,
    first: u32,
    selector: u32,
    expected: u8,
) -> Option<[usize; 2]> {
    (first == 0
        && selector != 0
        && selector == u32::from(expected)
        && selector < count
        && count <= 64)
        .then_some([0, selector as usize])
}

// sga::Buffer stores the stride in the low 12 bits. Preserve the full span
// even when the shader-visible record count saturates.
pub(super) unsafe fn ring_entry(ring: usize, index: u32) -> Option<(u64, u64, u16)> {
    if ring == 0 || index >= 16 {
        return None;
    }
    // SAFETY: the caller owns the current ring and its live buffers.
    unsafe {
        let buffer = read::<usize>(ring + 8 * index as usize);
        if buffer == 0 {
            return None;
        }
        let va = read::<u64>(buffer + 0x38);
        let count = read::<u32>(buffer + 8);
        let stride = u64::from(read::<u16>(buffer + 0xc) & 0xfff);
        if va == 0 || count == 0 || stride != RECORD_BYTES {
            return None;
        }
        let bytes = u64::from(count) * stride;
        va.checked_add(bytes)?;
        Some((va, bytes, count.min(u32::from(u16::MAX)) as u16))
    }
}

pub(super) unsafe fn near_radius(scene: usize) -> Option<f32> {
    // Prefer the inserted settings, then the requested settings.
    [0x2b0, 0x140]
        .into_iter()
        .map(|offset| unsafe { read::<f32>(scene + offset + 0xe4) })
        .find(|r| r.is_finite() && *r > 0.0)
}

pub(super) unsafe fn resolve(
    scene: usize,
    selector: u8,
    expected: u8,
    valid: impl Fn(usize, u32) -> bool,
) -> Option<Scene> {
    if scene == 0 {
        return None;
    }
    // SAFETY: the title pins the main scene and its build/view arrays for this phase.
    unsafe {
        let count = read::<u32>(scene + 0x10c);
        let pair = partition_pair(count, 0, selector.into(), expected)?;
        let views = read::<usize>(scene + 8);
        let builds = read::<usize>(scene + 0x18);
        if views == 0
            || builds == 0
            || read::<u32>(scene + 4) < count
            || read::<u32>(scene + 0x14) < count
            || pair.iter().any(|&i| !valid(scene, i as u32))
        {
            return None;
        }
        let roots = pair.map(|i| read::<u64>(builds + 0x70 * i + 0x18));
        let views = pair.map(|i| read::<usize>(views + 8 * i));
        if roots.contains(&0) || views.contains(&0) {
            return None;
        }
        let handles = views.map(|v| read::<u64>(v + 0x18));
        if handles.contains(&0) {
            return None;
        }
        Some(Scene {
            handles,
            roots,
            near_radius: near_radius(scene)?,
        })
    }
}

pub(super) unsafe fn current() -> Option<Scene> {
    let base = runtime().base;
    unsafe {
        let selector: unsafe extern "system" fn() -> u8 =
            std::mem::transmute(base + SELECTOR_GETTER);
        let valid: unsafe extern "system" fn(usize, u32) -> u8 =
            std::mem::transmute(base + VALID_PARTITION);
        resolve(
            global(MAIN_SCENE),
            selector(),
            read(base + SELECTOR),
            |ptr, index| valid(ptr, index) != 0,
        )
    }
}

pub(super) unsafe fn hit_scene(scene: Scene) -> Option<PinnedHitScene> {
    let rt = runtime();
    let reset_epoch = rt.backend.current_epoch();
    unsafe {
        let ring = global(HIT_RING);
        if ring == 0 {
            return None;
        }
        let index: unsafe extern "system" fn(usize) -> u32 =
            std::mem::transmute(rt.base + RING_INDEX);
        let ring_index = index(ring);
        let (hit_records_title_va, hit_records_bytes, hit_record_count) =
            ring_entry(ring, ring_index)?;
        let material_table_title_va = read(rt.base + MATERIAL_TABLE);
        if material_table_title_va == 0 || reset_epoch != rt.backend.current_epoch() {
            return None;
        }
        Some(PinnedHitScene {
            generation: GENERATION.fetch_add(1, Relaxed),
            reset_epoch,
            tlas_roots: scene.roots,
            hit_records_title_va,
            hit_records_bytes,
            hit_record_count,
            ring_index,
            material_table_title_va,
        })
    }
}
