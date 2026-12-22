//! Live Creative sliders for the player's flashlight (`flashlight_range`,
//! `flashlight_cone`).
//!
//! Each frame the title uploads its local-light arrays from transient CPU
//! memory into GPU-owned buffers via `CopyBufferRegion` (`crate::list`
//! `copy_owned`):
//! - Full light records (512 bytes each): `w03 = f16(invRangeSq, range)`,
//!   `w06.hi = 0x4001` (unique to the flashlight), `w07 = f16(spotScale,
//!   spotOffset)`, `w10 = f16(cos(outer), sin(outer))`,
//!   `w31 = f16(range, invRangeSq)`, `w34 = f16(range, range + 1 ulp)`.
//! - Culling records (16 bytes each, same light count `N`, sitting right
//!   before the full array in CPU memory so `cull_src + cull_len == full_src`):
//!   `c1.hi = f16(-range)`, `c3.hi = f16(cos(outer))`.
//!
//! When either slider differs from 100%, we copy the title's bytes into a
//! host upload buffer owned by the command list, patch only the flashlight
//! record in our staging buffer (never modifying the title's memory), and
//! copy from the staging buffer into the GPU-owned destination. At 100%/100%
//! `active()` is a single relaxed atomic load.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use crate::host::{Host, HostList};

/// Byte stride of a full local-light record.
const FULL_STRIDE: usize = 512;
/// Byte stride of a local-light culling record.
const CULL_STRIDE: usize = 16;
/// Generous upper bound on the number of local lights in one upload.
const MAX_LIGHTS: usize = 1024;
/// `w06.hi` flag word carried by the player's flashlight (also shared by some
/// flickering/dynamic world spotlights, so we also filter by distance and
/// alignment with the camera's forward vector).
const FLASHLIGHT_FLAGS: u16 = 0x4001;
/// Maximum distance squared from the camera origin for the flashlight (6 m).
/// Covers both 1st-person (<1.5 m) and zoomed-out 3rd-person (~2-4.5 m) while
/// excluding more distant world lamps.
const MAX_CAMERA_DIST_SQ: f32 = 36.0;
/// Minimum dot product between the light's direction and the camera's world
/// forward vector (~60° cone). World lamps pointing down/sideways fail this.
const MIN_CAM_FORWARD_DOT: f32 = 0.5;
/// Maximum allowed outer cone half-angle (80 degrees, in radians).
const MAX_OUTER_RAD: f32 = 80.0 * std::f32::consts::PI / 180.0;
/// Minimum allowed outer cone half-angle (1 degree, in radians).
const MIN_OUTER_RAD: f32 = 1.0 * std::f32::consts::PI / 180.0;
/// Minimum separation between inner and outer cone half-angles (0.1 degree).
const MIN_INNER_GAP_RAD: f32 = 0.1 * std::f32::consts::PI / 180.0;

static RANGE_SCALE: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static CONE_SCALE: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BRIGHT_SCALE: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static BRIGHT_ON: AtomicBool = AtomicBool::new(false);

/// Counters, logged every 10 s while a slider is away from 100%: copies
/// of whole light records looked at, the flashlight found in them, full
/// records patched, culling records patched, light-colour dispatches looked
/// at, intensities patched.
static STATS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
const S_COPIES: usize = 0;
const S_FOUND: usize = 1;
const S_FULL: usize = 2;
const S_CULL: usize = 3;
const S_COLOUR: usize = 4;
const S_BRIGHT: usize = 5;
const S_HERO_LOOKED: usize = 6;
const S_HERO_FOUND: usize = 7;
const S_HERO_PATCHED: usize = 8;
static REPORTED_MS: AtomicU64 = AtomicU64::new(0);

/// The flashlight as a whole light record held it, for finding its
/// light-colour record ([`brightness_targets`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    /// Its position, from the camera (world axes).
    pos: [f32; 3],
    /// Its direction: the same, with the same sign, in both kinds of record.
    dir: [f32; 3],
}

/// The flashlight in the two kinds of light list the title keeps, each as its
/// last upload held it; `None` where that upload had none (it is off). Each
/// writer answers for its own list only.
static SEEN: Mutex<[Option<Seen>; 2]> = Mutex::new([None; 2]);
/// [`SEEN`] of the shadowed and ray-traced lights' buffer ([`patch_hero_upload`]).
const SEEN_HERO: usize = 0;
/// [`SEEN`] of the clustered lights' copies ([`try_stage_patched`]).
const SEEN_CLUSTER: usize = 1;

/// List `which` was just looked through: the flashlight in it, or that it has none.
fn note_seen(which: usize, seen: Option<Seen>) {
    SEEN.lock().unwrap_or_else(|e| e.into_inner())[which] = seen;
}

/// What [`Seen`] keeps of the flashlight's whole record.
fn seen_in(rec: &[u8; FULL_STRIDE]) -> Seen {
    let (dx, dy) = unpack_u16(read_u32(rec, 5));
    let (dz, _) = unpack_u16(read_u32(rec, 6));
    Seen {
        pos: [0, 1, 2].map(|w| f32::from_bits(read_u32(rec, w))),
        dir: [f16_to_f32(dx), f16_to_f32(dy), f16_to_f32(dz)],
    }
}

/// Expected CPU source address of the culling copy that follows a patched
/// full-record copy (`0` when none is pending). Checked lock-free before
/// touching [`PENDING_CULL`].
static PENDING_CULL_SRC: AtomicU64 = AtomicU64::new(0);
static PENDING_CULL: Mutex<Option<PendingCull>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct PendingCull {
    cull_src: u64,
    cull_len: u64,
    light_idx: usize,
    orig_range: f32,
    orig_cos_outer: f32,
    new_range: Option<f32>,
    new_cos_outer: Option<f32>,
}

fn update_active() {
    let r = f32::from_bits(RANGE_SCALE.load(Ordering::Relaxed));
    let c = f32::from_bits(CONE_SCALE.load(Ordering::Relaxed));
    let b = f32::from_bits(BRIGHT_SCALE.load(Ordering::Relaxed));
    let bright = (b - 1.0).abs() > 1e-4;
    BRIGHT_ON.store(bright, Ordering::Relaxed);
    let on = (r - 1.0).abs() > 1e-4 || (c - 1.0).abs() > 1e-4;
    ACTIVE.store(on || bright, Ordering::Relaxed);
    if !on {
        PENDING_CULL_SRC.store(0, Ordering::Relaxed);
    }
}

/// Sets the flashlight range multiplier (0.5 to 4.0; 1.0 leaves it untouched).
pub fn ask_range(value: f64) {
    let v = if value.is_finite() {
        value.clamp(0.5, 4.0) as f32
    } else {
        1.0
    };
    RANGE_SCALE.store(v.to_bits(), Ordering::Relaxed);
    update_active();
}

/// Sets the flashlight outer-cone angle multiplier (0.5 to 2.0; 1.0 leaves it
/// untouched).
pub fn ask_cone(value: f64) {
    let v = if value.is_finite() {
        value.clamp(0.5, 2.0) as f32
    } else {
        1.0
    };
    CONE_SCALE.store(v.to_bits(), Ordering::Relaxed);
    update_active();
}

/// Whether either flashlight slider is away from 100%.
///
/// At 100%/100% this is a single relaxed atomic load returning `false`.
#[inline]
pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Sets the flashlight brightness multiplier (0.01 to 8.0; 1.0 leaves it
/// untouched).
pub fn ask_brightness(value: f64) {
    let v = if value.is_finite() {
        value.clamp(0.01, 8.0) as f32
    } else {
        1.0
    };
    BRIGHT_SCALE.store(v.to_bits(), Ordering::Relaxed);
    update_active();
}

/// Whether the brightness slider is away from 100%.
#[inline]
pub(crate) fn bright_active() -> bool {
    BRIGHT_ON.load(Ordering::Relaxed)
}

/// The compute programs that turn the title's per-light colour records
/// (128 bytes each: f32 world position w0..2, f32 direction w4..6, f32 RGB
/// w8..10, f32 intensity w11) into the light-colour tables the lighting
/// passes read (`l_col4.xyz * l_col4.w`).
pub(crate) fn is_colour_program(hash: &str) -> bool {
    const PROGRAMS: [&str; 2] = ["ab619d0b7b7684d2", "6a62009bc6a4146e"];
    PROGRAMS.iter().any(|p| hash.len() >= p.len() && hash[..p.len()].eq_ignore_ascii_case(p))
}

/// Byte stride of a light-colour record.
const COLOUR_STRIDE: u64 = 128;
/// Byte offset of the intensity (f32) in a light-colour record.
const INTENSITY_AT: u64 = 44;

/// Byte length of the title's view constants as the colour programs read
/// them, and where in them the camera's world position lies (3 x f32). In
/// every capture of 2026-12-12 it is a light's world position (its colour
/// record) less its position from the camera (its whole record).
const VIEW_CONSTANTS_LEN: u64 = 2044;
const CAMERA_AT: u64 = 944;

/// How far (metres) the flashlight's colour record may lie from where its
/// whole record puts it. The two may be a frame apart: this allows for the
/// camera swinging round the player meanwhile.
const MAX_OFF: f32 = 1.5;

/// Of light-colour records (`read`: the record at an index, `None` if it
/// cannot be read), the flashlight's: its index and intensity. It looks like
/// a light colour (w16 = 0x20, w17 = all ones), lies where `seen` puts the
/// flashlight from the world position `camera`, and points the same way (not
/// the opposite one); the nearest of several. A lamp elsewhere is never
/// taken, whichever way it points.
fn flashlight_colour(
    count: usize,
    camera: [f32; 3],
    seen: &[Seen],
    read: impl Fn(usize) -> Option<[u8; COLOUR_STRIDE as usize]>,
) -> Option<(usize, f32)> {
    let mut best: Option<(f32, usize, f32)> = None;
    for idx in 0..count {
        let Some(rec) = read(idx) else { continue };
        if read_u32(&rec, 16) != 0x20 || read_u32(&rec, 17) != u32::MAX {
            continue;
        }
        let f = |w: usize| f32::from_bits(read_u32(&rec, w));
        let intensity = f(11);
        if !(intensity.is_finite() && intensity > 0.0) {
            continue;
        }
        for s in seen {
            let dot = f(4) * s.dir[0] + f(5) * s.dir[1] + f(6) * s.dir[2];
            let off: f32 = (0..3).map(|i| (f(i) - camera[i] - s.pos[i]).powi(2)).sum();
            // (A comparison with a NaN is false: such a record is not taken.)
            if dot > 0.995 && off < MAX_OFF * MAX_OFF && best.is_none_or(|(b, ..)| off < b) {
                best = Some((off, idx, intensity));
            }
        }
    }
    best.map(|(_, idx, intensity)| (idx, intensity))
}

/// Of a light-colour dispatch's buffer views (title address, length): per
/// view holding light-colour records, the title address of the flashlight's
/// intensity and the value to put there (its title value times the slider).
/// The title keeps two such lists (the shadowed and ray-traced lights' and
/// the clustered lights'), each looked through by [`flashlight_colour`].
/// Nothing where the flashlight is off or the camera is not known.
pub(crate) fn brightness_targets(views: &[(u64, u64)]) -> Vec<(u64, f32)> {
    STATS[S_COLOUR].fetch_add(1, Ordering::Relaxed);
    report();
    let mut out = Vec::new();
    let seen: Vec<Seen> = SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().copied().collect();
    if seen.is_empty() {
        return out;
    }
    let Some(camera) = views.iter().filter(|v| v.0 != 0 && v.1 == VIEW_CONSTANTS_LEN).find_map(|v| camera_at(v.0)) else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!("flashlight brightness: a light-colour dispatch without the camera's position: its lights are left as they are (said once)")
        });
        return out;
    };
    let scale = f32::from_bits(BRIGHT_SCALE.load(Ordering::Relaxed));
    for &(at, len) in views {
        if at == 0 || len < COLOUR_STRIDE || len % COLOUR_STRIDE != 0 || len > MAX_COLOUR_RECORDS * COLOUR_STRIDE {
            continue;
        }
        let count = (len / COLOUR_STRIDE) as usize;
        let read = |idx: usize| {
            let mut rec = [0u8; COLOUR_STRIDE as usize];
            crate::host::read_title((at + idx as u64 * COLOUR_STRIDE) as *const u8, &mut rec).then_some(rec)
        };
        if let Some((idx, intensity)) = flashlight_colour(count, camera, &seen, read) {
            STATS[S_BRIGHT].fetch_add(1, Ordering::Relaxed);
            out.push((at + idx as u64 * COLOUR_STRIDE + INTENSITY_AT, intensity * scale));
        }
    }
    out
}

/// The camera's world position in the view constants at title address `at`.
fn camera_at(at: u64) -> Option<[f32; 3]> {
    let mut bytes = [0u8; 12];
    if !crate::host::read_title((at + CAMERA_AT) as *const u8, &mut bytes) {
        return None;
    }
    let camera = [0, 1, 2].map(|w| f32::from_bits(read_u32(&bytes, w)));
    camera.iter().all(|c| c.is_finite()).then_some(camera)
}

/// Most light-colour records a view is looked through for.
const MAX_COLOUR_RECORDS: u64 = 384;

/// Byte length of the title's buffer of the shadowed and ray-traced lights'
/// whole records (384 records of 512 bytes, two of them used in turn),
/// written by the CPU and sent up whole (`crate::shadow`, a buffer object's
/// upload): the visible beam's light is read from it.
pub(crate) const HERO_LIGHTS_LEN: u64 = 384 * FULL_STRIDE as u64;
/// Records of it looked through for the flashlight.
const HERO_SCAN: usize = 32;

/// As the hero lights' buffer at title address `start` goes up into `into`
/// (upload memory: written, never read): the flashlight's record there with
/// the range and cone sliders applied. Remembers where it is for the
/// brightness slider either way, or that it is off.
pub(crate) fn patch_hero_upload(start: u64, into: &mut [u8]) {
    report();
    let cam_fwd = crate::dlssfg::current_camera_forward();
    let mut rec = [0u8; FULL_STRIDE];
    let mut best: Option<(f32, usize, [u8; FULL_STRIDE])> = None;
    for idx in 0..HERO_SCAN.min(into.len() / FULL_STRIDE) {
        if !crate::host::read_title((start + (idx * FULL_STRIDE) as u64) as *const u8, &mut rec) {
            return;
        }
        if rec.iter().all(|&b| b == 0) {
            break;
        }
        if let Some(dist_sq) = flashlight_match_dist_sq(&rec, cam_fwd)
            && best.as_ref().is_none_or(|(b, ..)| dist_sq < *b)
        {
            best = Some((dist_sq, idx, rec));
        }
    }
    STATS[S_HERO_LOOKED].fetch_add(1, Ordering::Relaxed);
    note_seen(SEEN_HERO, best.as_ref().map(|(_, _, r)| seen_in(r)));
    let Some((_, idx, mut rec)) = best else { return };
    STATS[S_HERO_FOUND].fetch_add(1, Ordering::Relaxed);
    let range_scale = f32::from_bits(RANGE_SCALE.load(Ordering::Relaxed));
    let cone_scale = f32::from_bits(CONE_SCALE.load(Ordering::Relaxed));
    if (range_scale - 1.0).abs() <= 1e-4 && (cone_scale - 1.0).abs() <= 1e-4 {
        return;
    }
    patch_full_record(&mut rec, range_scale, cone_scale);
    let off = idx * FULL_STRIDE;
    into[off..off + FULL_STRIDE].copy_from_slice(&rec);
    STATS[S_HERO_PATCHED].fetch_add(1, Ordering::Relaxed);
}

/// Logs the counters every 10 s while a slider is away from 100%.
fn report() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64;
    let last = REPORTED_MS.load(Ordering::Relaxed);
    if now < last + 10_000
        || REPORTED_MS.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err()
    {
        return;
    }
    let s: Vec<u64> = STATS.iter().map(|c| c.swap(0, Ordering::Relaxed)).collect();
    let pct = |a: &AtomicU32| (f32::from_bits(a.load(Ordering::Relaxed)) * 100.0).round();
    tracing::info!(
        "flashlight sliders (range {}%, cone {}%, brightness {}%), last 10 s: light record copies looked at {}, \
         the flashlight found in {}, full records patched {}, culling records patched {}; light-colour dispatches {}, \
         intensities patched {}; hero light uploads {}, the flashlight found in {}, patched {}",
        pct(&RANGE_SCALE),
        pct(&CONE_SCALE),
        pct(&BRIGHT_SCALE),
        s[S_COPIES],
        s[S_FOUND],
        s[S_FULL],
        s[S_CULL],
        s[S_COLOUR],
        s[S_BRIGHT],
        s[S_HERO_LOOKED],
        s[S_HERO_FOUND],
        s[S_HERO_PATCHED]
    );
}

#[inline]
fn read_u32(rec: &[u8], word: usize) -> u32 {
    let off = word * 4;
    u32::from_le_bytes([rec[off], rec[off + 1], rec[off + 2], rec[off + 3]])
}

#[inline]
fn write_u32(rec: &mut [u8], word: usize, val: u32) {
    let off = word * 4;
    rec[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn unpack_u16(word: u32) -> (u16, u16) {
    (word as u16, (word >> 16) as u16)
}

#[inline]
fn pack_u16(lo: u16, hi: u16) -> u32 {
    u32::from(lo) | (u32::from(hi) << 16)
}

/// Converts an IEEE-754 binary16 bit pattern to `f32`.
pub(crate) fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exp = u32::from((bits >> 10) & 0x1F);
    let mant = u32::from(bits & 0x03FF);
    if exp == 0 {
        if mant == 0 {
            return f32::from_bits(sign);
        }
        // Subnormal binary16: normalize into f32.
        let mut m = mant;
        let mut e: u32 = 113; // 127 - 14
        while (m & 0x0400) == 0 {
            m <<= 1;
            e -= 1;
        }
        m &= 0x03FF;
        f32::from_bits(sign | (e << 23) | (m << 13))
    } else if exp == 31 {
        f32::from_bits(sign | (0xFF << 23) | (mant << 13))
    } else {
        f32::from_bits(sign | ((exp + 112) << 23) | (mant << 13))
    }
}

/// Converts an `f32` to IEEE-754 binary16 (round-to-nearest-even), including
/// subnormals (needed e.g. for `invRangeSq = 1 / 160² ≈ 3.9e-5` at 400% range).
pub(crate) fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mant = bits & 0x007F_FFFF;

    if exp == 0xFF {
        // Inf or NaN.
        return if mant == 0 {
            sign | 0x7C00
        } else {
            sign | 0x7E00 | ((mant >> 13) as u16).max(1)
        };
    }

    let unbiased = exp - 127;
    if unbiased > 15 {
        return sign | 0x7C00; // Overflow to +/-Inf.
    }
    if unbiased < -24 {
        return sign; // Underflow to +/-0.
    }
    if unbiased < -14 {
        // Subnormal binary16 (-24..=-15).
        let full_mant = mant | 0x0080_0000;
        let shift = (-14 - unbiased) as u32 + 13;
        let half = 1u32 << (shift - 1);
        let rem = full_mant & ((1u32 << shift) - 1);
        let mut h_mant = full_mant >> shift;
        if rem > half || (rem == half && (h_mant & 1) != 0) {
            h_mant += 1;
        }
        return sign | (h_mant as u16);
    }

    let mut h_exp = (unbiased + 15) as u32;
    let rem = mant & 0x1FFF;
    let mut h_mant = mant >> 13;
    if rem > 0x1000 || (rem == 0x1000 && (h_mant & 1) != 0) {
        h_mant += 1;
    }
    if h_mant == 0x0400 {
        h_mant = 0;
        h_exp += 1;
    }
    if h_exp >= 31 {
        return sign | 0x7C00;
    }
    sign | ((h_exp as u16) << 10) | (h_mant as u16)
}

/// Returns `Some(dist_sq)` if a 512-byte local-light record matches the
/// player's flashlight, checking flags, distance from camera, range/cone
/// sanity, and (when `cam_fwd` is known) alignment with the camera's forward
/// vector so nearby flickering/blinking world spotlights are ignored.
pub(crate) fn flashlight_match_dist_sq(rec: &[u8; FULL_STRIDE], cam_fwd: Option<[f32; 3]>) -> Option<f32> {
    let (_, w06_hi) = unpack_u16(read_u32(rec, 6));
    if w06_hi != FLASHLIGHT_FLAGS {
        return None;
    }
    let w07 = read_u32(rec, 7);
    if w07 == 0 {
        return None;
    }
    let px = f32::from_bits(read_u32(rec, 0));
    let py = f32::from_bits(read_u32(rec, 1));
    let pz = f32::from_bits(read_u32(rec, 2));
    if !(px.is_finite() && py.is_finite() && pz.is_finite()) {
        return None;
    }
    let dist_sq = px * px + py * py + pz * pz;
    if dist_sq >= MAX_CAMERA_DIST_SQ {
        return None;
    }
    let (_, w03_hi) = unpack_u16(read_u32(rec, 3));
    let (w34_lo, w34_hi) = unpack_u16(read_u32(rec, 34));
    if w34_lo != w03_hi || w34_hi != w34_lo.wrapping_add(1) {
        return None;
    }
    let range = f16_to_f32(w03_hi);
    if !range.is_finite() || range <= 1.0 || range >= 500.0 {
        return None;
    }
    let (w10_lo, _) = unpack_u16(read_u32(rec, 10));
    let cos_outer = f16_to_f32(w10_lo);
    if !(cos_outer.is_finite() && cos_outer > 0.0 && cos_outer < 0.9999) {
        return None;
    }
    if let Some(fwd) = cam_fwd {
        let dir = seen_in(rec).dir;
        let dot = dir[0] * fwd[0] + dir[1] * fwd[1] + dir[2] * fwd[2];
        if !(dot.is_finite() && dot >= MIN_CAM_FORWARD_DOT) {
            return None;
        }
    }
    Some(dist_sq)
}

/// Returns whether a 512-byte local-light record is the player's flashlight.
pub(crate) fn is_flashlight_full(rec: &[u8; FULL_STRIDE]) -> bool {
    flashlight_match_dist_sq(rec, None).is_some()
}

/// Quick check for whether record 0 of a 512-byte-aligned buffer looks like
/// the local-light array (used only to decide whether to scan records 1..N
/// when record 0 is not the flashlight).
fn looks_like_light_array_head(rec: &[u8; FULL_STRIDE]) -> bool {
    let w04 = read_u32(rec, 4);
    let (w34_lo, w34_hi) = unpack_u16(read_u32(rec, 34));
    let w35 = read_u32(rec, 35);
    (w04 & 0xFF) == 0 && w35 == 0x00FF_FFF8 && w34_hi == w34_lo.wrapping_add(1)
}

/// Verifies that a 16-byte culling record matches the flashlight's original
/// range and outer cone cosine before patching it.
pub(crate) fn matches_flashlight_cull(rec: &[u8; CULL_STRIDE], orig_range: f32, orig_cos_outer: f32) -> bool {
    let (_, c1_hi) = unpack_u16(read_u32(rec, 1));
    let (_, c3_hi) = unpack_u16(read_u32(rec, 3));
    let cull_range = f16_to_f32(c1_hi);
    let cull_cos = f16_to_f32(c3_hi);
    cull_range.is_finite()
        && cull_cos.is_finite()
        && cull_range < 0.0
        && (cull_range + orig_range).abs() <= orig_range * 0.02 + 0.05
        && (cull_cos - orig_cos_outer).abs() <= 0.02
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PatchResult {
    pub(crate) orig_range: f32,
    pub(crate) orig_cos_outer: f32,
    pub(crate) new_range: Option<f32>,
    pub(crate) new_cos_outer: Option<f32>,
}

/// Patches a single 512-byte flashlight record in place according to
/// `range_scale` and `cone_scale`.
pub(crate) fn patch_full_record(rec: &mut [u8; FULL_STRIDE], range_scale: f32, cone_scale: f32) -> PatchResult {
    let (_, w03_hi) = unpack_u16(read_u32(rec, 3));
    let orig_range = f16_to_f32(w03_hi);
    let (w10_lo, _) = unpack_u16(read_u32(rec, 10));
    let orig_cos_outer = f16_to_f32(w10_lo);

    let new_range = if (range_scale - 1.0).abs() > 1e-4 {
        let r = (orig_range * range_scale).clamp(0.1, 65000.0);
        let r_f16 = f32_to_f16(r);
        let r_plus1 = if r_f16 < 0x7BFF { r_f16 + 1 } else { 0x7BFF };
        let inv_r2_f16 = f32_to_f16(1.0 / (r * r));
        write_u32(rec, 3, pack_u16(inv_r2_f16, r_f16));
        write_u32(rec, 31, pack_u16(r_f16, inv_r2_f16));
        write_u32(rec, 34, pack_u16(r_f16, r_plus1));
        Some(r)
    } else {
        None
    };

    let new_cos_outer = if (cone_scale - 1.0).abs() > 1e-4 {
        let orig_outer = orig_cos_outer.clamp(-1.0, 1.0).acos();
        let (w07_lo, _) = unpack_u16(read_u32(rec, 7));
        let orig_scale = f16_to_f32(w07_lo);
        let ratio = if orig_scale.is_finite() && orig_scale > 0.0 && orig_outer > 1e-4 {
            let orig_cos_inner = (orig_cos_outer + 1.0 / orig_scale).clamp(-1.0, 1.0);
            (orig_cos_inner.acos() / orig_outer).clamp(0.0, 0.99)
        } else {
            0.25
        };

        let new_outer = (orig_outer * cone_scale).clamp(MIN_OUTER_RAD, MAX_OUTER_RAD);
        let new_inner = (new_outer * ratio).min((new_outer - MIN_INNER_GAP_RAD).max(0.0));
        let cos_outer = new_outer.cos();
        let sin_outer = new_outer.sin();
        let cos_inner = new_inner.cos();
        let scale = 1.0 / (cos_inner - cos_outer).max(1e-4);
        let offset = -cos_outer * scale;

        write_u32(rec, 7, pack_u16(f32_to_f16(scale), f32_to_f16(offset)));
        write_u32(rec, 10, pack_u16(f32_to_f16(cos_outer), f32_to_f16(sin_outer)));
        Some(cos_outer)
    } else {
        None
    };

    PatchResult {
        orig_range,
        orig_cos_outer,
        new_range,
        new_cos_outer,
    }
}

/// Patches a single 16-byte flashlight culling record in place.
pub(crate) fn patch_cull_record(
    rec: &mut [u8; CULL_STRIDE],
    new_range: Option<f32>,
    new_cos_outer: Option<f32>,
) {
    if let Some(r) = new_range {
        let (c1_lo, _) = unpack_u16(read_u32(rec, 1));
        write_u32(rec, 1, pack_u16(c1_lo, f32_to_f16(-r)));
    }
    if let Some(c) = new_cos_outer {
        let (c3_lo, _) = unpack_u16(read_u32(rec, 3));
        write_u32(rec, 3, pack_u16(c3_lo, f32_to_f16(c)));
    }
}

/// Copies `len` bytes from title CPU memory `src` into a fresh list-owned
/// upload buffer and overwrites the single record at `record_off` with
/// `patched`. Never reads from the write-combined upload mapping and never
/// modifies `src`.
fn stage_with_patch(
    list: &HostList,
    src: u64,
    len: u64,
    record_off: usize,
    patched: &[u8],
) -> Option<(ID3D12Resource, u64)> {
    let total = len as usize;
    let (buffer, offset, _, ptr) = list.scratch_view(len)?;
    // SAFETY: `ptr` is a mapped upload buffer of `total` writable bytes owned
    // by `list` until reset; `read_title` only writes into it.
    let dst_slice = unsafe { std::slice::from_raw_parts_mut(ptr, total) };
    if !crate::host::read_title(src as *const u8, dst_slice) {
        return None;
    }
    // SAFETY: `record_off + patched.len() <= total`, checked by callers; pure
    // write into write-combined upload memory.
    unsafe {
        std::ptr::copy_nonoverlapping(patched.as_ptr(), ptr.add(record_off), patched.len());
    }
    Some((buffer.to_owned(), offset))
}

/// Inspects a title-to-GPU copy `(src, len)` when at least one flashlight
/// slider is active. If it is the 512-byte local-light upload containing the
/// flashlight or the matching 16-byte culling upload, returns a host upload
/// buffer holding the patched bytes (owned by `list` until reset).
///
/// If the culling copy is not seen in the same frame (for example if its
/// layout or order changes), only the full record is patched and the pending
/// culling entry is simply replaced on the next frame.
pub(crate) fn try_stage_patched(
    list: &HostList,
    _host: &Host,
    src: u64,
    len: u64,
) -> Option<(ID3D12Resource, u64)> {
    let n = len as usize;
    report();

    // 1. Matching 16-byte culling copy (arrives right after the full copy on
    //    the same list, with `cull_src + cull_len == full_src`).
    if src != 0
        && src == PENDING_CULL_SRC.load(Ordering::Relaxed)
        && n >= CULL_STRIDE
        && n % CULL_STRIDE == 0
    {
        let pending = {
            let guard = PENDING_CULL.lock().unwrap_or_else(|e| e.into_inner());
            guard.filter(|p| {
                p.cull_src == src
                    && p.cull_len == len
                    && (p.light_idx + 1) * CULL_STRIDE <= n
            })
        };
        if let Some(p) = pending {
            let rec_off = p.light_idx * CULL_STRIDE;
            let mut rec = [0u8; CULL_STRIDE];
            if crate::host::read_title((src + rec_off as u64) as *const u8, &mut rec)
                && matches_flashlight_cull(&rec, p.orig_range, p.orig_cos_outer)
            {
                PENDING_CULL_SRC.store(0, Ordering::Relaxed);
                if let Ok(mut guard) = PENDING_CULL.lock() {
                    *guard = None;
                }
                patch_cull_record(&mut rec, p.new_range, p.new_cos_outer);
                STATS[S_CULL].fetch_add(1, Ordering::Relaxed);
                return stage_with_patch(list, src, len, rec_off, &rec);
            }
        }
    }

    // 2. 512-byte full local-light record upload.
    if n < FULL_STRIDE || n % FULL_STRIDE != 0 || n > MAX_LIGHTS * FULL_STRIDE {
        return None;
    }

    let n_lights = n / FULL_STRIDE;
    let mut rec = [0u8; FULL_STRIDE];
    if !crate::host::read_title(src as *const u8, &mut rec) {
        return None;
    }
    STATS[S_COPIES].fetch_add(1, Ordering::Relaxed);
    // (Other copies have such lengths too: only a light list says the
    // flashlight is off.)
    let lights = looks_like_light_array_head(&rec);

    // (Every record is looked at and scored: the flashlight is not always the
    // first, and nearby blinking world lamps can also carry 0x4001.)
    let cam_fwd = crate::dlssfg::current_camera_forward();
    let mut best: Option<(f32, usize, [u8; FULL_STRIDE])> =
        flashlight_match_dist_sq(&rec, cam_fwd).map(|d| (d, 0, rec));
    if n_lights > 1 {
        for idx in 1..n_lights {
            let off = (idx * FULL_STRIDE) as u64;
            if !crate::host::read_title((src + off) as *const u8, &mut rec) {
                return None;
            }
            if let Some(dist_sq) = flashlight_match_dist_sq(&rec, cam_fwd)
                && best.as_ref().is_none_or(|(b, ..)| dist_sq < *b)
            {
                best = Some((dist_sq, idx, rec));
            }
        }
    }
    let Some((_, light_idx, mut rec)) = best else {
        if lights {
            note_seen(SEEN_CLUSTER, None);
        }
        return None;
    };
    STATS[S_FOUND].fetch_add(1, Ordering::Relaxed);
    note_seen(SEEN_CLUSTER, Some(seen_in(&rec)));

    let range_scale = f32::from_bits(RANGE_SCALE.load(Ordering::Relaxed));
    let cone_scale = f32::from_bits(CONE_SCALE.load(Ordering::Relaxed));
    if (range_scale - 1.0).abs() <= 1e-4 && (cone_scale - 1.0).abs() <= 1e-4 {
        return None;
    }

    let patch = patch_full_record(&mut rec, range_scale, cone_scale);
    let rec_off = light_idx * FULL_STRIDE;
    let staged = stage_with_patch(list, src, len, rec_off, &rec)?;
    STATS[S_FULL].fetch_add(1, Ordering::Relaxed);

    // Expect the matching 16-byte culling copy right before `src` in CPU
    // memory (`cull_src + cull_len == full_src`). If the culling copy isn't
    // seen in the same frame, only the full record is patched.
    let cull_len = (n_lights * CULL_STRIDE) as u64;
    if let Some(cull_src) = src.checked_sub(cull_len) {
        let pending = PendingCull {
            cull_src,
            cull_len,
            light_idx,
            orig_range: patch.orig_range,
            orig_cos_outer: patch.orig_cos_outer,
            new_range: patch.new_range,
            new_cos_outer: patch.new_cos_outer,
        };
        *PENDING_CULL.lock().unwrap_or_else(|e| e.into_inner()) = Some(pending);
        PENDING_CULL_SRC.store(cull_src, Ordering::Relaxed);
    }

    Some(staged)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds the exact 512-byte flashlight record #00 captured in frame 6240
    /// (HANDOVER-20261212-flashlight.md).
    fn handover_flashlight_full() -> [u8; FULL_STRIDE] {
        const WORDS: [u32; 36] = [
            0xc0409000, 0x3e443000, 0xbfa70f46, 0x5100111e,
            0x78000000, 0x32eabb1c, 0x4001b676, 0xc3004492,
            0xa8da367e, 0x0000bb4e, 0x39243a20, 0x14182417,
            0x000261e6, 0x09fffbff, 0x80000000, 0x00ff2f1c,
            0x00000000, 0x2f1c2f1c, 0x24177c00, 0x04000000,
            0x63cf53d3, 0x423dffff, 0x4574e04c, 0x00007bff,
            0xff0098de, 0x3f800000, 0x0000211e, 0x00ffffff,
            0x3c003c00, 0x4d7a4d7a, 0x38003800, 0x111e5100,
            0x14182417, 0x38631c7e, 0x51015100, 0x00fffff8,
        ];
        let mut rec = [0u8; FULL_STRIDE];
        for (i, &w) in WORDS.iter().enumerate() {
            write_u32(&mut rec, i, w);
        }
        rec
    }

    /// Builds the exact 16-byte flashlight culling record #00 from the handover.
    fn handover_flashlight_cull() -> [u8; CULL_STRIDE] {
        let mut rec = [0u8; CULL_STRIDE];
        write_u32(&mut rec, 0, pack_u16(f32_to_f16(-3.0), f32_to_f16(0.19)));
        write_u32(&mut rec, 1, pack_u16(f32_to_f16(-1.3), 0xD100)); // -40.0
        write_u32(&mut rec, 2, pack_u16(f32_to_f16(-0.888), f32_to_f16(0.207)));
        write_u32(&mut rec, 3, pack_u16(f32_to_f16(-0.404), 0x3A20)); // cos(40°)
        rec
    }

    #[test]
    fn f16_conversions_match_handover_values() {
        assert_eq!(f32_to_f16(40.0), 0x5100);
        assert_eq!(f32_to_f16(-40.0), 0xD100);
        assert_eq!(f16_to_f32(0x5100), 40.0);
        assert_eq!(f16_to_f32(0xD100), -40.0);

        // cos(40°) and sin(40°) from w10.
        assert!((f16_to_f32(0x3A20) - 0.765625).abs() < 1e-6);
        assert_eq!(f32_to_f16(f16_to_f32(0x3A20)), 0x3A20);
        assert_eq!(f32_to_f16(f16_to_f32(0x3924)), 0x3924);

        // spotScale and spotOffset from w07.
        assert_eq!(f32_to_f16(f16_to_f32(0x4492)), 0x4492);
        assert_eq!(f32_to_f16(-3.5), 0xC300);

        // Subnormal f16: 1 / 160² = 3.90625e-5 (400% of 40 m range).
        let inv_160_sq = 1.0_f32 / (160.0 * 160.0);
        let h = f32_to_f16(inv_160_sq);
        assert!(h > 0 && h < 0x0400, "expected subnormal f16, got {h:#06x}");
        let back = f16_to_f32(h);
        assert!((back - inv_160_sq).abs() / inv_160_sq < 0.002);

        // Special values.
        assert_eq!(f32_to_f16(0.0), 0x0000);
        assert_eq!(f32_to_f16(-0.0), 0x8000);
        assert_eq!(f32_to_f16(f32::INFINITY), 0x7C00);
        assert_eq!(f32_to_f16(f32::NEG_INFINITY), 0xFC00);
        assert!(f16_to_f32(f32_to_f16(f32::NAN)).is_nan());
    }

    /// A light-colour record at world position `pos`, pointing along `dir`.
    fn colour(pos: [f32; 3], dir: [f32; 3], intensity: f32) -> [u8; COLOUR_STRIDE as usize] {
        let mut rec = [0u8; COLOUR_STRIDE as usize];
        for i in 0..3 {
            write_u32(&mut rec, i, pos[i].to_bits());
            write_u32(&mut rec, 4 + i, dir[i].to_bits());
        }
        write_u32(&mut rec, 11, intensity.to_bits());
        write_u32(&mut rec, 16, 0x20);
        write_u32(&mut rec, 17, u32::MAX);
        rec
    }

    // Capture flashcap2, frame 6542: the camera, the flashlight's whole
    // record and the two colour records' values.
    const CAMERA: [f32; 3] = [-1166.8068, -1611.7246, 5.714166];
    const TORCH: Seen = Seen { pos: [-1.21, 2.71, -0.89], dir: [-0.2200, 0.8892, -0.4001] };
    const TORCH_WORLD: [f32; 3] = [-1168.012, -1609.017, 4.829];
    const TORCH_DIR: [f32; 3] = [-0.2200, 0.8895, -0.4005];
    const STREET: ([f32; 3], [f32; 3]) = ([-1202.41, -1575.80, 12.28], [0.237, -0.103, -0.966]);

    fn pick(list: &[[u8; COLOUR_STRIDE as usize]], seen: &[Seen]) -> Option<(usize, f32)> {
        flashlight_colour(list.len(), CAMERA, seen, |i| list.get(i).copied())
    }

    #[test]
    fn the_flashlights_colour_is_found_at_any_place_in_the_list() {
        let (torch, street) = (colour(TORCH_WORLD, TORCH_DIR, 481.838), colour(STREET.0, STREET.1, 2308.3));
        assert_eq!(pick(&[torch, street], &[TORCH]), Some((0, 481.838)));
        assert_eq!(pick(&[street, torch], &[TORCH, TORCH]), Some((1, 481.838)));
        assert_eq!(pick(&[street], &[TORCH]), None);
        // Not a light colour: left alone.
        let mut other = torch;
        write_u32(&mut other, 17, 0);
        assert_eq!(pick(&[other], &[TORCH]), None);
    }

    #[test]
    fn a_lamp_pointing_the_opposite_way_is_ignored() {
        let lamp = colour(TORCH_WORLD, TORCH_DIR.map(|d| -d), 900.0);
        assert_eq!(pick(&[lamp], &[TORCH]), None);
        assert_eq!(pick(&[lamp, colour(TORCH_WORLD, TORCH_DIR, 481.838)], &[TORCH]), Some((1, 481.838)));
    }

    #[test]
    fn a_lamp_elsewhere_pointing_the_same_way_is_ignored() {
        for away in [2.0, 8.0, 40.0] {
            let at = [TORCH_WORLD[0] + away, TORCH_WORLD[1], TORCH_WORLD[2]];
            let lamp = colour(at, TORCH_DIR, 900.0);
            assert_eq!(pick(&[lamp], &[TORCH]), None, "{away} m");
            assert_eq!(pick(&[lamp, colour(TORCH_WORLD, TORCH_DIR, 481.838)], &[TORCH]), Some((1, 481.838)));
        }
        // Two near enough: the nearest.
        let beside = colour([TORCH_WORLD[0] + 0.8, TORCH_WORLD[1], TORCH_WORLD[2]], TORCH_DIR, 900.0);
        assert_eq!(pick(&[beside, colour(TORCH_WORLD, TORCH_DIR, 481.838)], &[TORCH]), Some((1, 481.838)));
    }

    #[test]
    fn the_flashlight_turned_off_is_forgotten() {
        let seen = || SEEN.lock().unwrap_or_else(|e| e.into_inner())[SEEN_HERO];
        let torch = handover_flashlight_full();
        let mut lamp = torch;
        write_u32(&mut lamp, 6, pack_u16(unpack_u16(read_u32(&torch, 6)).0, 0x4021));
        let mut list = vec![0u8; 4 * FULL_STRIDE];
        let mut into = vec![0u8; 4 * FULL_STRIDE];
        // On, second in the list.
        list[..FULL_STRIDE].copy_from_slice(&lamp);
        list[FULL_STRIDE..2 * FULL_STRIDE].copy_from_slice(&torch);
        patch_hero_upload(list.as_ptr() as u64, &mut into);
        let on = seen().expect("the flashlight is on");
        assert_eq!(on, seen_in(&torch));
        assert!((on.pos[0] + 3.0088).abs() < 1e-3 && (on.dir[0] + 0.8887).abs() < 1e-3);
        // Off: a lamp stands in its place.
        list[FULL_STRIDE..2 * FULL_STRIDE].copy_from_slice(&lamp);
        patch_hero_upload(list.as_ptr() as u64, &mut into);
        assert_eq!(seen(), None);
        // On, then no light at all.
        list[..FULL_STRIDE].copy_from_slice(&torch);
        patch_hero_upload(list.as_ptr() as u64, &mut into);
        assert!(seen().is_some());
        list.fill(0);
        patch_hero_upload(list.as_ptr() as u64, &mut into);
        assert_eq!(seen(), None);
    }

    #[test]
    fn recognises_flashlight_and_rejects_other_lights() {
        let fl = handover_flashlight_full();
        assert!(is_flashlight_full(&fl));
        assert!(looks_like_light_array_head(&fl));

        // Ordinary spotlight (w06.hi = 0x4121).
        let mut other_spot = fl;
        let (w06_lo, _) = unpack_u16(read_u32(&other_spot, 6));
        write_u32(&mut other_spot, 6, pack_u16(w06_lo, 0x4121));
        assert!(!is_flashlight_full(&other_spot));

        // Point light (w07 == 0).
        let mut point = fl;
        write_u32(&mut point, 7, 0);
        assert!(!is_flashlight_full(&point));

        // Far from camera (pos.len() >= 10).
        let mut far = fl;
        write_u32(&mut far, 0, 15.0_f32.to_bits());
        assert!(!is_flashlight_full(&far));

        // Zeroed buffer.
        assert!(!is_flashlight_full(&[0u8; FULL_STRIDE]));

        // Culling record match / mismatch.
        let cull = handover_flashlight_cull();
        assert!(matches_flashlight_cull(&cull, 40.0, f16_to_f32(0x3A20)));

        // Ordinary light culling record (-12.0 range).
        let mut other_cull = cull;
        let (c1_lo, _) = unpack_u16(read_u32(&other_cull, 1));
        write_u32(&mut other_cull, 1, pack_u16(c1_lo, f32_to_f16(-12.0)));
        assert!(!matches_flashlight_cull(&other_cull, 40.0, f16_to_f32(0x3A20)));
    }

    #[test]
    fn range_patch_updates_full_and_cull_records() {
        let mut rec = handover_flashlight_full();
        let orig_w07 = read_u32(&rec, 7);
        let orig_w10 = read_u32(&rec, 10);

        let res = patch_full_record(&mut rec, 2.5, 1.0);
        assert_eq!(res.orig_range, 40.0);
        assert_eq!(res.new_range, Some(100.0));
        assert_eq!(res.new_cos_outer, None);

        // Cone words must be untouched when cone_scale == 1.0.
        assert_eq!(read_u32(&rec, 7), orig_w07);
        assert_eq!(read_u32(&rec, 10), orig_w10);

        let (inv_r2, r) = unpack_u16(read_u32(&rec, 3));
        assert_eq!(f16_to_f32(r), 100.0);
        assert!((f16_to_f32(inv_r2) - 1.0 / 10000.0).abs() < 1e-6);
        assert_eq!(read_u32(&rec, 31), pack_u16(r, inv_r2));
        assert_eq!(read_u32(&rec, 34), pack_u16(r, r + 1));

        // Culling record: c1.hi = -100.0, c3.hi untouched.
        let mut cull = handover_flashlight_cull();
        let orig_c3 = read_u32(&cull, 3);
        patch_cull_record(&mut cull, res.new_range, res.new_cos_outer);
        let (_, c1_hi) = unpack_u16(read_u32(&cull, 1));
        assert_eq!(f16_to_f32(c1_hi), -100.0);
        assert_eq!(read_u32(&cull, 3), orig_c3);
    }

    #[test]
    fn cone_patch_preserves_inner_ratio_and_clamps_to_80_deg() {
        let orig = handover_flashlight_full();
        let orig_w03 = read_u32(&orig, 3);
        let orig_w31 = read_u32(&orig, 31);
        let orig_w34 = read_u32(&orig, 34);

        // 150% of ~40° -> ~60° outer, ~15° inner.
        let mut rec = orig;
        let res = patch_full_record(&mut rec, 1.0, 1.5);
        assert_eq!(res.new_range, None);
        assert_eq!(read_u32(&rec, 3), orig_w03);
        assert_eq!(read_u32(&rec, 31), orig_w31);
        assert_eq!(read_u32(&rec, 34), orig_w34);

        let (cos_h, sin_h) = unpack_u16(read_u32(&rec, 10));
        let cos_o = f16_to_f32(cos_h);
        let sin_o = f16_to_f32(sin_h);
        assert!((cos_o.acos().to_degrees() - 60.0).abs() < 0.3);
        assert!((sin_o - 60.0_f32.to_radians().sin()).abs() < 0.01);

        let (scale_h, offset_h) = unpack_u16(read_u32(&rec, 7));
        let scale = f16_to_f32(scale_h);
        let offset = f16_to_f32(offset_h);
        // At dot = cos(outer): scale * cos(outer) + offset ≈ 0.
        assert!((scale * cos_o + offset).abs() < 0.02);
        // At dot = cos(inner ≈ 15°): scale * cos(15°) + offset ≈ 1.
        let cos_15 = 15.0_f32.to_radians().cos();
        assert!((scale * cos_15 + offset - 1.0).abs() < 0.03);

        // Culling record: c3.hi = cos(60°), c1.hi untouched.
        let mut cull = handover_flashlight_cull();
        let orig_c1 = read_u32(&cull, 1);
        patch_cull_record(&mut cull, res.new_range, res.new_cos_outer);
        assert_eq!(read_u32(&cull, 1), orig_c1);
        let (_, c3_hi) = unpack_u16(read_u32(&cull, 3));
        assert!((f16_to_f32(c3_hi) - cos_o).abs() < 0.002);

        // Clamping: 300% of 40° must clamp outer angle to at most 80°.
        let mut clamped = orig;
        let res_clamp = patch_full_record(&mut clamped, 1.0, 3.0);
        let cos_clamped = res_clamp.new_cos_outer.unwrap();
        assert!((cos_clamped.acos().to_degrees() - 80.0).abs() < 0.05);
    }

    #[test]
    fn rejects_blinking_world_lamps_sharing_0x4001() {
        let fl = handover_flashlight_full();
        let fl_dir = seen_in(&fl).dir; // [-0.888, +0.207, -0.404]

        // Flashlight matches when camera looks in the same direction.
        assert!(flashlight_match_dist_sq(&fl, Some(fl_dir)).is_some());

        // A blinking world lamp with 0x4001 pointing downward/sideways fails camera-forward alignment.
        let mut world_lamp = fl;
        write_u32(&mut world_lamp, 5, pack_u16(f32_to_f16(0.0), f32_to_f16(0.0)));
        write_u32(&mut world_lamp, 6, pack_u16(f32_to_f16(-1.0), FLASHLIGHT_FLAGS));
        assert!(flashlight_match_dist_sq(&world_lamp, Some([0.0, 1.0, 0.0])).is_none());

        // A world lamp 7 m away fails the tightened 6 m distance cap even if aligned.
        let mut far_lamp = fl;
        write_u32(&mut far_lamp, 0, 7.0_f32.to_bits());
        write_u32(&mut far_lamp, 1, 0.0_f32.to_bits());
        write_u32(&mut far_lamp, 2, 0.0_f32.to_bits());
        assert!(flashlight_match_dist_sq(&far_lamp, Some(fl_dir)).is_none());
    }
}
