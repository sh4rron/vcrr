//! Full-bindless PT hit core scene pinning, slot residency/kind validation,
//! CPU/GPU hit-record parity helpers, and opt-in debug hit-probe (`VCRR_PT_HIT_PROBE=1`).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

pub const PT_STATUS_HIT: u32 = 0;
pub const PT_STATUS_MISS: u32 = 1;
pub const PT_STATUS_UNKNOWN: u32 = 2;
pub const PT_STATUS_INVALID: u32 = 3;

pub const PT_SLOT_KIND_INVALID: u8 = 0;
pub const PT_SLOT_KIND_RAW_BUFFER: u8 = 1;
pub const PT_SLOT_KIND_TEX2D: u8 = 2;
pub const PT_SLOT_KIND_TYPED_UINT: u8 = 3;
pub const PT_SLOT_FLAG_RESIDENT: u8 = 1;

pub const PT_HIT_RECORD_BYTES: usize = 116;
pub const PT_HIT_SPECIAL_LAYOUT_MASK: u32 = 0x138;
pub const PT_HIT_CORNER_SWAP_BIT: u32 = 0x40;
pub const PT_HIT_PACKED_53_TAG: u32 = 0x8000_0000;
pub const PT_HIT_CONTRIBUTION_MASK: u32 = 0x3FFF;
pub const PT_SUPPORTED_BIN_WORDS: usize = 32;
pub const PT_MAX_MATERIAL_BINS: usize = 1024;

pub const PT_DIAG_BINS: usize = 16;
pub const PT_DIAG_STRIDE: usize = 10;
pub const PT_DIAG_WORDS: usize = PT_DIAG_BINS * PT_DIAG_STRIDE;

pub const PT_SCENE_FLAG_POSITIONS_NEAR: u32 = 1;
pub const PT_SCENE_FLAG_POSITIONS_FAR: u32 = 2;
pub const PT_SCENE_FLAG_EXPOSURE_BOUND: u32 = 4;
pub const PT_SCENE_FLAG_LIGHTS_BOUND: u32 = 8;
pub const PT_SCENE_FLAG_FULL_ESTIMATOR: u32 = 16;
pub const PT_SCENE_FLAG_IC_BOUND: u32 = 32;
pub const PT_SCENE_FLAG_SKY_FALLBACK: u32 = 64;
pub const PT_SCENE_FLAG_SUN_AIR_BOUND: u32 = 128;

/// Opt-in flag (`VCRR_PT_HIT_PROBE=1`). Default OFF (zero overhead when off).
pub fn hit_probe_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VCRR_PT_HIT_PROBE").as_deref() == Some(std::ffi::OsStr::new("1")))
}

/// Optional probe mode (`VCRR_PT_HIT_PROBE_MODE=0..4`: albedo, normal, uv, bin, mirror).
pub fn hit_probe_mode() -> u32 {
    static MODE: OnceLock<u32> = OnceLock::new();
    *MODE.get_or_init(|| {
        std::env::var("VCRR_PT_HIT_PROBE_MODE")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|&m| m <= 4)
            .unwrap_or(0)
    })
}

/// Pinned title-address snapshot for the exact TLAS generation's 116-byte hit-record ring
/// and material table base (`*[0x75df140]`).
/// Title addresses are resolved through Native Space before dispatch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PinnedHitScene {
    pub generation: u64,
    pub reset_epoch: u64,
    pub tlas_roots: [u64; 2],
    pub hit_records_title_va: u64,
    pub hit_records_bytes: u64,
    pub hit_record_count: u16,
    pub ring_index: u32,
    pub material_table_title_va: u64,
}

impl PinnedHitScene {
    pub fn is_valid_for_probe(&self) -> bool {
        self.hit_records_title_va != 0
            && self.hit_record_count > 0
            && self.hit_records_bytes >= u64::from(self.hit_record_count) * PT_HIT_RECORD_BYTES as u64
            && self.material_table_title_va != 0
            && !self.tlas_roots.contains(&0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveExposure {
    pub view_handle: u64,
    pub bytes: u64,
}

static PINNED_HIT_SCENE: Mutex<Option<PinnedHitScene>> = Mutex::new(None);
static HIT_SCENE_UPDATES: AtomicU64 = AtomicU64::new(0);
static HIT_SCENES_BEFORE_RESET: AtomicU64 = AtomicU64::new(0);
static HIT_PROBE_DISPATCHES: AtomicU64 = AtomicU64::new(0);

/// Publishes the pinned GPU addresses for the live hit-record ring generation.
pub fn publish_hit_scene(snapshot: PinnedHitScene) {
    if !super::hit_scene_needed() || !scene_matches_epoch(&snapshot) {
        return;
    }
    *PINNED_HIT_SCENE.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot);
    HIT_SCENE_UPDATES.fetch_add(1, Relaxed);
}

pub(super) fn forget_hit_scene() {
    *PINNED_HIT_SCENE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn scene_matches_epoch(scene: &PinnedHitScene) -> bool {
    let current = scene.reset_epoch == super::current_epoch();
    if !current {
        HIT_SCENES_BEFORE_RESET.fetch_add(1, Relaxed);
    }
    current
}

/// Reads the latest pinned hit-scene snapshot (zero heap allocs).
pub fn pinned_hit_scene() -> Option<PinnedHitScene> {
    PINNED_HIT_SCENE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(scene_matches_epoch)
}

pub(crate) fn select_hit_scene(live: Option<PinnedHitScene>) -> Option<PinnedHitScene> {
    match live {
        Some(scene) => {
            if !scene_matches_epoch(&scene) {
                return None;
            }
            HIT_SCENE_UPDATES.fetch_add(1, Relaxed);
            Some(scene)
        }
        None => pinned_hit_scene(),
    }
}

pub(crate) fn record_hit_probe_dispatch() {
    HIT_PROBE_DISPATCHES.fetch_add(1, Relaxed);
}

/// Per-slot residency & kind metadata published to GPU (`pt_slot_meta`, 12 bytes/slot).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct PtSlotMeta {
    pub word0: u32,
    pub raw_bias: u32,
    pub byte_length: u32,
}

impl PtSlotMeta {
    pub const fn new(kind: u8, resident: bool, generation: u16, raw_bias: u32, byte_length: u32) -> Self {
        let flags = if resident { PT_SLOT_FLAG_RESIDENT } else { 0 };
        let word0 = ((kind as u32) << 24) | ((flags as u32) << 16) | (generation as u32);
        Self {
            word0,
            raw_bias,
            byte_length,
        }
    }

    pub const fn invalid() -> Self {
        Self {
            word0: 0,
            raw_bias: 0,
            byte_length: 0,
        }
    }

    pub const fn kind(self) -> u8 {
        (self.word0 >> 24) as u8
    }

    pub const fn is_resident(self) -> bool {
        ((self.word0 >> 16) as u8 & PT_SLOT_FLAG_RESIDENT) != 0
    }

    pub const fn generation(self) -> u16 {
        (self.word0 & 0xFFFF) as u16
    }

    pub fn validate(table: &[PtSlotMeta], slot: u32, expected_kind: u8) -> Result<(u32, u32), SlotReject> {
        let Some(&entry) = table.get(slot as usize) else {
            return Err(SlotReject::Missing);
        };
        if slot == 0 {
            return Err(SlotReject::Missing);
        }
        if !entry.is_resident() {
            return Err(SlotReject::Stale);
        }
        if entry.kind() != expected_kind {
            return Err(SlotReject::WrongKind);
        }
        Ok((entry.raw_bias, entry.byte_length))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotReject {
    Missing,
    Stale,
    WrongKind,
    OutOfBounds,
}

pub const fn supported_bins_empty() -> [u32; PT_SUPPORTED_BIN_WORDS] {
    [0; PT_SUPPORTED_BIN_WORDS]
}

pub const fn supported_bins_all() -> [u32; PT_SUPPORTED_BIN_WORDS] {
    [u32::MAX; PT_SUPPORTED_BIN_WORDS]
}

pub fn supported_bins_standard() -> [u32; PT_SUPPORTED_BIN_WORDS] {
    let mut words = [u32::MAX; PT_SUPPORTED_BIN_WORDS];
    words[PT_SUPPORTED_BIN_WORDS - 1] = 0x7FFF_FFFF;
    words
}

pub fn supported_bins_from_slice(bins: &[u16]) -> [u32; PT_SUPPORTED_BIN_WORDS] {
    let mut words = [0u32; PT_SUPPORTED_BIN_WORDS];
    for &bin in bins {
        let b = usize::from(bin);
        if b < PT_MAX_MATERIAL_BINS {
            words[b >> 5] |= 1u32 << (b & 31);
        }
    }
    words
}

pub const fn bin_is_supported(words: &[u32; PT_SUPPORTED_BIN_WORDS], raw_bin: u32) -> bool {
    if raw_bin >= PT_MAX_MATERIAL_BINS as u32 {
        return false;
    }
    let w = words[(raw_bin >> 5) as usize];
    ((w >> (raw_bin & 31)) & 1) != 0
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PtSceneMetaCbv {
    pub hit_record_count: u32,
    pub slot_meta_count: u32,
    pub material_buf_slot: u32,
    pub pc_light_count: u32,
    pub near_radius: f32,
    pub far_overlap_scale: f32,
    pub probe_mode: u32,
    pub diag_enabled: u32,
    pub exposure_word_offset: u32,
    pub scene_flags: u32,
    pub ic_consts_slot: u32,
    pub ic_table_slot: u32,
    pub ic_sh_slot: u32,
    pub ic_depth_slot: u32,
    pub sun_light_slot: u32,
    pub sun_scale_slot: u32,
    pub sun_clouds_slot: u32,
    pub sun_air_slot: u32,
    pub sky_rgb: [f32; 3],
    pub pad: [u32; 3],
    pub supported_bins: [u32; PT_SUPPORTED_BIN_WORDS],
}

impl Default for PtSceneMetaCbv {
    fn default() -> Self {
        Self {
            hit_record_count: 0,
            slot_meta_count: 0,
            material_buf_slot: 0,
            pc_light_count: 0,
            near_radius: 0.0,
            far_overlap_scale: 0.0,
            probe_mode: 0,
            diag_enabled: 0,
            exposure_word_offset: 0,
            scene_flags: 0,
            ic_consts_slot: 0,
            ic_table_slot: 0,
            ic_sh_slot: 0,
            ic_depth_slot: 0,
            sun_light_slot: 0,
            sun_scale_slot: 0,
            sun_clouds_slot: 0,
            sun_air_slot: 0,
            sky_rgb: [0.0; 3],
            pad: [0; 3],
            supported_bins: supported_bins_empty(),
        }
    }
}

const _: () = assert!(std::mem::size_of::<PtSceneMetaCbv>() == 224);
const _: () = assert!(std::mem::size_of::<PtSceneMetaCbv>() <= 256);

pub fn resolve_hit_record_index(contribution: u32, geometry: u32, live_count: u16) -> Option<usize> {
    if (contribution >> 24) != 0 || (geometry >> 24) != 0 {
        return None;
    }
    let idx = (contribution & PT_HIT_CONTRIBUTION_MASK) + (geometry & 0x00FF_FFFF);
    (idx < u32::from(live_count)).then_some(idx as usize)
}

pub fn decode_non_indexed_indices(
    primitive: u32,
    swap_corners: bool,
    first_vertex: u32,
    base_vertex: u32,
) -> Option<[u32; 3]> {
    let i0 = first_vertex.checked_add(primitive.checked_mul(3)?)?;
    let mut idxs = [i0, i0.checked_add(1)?, i0.checked_add(2)?];
    if swap_corners {
        idxs.swap(0, 2);
    }
    Some([
        idxs[0].checked_add(base_vertex)?,
        idxs[1].checked_add(base_vertex)?,
        idxs[2].checked_add(base_vertex)?,
    ])
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let slice: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(slice))
}

fn read_u16_raw(bytes: &[u8], bias: usize, byte_off: usize) -> Option<u32> {
    let a = bias.checked_add(byte_off)?;
    let aligned = a & !3usize;
    let w = read_u32_le(bytes, aligned)?;
    Some((w >> ((a & 2) * 8)) & 0xFFFF)
}

/// Exact CPU parity decoder for packed format-53 index buffers matching `rt.rs:9172-9210`
/// and `pt_scene.hlsli::PtDecodeIndices`.
pub fn decode_packed_53_indices(
    ib_bytes: &[u8],
    ib_bias: usize,
    ib_len: usize,
    primitive: u32,
    swap_corners: bool,
    base_vertex: u32,
) -> Option<[u32; 3]> {
    if ib_len < 12 || ib_bias.checked_add(ib_len)? > ib_bytes.len() {
        return None;
    }
    let h0 = read_u32_le(ib_bytes, ib_bias)?;
    let h1 = read_u32_le(ib_bytes, ib_bias + 4)?;
    let blocks = (h0 & 0x1FFFF) as usize;
    let words = h1 as usize;
    let f = 12usize.checked_add(16usize.checked_mul(blocks)?)?;
    let prim = primitive as usize;
    if prim >= words || f.checked_add(4 * (prim + 1))? > ib_len {
        return None;
    }
    let t = read_u32_le(ib_bytes, ib_bias + f + 4 * prim)?;
    let blk = (t >> 21) as usize;
    if blk >= blocks || 12usize.checked_add(16 * (blk + 1))? > ib_len {
        return None;
    }
    let d0 = read_u32_le(ib_bytes, ib_bias + 12 + 16 * blk)?;
    let d1 = read_u32_le(ib_bytes, ib_bias + 16 + 16 * blk)?;
    let base = ((((d0 >> 14) & 1) << 16) | (d1 & 0xFFFF)) as usize;
    let mut c = [
        (t & 0x7F) as usize,
        ((t >> 7) & 0x7F) as usize,
        ((t >> 14) & 0x7F) as usize,
    ];
    if swap_corners {
        c.swap(0, 2);
    }
    let idx_base = f.checked_add(4usize.checked_mul(words)?)?;
    let mut out = [0u32; 3];
    for k in 0..3 {
        let off = idx_base.checked_add(2usize.checked_mul(base.checked_add(c[k])?)?)?;
        if off.checked_add(2)? > ib_len {
            return None;
        }
        out[k] = read_u16_raw(ib_bytes, ib_bias, off)?.checked_add(base_vertex)?;
    }
    Some(out)
}

/// Exact CPU parity decoder for plain 16-bit (`0x39`) and 32-bit (`0x2a`) triangle lists.
pub fn decode_plain_indices(
    ib_bytes: &[u8],
    ib_bias: usize,
    ib_len: usize,
    primitive: u32,
    is_32bit: bool,
    swap_corners: bool,
    first_index: u32,
    base_vertex: u32,
) -> Option<[u32; 3]> {
    if ib_bias.checked_add(ib_len)? > ib_bytes.len() {
        return None;
    }
    let base_i = first_index.checked_add(primitive.checked_mul(3)?)? as usize;
    let mut idxs = [base_i, base_i + 1, base_i + 2];
    if swap_corners {
        idxs.swap(0, 2);
    }
    let mut out = [0u32; 3];
    if is_32bit {
        for k in 0..3 {
            let off = idxs[k].checked_mul(4)?;
            if off.checked_add(4)? > ib_len {
                return None;
            }
            out[k] = read_u32_le(ib_bytes, ib_bias + off)?.checked_add(base_vertex)?;
        }
    } else {
        for k in 0..3 {
            let off = idxs[k].checked_mul(2)?;
            if off.checked_add(2)? > ib_len {
                return None;
            }
            out[k] = read_u16_raw(ib_bytes, ib_bias, off)?.checked_add(base_vertex)?;
        }
    }
    Some(out)
}

/// Decodes 10:10:10 normal matching `pt_scene.hlsli::PtDecode101010Normal`.
pub fn decode_normal_101010(word: u32) -> [f32; 3] {
    [
        (word & 0x3FF) as f32 * (2.0 / 1023.0) - 1.0,
        ((word >> 10) & 0x3FF) as f32 * (2.0 / 1023.0) - 1.0,
        ((word >> 20) & 0x3FF) as f32 * (2.0 / 1023.0) - 1.0,
    ]
}

/// Decodes `VB+12` UV0 header matching `pt_scene.hlsli::PtDecodeVertexUV0`.
pub fn decode_uv0_header(vb_bytes: &[u8], vb_bias: usize, vb_len: usize, vertex: u32) -> Option<[f32; 2]> {
    if vb_len < 16 || vb_bias.checked_add(vb_len)? > vb_bytes.len() {
        return None;
    }
    let h = read_u32_le(vb_bytes, vb_bias + 12)?;
    let base_off = ((h >> 7) & 0x01FF_FFFC) as usize;
    let stride = ((h >> 3) & 60) as usize;
    let addr = base_off.checked_add((vertex as usize).checked_mul(stride)?)?;
    if (h & 15) == 2 {
        if addr.checked_add(8)? > vb_len {
            return None;
        }
        let u = f32::from_bits(read_u32_le(vb_bytes, vb_bias + addr)?);
        let v = f32::from_bits(read_u32_le(vb_bytes, vb_bias + addr + 4)?);
        return Some([u, v]);
    }
    if addr.checked_add(4)? > vb_len || vb_len < 128 {
        return None;
    }
    let packed = read_u32_le(vb_bytes, vb_bias + addr)?;
    let sx = (packed & 0xFFFF) as i16 as f32;
    let sy = ((packed >> 16) & 0xFFFF) as i16 as f32;
    let scale = f32::from_bits(read_u32_le(vb_bytes, vb_bias + 124)?);
    Some([
        (sx / 32767.0).clamp(-1.0, 1.0) * scale,
        (sy / 32767.0).clamp(-1.0, 1.0) * scale,
    ])
}

/// Logs hit-probe summary counters at exit when `VCRR_PT_HIT_PROBE=1` was active.
pub fn report_hit_probe_exit() {
    let dispatches = HIT_PROBE_DISPATCHES.load(Relaxed);
    let updates = HIT_SCENE_UPDATES.load(Relaxed);
    if dispatches == 0 && updates == 0 {
        return;
    }
    tracing::info!(
        dispatches,
        updates,
        stale = HIT_SCENES_BEFORE_RESET.load(Relaxed),
        "PT hit scene"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_record_index_matches_verified_formula_and_rejects_high_bits_or_oob() {
        // Two instances sharing a BLAS with distinct contribution + multiple geometries.
        assert_eq!(resolve_hit_record_index(10, 0, 100), Some(10));
        assert_eq!(resolve_hit_record_index(10, 3, 100), Some(13));
        assert_eq!(resolve_hit_record_index(25, 3, 100), Some(28));
        // Out of domain must NEVER silently modulo into a valid index!
        assert_eq!(resolve_hit_record_index(99, 1, 100), None);
        assert_eq!(resolve_hit_record_index(100, 0, 100), None);
        // High bits in contribution or geometry must be rejected cleanly.
        assert_eq!(resolve_hit_record_index(0x0100_0005, 0, 100), None);
        assert_eq!(resolve_hit_record_index(5, 0x0200_0000, 100), None);
        assert_eq!(resolve_hit_record_index(0x4000 | 10, 3, 20000), Some(13));
        assert_eq!(resolve_hit_record_index(0x00FC_0000 | 10, 3, 20000), Some(13));
    }

    #[test]
    fn supported_bins_1024_empty_rejects_all_and_allows_raw_high_bins() {
        let empty = supported_bins_empty();
        for b in [0u32, 1, 15, 16, 300, 1022, 1023, 1024] {
            assert!(!bin_is_supported(&empty, b));
        }
        assert_eq!(PtSceneMetaCbv::default().supported_bins, empty);
        let custom = supported_bins_from_slice(&[0, 15, 300, 1022, 1024]);
        assert!(bin_is_supported(&custom, 0));
        assert!(bin_is_supported(&custom, 15));
        assert!(!bin_is_supported(&custom, 16));
        assert!(bin_is_supported(&custom, 300));
        assert!(bin_is_supported(&custom, 1022));
        assert!(!bin_is_supported(&custom, 1023));
        assert!(!bin_is_supported(&custom, 1024));
        let standard = supported_bins_standard();
        assert!(bin_is_supported(&standard, 0));
        assert!(bin_is_supported(&standard, 1022));
        assert!(!bin_is_supported(&standard, 1023));
        assert!(bin_is_supported(&supported_bins_all(), 1023));
        assert!(!bin_is_supported(&supported_bins_all(), 1024));
    }

    #[test]
    fn non_indexed_indices_decode_with_optional_swap() {
        assert_eq!(decode_non_indexed_indices(2, false, 4, 10), Some([20, 21, 22]));
        assert_eq!(decode_non_indexed_indices(2, true, 4, 10), Some([22, 21, 20]));
    }

    #[test]
    fn packed_53_decode_matches_rt_parity_including_odd_u16_alignment_and_corner_swap() {
        // Build a synthetic packed-53 buffer with 2 blocks, 2 triangles, and odd u16 offsets.
        let blocks = 2u32;
        let words = 2u32;
        let f = 12 + 16 * blocks as usize; // 44
        let idx_base = f + 4 * words as usize; // 52
        // Put 12 u16 indices starting at idx_base (24 bytes), padded to 4-byte alignment.
        let mut buf = vec![0u8; idx_base + 24];
        // Header: h0 = blocks, h1 = words
        buf[0..4].copy_from_slice(&blocks.to_le_bytes());
        buf[4..8].copy_from_slice(&words.to_le_bytes());
        // Block 0 at offset 12: d0 = 0, d1 = 0 -> base = 0
        // Block 1 at offset 28: d0 = 0, d1 = 3 (odd index base -> odd u16 alignment!)
        buf[28..32].copy_from_slice(&0u32.to_le_bytes());
        buf[32..36].copy_from_slice(&3u32.to_le_bytes());
        // Triangle 0 at offset 44: block 0, c0=0, c1=1, c2=2
        let t0 = (0u32 << 21) | (2u32 << 14) | (1u32 << 7) | 0u32;
        buf[44..48].copy_from_slice(&t0.to_le_bytes());
        // Triangle 1 at offset 48: block 1, c0=0 (idx 3), c1=2 (idx 5), c2=4 (idx 7)
        let t1 = (1u32 << 21) | (4u32 << 14) | (2u32 << 7) | 0u32;
        buf[48..52].copy_from_slice(&t1.to_le_bytes());
        // Write 12 u16 values: [100, 101, 102, 200, 201, 202, 203, 204, ...]
        let vals: [u16; 12] = [100, 101, 102, 200, 201, 202, 203, 204, 300, 301, 302, 303];
        for (i, &v) in vals.iter().enumerate() {
            buf[idx_base + 2 * i..idx_base + 2 * i + 2].copy_from_slice(&v.to_le_bytes());
        }

        // Test with nonzero byte bias (prepend 16 junk bytes).
        let mut biased = vec![0xAAu8; 16];
        biased.extend_from_slice(&buf);
        let len = buf.len();

        // Triangle 0 no swap
        assert_eq!(
            decode_packed_53_indices(&biased, 16, len, 0, false, 0),
            Some([100, 101, 102])
        );
        // Triangle 0 with corner 0<->2 swap
        assert_eq!(
            decode_packed_53_indices(&biased, 16, len, 0, true, 0),
            Some([102, 101, 100])
        );
        // Triangle 1 (odd u16 base=3) + base_vertex=50
        assert_eq!(
            decode_packed_53_indices(&biased, 16, len, 1, false, 50),
            Some([250, 252, 254])
        );
        assert_eq!(
            decode_packed_53_indices(&biased, 16, len, 1, true, 50),
            Some([254, 252, 250])
        );
        // Out-of-bounds primitive must fail cleanly
        assert_eq!(decode_packed_53_indices(&biased, 16, len, 2, false, 0), None);
    }

    #[test]
    fn plain_16_and_32_bit_indices_decode_with_odd_alignment_and_swap() {
        let mut buf16 = vec![0u8; 16];
        for (i, v) in [10u16, 11, 12, 20, 21, 22, 30, 31].into_iter().enumerate() {
            buf16[2 * i..2 * i + 2].copy_from_slice(&v.to_le_bytes());
        }
        // first_index = 1 -> odd u16 alignment (byte offset 2)!
        assert_eq!(
            decode_plain_indices(&buf16, 0, buf16.len(), 0, false, false, 1, 5),
            Some([16, 17, 25])
        );
        assert_eq!(
            decode_plain_indices(&buf16, 0, buf16.len(), 0, false, true, 1, 5),
            Some([25, 17, 16])
        );
        let mut buf32 = Vec::new();
        for v in [100u32, 200, 300, 400, 500, 600] {
            buf32.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(
            decode_plain_indices(&buf32, 0, buf32.len(), 1, true, true, 0, 10),
            Some([610, 510, 410])
        );
        assert_eq!(decode_plain_indices(&buf32, 0, buf32.len(), 2, true, false, 0, 0), None);
    }

    #[test]
    fn uv0_header_decodes_both_float2_and_packed_i16_scaled() {
        // Float2 mode: (H & 15) == 2, base_off = 32, stride = 16
        let mut vb = vec![0u8; 160];
        let h_float = (32u32 << 7) | (16u32 << 3) | 2u32;
        vb[12..16].copy_from_slice(&h_float.to_le_bytes());
        // Vertex 2 at 32 + 2*16 = 64
        vb[64..68].copy_from_slice(&0.25f32.to_le_bytes());
        vb[68..72].copy_from_slice(&0.75f32.to_le_bytes());
        let uv = decode_uv0_header(&vb, 0, vb.len(), 2).unwrap();
        assert!((uv[0] - 0.25).abs() < 1e-6 && (uv[1] - 0.75).abs() < 1e-6);

        // Packed signed i16 mode: (H & 15) == 0, base_off = 32, stride = 8, scale at +124 = 2.0
        let h_packed = (32u32 << 7) | (8u32 << 3);
        vb[12..16].copy_from_slice(&h_packed.to_le_bytes());
        vb[124..128].copy_from_slice(&2.0f32.to_le_bytes());
        // Vertex 1 at 32 + 8 = 40: sx = +16384 (~0.5), sy = -32767 (-1.0)
        let packed = (16384i16 as u16 as u32) | (((-32767i16 as u16) as u32) << 16);
        vb[40..44].copy_from_slice(&packed.to_le_bytes());
        let uv_p = decode_uv0_header(&vb, 0, vb.len(), 1).unwrap();
        assert!((uv_p[0] - 1.0).abs() < 1e-3 && (uv_p[1] + 2.0).abs() < 1e-5);
    }

    #[test]
    fn slot_meta_rejects_stale_wrong_kind_and_missing_without_deref() {
        let table = [
            PtSlotMeta::invalid(),
            PtSlotMeta::new(PT_SLOT_KIND_RAW_BUFFER, true, 7, 16, 4096),
            PtSlotMeta::new(PT_SLOT_KIND_TEX2D, true, 3, 0, 0),
            PtSlotMeta::new(PT_SLOT_KIND_TEX2D, false, 4, 0, 0), // stale / non-resident
        ];
        assert_eq!(
            PtSlotMeta::validate(&table, 0, PT_SLOT_KIND_RAW_BUFFER),
            Err(SlotReject::Missing)
        );
        assert_eq!(
            PtSlotMeta::validate(&table, 99, PT_SLOT_KIND_RAW_BUFFER),
            Err(SlotReject::Missing)
        );
        assert_eq!(PtSlotMeta::validate(&table, 1, PT_SLOT_KIND_RAW_BUFFER), Ok((16, 4096)));
        assert_eq!(
            PtSlotMeta::validate(&table, 1, PT_SLOT_KIND_TEX2D),
            Err(SlotReject::WrongKind)
        );
        assert_eq!(PtSlotMeta::validate(&table, 2, PT_SLOT_KIND_TEX2D), Ok((0, 0)));
        assert_eq!(
            PtSlotMeta::validate(&table, 3, PT_SLOT_KIND_TEX2D),
            Err(SlotReject::Stale)
        );
    }
}
