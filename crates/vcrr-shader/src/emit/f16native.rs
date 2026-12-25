//! `VCRR_F16_NATIVE=1` (off unset): the console's 16-bit float results narrowed from the f32
//! the lowering computes them in by a shorter sequence that gives the same bits as the
//! emulation (`Lower::f16_emulated`) for every input (GPL-3.0-or-later)
//! (`emit/f16native.rs`, GPL-3.0-or-later), its live mode only.
//!
//! What it saves: the emulation's path for results below the smallest normal half (a variable
//! shift with a sticky bit and a tie test, about twenty operations) becomes one exact scaling
//! (the exponent field moved up by 24), a `Round_ne`/`Round_z` to an integer and an `fptoui`.
//! Only operations whose results D3D fixes exactly are used, so the bits cannot differ by card:
//! the host's own half conversion is not (D3D lets it round toward zero where the console rounds
//! to nearest even). A switch of the translation (`crate::SWITCHES`): its shaders are translated
//! again once when it changes.

/// Whether the bit-exact short f32->f16 narrowing form is emitted (default ON; `VCRR_F16_NATIVE=0` disables).
pub(crate) fn live() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("VCRR_F16_NATIVE")
            .is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"))
    })
}

/// Both forms on the bits, as the lowering emits them (for the tests).
#[cfg(test)]
mod model {
    pub fn emulated(x: u32, rtz: bool) -> u32 {
        let sign = (x >> 16) & 0x8000;
        let a = x & 0x7FFF_FFFF;
        let rebased = a.wrapping_sub(0x3800_0000);
        let normal = if rtz {
            rebased >> 13
        } else {
            let lsb = (rebased >> 13) & 1;
            rebased.wrapping_add(0xFFF).wrapping_add(lsb) >> 13
        };
        let (inf, big) = (0x7C00, if rtz { 0x7BFF } else { 0x7C00 });
        let normal = if normal >= inf { big } else { normal };
        let normal = if a == 0x7F80_0000 { inf } else { normal };
        let e = a >> 23;
        let s = 126u32.wrapping_sub(e).min(31);
        let mant = if e == 0 { 0 } else { (a & 0x7F_FFFF) | 0x80_0000 };
        let q = mant.wrapping_shr(s);
        let den = if rtz {
            q
        } else {
            let s1 = s.wrapping_sub(1);
            let half = mant.wrapping_shr(s1) & 1;
            let rest = u32::from(mant & 1u32.wrapping_shl(s1).wrapping_sub(1) != 0);
            q.wrapping_add(half & (rest | (q & 1)))
        };
        let r = if a < 0x3880_0000 { den } else { normal };
        let r = if a > 0x7F80_0000 { ((a >> 13) & 0x3FF) | 0x7E00 } else { r };
        r | sign
    }

    pub fn short(x: u32, rtz: bool) -> u32 {
        let sign = (x >> 16) & 0x8000;
        let a = x & 0x7FFF_FFFF;
        let rebased = a.wrapping_sub(0x3800_0000);
        let normal = if rtz {
            rebased >> 13
        } else {
            let lsb = (rebased >> 13) & 1;
            rebased.wrapping_add(0xFFF).wrapping_add(lsb) >> 13
        };
        let over = normal >= 0x7C00;
        let normal = if rtz {
            let big = if over { 0x7BFF } else { normal };
            if a == 0x7F80_0000 { 0x7C00 } else { big }
        } else if over {
            0x7C00
        } else {
            normal
        };
        let f = f32::from_bits(a.wrapping_add(0x0C00_0000));
        let f = if rtz { f.trunc() } else { f.round_ties_even() };
        let den = f as u32;
        let r = if a < 0x3880_0000 { den } else { normal };
        let r = if a > 0x7F80_0000 { ((a >> 13) & 0x3FF) | 0x7E00 } else { r };
        r | sign
    }
}

#[cfg(test)]
mod tests {
    use super::model::{emulated, short};

    #[test]
    fn the_short_form_gives_the_emulations_bits() {
        // Every f32 below the smallest normal half and around it (the part that differs), then a
        // spread over all of them, both signs, both roundings.
        let below = (0..0x3900_0000u32).step_by(7919);
        let around = (0x387F_0000..0x3881_0000u32).step_by(3);
        let spread = (0..=u32::MAX).step_by(65_537);
        let specials = [0x7F80_0000, 0x7F80_0001, 0x7FC0_0000, 0x477F_E000, 0x477F_F000, 0x4780_0000, 0x3380_0000, 0x3380_0001];
        for x in below.chain(around).chain(spread).chain(specials) {
            for x in [x, x | 0x8000_0000] {
                for rtz in [false, true] {
                    assert_eq!(short(x, rtz), emulated(x, rtz), "{x:#010x} rtz={rtz}");
                }
            }
        }
    }

    /// The f32 of half `h`, exactly, built in f64 (independent of both forms).
    fn widen(h: u32) -> u32 {
        let sign = (h & 0x8000) << 16;
        let e = (h >> 10) & 0x1F;
        let m = h & 0x3FF;
        if e == 0x1F {
            return sign | 0x7F80_0000 | m << 13;
        }
        let v = if e == 0 {
            f64::from(m) * 2f64.powi(-24)
        } else {
            f64::from(m + 1024) * 2f64.powi(e as i32 - 25)
        };
        (v as f32).to_bits() | sign
    }

    /// IEEE binary16 of the f32 `x`, from its exact value in f64: to nearest
    /// even, or toward zero (`rtz`: an overflow gives the largest half). As the
    /// console narrows: an f32 denormal reads as zero; a NaN keeps the top of
    /// its payload, quieted.
    fn ieee(x: u32, rtz: bool) -> u32 {
        let sign = (x >> 16) & 0x8000;
        let a = x & 0x7FFF_FFFF;
        if a > 0x7F80_0000 {
            return sign | 0x7E00 | ((a >> 13) & 0x3FF);
        }
        if a == 0x7F80_0000 {
            return sign | 0x7C00;
        }
        if a < 0x80_0000 {
            return sign;
        }
        sign | ieee_magnitude(f64::from(f32::from_bits(a)), rtz)
    }

    /// The binary16 bits of a finite `v >= 0` (no sign), rounded once from `v`.
    fn ieee_magnitude(v: f64, rtz: bool) -> u32 {
        if v.is_infinite() {
            return 0x7C00;
        }
        let round = |q: f64| if rtz { q.trunc() } else { q.round_ties_even() };
        if v < 2f64.powi(-14) {
            return round(v * 2f64.powi(24)) as u32;
        }
        let mut e = v.log2().floor() as i32;
        // (log2 of a value just under a power of two may round up)
        if 2f64.powi(e) > v {
            e -= 1;
        }
        let mut m = round(v / 2f64.powi(e - 10)) as u32;
        if m == 2048 {
            m = 1024;
            e += 1;
        }
        if e > 15 {
            return if rtz { 0x7BFF } else { 0x7C00 };
        }
        ((e + 15) as u32) << 10 | (m - 1024)
    }

    /// Every half, widened, narrows back to itself in both forms; NaNs as the console's.
    #[test]
    fn every_half_round_trips_in_both_forms() {
        for h in 0..=0xFFFFu32 {
            let x = widen(h);
            let nan = (h & 0x7FFF) > 0x7C00;
            let want = if nan { (h & 0x8000) | 0x7E00 | (h & 0x3FF) } else { h };
            for rtz in [false, true] {
                assert_eq!(ieee(x, rtz), want, "reference h={h:#06x} rtz={rtz}");
                assert_eq!(emulated(x, rtz), want, "emulation h={h:#06x} rtz={rtz}");
                assert_eq!(short(x, rtz), want, "short h={h:#06x} rtz={rtz}");
            }
        }
    }

    /// A fixed sample of f32 bit patterns: every top 19 bits (sign, exponent,
    /// top 10 mantissa bits) with the low 13 bits at the rounding edges and
    /// two pseudo-random values.
    fn sample() -> impl Iterator<Item = u32> {
        const LOW: [u32; 12] = [0, 1, 0x7FF, 0x800, 0x801, 0xFFE, 0xFFF, 0x1000, 0x1001, 0x17FF, 0x1800, 0x1FFF];
        let mut seed = 0x9E37_79B9u32;
        (0..1u32 << 19).flat_map(move |hi| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = seed >> 19;
            LOW.iter().copied().chain([r, r ^ 0x1555]).map(move |lo| hi << 13 | lo)
        })
    }

    /// The emulation is IEEE (to nearest even and toward zero) and the short
    /// form is the emulation, bit for bit, on the sample.
    #[test]
    fn sampled_f32_short_form_is_the_emulation_is_ieee() {
        for x in sample() {
            for rtz in [false, true] {
                let e = emulated(x, rtz);
                assert_eq!(e, ieee(x, rtz), "emulation vs IEEE x={x:#010x} rtz={rtz}");
                assert_eq!(short(x, rtz), e, "short vs emulation x={x:#010x} rtz={rtz}");
            }
        }
    }
}
