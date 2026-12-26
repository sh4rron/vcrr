//! Raw buffer loads, as rows of the element that begin on sixteen bytes.
//!
//! A material's or an instance's fields are read one by one, or four from any dword on. An NVIDIA
//! card takes up to sixteen bytes with one load, but only from an address the program says is a
//! multiple of that size: a load of four dwords that names an alignment of 4 is run as four loads
//! (RTX 4060 Laptop, one address a thread: 5.8 ms for 128 dwords in loads of four, 1.1 ms with
//! an alignment of 16, 4.3 ms dword by dword).
//!
//! [`Module::roomy_addresses`] has left every such address as an element's start and a field's
//! constant. Where the element's start is known to lie on sixteen (or eight) bytes, each of its
//! rows that is read is read once, by the first load that touches it: from the row's start with
//! that alignment, or as one dword where no more is asked for.
//!
//! Where it is not (elements of 100 bytes, or a place a constant gives), and enough is read, the
//! rows of memory the fields lie in are read, and each dword is picked from the four places it
//! can have there ([`Module::turn_field_rows`]).
//!
//! What a view adds to every address (the bytes it begins before the console's) is in the way of
//! that for a view of single dwords. A structured view of rows adds nothing, and the lowering says
//! so (`emit::costly::whole_rows`).
//!
//! A load only takes the place of one that is certain to run after it (later in its block, or in a
//! block it is on every way to), so nothing is read that was not read before but for the rest of a
//! row, and a view of the heap answers a dword past its end with nought by itself.

use super::super::{Bin, Inst, Module, Op, V, bin_flags, pred, TypeDef};
use super::Tree;
use crate::det::HashMap;
use std::collections::BTreeSet;

/// The furthest a field may lie from its element's start (as in [`super::roomy_addresses`]).
const FIELD: u64 = 0x1000;

/// How far back an element's start is looked at.
const DEPTH: u32 = 6;

/// The dwords read of one row (or half row), and by which loads.
struct Row {
    /// Where its load goes: block, place in it, and the load that stands there.
    block: usize,
    at: usize,
    load: u32,
    /// What the buffers held there: a load of another state reads its own.
    state: usize,
    /// The dwords asked for, by their place in the row.
    dwords: u8,
    /// The loads that ask, each with its field's first dword counted from the row's.
    of: Vec<(u32, i32)>,
}

/// How a row is read: its first dword, mask and alignment.
fn shape(dwords: u8) -> (u32, u32, u32) {
    let (first, last) = (dwords.trailing_zeros(), 7 - dwords.leading_zeros());
    match (first, last) {
        (a, b) if a == b => (a, 1, 4),
        (0, 1) | (2, 3) => (first, 3, 8),
        // (Three dwords cost two loads, four cost one.)
        _ => (0, 15, 16),
    }
}

/// The dwords read of an element that begins anywhere, from the rows of memory they lie in.
struct Turned {
    block: usize,
    at: usize,
    load: u32,
    state: usize,
    base: V,
    /// Dwords asked for, counted from the element's start.
    dwords: BTreeSet<u32>,
    /// The loads that ask, each with its first dword.
    of: Vec<(u32, u32)>,
}

/// The rows of sixteen bytes, counted from the one the element begins in, that dword `k` of the
/// element can lie in: one where it is the first of four, else two.
fn rows_of(k: u32) -> std::ops::RangeInclusive<u32> {
    k / 4..=(k + 3) / 4
}

impl Turned {
    /// Leaves out the dwords that cost as much here as by themselves (each asks for a row no
    /// other does), and then what lies together and saves less than two loads. Whether anything
    /// is left.
    fn trim(&mut self) -> bool {
        loop {
            let mut asked: HashMap<u32, u32> = HashMap::default();
            for r in self.dwords.iter().flat_map(|&k| rows_of(k)) {
                *asked.entry(r).or_default() += 1;
            }
            let Some(&k) = self.dwords.iter().find(|&&k| rows_of(k).any(|r| asked[&r] == 1)) else { break };
            self.dwords.remove(&k);
        }
        let mut together: Vec<(Vec<u32>, u32, u32)> = Vec::new();
        for &k in &self.dwords {
            let (from, to) = rows_of(k).into_inner();
            match together.last_mut() {
                Some((dwords, _, last)) if from <= *last => {
                    dwords.push(k);
                    *last = to;
                }
                _ => together.push((vec![k], from, to)),
            }
        }
        self.dwords = together.into_iter().filter(|(d, from, to)| d.len() as u32 >= to - from + 3).flat_map(|(d, ..)| d).collect();
        !self.dwords.is_empty()
    }
}

impl Module {
    /// Whether `handle` is a view taken from the heap: those answer a dword past their end with nought.
    fn is_heap_view(&self, handle: V) -> bool {
        self.call_args(handle, "dx.op.annotateHandle")
            .and_then(|a| a.get(1).copied())
            .is_some_and(|h| self.call_args(h, "dx.op.createHandleFromHeap").is_some())
    }

    /// The low bits of an element's start that are certainly nought.
    fn start_low_bits(&self, v: V, depth: u32) -> u32 {
        let Some(next) = depth.checked_sub(1) else { return 0 };
        let both = |a, b| self.start_low_bits(a, next).min(self.start_low_bits(b, next));
        match self.op_of_v(v) {
            Some(&Op::Bin(Bin::Add, a, b, _)) | Some(&Op::Select(_, a, b)) => both(a, b),
            Some(Op::Phi(from)) => from.iter().map(|&(x, _)| if x == v { 32 } else { self.start_low_bits(x, next) }).min().unwrap_or(0),
            Some(op) => match self.binary_i32_args(op, 40) {
                Some((a, b)) => both(a, b),
                None => self.even_low_bits(v, DEPTH as u8),
            },
            None => self.even_low_bits(v, 0),
        }
    }

    /// See the module's head. With `across`, also a load of a block that every way to it passes.
    /// Whether anything changed.
    pub(crate) fn join_field_rows(&mut self, across: bool) -> bool {
        let tree = self.dominator_tree();
        let rows = self.field_rows(&tree, across);
        if rows.is_empty() {
            return false;
        }
        let int = self.int(32);
        // Per load and lane: the load that brings it now, and its lane there.
        let mut now: HashMap<(u32, u32), (u32, u32)> = HashMap::default();
        let mut before: Vec<(usize, usize, u32)> = Vec::new();
        for (base, start, row) in &rows {
            let (first, mask, align) = shape(row.dwords);
            let mut address = *base;
            if start + 4 * first != 0 {
                let field = self.i32(start + 4 * first);
                let id = self.insts.len() as u32;
                self.insts.push(Inst { ty: int, op: Op::Bin(Bin::Add, address, field, bin_flags::OBO_NUW) });
                before.push((row.block, row.at, id));
                address = V::Inst(id);
            }
            let mask = self.i8(mask as u8);
            let align = self.i32(align);
            let Inst { ty, op: Op::Call(f, args) } = &self.insts[row.load as usize] else { unreachable!() };
            let args = vec![args[0], args[1], address, args[3], mask, align];
            let load = Inst { ty: *ty, op: Op::Call(*f, args) };
            let id = self.insts.len() as u32;
            self.insts.push(load);
            before.push((row.block, row.at, id));
            for &(load, offset) in &row.of {
                for lane in 0..4 {
                    let dword = offset + lane as i32;
                    if (0..4).contains(&dword) && row.dwords & 1 << dword != 0 {
                        now.insert((load, lane), (id, dword as u32 - first));
                    }
                }
            }
        }
        for inst in &mut self.insts {
            if let Op::Extract(V::Inst(load), lane) = inst.op
                && let Some(&(load, lane)) = now.get(&(load, lane))
            {
                inst.op = Op::Extract(V::Inst(load), lane);
            }
        }
        self.put_before(before);
        self.drop_dead();
        true
    }

    /// An address as an element's and the field's offset.
    fn element_and_field(&self, v: V) -> (V, u64) {
        if let Some(&Op::Bin(Bin::Add, a, k, flags)) = self.op_of_v(v)
            && flags & bin_flags::OBO_NUW != 0
            && let Some((32, k)) = self.int_k(k)
            && k < FIELD
            && self.int_k(a).is_none()
        {
            return (a, k);
        }
        (v, 0)
    }

    /// Whether instruction `i` may change what a load of a buffer gives.
    fn changes_buffers(&self, i: u32) -> bool {
        let Op::Call(f, _) = &self.insts[i as usize].op else { return false };
        let name = self.func_name(*f);
        let name = name.strip_prefix("dx.op.").unwrap_or(name);
        // What lies in the group's shared memory is no buffer; what other threads stored is seen
        // after a barrier over the views' memory.
        let views = |mode: u32| mode & 6 != 0;
        ["bufferStore", "rawBufferStore", "atomic"].iter().any(|n| name.starts_with(n))
            || name.starts_with("barrier") && self.barrier_mode(i).is_none_or(views)
    }

    /// The lanes read of each instruction's result; bit 7 where it is read as a whole, or for a
    /// load's status: such a load stays as it is.
    fn lanes_read(&self) -> Vec<u8> {
        let mut lanes = vec![0u8; self.insts.len()];
        for block in &self.blocks {
            for &i in block.phis.iter().chain(&block.body) {
                let op = &self.insts[i as usize].op;
                if let &Op::Extract(V::Inst(x), lane @ 0..=3) = op {
                    lanes[x as usize] |= 1 << lane;
                    continue;
                }
                super::super::for_each_operand(op, |v| {
                    if let V::Inst(i) = v {
                        lanes[i as usize] |= 1 << 7;
                    }
                });
            }
        }
        lanes
    }

    /// A load of a heap view that may be read another way: its function, handle, element's start
    /// and field.
    fn field_load(&self, i: u32) -> Option<(u32, V, V, u32)> {
        let (func, args, _) = self.raw_srv_load(i)?;
        let &[_, handle, address, element, _, align] = args else { return None };
        if !self.is_undef(element) || self.int_k(align) != Some((32, 4)) || self.int_k(address).is_some() || !self.is_heap_view(handle) {
            return None;
        }
        let (base, start) = self.element_and_field(address);
        start.is_multiple_of(4).then_some((func, handle, base, start as u32))
    }

    /// Elements that begin anywhere: see the module's head. Whether anything changed.
    pub(crate) fn turn_field_rows(&mut self) -> bool {
        let tree = self.dominator_tree();
        let lanes = self.lanes_read();
        let states = self.has_any_buffer_stores().then(|| self.memory_regions(&tree, |i| self.changes_buffers(i)));
        let mut all: Vec<Turned> = Vec::new();
        for &b in &tree.order {
            let mut state = states.as_ref().map_or(0, |s| s[b]);
            let mut here: HashMap<(u32, V, V), usize> = HashMap::default();
            for (at, &i) in self.blocks[b].body.iter().enumerate() {
                if states.is_some() && self.changes_buffers(i) {
                    state = self.blocks.len() + i as usize;
                }
                let read = lanes[i as usize];
                if read == 0 || read >> 7 != 0 {
                    continue;
                }
                let Some((func, handle, base, start)) = self.field_load(i) else { continue };
                let group = here.entry((func, handle, base)).or_insert(usize::MAX);
                if all.get(*group).is_none_or(|t| t.state != state) {
                    *group = all.len();
                    all.push(Turned { block: b, at, load: i, state, base, dwords: BTreeSet::new(), of: Vec::new() });
                }
                let t = &mut all[*group];
                t.dwords.extend((0..4).filter(|l| read & 1 << l != 0).map(|l| start / 4 + l));
                t.of.push((i, start / 4));
            }
        }
        all.retain_mut(Turned::trim);
        if all.is_empty() {
            return false;
        }
        let (int, bit) = (self.int(32), self.int(1));
        let mut now: HashMap<(u32, u32), Op> = HashMap::default();
        let mut before: Vec<(usize, usize, u32)> = Vec::new();
        for t in &all {
            let [zero, four, eight, down] = [0, 4, 8, !15u32].map(|n| self.i32(n));
            let mut put = |m: &mut Module, ty, op| {
                let id = m.insts.len() as u32;
                m.insts.push(Inst { ty, op });
                before.push((t.block, t.at, id));
                V::Inst(id)
            };
            // The row the element begins in, and by one and by two dwords it begins further on.
            let start = put(self, int, Op::Bin(Bin::And, t.base, down, 0));
            let [one, two] = [four, eight].map(|size| {
                let part = put(self, int, Op::Bin(Bin::And, t.base, size, 0));
                put(self, bit, Op::Cmp(pred::NE, part, zero))
            });
            let Inst { ty, op: Op::Call(f, args) } = &self.insts[t.load as usize] else { unreachable!() };
            let (ty, f, args) = (*ty, *f, args.clone());
            let TypeDef::Struct(_, lanes) = &self.types[ty.0 as usize] else { unreachable!() };
            let lane_ty = lanes[0];
            let rows: BTreeSet<u32> = t.dwords.iter().flat_map(|&k| rows_of(k)).collect();
            let (all_four, sixteen) = (self.i8(15), self.i32(16));
            let mut word: HashMap<u32, V> = HashMap::default();
            for &r in &rows {
                let mut address = start;
                if r != 0 {
                    let by = self.i32(16 * r);
                    address = put(self, int, Op::Bin(Bin::Add, start, by, bin_flags::OBO_NUW));
                }
                let load = put(self, ty, Op::Call(f, vec![args[0], args[1], address, args[3], all_four, sixteen]));
                for lane in 0..4 {
                    word.insert(4 * r + lane, put(self, lane_ty, Op::Extract(load, lane)));
                }
            }
            let mut near: HashMap<u32, V> = HashMap::default();
            for &d in &t.dwords {
                let [low, high] = [d, d + 2].map(|d| {
                    if let Some(&v) = near.get(&d) {
                        return v;
                    }
                    let v = put(self, lane_ty, Op::Select(one, word[&(d + 1)], word[&d]));
                    near.insert(d, v);
                    v
                });
                for &(load, first) in &t.of {
                    if (first..first + 4).contains(&d) {
                        now.insert((load, d - first), Op::Select(two, high, low));
                    }
                }
            }
        }
        for inst in &mut self.insts {
            if let Op::Extract(V::Inst(load), lane) = inst.op
                && let Some(op) = now.get(&(load, lane))
            {
                inst.op = op.clone();
            }
        }
        self.put_before(before);
        self.drop_dead();
        true
    }

    /// Puts each new instruction into its block, before what stands at its place there; of one
    /// place, in the order they were made.
    fn put_before(&mut self, mut new: Vec<(usize, usize, u32)>) {
        new.sort_unstable_by_key(|&(b, at, id)| std::cmp::Reverse((b, at, id)));
        for (b, at, id) in new {
            self.blocks[b].body.insert(at, id);
        }
    }

    /// The rows worth a load of their own, each with its element's start and its own offset there.
    fn field_rows(&self, tree: &Tree, across: bool) -> Vec<(V, u32, Row)> {
        let lanes = self.lanes_read();
        let states = self.has_any_buffer_stores().then(|| self.memory_regions(tree, |i| self.changes_buffers(i)));
        let mut order = Vec::new();
        let mut elements: HashMap<(u32, V, V, u32), Vec<Row>> = HashMap::default();
        let mut low: HashMap<V, u32> = HashMap::default();
        for &b in &tree.order {
            let mut state = states.as_ref().map_or(0, |s| s[b]);
            for (at, &i) in self.blocks[b].body.iter().enumerate() {
                if states.is_some() && self.changes_buffers(i) {
                    state = self.blocks.len() + i as usize;
                }
                let lanes = lanes[i as usize];
                if lanes == 0 || lanes >> 7 != 0 {
                    continue;
                }
                let Some((func, handle, base, start)) = self.field_load(i) else { continue };
                let low = *low.entry(base).or_insert_with(|| self.start_low_bits(base, DEPTH));
                if low < 3 {
                    continue;
                }
                let size = if low == 3 { 8 } else { 16 };
                let (from, to) = (start + 4 * lanes.trailing_zeros(), start + 4 * (7 - lanes.leading_zeros()));
                for row in from / size..=to / size {
                    let row = row * size;
                    let offset = (start as i32 - row as i32) / 4;
                    let dwords = (0..4).filter(|l| lanes & 1 << l != 0).map(|l| offset + l).filter(|d| (0..size as i32 / 4).contains(d)).fold(0, |m, d| m | 1u8 << d);
                    if dwords == 0 {
                        continue;
                    }
                    let key = (func, handle, base, row);
                    let rows = elements.entry(key).or_insert_with(|| {
                        order.push(key);
                        Vec::new()
                    });
                    match rows.iter_mut().find(|r| r.state == state && (r.block == b || across && tree.dominates(r.block, b))) {
                        Some(r) => {
                            r.dwords |= dwords;
                            r.of.push((i, offset));
                        }
                        None => rows.push(Row { block: b, at, load: i, state, dwords, of: vec![(i, offset)] }),
                    }
                }
            }
        }
        let one = |r: &Row| r.of.len() == 1 && r.dwords.is_power_of_two() && lanes[r.load as usize].is_power_of_two();
        order
            .iter()
            .flat_map(|k| elements.remove(k).unwrap_or_default().into_iter().map(|r| (k.2, k.3, r)))
            .filter(|(.., r)| !one(r))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{Attr, Cast, Term};
    use super::*;
    use crate::emit::shader::Shader;

    fn word(s: &mut Shader, row: u32) -> V {
        let (b, h, r) = (s.entry, s.root_cbv_handle(0), s.m.i32(row));
        let load = s.op(b, "cbufferLoadLegacy.i32", Attr::ReadOnly, s.t.cbuf_ret, 59, &[h, r]);
        s.m.extract(b, load, 0)
    }

    /// A raw view of the heap and the start of one of its elements of `stride` bytes.
    fn element_of(s: &mut Shader, stride: u32) -> (V, V) {
        let b = s.entry;
        let (slot, index) = (word(s, 0), word(s, 1));
        let stride = s.m.i32(stride);
        let base = s.m.bin(b, Bin::Mul, index, stride);
        let no = s.m.bool(false);
        let h = s.op(b, "createHandleFromHeap", Attr::ReadNone, s.t.handle, 218, &[slot, no, no]);
        (s.annotate(b, h, 11, 0), base)
    }

    fn element(s: &mut Shader) -> (V, V) {
        element_of(s, 48)
    }

    fn load(s: &mut Shader, b: usize, (handle, base): (V, V), field: u32, width: u32) {
        let k = s.m.i32(field);
        let at = if field == 0 { base } else { s.m.bin_flags(b, Bin::Add, base, k, bin_flags::OBO_NUW) };
        let ret = s.m.named_struct("dx.types.ResRet.i32", vec![s.t.i32; 5]);
        let (none, mask, four) = (s.m.undef(s.t.i32), s.m.i8(((1 << width) - 1) as u8), s.m.i32(4));
        let l = s.op(b, "rawBufferLoad.i32", Attr::ReadOnly, ret, 139, &[handle, at, none, mask, four]);
        for lane in 0..width {
            let word = s.m.extract(b, l, lane);
            let v = s.m.cast(b, Cast::Bitcast, word, s.t.f32);
            let (zero, col) = (s.m.i32(0), s.m.i8(0));
            s.op(b, "storeOutput.f32", Attr::NoUnwind, s.t.void, 5, &[zero, zero, col, v]);
        }
    }

    /// The loads as (offset in the element, dwords), and the offset each output shows.
    fn seen(s: &Shader) -> (Vec<(u64, u32)>, Vec<u64>) {
        let (mut loads, mut shown) = (Vec::new(), Vec::new());
        for &i in s.m.blocks.iter().flat_map(|b| &b.body) {
            if let Some((_, args, _)) = s.m.raw_srv_load(i) {
                let mask = s.m.int_k(args[4]).expect("a mask").1;
                loads.push((s.m.element_and_field(args[2]).1, mask.count_ones()));
            }
            if let Some(args) = s.m.call_args(V::Inst(i), "dx.op.storeOutput.f32") {
                let Some(&Op::Cast(_, word)) = s.m.op_of_v(args[4]) else { panic!("a cast") };
                let Some(&Op::Extract(V::Inst(l), lane)) = s.m.op_of_v(word) else { panic!("a lane") };
                let (_, args, _) = s.m.raw_srv_load(l).expect("of a load");
                shown.push(s.m.element_and_field(args[2]).1 + 4 * u64::from(lane));
            }
        }
        (loads, shown)
    }

    fn done(s: &mut Shader, across: bool) -> bool {
        let changed = s.m.join_field_rows(across);
        s.m.verify().expect("a sound module");
        changed
    }

    #[test]
    fn fields_of_one_row_come_with_one_load_and_keep_their_values() {
        let mut s = Shader::new(false);
        let e = element(&mut s);
        let b = s.entry;
        for (field, width) in [(48, 1), (0, 1), (52, 1), (12, 1), (40, 2), (60, 1), (16, 1)] {
            load(&mut s, b, e, field, width);
        }
        s.m.terminate(b, Term::Ret);
        assert!(s.m.roomy_addresses());
        let before = seen(&s).1;
        assert!(done(&mut s, false));
        let (loads, shown) = seen(&s);
        assert_eq!(shown, before);
        assert_eq!(loads, [(48, 4), (0, 4), (40, 2), (16, 1)]);
    }

    #[test]
    fn a_load_on_one_way_only_is_not_taken_in_by_another_way() {
        // entry: 16; left: 4 and 8; right: 12; end: 0 and 24.
        let mut s = Shader::new(false);
        let e = element(&mut s);
        let entry = s.entry;
        let (left, right, end) = (s.m.new_block(), s.m.new_block(), s.m.new_block());
        load(&mut s, entry, e, 16, 1);
        load(&mut s, left, e, 4, 1);
        load(&mut s, left, e, 8, 1);
        load(&mut s, right, e, 12, 1);
        load(&mut s, end, e, 0, 1);
        load(&mut s, end, e, 24, 1);
        let way = word(&mut s, 2);
        let zero = s.m.i32(0);
        let way = s.m.cmp(entry, crate::emit::bitcode::pred::SLT, way, zero);
        s.m.terminate(entry, Term::CondBr(way, left, right));
        s.m.terminate(left, Term::Br(end));
        s.m.terminate(right, Term::Br(end));
        s.m.terminate(end, Term::Ret);
        assert!(s.m.roomy_addresses());
        let mut near = seen(&s).1;
        assert!(done(&mut s, false));
        let (loads, mut shown) = seen(&s);
        (near.sort_unstable(), shown.sort_unstable());
        assert_eq!(shown, near);
        assert_eq!(loads.len(), 5, "only the two of one block: {loads:?}");
        assert!(done(&mut s, true));
        let (loads, mut shown) = seen(&s);
        shown.sort_unstable();
        assert_eq!(shown, near);
        assert_eq!(loads, [(16, 4), (0, 4), (12, 1), (0, 1)]);
    }

    #[test]
    fn a_row_names_the_alignment_its_elements_have() {
        for (stride, rows) in [(48, vec![(0, 4, 16), (24, 2, 8)]), (24, vec![(0, 2, 8), (8, 2, 8), (24, 2, 8)]), (20, vec![])] {
            let mut s = Shader::new(false);
            let e = element_of(&mut s, stride);
            let b = s.entry;
            for (field, width) in [(0, 4), (24, 2)] {
                load(&mut s, b, e, field, width);
            }
            s.m.terminate(b, Term::Ret);
            assert!(s.m.roomy_addresses());
            let before = seen(&s).1;
            assert_eq!(done(&mut s, false), !rows.is_empty(), "elements of {stride}");
            if rows.is_empty() {
                continue;
            }
            assert_eq!(seen(&s).1, before);
            let aligned = |&i: &u32| {
                let (_, args, _) = s.m.raw_srv_load(i)?;
                let k = |v| s.m.int_k(v).expect("a constant").1;
                Some((s.m.element_and_field(args[2]).1, k(args[4]).count_ones(), k(args[5])))
            };
            assert_eq!(s.m.blocks[b].body.iter().filter_map(aligned).collect::<Vec<_>>(), rows);
        }
    }

    /// What `v` is where an element begins at `at`, with a memory whose dwords hold their own
    /// number.
    fn value(s: &Shader, v: V, (base, at): (V, u32)) -> u32 {
        let of = |v| value(s, v, (base, at));
        if v == base {
            return at;
        }
        if let Some((_, k)) = s.m.int_k(v) {
            return k as u32;
        }
        match s.m.op_of_v(v).expect("an instruction") {
            &Op::Bin(Bin::Add, a, b, _) => of(a) + of(b),
            &Op::Bin(Bin::And, a, b, _) => of(a) & of(b),
            &Op::Cmp(pred::NE, a, b) => u32::from(of(a) != of(b)),
            &Op::Select(c, a, b) => of(if of(c) != 0 { a } else { b }),
            &Op::Cast(_, x) => of(x),
            &Op::Extract(V::Inst(l), lane) => {
                let (_, args, _) = s.m.raw_srv_load(l).expect("of a load");
                let (from, mask, align) = (of(args[2]), of(args[4]), of(args[5]));
                assert!(from.is_multiple_of(align) && mask & 1 << lane != 0, "{from} as a multiple of {align}, mask {mask}");
                from / 4 + lane
            }
            op => panic!("{op:?}"),
        }
    }

    #[test]
    fn an_element_that_begins_anywhere_is_read_by_rows_of_memory() {
        let mut s = Shader::new(false);
        let e = element_of(&mut s, 100);
        let b = s.entry;
        let fields = [(4, 4), (28, 1), (20, 2), (32, 3), (72, 1), (88, 2)];
        for (field, width) in fields {
            load(&mut s, b, e, field, width);
        }
        s.m.terminate(b, Term::Ret);
        assert!(s.m.roomy_addresses());
        assert!(!s.m.join_field_rows(true), "a start on four bytes");
        let shown = |s: &Shader| -> Vec<V> { s.m.blocks[b].body.iter().filter_map(|&i| Some(s.m.call_args(V::Inst(i), "dx.op.storeOutput.f32")?[4])).collect() };
        let loads = |s: &Shader| s.m.blocks[b].body.iter().filter(|&&i| s.m.raw_srv_load(i).is_some()).count();
        let first = *s.m.blocks[b].body.iter().find(|&&i| s.m.raw_srv_load(i).is_some()).expect("a load");
        let base = s.m.field_load(first).expect("a field").2;
        assert!(s.m.turn_field_rows());
        s.m.verify().expect("a sound module");
        // Dwords 1 to 10 of the element lie in four rows; the loads of 18 and of 22 and 23 stay.
        assert_eq!(loads(&s), 4 + 2);
        let asked: Vec<u32> = fields.iter().flat_map(|&(field, width)| (0..width).map(move |l| field / 4 + l)).collect();
        for at in [1600, 1604, 1608, 1612] {
            let got: Vec<u32> = shown(&s).iter().map(|&v| value(&s, v, (base, at))).collect();
            assert_eq!(got, asked.iter().map(|k| at / 4 + k).collect::<Vec<_>>(), "from {at}");
        }
        assert!(!s.m.turn_field_rows(), "nothing is left to turn");
    }

    #[test]
    fn a_view_that_is_not_the_heaps_is_left_alone() {
        let mut s = Shader::new(false);
        let (_, base) = element(&mut s);
        let b = s.entry;
        let h = s.root_cbv_handle(0);
        for field in [0, 4] {
            load(&mut s, b, (h, base), field, 1);
        }
        s.m.terminate(b, Term::Ret);
        s.m.roomy_addresses();
        assert!(!done(&mut s, true), "a view the root signature binds");
    }

    #[test]
    fn a_store_between_two_loads_keeps_them_apart() {
        let mut s = Shader::new(false);
        let e = element(&mut s);
        let b = s.entry;
        load(&mut s, b, e, 0, 1);
        load(&mut s, b, e, 4, 1);
        let (h, at, none) = (s.annotate(b, e.0, 11 | 0x1000, 0), s.m.i32(0), s.m.undef(s.t.i32));
        let (value, one, four) = (s.m.i32(7), s.m.i8(1), s.m.i32(4));
        s.op(b, "rawBufferStore.i32", Attr::NoUnwind, s.t.void, 140, &[h, at, none, value, none, none, none, one, four]);
        load(&mut s, b, e, 8, 1);
        load(&mut s, b, e, 12, 1);
        s.m.terminate(b, Term::Ret);
        assert!(s.m.roomy_addresses());
        assert!(done(&mut s, true));
        assert_eq!(seen(&s).0, [(0, 2), (8, 2)]);
    }
}
