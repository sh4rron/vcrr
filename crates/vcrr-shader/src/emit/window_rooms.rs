//! Shared room lighting for detailed interiors and distant window volumes.
//! Runs with night lighting (`VCRR_NIGHT_LIGHTING`, which the start plan sends unless the player switched the
//! row off). Without it the programs keep the base's translation and its cache keys.
//! Keep the shader's own per-channel lighting, glass, time fade and texture detail.
//! A program its hooks do not fit (it is refused with them, or left with no clean form) is
//! translated once more without them (`or_plain`, `plain_if_unclean`): night lighting then
//! costs that program's lit windows, never the program.
use super::super::shader::USER_WINDOW_NIGHT;
use super::{Bin, Cast, Lower, Reg, RootType, V, Why, pred};
use crate::ShaderError;

// These layouts belong to the exact Series X pixel programs below. Each
// anchor describes the in-plane UV correction, negative camera origin and raw surface position
// as (instruction offset, vector register) pairs in world X, Y, Z order.
struct Interior {
    rgb: [usize; 3],
    anchors: [[(usize, u8); 3]; 3],
}

// Single-layer interiors (including Chariot) carry position in attr5.
// attr7 in this variant is a basis vector used by the UV correction.
const SINGLE: Interior = Interior {
    rgb: [0x3b64, 0x3b50, 0x3b94],
    anchors: [
        [(0x166c, 77), (0x2d8, 56), (0x290, 54)],
        [(0x1674, 84), (0x2dc, 57), (0x294, 55)],
        [(0x167c, 86), (0x2e0, 58), (0x298, 47)],
    ],
};
const STANDARD: Interior = Interior {
    rgb: [0x48bc, 0x486c, 0x48cc],
    anchors: [
        [(0x1824, 110), (0x1410, 80), (0x300, 17)],
        [(0x182c, 109), (0x140c, 81), (0x304, 18)],
        [(0x1834, 112), (0x1404, 82), (0x308, 76)],
    ],
};
const PXM: Interior = Interior {
    rgb: [0x5874, 0x5848, 0x58ac],
    anchors: [
        [(0x26d8, 110), (0x22c0, 56), (0x1fc, 11)],
        [(0x26ec, 113), (0x22bc, 57), (0x1a8, 12)],
        [(0x26f4, 115), (0x22b4, 58), (0x224, 51)],
    ],
};

#[derive(Clone, Copy)]
enum Pass {
    Detail(&'static Interior),
    Distant([(usize, u8); 3]),
}

pub(super) const WINDOW_CULL: u64 = 0xa1f6_cdf8_8749_60a9;

/// `VCRR_NIGHT_LIGHTING=1`: lit rooms and street lamps at night. Off unset, read once.
pub fn night_lighting() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("VCRR_NIGHT_LIGHTING")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
    })
}

fn window_pass(hash: u64) -> Option<Pass> {
    match hash {
        0x2dee_c721_a63f_e8a5 => Some(Pass::Detail(&SINGLE)),
        0x7bde_fdfd_e461_f6e3 => Some(Pass::Detail(&STANDARD)),
        0xee41_ebc3_eb3f_bbdc => Some(Pass::Detail(&PXM)),
        0x8174_9e9d_e9a4_8b7b => Some(Pass::Distant([(0x13c, 16), (0x144, 15), (0x174, 19)])),
        0x5661_fc67_ffee_fd94 => Some(Pass::Distant([(0x130, 4), (0x138, 2), (0x164, 2)])),
        _ => None,
    }
}

pub(in crate::emit) fn affected(hash: u64) -> bool {
    night_lighting() && (hash == WINDOW_CULL || window_pass(hash).is_some())
}

thread_local! {
    /// See [`with_hooks_off`].
    static HOOKS_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set while [`or_plain`] runs a whole translation, which it does not take a second time.
    static WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    /// A test's made-up layout: the program translated on this thread is hooked with it, whatever
    /// its hash and the environment.
    static MADE_UP: std::cell::Cell<Option<Pass>> = const { std::cell::Cell::new(None) };
    /// A finish fault a test leaves behind the tries of a hooked program ([`left_fault`]).
    static LEFT_FAULT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    /// Why the last program of this thread was translated without its hooks ([`note`]).
    static REASON: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with the window hooks that read anchors not applied (the program is lowered as the
/// console wrote it): the fall-back of a window program its hooks do not fit ([`or_plain`],
/// [`plain_if_unclean`]).
pub(in crate::emit) fn with_hooks_off<R>(f: impl FnOnce() -> R) -> R {
    crate::with_translation_setting(&HOOKS_OFF, true, f)
}

#[cfg(test)]
fn made_up() -> Option<Pass> {
    MADE_UP.get()
}

#[cfg(not(test))]
fn made_up() -> Option<Pass> {
    None
}

/// The layout the program being translated on this thread is hooked with now, if it is.
fn pass_now() -> Option<Pass> {
    if HOOKS_OFF.get() {
        return None;
    }
    if let Some(pass) = made_up() {
        return Some(pass);
    }
    if !night_lighting() {
        return None;
    }
    window_pass(super::super::by_hash::current_hash())
}

/// Whether the program with this hash is translated with hooks that read anchors now: the hooks
/// that can be refused. (The cull program's one hook is a product with a constant in
/// `Lower::write_f`: it reads no anchor, cannot be refused, and is not left out by
/// [`with_hooks_off`].)
fn hooked(hash: u64) -> bool {
    !HOOKS_OFF.get() && (made_up().is_some() || (night_lighting() && window_pass(hash).is_some()))
}

/// Says that a program is translated without its window hooks, and why: once per program and
/// process.
fn note(hash: u64, why: &str) {
    static SAID: std::sync::Mutex<std::collections::BTreeSet<u64>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    #[cfg(test)]
    REASON.set(Some(why.to_owned()));
    let first = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(hash);
    if first {
        tracing::warn!("NIGHT-LIGHTING {hash:016x}: {why}; translated without the window hooks");
    }
}

/// [`crate::emit::translate_built`], which asks here first, with itself as `whole`: `None` for
/// every program but a hooked window program, and for the translation this function runs.
/// For a hooked window program `whole` runs here. Translated, its result is returned as it is:
/// the program went once through `translate_built` as it would have without this function.
/// Refused, the whole translation runs once more without the hooks, and what that gives
/// stands, a refusal too: night lighting costs that program's lit windows, not the program.
///
/// It is the whole translation that is tried again, not one form of it: a form refused with
/// the hooks may be followed by one that takes them, and that program keeps its lit windows.
///
/// The result stays in the cache under the key of the hooked program ([`affected`] is asked
/// before a program is translated). That is never a wrong picture: the same program, translator
/// and switches fall back the same way every time, and any change to this file gives the
/// program a new key.
pub(in crate::emit) fn or_plain<T>(
    hash: impl FnOnce() -> u64,
    whole: impl Fn() -> Result<T, ShaderError>,
) -> Option<Result<T, ShaderError>> {
    // (asked before the hash, which is taken of the whole container)
    let asked = made_up().is_some() || night_lighting();
    if WHOLE.get() || !asked {
        return None;
    }
    let hash = hash();
    if !hooked(hash) {
        return None;
    }
    let first = crate::with_translation_setting(&WHOLE, true, &whole);
    if first.is_ok() {
        return Some(first);
    }
    let plain = crate::with_translation_setting(&WHOLE, true, || with_hooks_off(&whole));
    if let (Err(refusal), Ok(_)) = (&first, &plain) {
        note(hash, &refusal.to_string());
    }
    Some(plain)
}

/// The finish fault the tries of a program left behind, taken.
#[cfg(not(test))]
fn left_fault() -> Option<String> {
    super::super::shader::take_finish_fault()
}

/// The finish fault the tries of a program left behind, taken. (Nothing notes one under tests,
/// which check a module after every pass and panic: a test leaves its own.)
#[cfg(test)]
fn left_fault() -> Option<String> {
    super::super::shader::take_finish_fault().or_else(|| LEFT_FAULT.take().map(str::to_owned))
}

/// [`crate::emit::emit`], after its tries with fewer passes: a hooked window program that still
/// has a finish fault (no clean form) goes through the same tries once more without its hooks,
/// and what they give stands. With no fault left, or for any other program, nothing runs here
/// and `result` is not touched.
pub(in crate::emit) fn plain_if_unclean<T>(
    hash: u64,
    result: &mut Result<T, ShaderError>,
    once: impl Fn() -> Result<T, ShaderError>,
) {
    if !hooked(hash) {
        return;
    }
    let Some(fault) = left_fault() else { return };
    note(hash, &fault);
    *result = with_hooks_off(|| {
        let mut plain = once();
        for off in super::super::FALLBACK_OFF {
            let Some(fault) = super::super::shader::take_finish_fault() else { break };
            tracing::info!(
                "SHADER-FALLBACK {hash:016x}: {fault}; translated again with passes {off:#x} off"
            );
            plain = crate::with_translation_setting(&super::super::shader::PASSES_OFF, off, &once);
        }
        plain
    });
}

impl Lower<'_> {
    fn window_cell(&mut self, p: V, scale: f32) -> V {
        let scale = self.s.m.f32(scale.to_bits());
        let scaled = self.s.m.bin(self.cur, Bin::Mul, p, scale);
        let floor = self.unary(27, scaled);
        self.s.m.cast(self.cur, Cast::FpToSi, floor, self.s.t.i32)
    }

    fn window_mix(&mut self, key: V, value: V, stride: u32) -> V {
        let stride = self.s.m.i32(stride);
        let part = self.s.m.bin(self.cur, Bin::Mul, value, stride);
        self.s.m.bin(self.cur, Bin::Add, key, part)
    }

    fn window_noise(&mut self, key: V, salt: u32) -> V {
        let bias = self.s.m.i32(salt);
        let v = self.window_mix(bias, key, 747796405);
        let n = self.s.m.i32(16);
        let q = self.s.m.bin(self.cur, Bin::LShr, v, n);
        let v = self.s.m.bin(self.cur, Bin::Xor, v, q);
        let m = self.s.m.i32(277803737);
        self.s.m.bin(self.cur, Bin::Mul, v, m)
    }

    fn window_below(&mut self, noise: V, fraction: f64) -> V {
        let limit = self.s.m.i32((fraction * 4294967296.0) as u32);
        self.s.m.cmp(self.cur, pred::IULT, noise, limit)
    }

    fn window_pick(&mut self, condition: V, a: f32, b: f32) -> V {
        let a = self.s.m.f32(a.to_bits());
        let b = self.s.m.f32(b.to_bits());
        self.s.m.select(self.cur, condition, a, b)
    }

    pub(super) fn window_emission(&mut self, f: V, offset: usize) -> Result<V, Why> {
        let Some(pass) = pass_now() else { return Ok(f) };
        // Both distant programs have a palette path and an inline colour path.
        // Intercept the RGB products before their own distance and fog attenuation.
        let ch = match pass {
            Pass::Detail(layout) => layout.rgb.iter().position(|&at| at == offset),
            Pass::Distant(_) => match offset {
                0x6f0 | 0x718 => Some(0),
                0x6f4 | 0x71c => Some(1),
                0x6f8 | 0x720 => Some(2),
                _ => None,
            },
        };
        let Some(ch) = ch else { return Ok(f) };
        let state = self.host_word(RootType::Other(USER_WINDOW_NIGHT), 0, 0);
        // Keep SSA values in their defining block, including on the two
        // alternative distant colour paths.
        let gains = match self.window_gains {
            Some((block, gains)) if block == self.cur => gains,
            _ => {
                let center = self.window_center(pass)?;
                let mask = self.s.m.i32(0x1ffff);
                let night = self.s.m.bin(self.cur, Bin::And, state, mask);
                let shift = self.s.m.i32(17);
                let upper = self.s.m.bin(self.cur, Bin::LShr, state, shift);
                let mask = self.s.m.i32(0x7f);
                let percent = self.s.m.bin(self.cur, Bin::And, upper, mask);
                let gains = self.emit_window_gains(center, night, percent);
                self.window_gains = Some((self.cur, gains));
                gains
            }
        };
        match pass {
            Pass::Detail(_) => Ok(self.s.m.bin(self.cur, Bin::Mul, f, gains[ch])),
            Pass::Distant(_) => {
                let shift = self.s.m.i32(24);
                let fade = self.s.m.bin(self.cur, Bin::LShr, state, shift);
                let fade = self.s.m.cast(self.cur, Cast::UiToFp, fade, self.s.t.f32);
                let unit = self.s.m.f32((1.0f32 / 255.0).to_bits());
                let weight = self.s.m.bin(self.cur, Bin::Mul, fade, unit);
                // A palette entry describes colour, not occupancy. Forcing
                // entry 41 on here creates solid columns only in the far pass.
                let delta = self.s.m.bin(self.cur, Bin::Sub, gains[ch], f);
                let change = self.s.m.bin(self.cur, Bin::Mul, delta, weight);
                Ok(self.s.m.bin(self.cur, Bin::Add, f, change))
            }
        }
    }

    fn window_center(&mut self, pass: Pass) -> Result<[V; 3], Why> {
        let mut center = [self.s.m.f32(0); 3];
        let program = self.x.p;
        let instruction = |at| {
            program
                .blocks
                .iter()
                .flat_map(|b| &b.insts)
                .find(|i| i.machine.offset == at)
                .ok_or("missing window instruction")
        };
        match pass {
            Pass::Distant(coords) => {
                // In the vertex programs the volume starts at O and extends
                // along -U and -V. The depth estimate uses -(O + (U+V)/2).
                // Reflect it about O to get O - (U+V)/2, before screen-size
                // expansion, camera transforms or the per-vertex corner choice.
                for (k, (at, reg)) in coords.into_iter().enumerate() {
                    let inst = instruction(at)?;
                    let neg = inst.write(Reg::V(reg)).ok_or("missing projected window")?;
                    let origin = inst
                        .read(Reg::V(20 + k as u8))
                        .ok_or("missing window corner")?;
                    let origin = self.float_of(origin)?;
                    let neg = self.float_of(neg)?;
                    let delta = self.s.m.bin(self.cur, Bin::Add, origin, neg);
                    center[k] = self.s.m.bin(self.cur, Bin::Add, origin, delta);
                }
            }
            Pass::Detail(layout) => {
                // Use the surface position and the in-plane UV correction.
                // Exclude the view vector introduced by refraction and the
                // offset behind the glass used for interior parallax.
                for (k, [(at, reg), (origin, scalar), (attr, attr_reg)]) in
                    layout.anchors.into_iter().enumerate()
                {
                    let cam = instruction(origin)?
                        .read(Reg::S(scalar))
                        .ok_or("missing window origin")?;
                    let relative = instruction(attr)?
                        .write(Reg::V(attr_reg))
                        .ok_or("missing window position")?;
                    let uv = instruction(at)?
                        .write(Reg::V(reg))
                        .ok_or("missing window UV offset")?;
                    let cam = self.float_of(cam)?;
                    let relative = self.float_of(relative)?;
                    let uv = self.float_of(uv)?;
                    let surface = self.s.m.bin(self.cur, Bin::Sub, relative, cam);
                    center[k] = self.s.m.bin(self.cur, Bin::Add, surface, uv);
                }
            }
        }
        Ok(center)
    }

    // Use the same horizontal room anchor in both interior and distant
    // passes. A stairwell spans floors and never changes tenants at midnight.
    // Palette indices alone cannot distinguish it from neighbouring rooms.
    fn stairwell(&mut self, x: V, y: V) -> V {
        // Six-metre bays centred on X multiples of six. The measured pairs
        // (-424.25, -784.25) / (-426.5, -785.75) land in one bay, and
        // the two shafts around (-600, 82) and (-600, 92) stay separate.
        let half = self.s.m.f32(3.0_f32.to_bits());
        let x = self.s.m.bin(self.cur, Bin::Add, x, half);
        let x = self.window_cell(x, 1.0 / 6.0);
        let y = self.window_cell(y, 1.0 / 6.0);
        let key = self.window_mix(x, y, 0x27d4_eb2d);
        // Keep a small fraction of other vertical stacks on for shared
        // areas. Only the measured shafts have explicit assignments.
        let sample = self.window_noise(key, 0x5c12_9a73);
        let mut fixed = self.window_below(sample, 0.012);
        for (i, j) in [(-71_i32, -131_i32), (-100, 13), (-100, 15)] {
            let bay = self
                .s
                .m
                .i32((i as u32).wrapping_add((j as u32).wrapping_mul(0x27d4_eb2d)));
            let hit = self.s.m.cmp(self.cur, pred::EQ, key, bay);
            fixed = self.s.m.bin(self.cur, Bin::Or, fixed, hit);
        }
        fixed
    }

    fn emit_window_gains(&mut self, center: [V; 3], night: V, percent: V) -> [V; 3] {
        let [x, y, z] = center;
        // Use the room-box location for a stable facade palette. Neighbouring
        // boxes share a base colour but can have different lamps and brightness.
        let bx = self.window_cell(x, 1.0 / 120.0);
        let by = self.window_cell(y, 1.0 / 184.0);
        let block = self.window_mix(bx, by, 0x85eb_ca6b);
        let profile = self.window_noise(block, 6157);
        // Thresholds approximate facade families. Keep the two office palettes
        // distinct from the warm, neutral and cool residential sections.
        let cool = self.window_below(profile, 0.29);
        let neutral = self.window_below(profile, 0.47);
        let ice = self.window_below(profile, 0.13);
        let teal = self.window_below(profile, 0.22);
        let gold = self.window_below(profile, 0.635);
        let glass_office = self.s.m.bin(self.cur, Bin::Xor, ice, teal);
        let warm_office = self.s.m.bin(self.cur, Bin::Xor, neutral, gold);
        let office = self.s.m.bin(self.cur, Bin::Or, glass_office, warm_office);

        let cx = self.window_cell(x, 1.0 / 10.0);
        let cy = self.window_cell(y, 1.0 / 10.0);
        // The two meshes can disagree on the sill height by several tenths
        // of a metre. Keep the 3.30 m storeys centered in matching bands
        // instead of letting the old 3.57 m pitch drift through each row.
        let datum = self.s.m.f32(0.30_f32.to_bits());
        let height = self.s.m.bin(self.cur, Bin::Sub, z, datum);
        let cz = self.window_cell(height, 1.0 / 3.30);
        let column = self.window_mix(cx, cy, 0x27d4_eb2d);
        let room = self.window_mix(column, cz, 0x1656_67b1);
        // Stratify each vertical stack into eight equal probability bands.
        // An odd stride visits each band once. This keeps whole stacks from
        // going dark at the default without requiring lists or history buffers.
        let group_mask = self.s.m.i32(!7u32);
        let group = self.s.m.bin(self.cur, Bin::And, cz, group_mask);
        let share = self.window_noise(column, 0xea83_931b);
        let share = self.window_below(share, 0.68);
        let row = self.s.m.bin(self.cur, Bin::And, office, share);
        let key = self.s.m.select(self.cur, row, block, column);
        let stack = self.window_mix(key, group, 0x1656_67b1);
        let nightly = self.window_mix(stack, night, 0x9e37_79b9);
        let seed = self.window_noise(nightly, 0xac56_4b05);
        let rank = self.window_mix(seed, cz, 0x6000_0000);
        let band_mask = self.s.m.i32(0xe000_0000);
        let band = self.s.m.bin(self.cur, Bin::And, rank, band_mask);

        // Independent room jitter inside the band. The slider changes only
        // the cutoff, so raising it never extinguishes or recolours a room.
        let nightly_room = self.window_mix(room, night, 0x9e37_79b9);
        let jitter = self.window_noise(nightly_room, 0x75b3_26a1);
        let tail_mask = self.s.m.i32(0x1fff_ffff);
        let tail = self.s.m.bin(self.cur, Bin::And, jitter, tail_mask);
        let rank = self.s.m.bin(self.cur, Bin::Or, band, tail);
        let shift = self.s.m.i32(8);
        let score = self.s.m.bin(self.cur, Bin::LShr, rank, shift);
        let unit = self.s.m.i32(167_773); // ceil(2^24 / 100), inclusive at 100%
        let limit = self.s.m.bin(self.cur, Bin::Mul, percent, unit);
        let active = self.s.m.cmp(self.cur, pred::IULT, score, limit);

        // Separate fixed lamp colour (high bits) and power (lower bits)
        // from the date. Give offices more uniform lighting along a row.
        let lamp = self.window_noise(room, 0xd1b5_4a35);
        let varied = self.window_below(lamp, 0.245);
        let occasional = self.window_below(lamp, 0.105);
        let exception = self.s.m.select(self.cur, cool, occasional, varied);
        let accent = self.window_below(lamp, 0.046);
        let violet = self.window_below(lamp, 0.012);
        let shift = self.s.m.i32(12);
        let power = self.s.m.bin(self.cur, Bin::Shl, lamp, shift);
        let dim = self.window_below(power, 0.38);
        let subdued = self.window_below(power, 0.79);
        let normal = self.window_pick(dim, 0.20, 0.51);
        let high = self.s.m.f32(1.0_f32.to_bits());
        let home_power = self.s.m.select(self.cur, subdued, normal, high);
        let office_power = self.window_pick(dim, 0.50, 0.96);
        let scale = self.s.m.select(self.cur, office, office_power, home_power);
        let zero = self.s.m.f32(0);
        let scale = self.s.m.select(self.cur, active, scale, zero);
        let fixed = self.stairwell(x, y);
        std::array::from_fn(|ch| {
            let base = self.window_pick(neutral, [0.98, 0.96, 0.93][ch], [1.0, 0.60, 0.255][ch]);
            let blue = self.s.m.f32([0.43_f32, 0.85, 1.0][ch].to_bits());
            let primary = self.s.m.select(self.cur, cool, blue, base);
            let variant = self.window_pick(neutral, [1.0, 0.79, 0.53][ch], [0.90, 0.97, 1.0][ch]);
            let colour = self.s.m.select(self.cur, exception, variant, primary);
            let tint = self.window_pick(violet, [0.91, 0.065, 1.0][ch], [0.105, 0.98, 0.77][ch]);
            let home = self.s.m.select(self.cur, accent, tint, colour);
            let work =
                self.window_pick(glass_office, [0.70, 1.18, 1.06][ch], [1.0, 0.61, 0.24][ch]);
            let colour = self.s.m.select(self.cur, office, work, home);
            let room = self.s.m.bin(self.cur, Bin::Mul, colour, scale);
            let shaft = self.s.m.f32([0.76_f32, 0.93, 0.93][ch].to_bits());
            self.s.m.select(self.cur, fixed, shaft, room)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Interior, LEFT_FAULT, MADE_UP, Pass, REASON, USER_WINDOW_NIGHT};
    use crate::emit::HostShader;
    use crate::native::{
        ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
    };
    use crate::{ShaderError, ir};

    const S_ENDPGM: u32 = 0xBF81_0000;
    const S_NOP: u32 = 0xBF80_0000;
    /// The byte offset of the first made-up colour product: the first of the offsets
    /// `Lower::write_f` hands to the hooks, so the made-up program is as long as that.
    const SITE: usize = 0x6f0;
    /// The made-up layout of [`windows`], the same for the three axes: 0x1c writes the UV
    /// correction to v6, 0x14 reads the camera origin from s16, 0x18 writes the surface position
    /// to v5; the three colour products sit at [`SITE`].
    const ROOMS: Interior = Interior {
        rgb: [SITE, SITE + 4, SITE + 8],
        anchors: [[(0x1c, 6), (0x14, 16), (0x18, 5)]; 3],
    };
    /// The same with its UV anchor past the end of the program: no instruction is there.
    const ROOMS_MISSING_AN_ANCHOR: Interior = Interior {
        rgb: [SITE, SITE + 4, SITE + 8],
        anchors: [[(0x4000, 6), (0x14, 16), (0x18, 5)]; 3],
    };
    const FITTING: Pass = Pass::Detail(&ROOMS);
    const MISSING: Pass = Pass::Detail(&ROOMS_MISSING_AN_ANCHOR);

    const fn sop1(op: u32, sdst: u32, src0: u32) -> u32 {
        0xBE80_0000 | sdst << 16 | op << 8 | src0
    }

    const fn vop2(op: u32, vdst: u32, src0: u32, vsrc1: u32) -> u32 {
        op << 25 | vdst << 17 | vsrc1 << 9 | src0
    }

    /// `v_mov_b32 v<vdst>, v<vsrc>`
    const fn v_mov(vdst: u32, vsrc: u32) -> u32 {
        0x7E00_0000 | vdst << 17 | 0x01 << 9 | (256 + vsrc)
    }

    const fn store_dword(vdata: u32, offset: u32) -> [u32; 2] {
        [0x38 << 26 | 0x1C << 18 | offset, 0x80 << 24 | 2 << 16 | vdata << 8]
    }

    // (`setup`, `store_dword` and `native` are those of `lower`'s `wave64_early_out_tests`)
    fn setup() -> Vec<u32> {
        let mut words = vec![sop1(0x03, 5, 0x80)];
        words.extend([0x3D << 26 | 0x02 << 18 | 8 << 6 | 4 >> 1, 125 << 25]);
        words.push(0x7E00_0000 | 2 << 17 | 0x01 << 9 | 256);
        words
    }

    fn native(words: Vec<u32>) -> NativeProgram {
        NativeProgram {
            stage: HwStage::Cs,
            wave64: true,
            vgprs: 8,
            layout: vec![
                RootParam {
                    root: RootType::Constants,
                    table_offset_dwords: 0,
                    sgprs: 4,
                    base_register: 0,
                    user_data: 0,
                    slot: 0,
                },
                RootParam {
                    root: RootType::Table,
                    table_offset_dwords: 0,
                    sgprs: 1,
                    base_register: 0,
                    user_data: 4,
                    slot: 1,
                },
            ],
            used: vec![UsedResource {
                kind: ResourceType::Uav,
                root: RootType::Table,
                table_offset_dwords: 0,
                lower_bound: 0,
                stride: 0,
                dwords: 4,
                user_data: 4,
                slot: 1,
            }],
            io: StageIo::Cs(ComputeIo {
                rsrc2: 5 << 1,
                threads: [64, 1, 1],
            }),
            code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
        }
    }

    /// A made-up compute program with the anchors of [`ROOMS`] after `setup` and, at [`SITE`],
    /// three colour products (v3, v4, v7 = v0 * v2), which are summed and stored.
    fn windows() -> NativeProgram {
        let mut words = setup();
        // 0x10: s_mov_b32 s16, 1; 0x14: v_mov_b32 v4, s16
        words.extend([sop1(0x03, 16, 129), 0x7E00_0000 | 4 << 17 | 0x01 << 9 | 16]);
        // 0x18: v_mov_b32 v5, v0; 0x1c: v_mov_b32 v6, v0
        words.extend([v_mov(5, 0), v_mov(6, 0)]);
        words.resize(SITE / 4, S_NOP);
        // v_mul_f32 at 0x6f0, 0x6f4, 0x6f8
        words.extend([vop2(8, 3, 256, 2), vop2(8, 4, 256, 2), vop2(8, 7, 256, 2)]);
        // v_add_f32 v3, v3, v4; v_add_f32 v3, v3, v7
        words.extend([vop2(3, 3, 256 + 3, 4), vop2(3, 3, 256 + 3, 7)]);
        words.extend(store_dword(3, 0));
        words.push(S_ENDPGM);
        native(words)
    }

    /// The program translated with `layout` as its window layout (none: as the console wrote
    /// it), and why it was translated without its hooks, if it was.
    fn translated(native: &NativeProgram, layout: Option<Pass>) -> (HostShader, Option<String>) {
        let p = ir::build(&native.code, native.wave64, native.vgprs).expect("ir::build");
        let c = crate::dxbc::Container {
            digest: [0; 16],
            version: (0, 0),
            size: 0,
            parts: Vec::new(),
            raw: &[],
        };
        let wave32 = super::super::TEST_HOST_WAVE32.replace(Some(false));
        let wave = super::super::TEST_HOST_WAVE.replace(Some(64));
        REASON.set(None);
        let before = MADE_UP.replace(layout);
        let shader = crate::emit::translate_built(&c, native, &p);
        MADE_UP.set(before);
        super::super::TEST_HOST_WAVE.set(wave);
        super::super::TEST_HOST_WAVE32.set(wave32);
        (shader.expect("a made-up window program"), REASON.take())
    }

    fn reads_the_night_word(shader: &HostShader) -> bool {
        shader.user_data.iter().any(|u| u.root == RootType::Other(USER_WINDOW_NIGHT))
    }

    fn refusal(what: &'static str) -> ShaderError {
        ShaderError::Unsupported { offset: 4, what }
    }

    #[test]
    fn the_hooks_are_off_inside_the_fall_back_and_on_again_after_it() {
        MADE_UP.set(Some(FITTING));
        assert!(super::pass_now().is_some());
        assert!(super::hooked(0));
        super::with_hooks_off(|| {
            assert!(super::pass_now().is_none());
            assert!(!super::hooked(0));
        });
        assert!(super::pass_now().is_some());
        assert!(super::hooked(0));
        MADE_UP.set(None);
        // (hash 0 is no window program's, whatever the environment asks)
        assert!(super::pass_now().is_none());
        assert!(!super::hooked(0));
    }

    #[test]
    fn a_hooked_program_refused_as_a_whole_is_translated_once_more_without_its_hooks() {
        let tries = std::cell::Cell::new(0);
        let whole = || {
            tries.set(tries.get() + 1);
            // (the translation this runs is not taken a second time)
            assert!(super::or_plain(|| 0, || Ok(())).is_none());
            if super::pass_now().is_some() {
                Err(refusal("missing window instruction"))
            } else {
                Ok("plain")
            }
        };
        // no hooks: not taken here at all, the caller goes on as it always did
        REASON.set(None);
        assert!(super::or_plain(|| 0, &whole).is_none());
        assert_eq!(tries.replace(0), 0);
        // hooks that do not fit: a second whole translation without them, and the reason is said
        MADE_UP.set(Some(FITTING));
        assert_eq!(super::or_plain(|| 0, &whole), Some(Ok("plain")));
        MADE_UP.set(None);
        assert_eq!(tries.replace(0), 2);
        assert_eq!(
            REASON.take().as_deref(),
            Some("GFX10 code at 0x4: missing window instruction is not supported")
        );
    }

    #[test]
    fn a_hooked_program_that_translates_is_returned_as_it_is_and_one_refused_twice_stays_refused() {
        let tries = std::cell::Cell::new(0);
        let fits = || -> Result<&'static str, ShaderError> {
            tries.set(tries.get() + 1);
            Ok(if super::pass_now().is_some() { "lit" } else { "plain" })
        };
        let refused = || -> Result<&'static str, ShaderError> {
            tries.set(tries.get() + 1);
            Err(refusal(if super::pass_now().is_some() { "with hooks" } else { "without hooks" }))
        };
        REASON.set(None);
        MADE_UP.set(Some(FITTING));
        assert_eq!(super::or_plain(|| 0, &fits), Some(Ok("lit")));
        assert_eq!(tries.replace(0), 1, "the hooks fit: one translation");
        assert_eq!(super::or_plain(|| 0, &refused), Some(Err(refusal("without hooks"))));
        MADE_UP.set(None);
        assert_eq!(tries.replace(0), 2);
        assert_eq!(REASON.take(), None, "refused either way: night lighting is not the reason");
    }

    #[test]
    fn a_fault_left_sends_a_hooked_program_through_its_tries_without_hooks_and_no_other() {
        let once = || -> Result<&'static str, ShaderError> {
            Ok(if super::pass_now().is_some() { "lit" } else { "plain" })
        };
        // no hooks: the fault is not taken here
        REASON.set(None);
        LEFT_FAULT.set(Some("a made-up fault"));
        let mut result = once();
        super::plain_if_unclean(0, &mut result, &once);
        assert_eq!(result, Ok("plain"));
        assert_eq!(LEFT_FAULT.take(), Some("a made-up fault"));
        assert_eq!(REASON.take(), None);
        // hooks and no fault left: the result is not touched
        MADE_UP.set(Some(FITTING));
        let mut result = once();
        super::plain_if_unclean(0, &mut result, &once);
        assert_eq!(result, Ok("lit"));
        assert_eq!(REASON.take(), None);
        // hooks and a fault left: once more without them
        LEFT_FAULT.set(Some("a made-up fault"));
        super::plain_if_unclean(0, &mut result, &once);
        MADE_UP.set(None);
        assert_eq!(result, Ok("plain"));
        assert_eq!(LEFT_FAULT.take(), None);
        assert_eq!(REASON.take().as_deref(), Some("a made-up fault"));
    }

    #[test]
    fn a_fitting_window_layout_lights_the_program_and_reads_the_night_word() {
        let program = windows();
        let (plain, why) = translated(&program, None);
        assert_eq!(why, None);
        assert!(!reads_the_night_word(&plain));
        let (lit, why) = translated(&program, Some(FITTING));
        assert_eq!(why, None, "the hooks fit: nothing falls back");
        assert!(reads_the_night_word(&lit));
        assert_ne!(lit.dxil, plain.dxil);
        // and without a layout it is the console's program again
        assert_eq!(translated(&program, None).0, plain);
    }

    #[test]
    fn a_window_program_with_a_missing_anchor_is_translated_as_the_console_wrote_it() {
        let program = windows();
        let (plain, _) = translated(&program, None);
        let (fallen, why) = translated(&program, Some(MISSING));
        assert_eq!(fallen, plain);
        let why = why.expect("the fall-back is said");
        assert!(why.contains("missing window instruction"), "{why}");
    }

    #[test]
    fn a_window_program_left_with_a_finish_fault_is_translated_as_the_console_wrote_it() {
        let program = windows();
        let (plain, _) = translated(&program, None);
        LEFT_FAULT.set(Some("a made-up fault"));
        let (fallen, why) = translated(&program, Some(FITTING));
        assert_eq!(LEFT_FAULT.take(), None, "the fault was taken");
        assert_eq!(fallen, plain);
        assert_eq!(why.as_deref(), Some("a made-up fault"));
    }
}
