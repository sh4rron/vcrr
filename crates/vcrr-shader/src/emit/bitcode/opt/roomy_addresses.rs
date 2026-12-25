//! The addresses of raw buffer loads, with one limit for each base they are counted from.
//!
//! The lowering limits an address twice, `min(min(x + k, R) + shift, R)` with
//! [`REACH`] (just under 2^31) as `R`, once for each load. A material's fields are many loads of
//! one element, so a third of the integer work of such a program was limits. Two numbers of at
//! most `R` add up to less than 2^32 with 64 KiB to spare, and no view shows more than `R` bytes:
//! `min(x, R) + shift + k` reads the same bytes, and nothing where the other read nothing. The
//! first two terms are then the same for every field, and the card's load adds the last by itself.

use super::super::{Attr, Bin, Inst, Module, Op, V, bin_flags};
use super::{FOLD, REUSE};
use crate::emit::shader::CONSTANTS_REACH as REACH;

/// The furthest a field may lie from its element's start. A constant that is more, or negative,
/// stays under the limit with its base.
const FIELD: u64 = 0x1000;

/// How far back a value's greatest size is looked for.
const DEPTH: u32 = 6;

impl Module {
    /// `v` without a limit of at least [`REACH`] round it.
    fn past_limit(&self, v: V) -> (V, bool) {
        match self.op_of_v(v).and_then(|op| self.binary_i32_args(op, 40)) {
            Some((x, k)) if self.int_k(k).is_some_and(|(_, k)| k >= REACH) => (x, true),
            Some((k, x)) if self.int_k(k).is_some_and(|(_, k)| k >= REACH) => (x, true),
            _ => (v, false),
        }
    }

    /// `v` as something and a field's offset.
    fn past_field(&self, v: V) -> (V, u64) {
        if let Some(&Op::Bin(Bin::Add, a, b, _)) = self.op_of_v(v) {
            for (x, k) in [(a, b), (b, a)] {
                if let Some((32, k)) = self.int_k(k)
                    && k < FIELD
                    && self.int_k(x).is_none()
                {
                    return (x, k);
                }
            }
        }
        (v, 0)
    }

    /// `(base, whether it needs a limit, shift, field)` of an address the lowering limited: a shift
    /// is at most [`REACH`], and so is a base without a limit (the lowering says that no such sum
    /// wraps only where it knows that).
    fn limited_address(&self, v: V) -> Option<(V, bool, Option<V>, u64)> {
        let (mut v, mut limited, mut field) = (v, false, 0);
        for _ in 0..3 {
            let (x, was) = self.past_limit(v);
            let (x, k) = self.past_field(x);
            (v, limited, field) = (x, limited | was, field + k);
        }
        let under = |v: V| self.unsigned_max(v, 32, DEPTH) <= REACH;
        if let Some(&Op::Bin(Bin::Add, a, b, flags)) = self.op_of_v(v) {
            for (base, shift) in [(a, b), (b, a)] {
                let (x, was) = self.past_limit(base);
                if (was || limited && flags & bin_flags::OBO_NUW != 0) && under(shift) {
                    let (x, k) = self.past_field(x);
                    let limit = was && !under(x);
                    return (self.int_k(x).is_none() && field + k < FIELD).then_some((x, limit, Some(shift), field + k));
                }
            }
        }
        (limited && self.int_k(v).is_none() && field < FIELD).then_some((v, !under(v), None, field))
    }

    /// See the module's head. Whether anything changed.
    pub(crate) fn roomy_addresses(&mut self) -> bool {
        let mut plan = Vec::new();
        for (b, block) in self.blocks.iter().enumerate() {
            for (at, &i) in block.body.iter().enumerate() {
                if let Op::Call(f, args) = &self.insts[i as usize].op
                    && self.funcs[*f as usize].name.starts_with("dx.op.rawBufferLoad.")
                    && args.len() > 3
                    && let Some(address) = self.limited_address(args[2])
                {
                    plan.push((b, at, i, address));
                }
            }
        }
        if plan.is_empty() {
            return false;
        }
        let int = self.int(32);
        let ty = self.func_ty(int, vec![int, int, int]);
        let V::Func(binary) = self.function("dx.op.binary.i32", ty, Some(Attr::ReadNone), false) else { return false };
        let (min, reach) = (self.i32(40), self.i32(REACH as u32));
        let mut before: Vec<(usize, usize, Vec<u32>)> = Vec::with_capacity(plan.len());
        for (b, at, load, (base, limit, shift, field)) in plan {
            let mut new = Vec::new();
            let mut push = |m: &mut Self, op: Op| {
                let id = m.insts.len() as u32;
                m.insts.push(Inst { ty: int, op });
                new.push(id);
                V::Inst(id)
            };
            let mut address = base;
            if limit {
                address = push(self, Op::Call(binary, vec![min, base, reach]));
            }
            if let Some(shift) = shift {
                address = push(self, Op::Bin(Bin::Add, address, shift, bin_flags::OBO_NUW));
            }
            if field != 0 {
                let field = self.i32(field as u32);
                address = push(self, Op::Bin(Bin::Add, address, field, bin_flags::OBO_NUW));
            }
            let Op::Call(_, args) = &mut self.insts[load as usize].op else { unreachable!() };
            args[2] = address;
            before.push((b, at, new));
        }
        // From the last place to the first, so that the places before stay right.
        for (b, at, new) in before.into_iter().rev() {
            self.blocks[b].body.splice(at..at, new);
        }
        while self.merge(REUSE | FOLD, &mut None) {}
        self.drop_dead();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{Cast, Term};
    use super::*;
    use crate::emit::shader::Shader;

    /// A load as the lowering has it: `min(min(base + field, R) + shift, R)`.
    fn load(s: &mut Shader, handle: V, base: V, field: u32, shift: V) -> V {
        let b = s.entry;
        let min = |s: &mut Shader, x: V| {
            let r = s.m.i32(REACH as u32);
            s.op(b, "binary.i32", Attr::ReadNone, s.t.i32, 40, &[x, r])
        };
        let k = s.m.i32(field);
        let x = s.m.bin(b, Bin::Add, base, k);
        let x = min(s, x);
        let x = s.m.bin(b, Bin::Add, x, shift);
        let x = min(s, x);
        let ret = s.m.named_struct("dx.types.ResRet.i32", vec![s.t.i32; 5]);
        let (none, one, four) = (s.m.undef(s.t.i32), s.m.i8(1), s.m.i32(4));
        s.op(b, "rawBufferLoad.i32", Attr::ReadOnly, ret, 139, &[handle, x, none, one, four])
    }

    fn word(s: &mut Shader, row: u32) -> V {
        let (b, h, r) = (s.entry, s.root_cbv_handle(0), s.m.i32(row));
        let load = s.op(b, "cbufferLoadLegacy.i32", Attr::ReadOnly, s.t.cbuf_ret, 59, &[h, r]);
        s.m.extract(b, load, 0)
    }

    fn output(s: &mut Shader, load: V) {
        let word = s.m.extract(s.entry, load, 0);
        let v = s.m.cast(s.entry, Cast::Bitcast, word, s.t.f32);
        let (zero, col) = (s.m.i32(0), s.m.i8(0));
        s.op(s.entry, "storeOutput.f32", Attr::NoUnwind, s.t.void, 5, &[zero, zero, col, v]);
    }

    fn limits(s: &Shader) -> usize {
        let body = s.m.blocks.iter().flat_map(|b| &b.body);
        body.filter(|&&i| s.m.binary_i32_args(&s.m.insts[i as usize].op, 40).is_some()).count()
    }

    /// A raw view of the heap, a base and a shift of at most twelve bytes or a limited one.
    fn parts(s: &mut Shader) -> (V, V, V) {
        let b = s.entry;
        let (slot, base, word) = (word(s, 0), word(s, 1), word(s, 2));
        let no = s.m.bool(false);
        let h = s.op(b, "createHandleFromHeap", Attr::ReadNone, s.t.handle, 218, &[slot, no, no]);
        let handle = s.annotate(b, h, 11, 0);
        let (k27, k12, k4, zero, r) = (s.m.i32(27), s.m.i32(12), s.m.i32(4), s.m.i32(0), s.m.i32(REACH as u32));
        let near = s.m.bin(b, Bin::LShr, word, k27);
        let near = s.m.bin(b, Bin::And, near, k12);
        let far = s.m.bin(b, Bin::Shl, word, k4);
        let far = s.op(b, "binary.i32", Attr::ReadNone, s.t.i32, 40, &[far, r]);
        let in_heap = s.m.cmp(b, crate::emit::bitcode::pred::SLT, word, zero);
        (handle, base, s.m.select(b, in_heap, far, near))
    }

    fn done(s: &mut Shader) -> bool {
        s.m.terminate(s.entry, Term::Ret);
        let changed = s.m.roomy_addresses();
        s.m.verify().expect("a sound module");
        changed
    }

    #[test]
    fn the_fields_of_one_element_share_one_limit() {
        let mut s = Shader::new(false);
        let (handle, base, shift) = parts(&mut s);
        for field in [16, 20, 24, 0] {
            let l = load(&mut s, handle, base, field, shift);
            output(&mut s, l);
        }
        assert_eq!(limits(&s), 13, "three for each load, one of them put there by the load itself, and the shift's");
        assert!(done(&mut s));
        assert_eq!(limits(&s), 2, "the base's and the shift's");
        let body = &s.m.blocks[0].body;
        let mut fields: Vec<Option<u64>> = Vec::new();
        for &i in body {
            if let Op::Call(f, args) = &s.m.insts[i as usize].op
                && s.m.funcs[*f as usize].name.starts_with("dx.op.rawBufferLoad.")
            {
                let (_, k) = s.m.past_field(args[2]);
                fields.push(Some(k));
            }
        }
        assert_eq!(fields, [Some(16), Some(20), Some(24), Some(0)]);
    }

    #[test]
    fn a_sum_known_not_to_wrap_needs_no_limit() {
        let mut s = Shader::new(false);
        let (handle, base, shift) = parts(&mut s);
        let b = s.entry;
        let near = s.m.i32(0xffff);
        let near = s.m.bin(b, Bin::And, base, near);
        let (none, one, four, r) = (s.m.undef(s.t.i32), s.m.i8(1), s.m.i32(4), s.m.i32(REACH as u32));
        let ret = s.m.named_struct("dx.types.ResRet.i32", vec![s.t.i32; 5]);
        for (field, flags) in [(8, bin_flags::OBO_NUW), (12, bin_flags::OBO_NUW)] {
            let x = s.m.bin_flags(b, Bin::Add, near, shift, flags);
            let k = s.m.i32(field);
            let x = s.m.bin(b, Bin::Add, x, k);
            let x = s.op(b, "binary.i32", Attr::ReadNone, s.t.i32, 40, &[x, r]);
            let l = s.op(b, "rawBufferLoad.i32", Attr::ReadOnly, ret, 139, &[handle, x, none, one, four]);
            output(&mut s, l);
        }
        let before = limits(&s);
        assert!(done(&mut s));
        assert_eq!((before > 1, limits(&s)), (true, 1), "the shift's own");
    }

    #[test]
    fn an_offset_below_the_base_stays_under_the_limit() {
        // `x - 16` of a small `x` lies past every view, and `x` alone does not.
        let mut s = Shader::new(false);
        let (handle, base, shift) = parts(&mut s);
        let l = load(&mut s, handle, base, 16u32.wrapping_neg(), shift);
        output(&mut s, l);
        done(&mut s);
        let whole = s.m.blocks[0].body.iter().any(|&i| match s.m.binary_i32_args(&s.m.insts[i as usize].op, 40) {
            Some((x, _)) => matches!(s.m.op_of_v(x), Some(&Op::Bin(Bin::Add, _, k, _)) if s.m.int_k(k) == Some((32, 0xffff_fff0))),
            None => false,
        });
        assert!(whole, "the limit is round the sum");
    }
}
