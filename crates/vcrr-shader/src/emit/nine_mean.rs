//! The mean of nine values in the two shadow-atlas denoise programs (`VCRR_SHADOW_NINE_MEAN`, default off), and
//! the own-tile reads of the packed one (`VCRR_SHADOW_OWN_TILE`, default off).
//!
//! What the translation shows (the programs' text, stage two of each): a lane whose cell value is above 10 and
//! whose class is 0 adds its own value and the values of eight lanes at distances of two (the eight exchange reads),
//! and the next instructions take the square root of that sum, scale it by 63, add a half, shift it left by two and
//! put the class below. The values are means of 0..1, so the sum goes up to 9 and its root to 3: the scaled byte
//! reaches 189, and shifted by two it has ten bits where the atlas has eight. A lane that does not take stage two
//! has its own value in the same register, so the scale must be made on the sum before the two meet, at the
//! eighth add, never at the root.
//!
//! Each program has its entry by its hash and the machine offset of that eighth add (and of the clamp that makes
//! the column two to the right, for the own-tile rule). The tables below are the only place that names them; a
//! hash without an entry is left as the translation has it. Both switches are off: the programs then keep their
//! translation and their cache keys. This file is a scoped source (`build.rs`): only the two programs take its
//! digest, and only with a switch on.
use super::{Bin, Lower};

/// The programs of the rule.
#[allow(dead_code)]
pub(super) const PROGRAMS: [u64; 2] = [0xb1eb_5db3_61c1_0621, 0xc078_2359_1d4c_66c0];

/// Per program: the machine offset of the eighth add of stage two (`v_add_f32 v5, v11, v0`, the one just before
/// the lanes' exec mask is restored and the square root is taken).
const LAST_ADD: &[(u64, usize)] = &[(0xb1eb_5db3_61c1_0621, 0x2418), (0xc078_2359_1d4c_66c0, 0x23e0)];

/// Per program: the machine offset of the clamp (`v_med3_i32 v8, v8, 0, 7`) that bounds the column two to the right
/// of the lane, which three of the eight reads share. Only the packed program, whose tiles are four columns wide.
const COLUMN_PLUS_TWO: &[(u64, usize)] = &[(0xc078_2359_1d4c_66c0, 0x2268)];

fn flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// `VCRR_SHADOW_NINE_MEAN=1`: the sum of the nine values is divided by nine before the root. Read once.
pub fn nine_mean() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| flag("VCRR_SHADOW_NINE_MEAN"))
}

/// `VCRR_SHADOW_OWN_TILE=1`: the column two to the right stays in the lane's own tile. Read once.
pub fn own_tile() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| flag("VCRR_SHADOW_OWN_TILE"))
}

fn listed(table: &[(u64, usize)], hash: u64) -> bool {
    table.iter().any(|&(h, _)| h == hash)
}

/// Which of the rule's parts apply to `hash` now: bit 0 the mean, bit 1 the own tile. Part of the program's key.
pub(in crate::emit) fn parts(hash: u64) -> u64 {
    u64::from(nine_mean() && listed(LAST_ADD, hash)) | u64::from(own_tile() && listed(COLUMN_PLUS_TWO, hash)) << 1
}

pub(in crate::emit) fn affected(hash: u64) -> bool {
    parts(hash) != 0
}

/// The factor the result of the instruction at `offset` of program `hash` is scaled by, if it is that program's
/// eighth add and the mean is on.
fn mean_factor(table: &[(u64, usize)], on: bool, hash: u64, offset: usize) -> Option<f32> {
    (on && table.iter().any(|&(h, at)| h == hash && at == offset)).then_some(1.0 / 9.0)
}

impl Lower<'_> {
    /// The upper bound of the clamp at `offset` of program `hash`, held to the last column of the lane's own
    /// four-column tile when it is the listed clamp and `VCRR_SHADOW_OWN_TILE` is on: `x | 3`, where `x` is the
    /// clamped value `x_plus_two` less its two. Any other instruction keeps `high`.
    pub(super) fn own_tile_bound(&mut self, hash: u64, offset: usize, x_plus_two: super::V, high: super::V) -> super::V {
        if !(own_tile() && COLUMN_PLUS_TWO.iter().any(|&(h, at)| h == hash && at == offset)) {
            return high;
        }
        let c = self.cur;
        let minus_two = self.s.m.i32((-2i32) as u32);
        let x = self.s.m.bin(c, Bin::Add, x_plus_two, minus_two);
        let three = self.s.m.i32(3);
        let last = self.s.m.bin(c, Bin::Or, x, three);
        let i32t = self.s.t.i32;
        // IMin 38.
        self.s.op(c, "binary.i32", super::Attr::ReadNone, i32t, 38, &[high, last])
    }

    /// The eighth add of stage two, scaled to the mean of the nine.
    pub(super) fn nine_mean_scaled(&mut self, hash: u64, offset: usize, f: super::V) -> super::V {
        match mean_factor(LAST_ADD, nine_mean(), hash, offset) {
            Some(k) => {
                let k = self.s.m.f32(k.to_bits());
                self.s.m.bin(self.cur, Bin::Mul, f, k)
            }
            None => f,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_listed_add_of_the_listed_program_is_scaled_and_only_with_the_switch() {
        let table = [(PROGRAMS[0], 0x2400), (PROGRAMS[1], 0x23e0)];
        assert_eq!(mean_factor(&table, true, PROGRAMS[1], 0x23e0), Some(1.0 / 9.0));
        assert_eq!(mean_factor(&table, false, PROGRAMS[1], 0x23e0), None, "switch off");
        assert_eq!(mean_factor(&table, true, PROGRAMS[1], 0x23dc), None, "another instruction");
        assert_eq!(mean_factor(&table, true, 0x1234, 0x23e0), None, "another program");
        assert!(listed(&table, PROGRAMS[0]) && !listed(&table, 0x1234));
    }

    #[test]
    fn the_listed_offsets_are_the_eighth_add_and_the_column_clamp_of_the_printed_programs() {
        use crate::gfx10;
        // The words printed at those offsets: `v_add_f32 v5, v11, v0` (both programs) and, in the packed one,
        // `v_med3_i32 v8, v8, 0, 7`.
        let name = |words: &[u32]| {
            let bytes: Vec<u8> = words.iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
            gfx10::decode(&bytes).unwrap()[0].name().map(str::to_owned)
        };
        assert_eq!(name(&[0x060A_010B]).as_deref(), Some("v_add_f32"));
        assert_eq!(name(&[0xD558_0008, 0x021D_0108]).as_deref(), Some("v_med3_i32"));
        assert_eq!(LAST_ADD.len(), PROGRAMS.len());
        assert!(LAST_ADD.iter().all(|&(h, _)| PROGRAMS.contains(&h)));
        assert!(COLUMN_PLUS_TWO.iter().all(|&(h, _)| PROGRAMS.contains(&h)));
    }

    #[test]
    fn nine_values_of_a_unit_mean_reach_a_byte_only_when_divided() {
        // 9 values of 1.0: the sum's root scaled by 63 is 189 + 0.5, shifted by two it is above a byte; the mean's is 63.
        let sum = 9.0f32;
        assert!((63.0 * sum.sqrt() + 0.5) as u32 > 63 && ((63.0 * sum.sqrt() + 0.5) as u32) << 2 > 255);
        let mean = sum * (1.0 / 9.0);
        assert!(((63.0 * mean.sqrt() + 0.5) as u32) << 2 <= 255);
    }
}
