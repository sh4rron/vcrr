//! Room for 64 lamps a tile in the lamp-shadow tile sorter (`VCRR_RT_LAMP_LIGHTS=64`, default 16: off).
//!
//! `CS_RTConstantCostShadowsTileClassificationNormalCones` walks a tile's lamps twice. The first walk keeps one
//! half-float per lamp in eight registers, sixteen places; the second reads them back in the same order. Both
//! walks stop at the sixteenth lamp, so a busy tile leaves the rest without a shadow. Its outputs carry the lamp's
//! own index and the tile, never the place in the list, so no other program sees how long the list may be.
//!
//! The rule keeps the program as it is and adds a list of 64 places a thread in group memory beside the sixteen
//! registers: the first walk also writes there, the second takes its value from there, and the two compares
//! against 16 compare against 64.
//!
//! More lamps append more entries to the program's six lists, and the program that follows
//! (`CS_SetRTShadowsIndirectArgs`) makes each counter the size of a dispatch as it stands. So right after each
//! counter's add the rule holds the counter to the list's own room, read from the list's view (`UMin`): every
//! add is followed by its own hold, so the counter ends within the room however the waves interleave, and
//! entries past it are dropped by the view. This file is a scoped source (`build.rs`): only this program takes its digest,
//! and only with the switch on. Off, the translation and its cache key are the base's.
use super::{Bin, Lower, Reg, V};
use crate::gfx10::Operand;

const PROGRAM: u64 = 0x2620_6188_6907_2a85;
/// Places a thread.
const PLACES: u32 = 64;
/// The two `v_cmp_gt_i32 _, 16, count` that end the walks.
const GATES: [usize; 2] = [0x0bb4, 0x255c];
/// `v_add_nc_u32 v84, 1, v52`: the first walk's count, still the place of the value being made.
const WRITE_PLACE: usize = 0x21e0;
/// The first reader of the value made (`v81`), in the same block.
const WRITE_VALUE: usize = 0x21fc;
/// `v_add_nc_u32 v38, 1, v38`: the second walk's count before its step.
const READ_PLACE: usize = 0x26cc;
/// The last select of the second walk, which leaves the value in `v42`.
const READ_VALUE: usize = 0x26d0;

/// Each counter's add, and the first store into the list it counts.
const COUNTED: [(usize, usize); 7] = [
    (0x29b8, 0x2a18),
    (0x2ac0, 0x2af8),
    (0x2b58, 0x2b9c),
    (0x2c54, 0x2c94),
    (0x2cf0, 0x2d3c),
    (0x2da0, 0x2e00),
    (0x2e70, 0x2ed0),
];

/// What the rule needs between its instructions.
#[derive(Default)]
pub(super) struct State {
    list: Option<V>,
    place: Option<V>,
}

fn asked(word: Option<&str>) -> bool {
    word.is_some_and(|v| v.trim() == "64")
}

/// `VCRR_RT_LAMP_LIGHTS=64`. Read once.
pub fn more_lamps() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| asked(std::env::var("VCRR_RT_LAMP_LIGHTS").ok().as_deref()))
}

pub(in crate::emit) fn affected(hash: u64) -> bool {
    hash == PROGRAM && more_lamps()
}

/// The operand of the instruction at `offset` as the rule reads it: 64 for the 16 of the two gates.
fn widened(on: bool, offset: usize, op: Operand) -> Operand {
    // Inline integer n is code 128 + n.
    match op {
        Operand::Const(code) if on && code == 128 + 16 && GATES.contains(&offset) => Operand::Const(128 + 64),
        other => other,
    }
}

pub(super) fn operand(offset: usize, op: Operand) -> Operand {
    widened(affected(crate::emit::by_hash::current_hash()), offset, op)
}

impl Lower<'_> {
    /// The rule's two writes and reads, after the instruction `(b, i)` was lowered as the base has it.
    pub(super) fn lamp_list_after(&mut self, b: usize, i: usize) -> Result<(), super::Why> {
        if !affected(crate::emit::by_hash::current_hash()) {
            return Ok(());
        }
        let inst = &self.x.p.blocks[b].insts[i];
        match inst.machine.offset {
            WRITE_PLACE => {
                let count = inst.read(Reg::V(52)).ok_or("the lamp list's count")?;
                self.lamps.place = Some(self.i32_of(count)?);
            }
            WRITE_VALUE => {
                let value = self.vgprs(inst, &Operand::Vector { reg: 81, dwords: 1 }, 1)?[0];
                let place = self.lamps.place.take().ok_or("the lamp list's place")?;
                let at = self.lamp_place(place)?;
                let guard = self.guard(b, i)?;
                let c = self.cur;
                // The place is this thread's alone: a lane that was off keeps what is there.
                let value = match guard {
                    Some(g) => {
                        let old = self.s.m.load(c, at);
                        self.s.m.select(c, g, value, old)
                    }
                    None => value,
                };
                self.s.m.store(c, at, value);
            }
            READ_PLACE => {
                let count = inst.read(Reg::V(38)).ok_or("the lamp list's count")?;
                self.lamps.place = Some(self.i32_of(count)?);
            }
            READ_VALUE => {
                let place = self.lamps.place.take().ok_or("the lamp list's place")?;
                let at = self.lamp_place(place)?;
                let guard = self.guard(b, i)?;
                let value = self.s.m.load(self.cur, at);
                self.write(inst, Reg::V(42), value, guard);
            }
            _ => {}
        }
        Ok(())
    }

    /// After the counter's add at `offset` (its raw view `counter`, at `coords`): the counter is held to the
    /// room of the list it counts, in entries of one dword. Four entries are left free for the bytes a view
    /// may begin before its list.
    pub(super) fn lamp_list_bound(&mut self, offset: usize, counter: V, coords: [V; 3]) -> Result<(), super::Why> {
        if !affected(crate::emit::by_hash::current_hash()) {
            return Ok(());
        }
        let Some(&(_, store)) = COUNTED.iter().find(|&&(add, _)| add == offset) else {
            return Ok(());
        };
        let p = self.x.p;
        let site = p
            .blocks
            .iter()
            .enumerate()
            .find_map(|(b, block)| Some((b, block.insts.iter().position(|i| i.machine.offset == store)?)))
            .ok_or("the lamp list's store")?;
        let list = self.descriptors.get(&(site, false)).copied().ok_or("the lamp list's buffer")?;
        let list = self.handle(site, list, false, (11 | 0x1000, 0))?;
        let c = self.cur;
        let i32t = self.s.t.i32;
        let dims = self.s.m.named_struct("dx.types.Dimensions", vec![i32t; 4]);
        let undef = self.s.m.undef(i32t);
        let size = self.s.op(c, "getDimensions", crate::emit::bitcode::Attr::ReadOnly, dims, 72, &[list, undef]);
        let bytes = self.s.m.extract(c, size, 0);
        let (two, spare) = (self.s.m.i32(2), self.s.m.i32(4));
        let entries = self.s.m.bin(c, Bin::LShr, bytes, two);
        // At least the four left free, so that the difference cannot wrap.
        let kept = self.s.op(c, "binary.i32", crate::emit::bitcode::Attr::ReadNone, i32t, 39, &[entries, spare]);
        let room = self.s.m.bin(c, Bin::Sub, kept, spare);
        // UMin is atomic operation 6.
        self.buffer_atomic(6, counter, coords, &[room]);
        Ok(())
    }

    /// The group-memory dword of this thread's place `place`.
    fn lamp_place(&mut self, place: V) -> Result<V, super::Why> {
        let threads: u32 = self.s.threads.ok_or("a lamp list outside compute")?.iter().product();
        if threads * PLACES > 4096 {
            return Err("a thread group too large for the lamp list");
        }
        let list = match self.lamps.list {
            Some(list) => list,
            None => {
                let array = self.s.m.array(threads * PLACES, self.s.t.i32);
                let list = self.s.m.global("lamps", array, 3);
                self.lamps.list = Some(list);
                list
            }
        };
        let (c, e, i32t) = (self.cur, self.s.entry, self.s.t.i32);
        let thread = self.s.op(e, "flattenedThreadIdInGroup.i32", crate::emit::bitcode::Attr::ReadNone, i32t, 96, &[]);
        let (places, last) = (self.s.m.i32(PLACES), self.s.m.i32(PLACES - 1));
        let first = self.s.m.bin(c, Bin::Mul, thread, places);
        let within = self.s.m.bin(c, Bin::And, place, last);
        let index = self.s.m.bin(c, Bin::Add, first, within);
        Ok(self.s.m.element(c, list, index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_word_64_turns_it_on_and_only_the_two_gates_widen() {
        assert!(asked(Some("64")));
        assert!(!asked(Some("16")) && !asked(Some("1")) && !asked(None));
        let (sixteen, wide) = (Operand::Const(144), Operand::Const(192));
        assert_eq!(widened(true, GATES[0], sixteen), wide);
        assert_eq!(widened(true, GATES[1], sixteen), wide);
        assert_eq!(widened(false, GATES[0], sixteen), sixteen);
        assert_eq!(widened(true, WRITE_PLACE, sixteen), sixteen);
        assert_eq!(widened(true, GATES[0], Operand::Const(143)), Operand::Const(143));
    }
}
