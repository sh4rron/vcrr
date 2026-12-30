//! Wave64 ballot patching for non-NVIDIA pixel shaders (adapted from Macko/hustler-amd
//! commit `2bc16e989c` / pyrodonkey/Hustler-AMD, GPL-3.0-or-later).
//!
//! Console pixel shaders are Wave32 and read only the low 32-bit word (`ballot.x`) of
//! `dx.op.waveActiveBallot`. When an AMD driver runs a pixel shader in Wave64, lanes 32..63
//! appear in `ballot.y`, so testing or reducing only `ballot.x` drops the upper half of
//! the wave and produces black blocks and triangular checkerboards.
//!
//! [`look_at_both_ballot_words`] patches unabbreviated LLVM 3.7 DXIL bitcode emitted by
//! `vcrr-shader` so single-word ballot checks (`icmp eq/ne` against 0 or another ballot,
//! `countbits`, `firstbitlow`, and `v_mbcnt_lo`) account for both `ballot.x` and `ballot.y`.
//! Shaders whose ballots already extract word 1, or that contain no single-word ballot uses,
//! are left untouched (`None`).

use std::collections::{HashMap, HashSet};

use vcrr_shader::emit::container_digest;
use vcrr_shader::{Container, FourCC};

const MODULE_BLOCK: u64 = 8;
const CONSTANTS_BLOCK: u64 = 11;
const FUNCTION_BLOCK: u64 = 12;
const VALUE_SYMTAB_BLOCK: u64 = 14;
const METADATA_BLOCK: u64 = 15;
const TYPE_BLOCK: u64 = 17;
/// Blocks a module nests at most. (What `vcrr-shader` writes has three.)
const DEEPEST: u32 = 16;

const BIN_ADD: u64 = 0;
const BIN_AND: u64 = 10;
const BIN_OR: u64 = 11;

const PRED_EQ: u64 = 32;
const PRED_NE: u64 = 33;

const DXOP_UNARY_BITS_COUNTBITS: u32 = 31;
const DXOP_UNARY_BITS_FIRSTBITLO: u32 = 32;
const DXOP_WAVE_ACTIVE_BALLOT: u32 = 116;

/// Patches a DXBC container's pixel DXIL so single-word `waveActiveBallot` uses inspect
/// both the low and high 32-bit ballot words. Returns `None` if nothing needed patching
/// or if the container is not, byte for byte, in the form `vcrr-shader` emits: what would not
/// come out as it was without a change is not changed.
pub(crate) fn look_at_both_ballot_words(container: &[u8]) -> Option<Vec<u8>> {
    let parsed = Container::parse(container).ok()?;
    let dxil = parsed.part(FourCC::DXIL)?.data;
    if dxil.len() < 24 || &dxil[8..12] != b"DXIL" {
        return None;
    }
    // Only pixel shaders (`kind == 0`).
    let kind = u32::from_le_bytes(*dxil.first_chunk()?) >> 16;
    if kind != 0 {
        return None;
    }
    let bc_offset = u32::from_le_bytes(dxil[16..20].try_into().ok()?) as usize;
    let bc_len = u32::from_le_bytes(dxil[20..24].try_into().ok()?) as usize;
    let bc_start = 8usize.checked_add(bc_offset)?;
    let bc_end = bc_start.checked_add(bc_len)?;
    let bitcode = dxil.get(bc_start..bc_end)?;

    let patched_bc = patch_bitcode(bitcode)?;
    // A digest of the program would be another one now. (`vcrr-shader` leaves it at nought.)
    if parsed.part(FourCC::HASH).is_some_and(|p| p.data.iter().any(|&b| b != 0)) {
        return None;
    }
    if with_program(&parsed, &with_bitcode(&dxil[..bc_start], bitcode)) != parsed.raw {
        return None;
    }
    let new_dxil = with_bitcode(&dxil[..bc_start], &patched_bc);
    let out = with_program(&parsed, &new_dxil);
    let again = Container::parse(&out).ok()?;
    let whole = again.size == out.len()
        && again.digest == container_digest(&out)
        && again.parts.len() == parsed.parts.len()
        && again.parts.iter().zip(&parsed.parts).all(|(new, old)| {
            new.fourcc == old.fourcc && new.data == if old.fourcc == FourCC::DXIL { &new_dxil[..] } else { old.data }
        });
    whole.then_some(out)
}

/// The `DXIL` part with this `head` (all before the bitcode) and bitcode.
fn with_bitcode(head: &[u8], bitcode: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(head.len() + bitcode.len() + 3);
    out.extend_from_slice(head);
    out.extend_from_slice(bitcode);
    out.resize(out.len().next_multiple_of(4), 0);
    let dwords = (out.len() / 4) as u32;
    out[4..8].copy_from_slice(&dwords.to_le_bytes());
    out[20..24].copy_from_slice(&(bitcode.len() as u32).to_le_bytes());
    out
}

/// The container with another `DXIL` part.
fn with_program(of: &Container<'_>, dxil: &[u8]) -> Vec<u8> {
    let parts: Vec<_> = of.parts.iter().map(|p| (p.fourcc.0, if p.fourcc == FourCC::DXIL { dxil } else { p.data })).collect();
    rebuild_container(&parts)
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Block { id: u64, abbrev: u32, items: Vec<Item> },
    Record { code: u64, ops: Vec<u64> },
}

fn encode_signed(v: i64) -> u64 {
    if v >= 0 {
        (v as u64) << 1
    } else {
        (v.unsigned_abs() << 1) | 1
    }
}

fn decode_signed(v: u64) -> i64 {
    if v & 1 == 0 {
        (v >> 1) as i64
    } else {
        -((v >> 1) as i64)
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn bits_left(&self) -> usize {
        (self.data.len() * 8).saturating_sub(self.pos)
    }

    fn read(&mut self, n: u32) -> Option<u64> {
        if n == 0 {
            return Some(0);
        }
        if n > 64 || (n as usize) > self.bits_left() {
            return None;
        }
        let mut out = 0u64;
        for i in 0..n {
            let byte = self.data[self.pos / 8];
            let bit = (byte >> (self.pos % 8)) & 1;
            out |= u64::from(bit) << i;
            self.pos += 1;
        }
        Some(out)
    }

    fn vbr(&mut self, width: u32) -> Option<u64> {
        if !(2..=32).contains(&width) {
            return None;
        }
        let mut out = 0u64;
        let mut shift = 0u32;
        let mask = (1u64 << (width - 1)) - 1;
        let cont = 1u64 << (width - 1);
        loop {
            if shift >= 64 {
                return None;
            }
            let chunk = self.read(width)?;
            out |= (chunk & mask) << shift;
            if chunk & cont == 0 {
                return Some(out);
            }
            shift += width - 1;
        }
    }

    fn align32(&mut self) {
        let rem = self.pos % 32;
        if rem != 0 {
            self.pos += 32 - rem;
        }
    }

    /// The block whose id comes next, behind its `ENTER_SUBBLOCK`; `depth`: how many are around it.
    fn block(&mut self, depth: u32) -> Option<Item> {
        if depth >= DEEPEST {
            return None;
        }
        let id = self.vbr(8)?;
        let abbrev = u32::try_from(self.vbr(4)?).ok().filter(|a| (2..=32).contains(a))?;
        self.align32();
        let len_words = self.read(32)? as usize;
        let end = self.pos.checked_add(len_words.checked_mul(32)?)?;
        if end > self.data.len() * 8 {
            return None;
        }
        let mut items = Vec::new();
        loop {
            match self.read(abbrev)? {
                0 => {
                    self.align32();
                    return (self.pos == end).then_some(Item::Block { id, abbrev, items });
                }
                1 => items.push(self.block(depth + 1)?),
                3 => {
                    let code = self.vbr(6)?;
                    // (Each takes six bits at least.)
                    let count = usize::try_from(self.vbr(6)?).ok().filter(|&n| n <= self.bits_left() / 6)?;
                    let ops = (0..count).map(|_| self.vbr(6)).collect::<Option<_>>()?;
                    items.push(Item::Record { code, ops });
                }
                // Abbreviated records (`DEFINE_ABBREV` or abbrev id >= 4) are not emitted by `vcrr-shader`.
                _ => return None,
            }
        }
    }
}

/// The blocks of a whole bitcode file.
fn parse_bitcode(bc: &[u8]) -> Option<Vec<Item>> {
    let mut reader = BitReader::new(bc.strip_prefix(b"BC\xC0\xDE")?);
    let mut top = Vec::new();
    while reader.bits_left() > 0 {
        if reader.read(2)? != 1 {
            return None;
        }
        top.push(reader.block(0)?);
    }
    Some(top)
}

fn write_bitcode(top: &[Item]) -> Vec<u8> {
    let mut writer = BitWriter::default();
    top.iter().for_each(|item| writer.write_item(item));
    writer.finish()
}

#[derive(Default)]
struct BitWriter {
    words: Vec<u32>,
    cur: u64,
    bits: u32,
    stack: Vec<(u32, usize)>,
}

impl BitWriter {
    fn emit(&mut self, v: u64, n: u32) {
        self.cur |= v << self.bits;
        self.bits += n;
        while self.bits >= 32 {
            self.words.push(self.cur as u32);
            self.cur >>= 32;
            self.bits -= 32;
        }
    }

    fn vbr(&mut self, mut v: u64, width: u32) {
        let mask = (1u64 << (width - 1)) - 1;
        let cont = 1u64 << (width - 1);
        loop {
            let chunk = v & mask;
            v >>= width - 1;
            if v == 0 {
                self.emit(chunk, width);
                break;
            }
            self.emit(chunk | cont, width);
        }
    }

    fn align32(&mut self) {
        if self.bits > 0 {
            self.words.push(self.cur as u32);
            self.cur = 0;
            self.bits = 0;
        }
    }

    fn abbrev(&self) -> u32 {
        self.stack.last().map_or(2, |s| s.0)
    }

    fn enter(&mut self, id: u64, abbrev: u32) {
        self.emit(1, self.abbrev());
        self.vbr(id, 8);
        self.vbr(u64::from(abbrev), 4);
        self.align32();
        let len_at = self.words.len();
        self.words.push(0);
        self.stack.push((abbrev, len_at));
    }

    fn record(&mut self, code: u64, ops: &[u64]) {
        self.emit(3, self.abbrev());
        self.vbr(code, 6);
        self.vbr(ops.len() as u64, 6);
        for &op in ops {
            self.vbr(op, 6);
        }
    }

    fn exit_block(&mut self) {
        let abbrev = self.abbrev();
        self.emit(0, abbrev);
        self.align32();
        let (_, len_at) = self.stack.pop().expect("balanced exit");
        let words = self.words.len() - len_at - 1;
        self.words[len_at] = words as u32;
    }

    fn write_item(&mut self, item: &Item) {
        match item {
            Item::Block { id, abbrev, items } => {
                self.enter(*id, *abbrev);
                for sub in items {
                    self.write_item(sub);
                }
                self.exit_block();
            }
            Item::Record { code, ops } => self.record(*code, ops),
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.align32();
        let mut out = Vec::with_capacity(4 + self.words.len() * 4);
        out.extend_from_slice(b"BC\xC0\xDE");
        for w in self.words {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Val {
    /// Original module/function value ID (remapped through `replace` if rewritten).
    Old(u32),
    /// Original value ID without applying `replace` (for newly inserted uses of an original inst).
    RawOld(u32),
    /// Newly appended i32 constant (index into `added_consts`).
    NewConst(u32),
    /// Newly inserted instruction (index into synthetic IDs).
    NewInst(u32),
}

#[derive(Clone, Debug, PartialEq)]
enum InstOp {
    Bin { a: Val, b: Val, op: u64, flags: Option<u64> },
    Cast { v: Val, ty: u64, op: u64 },
    Ret,
    Br(u64),
    CondBr { t: u64, f: u64, cond: Val },
    Phi { ty: u64, incoming: Vec<(Val, u64)> },
    Load { ptr: Val, ty: u64, align: u64, volatile: u64 },
    ExtractVal { agg: Val, idx: u64 },
    Cmp2 { a: Val, b: Val, pred: u64 },
    Select { t: Val, f: Val, cond: Val },
    Call { paramattr: u64, flags: u64, fn_ty: u64, callee: Val, args: Vec<Val> },
    AtomicRmw { ptr: Val, val: Val, rest: [u64; 4] },
    Gep { inbounds: u64, ty: u64, ptr: Val, indices: Vec<Val> },
    Store { ptr: Val, val: Val, align: u64, volatile: u64 },
    CmpXchg { ptr: Val, cmp: Val, new: Val, rest: [u64; 5] },
}

#[derive(Clone, Debug, PartialEq)]
struct IrInst {
    id: Option<Val>,
    op: InstOp,
}

impl IrInst {
    fn old_id(&self) -> Option<u32> {
        match self.id {
            Some(Val::Old(id)) => Some(id),
            _ => None,
        }
    }
}

fn patch_bitcode(bc: &[u8]) -> Option<Vec<u8>> {
    let mut top = parse_bitcode(bc)?;

    let module_idx = top.iter().position(|it| matches!(it, Item::Block { id: MODULE_BLOCK, .. }))?;
    let Item::Block { items: module_items, .. } = &top[module_idx] else {
        return None;
    };

    // Pass 1: inspect types, globals, functions, constants, metadata, and value symtab.
    let mut void_ty: Option<u64> = None;
    let mut i32_ty: Option<u64> = None;
    let mut func_ret_void: HashMap<u64, bool> = HashMap::new();
    let mut globals = 0u32;
    let mut func_tys: Vec<u64> = Vec::new();
    let mut const_block_idx: Option<usize> = None;
    let mut func_block_idx: Option<usize> = None;
    let mut i32_consts: HashMap<u32, u32> = HashMap::new();
    let mut const_by_i32: HashMap<u32, u32> = HashMap::new();
    let mut old_base = 0u32;
    let mut ballot_fn: Option<u32> = None;
    let mut unary_bits_fn: Option<u32> = None;

    for (idx, item) in module_items.iter().enumerate() {
        match item {
            Item::Block { id: TYPE_BLOCK, items, .. } => {
                let mut ty_id = 0u64;
                for rec in items {
                    let Item::Record { code, ops } = rec else { return None };
                    match *code {
                        1 | 19 => {}
                        2 => {
                            void_ty = Some(ty_id);
                            ty_id += 1;
                        }
                        7 => {
                            if ops.first() == Some(&32) {
                                i32_ty = Some(ty_id);
                            }
                            ty_id += 1;
                        }
                        21 => {
                            let ret = *ops.get(1)?;
                            func_ret_void.insert(ty_id, Some(ret) == void_ty);
                            ty_id += 1;
                        }
                        3 | 4 | 8 | 11 | 12 | 18 | 20 => ty_id += 1,
                        _ => return None,
                    }
                }
            }
            Item::Record { code: 7, .. } => globals += 1,
            Item::Record { code: 8, ops } => func_tys.push(*ops.first()?),
            Item::Block { id: CONSTANTS_BLOCK, items, .. } => {
                const_block_idx = Some(idx);
                let mut cur_ty: Option<u64> = None;
                let mut cid = globals + func_tys.len() as u32;
                for rec in items {
                    let Item::Record { code, ops } = rec else { return None };
                    match *code {
                        1 => cur_ty = ops.first().copied(),
                        4 => {
                            if cur_ty == i32_ty {
                                let v = decode_signed(*ops.first()?) as u32;
                                i32_consts.insert(cid, v);
                                const_by_i32.entry(v).or_insert(cid);
                            }
                            cid += 1;
                        }
                        2 | 3 | 6 | 7 => cid += 1,
                        _ => return None,
                    }
                }
                old_base = cid;
            }
            Item::Block { id: VALUE_SYMTAB_BLOCK, items, .. } => {
                for rec in items {
                    let Item::Record { code: 1, ops } = rec else { continue };
                    let vid = u32::try_from(*ops.first()?).ok()?;
                    let name: Vec<u8> = ops[1..].iter().map(|&b| b as u8).collect();
                    if name == b"dx.op.waveActiveBallot" {
                        ballot_fn = Some(vid);
                    } else if name == b"dx.op.unaryBits.i32" {
                        unary_bits_fn = Some(vid);
                    }
                }
            }
            Item::Block { id: FUNCTION_BLOCK, .. } => {
                if func_block_idx.is_some() {
                    // Only single-entry DXIL modules are handled.
                    return None;
                }
                func_block_idx = Some(idx);
            }
            _ => {}
        }
    }

    let ballot_fn = ballot_fn?;
    let i32_ty = i32_ty?;
    let const_block_idx = const_block_idx?;
    let func_block_idx = func_block_idx?;
    if old_base == 0 {
        old_base = globals + func_tys.len() as u32;
    }

    // Ensure metadata never references instruction value IDs (so appending constants is safe).
    for item in module_items {
        if let Item::Block { id: METADATA_BLOCK, items, .. } = item {
            for rec in items {
                if let Item::Record { code: 2, ops } = rec
                    && ops.get(1).is_some_and(|&v| v >= u64::from(old_base))
                {
                    return None;
                }
            }
        }
    }

    // Pass 2: decode FUNCTION_BLOCK into absolute-ID IrInsts.
    let Item::Block { items: func_items, .. } = &module_items[func_block_idx] else {
        return None;
    };
    let (num_blocks, insts) = decode_function(func_items, old_base, &func_ret_void)?;

    // Pass 3: find waveActiveBallot calls that only extract word 0.
    let mut def_idx: HashMap<u32, usize> = HashMap::with_capacity(insts.len());
    let mut ballot_ids: HashSet<u32> = HashSet::new();
    for (idx, inst) in insts.iter().enumerate() {
        if let Some(id) = inst.old_id() {
            def_idx.insert(id, idx);
            if let InstOp::Call { callee: Val::Old(c), args, .. } = &inst.op
                && *c == ballot_fn
                && args.len() == 2
                && let Val::Old(op_id) = args[0]
                && i32_consts.get(&op_id) == Some(&DXOP_WAVE_ACTIVE_BALLOT)
            {
                ballot_ids.insert(id);
            }
        }
    }
    if ballot_ids.is_empty() {
        return None;
    }

    let mut multi_word: HashSet<u32> = HashSet::new();
    let mut lo_extracts: Vec<(u32, u32)> = Vec::new();
    for inst in &insts {
        if let Some(id) = inst.old_id()
            && let InstOp::ExtractVal { agg: Val::Old(agg), idx } = inst.op
            && ballot_ids.contains(&agg)
        {
            if idx == 0 {
                lo_extracts.push((id, agg));
            } else {
                multi_word.insert(agg);
            }
        }
    }
    let lo_to_ballot: HashMap<u32, u32> = lo_extracts.into_iter().filter(|(_, b)| !multi_word.contains(b)).collect();
    if lo_to_ballot.is_empty() {
        return None;
    }

    // Pass 4: recognize single-word ballot uses and plan insertions.
    let mut synth_next = 0u32;
    let mut alloc_synth = || {
        let v = Val::NewInst(synth_next);
        synth_next += 1;
        v
    };
    let mut added_consts: Vec<u32> = Vec::new();
    let mut get_i32_const = |value: u32| -> Val {
        if let Some(&cid) = const_by_i32.get(&value) {
            return Val::Old(cid);
        }
        if let Some(pos) = added_consts.iter().position(|&v| v == value) {
            return Val::NewConst(pos as u32);
        }
        let pos = added_consts.len() as u32;
        added_consts.push(value);
        Val::NewConst(pos)
    };

    // For each `lo_id` that gets patched: `hi` (extractvalue ballot, 1) and optional `both` (lo | hi).
    let mut hi_for_lo: HashMap<u32, Val> = HashMap::new();
    let mut both_for_lo: HashMap<u32, Val> = HashMap::new();
    let mut ensure_hi = |lo_id: u32, alloc: &mut dyn FnMut() -> Val| -> Val {
        *hi_for_lo.entry(lo_id).or_insert_with(alloc)
    };

    #[derive(Clone, Debug)]
    enum Rewrite {
        /// Replace operand `lo` in `icmp eq/ne lo, 0` with `lo | hi`.
        CmpZero { lo_is_a: bool, both: Val },
        /// Append `hi1 ==/!= hi2` and `and`/`or` with original `c0`.
        CmpTwo { hi1: Val, hi2: Val, pred: u64, c1: Val, combined: Val },
        /// Append `countbits(hi)` and `add(c0, c1)`.
        CountBits { hi: Val, c1: Val, sum: Val },
        /// Append `firstbitlow(hi)` selection matching `s_ff1_i32_b64`.
        FirstBitLo { lo: u32, hi: Val, k0: Val, k32: Val, fb: Val, fb32: Val, none: Val, fb2: Val, low: Val, res: Val },
        /// Append upper-32 lane prefix count for `v_mbcnt_lo_u32_b32`.
        MbcntLo { hi: Val, m1: Val, full: Val, k0: Val, hi_masked: Val, hi_sel: Val, n_hi: Val, total: Val },
    }

    let mut rewrites: HashMap<usize, Rewrite> = HashMap::new();
    let mut replace: HashMap<u32, Val> = HashMap::new();

    for (idx, inst) in insts.iter().enumerate() {
        let Some(id) = inst.old_id() else { continue };
        match &inst.op {
            InstOp::Cmp2 { a: Val::Old(a), b: Val::Old(b), pred } if matches!(*pred, PRED_EQ | PRED_NE) => {
                let a_lo = lo_to_ballot.contains_key(a);
                let b_lo = lo_to_ballot.contains_key(b);
                if a_lo && i32_consts.get(b) == Some(&0) {
                    let _ = ensure_hi(*a, &mut alloc_synth);
                    let both = *both_for_lo.entry(*a).or_insert_with(&mut alloc_synth);
                    rewrites.insert(idx, Rewrite::CmpZero { lo_is_a: true, both });
                } else if b_lo && i32_consts.get(a) == Some(&0) {
                    let _ = ensure_hi(*b, &mut alloc_synth);
                    let both = *both_for_lo.entry(*b).or_insert_with(&mut alloc_synth);
                    rewrites.insert(idx, Rewrite::CmpZero { lo_is_a: false, both });
                } else if a_lo && b_lo {
                    let hi1 = ensure_hi(*a, &mut alloc_synth);
                    let hi2 = ensure_hi(*b, &mut alloc_synth);
                    let c1 = alloc_synth();
                    let combined = alloc_synth();
                    rewrites.insert(idx, Rewrite::CmpTwo { hi1, hi2, pred: *pred, c1, combined });
                    replace.insert(id, combined);
                }
            }
            InstOp::Call { callee: Val::Old(c), args, .. } if Some(*c) == unary_bits_fn && args.len() == 2 => {
                let (Val::Old(op_id), Val::Old(arg_id)) = (args[0], args[1]) else { continue };
                match i32_consts.get(&op_id).copied() {
                    Some(DXOP_UNARY_BITS_COUNTBITS) if lo_to_ballot.contains_key(&arg_id) => {
                        let hi = ensure_hi(arg_id, &mut alloc_synth);
                        let c1 = alloc_synth();
                        let sum = alloc_synth();
                        rewrites.insert(idx, Rewrite::CountBits { hi, c1, sum });
                        replace.insert(id, sum);
                    }
                    Some(DXOP_UNARY_BITS_FIRSTBITLO) if lo_to_ballot.contains_key(&arg_id) => {
                        let hi = ensure_hi(arg_id, &mut alloc_synth);
                        let k0 = get_i32_const(0);
                        let k32 = get_i32_const(32);
                        let (fb, fb32, none, fb2, low, res) = (
                            alloc_synth(),
                            alloc_synth(),
                            alloc_synth(),
                            alloc_synth(),
                            alloc_synth(),
                            alloc_synth(),
                        );
                        rewrites.insert(
                            idx,
                            Rewrite::FirstBitLo { lo: arg_id, hi, k0, k32, fb, fb32, none, fb2, low, res },
                        );
                        replace.insert(id, res);
                    }
                    Some(DXOP_UNARY_BITS_COUNTBITS) => {
                        // Pattern E: `countbits(lo & select(full, -1, m1))` from `v_mbcnt_lo_u32_b32`.
                        let Some(&and_idx) = def_idx.get(&arg_id) else { continue };
                        let InstOp::Bin { a: Val::Old(a), b: Val::Old(b), op: BIN_AND, .. } = insts[and_idx].op else {
                            continue;
                        };
                        let (lo_id, mask_id) = if lo_to_ballot.contains_key(&a) {
                            (a, b)
                        } else if lo_to_ballot.contains_key(&b) {
                            (b, a)
                        } else {
                            continue;
                        };
                        let Some(&sel_idx) = def_idx.get(&mask_id) else { continue };
                        let InstOp::Select { t: Val::Old(t_id), f: m1, cond: full } = insts[sel_idx].op else {
                            continue;
                        };
                        if i32_consts.get(&t_id) != Some(&u32::MAX) {
                            continue;
                        }
                        let hi = ensure_hi(lo_id, &mut alloc_synth);
                        let k0 = get_i32_const(0);
                        let (hi_masked, hi_sel, n_hi, total) = (alloc_synth(), alloc_synth(), alloc_synth(), alloc_synth());
                        rewrites.insert(idx, Rewrite::MbcntLo { hi, m1, full, k0, hi_masked, hi_sel, n_hi, total });
                        replace.insert(id, total);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if rewrites.is_empty() {
        return None;
    }

    // Written again without a change it must be what it was: else something in it is not understood.
    let as_it_was = |v: Val| if let Val::Old(id) = v { Some(id) } else { None };
    if encode_function(num_blocks, &insts, old_base, as_it_was)? != *func_items || write_bitcode(&top) != bc {
        return None;
    }

    // Pass 5: build the rewritten instruction stream.
    let mut out_insts: Vec<IrInst> = Vec::with_capacity(insts.len() + rewrites.len() * 4);
    for (idx, mut inst) in insts.into_iter().enumerate() {
        let old_id = inst.old_id();
        // If this is a rewritten CmpZero, update its operand in-place.
        if let Some(Rewrite::CmpZero { lo_is_a, both }) = rewrites.get(&idx)
            && let InstOp::Cmp2 { a, b, .. } = &mut inst.op
        {
            if *lo_is_a {
                *a = *both;
            } else {
                *b = *both;
            }
        }
        // Keep call metadata before pushing `inst` in case we need to clone the call signature.
        let call_meta = match &inst.op {
            InstOp::Call { paramattr, flags, fn_ty, callee, args } => args.first().map(|&op| (*paramattr, *flags, *fn_ty, *callee, op)),
            _ => None,
        };
        out_insts.push(inst);

        // Insert `hi` (and optional `both = lo | hi`) right after `lo = extractvalue ballot, 0`.
        if let Some(lo_id) = old_id
            && let Some(&hi) = hi_for_lo.get(&lo_id)
        {
            let ballot = lo_to_ballot[&lo_id];
            out_insts.push(IrInst { id: Some(hi), op: InstOp::ExtractVal { agg: Val::RawOld(ballot), idx: 1 } });
            if let Some(&both) = both_for_lo.get(&lo_id) {
                out_insts.push(IrInst {
                    id: Some(both),
                    op: InstOp::Bin { a: Val::RawOld(lo_id), b: hi, op: BIN_OR, flags: None },
                });
            }
        }

        // Insert suffix instructions for Patterns B–E right after the matched instruction.
        match rewrites.get(&idx) {
            Some(Rewrite::CmpZero { .. }) | None => {}
            Some(&Rewrite::CmpTwo { hi1, hi2, pred, c1, combined }) => {
                let c0 = Val::RawOld(old_id?);
                out_insts.push(IrInst { id: Some(c1), op: InstOp::Cmp2 { a: hi1, b: hi2, pred } });
                out_insts.push(IrInst {
                    id: Some(combined),
                    op: InstOp::Bin { a: c0, b: c1, op: if pred == PRED_EQ { BIN_AND } else { BIN_OR }, flags: None },
                });
            }
            Some(&Rewrite::CountBits { hi, c1, sum }) => {
                let c0 = Val::RawOld(old_id?);
                let (paramattr, flags, fn_ty, callee, op_arg) = call_meta?;
                out_insts.push(IrInst {
                    id: Some(c1),
                    op: InstOp::Call { paramattr, flags, fn_ty, callee, args: vec![op_arg, hi] },
                });
                out_insts.push(IrInst { id: Some(sum), op: InstOp::Bin { a: c0, b: c1, op: BIN_ADD, flags: None } });
            }
            Some(&Rewrite::FirstBitLo { lo, hi, k0, k32, fb, fb32, none, fb2, low, res }) => {
                let fa = Val::RawOld(old_id?);
                let (paramattr, flags, fn_ty, callee, op_arg) = call_meta?;
                out_insts.push(IrInst {
                    id: Some(fb),
                    op: InstOp::Call { paramattr, flags, fn_ty, callee, args: vec![op_arg, hi] },
                });
                out_insts.push(IrInst { id: Some(fb32), op: InstOp::Bin { a: fb, b: k32, op: BIN_ADD, flags: None } });
                out_insts.push(IrInst { id: Some(none), op: InstOp::Cmp2 { a: hi, b: k0, pred: PRED_EQ } });
                out_insts.push(IrInst { id: Some(fb2), op: InstOp::Select { t: fb, f: fb32, cond: none } });
                out_insts.push(IrInst { id: Some(low), op: InstOp::Cmp2 { a: Val::RawOld(lo), b: k0, pred: PRED_NE } });
                out_insts.push(IrInst { id: Some(res), op: InstOp::Select { t: fa, f: fb2, cond: low } });
            }
            Some(&Rewrite::MbcntLo { hi, m1, full, k0, hi_masked, hi_sel, n_hi, total }) => {
                let n = Val::RawOld(old_id?);
                let (paramattr, flags, fn_ty, callee, op_arg) = call_meta?;
                out_insts.push(IrInst { id: Some(hi_masked), op: InstOp::Bin { a: hi, b: m1, op: BIN_AND, flags: None } });
                out_insts.push(IrInst { id: Some(hi_sel), op: InstOp::Select { t: hi_masked, f: k0, cond: full } });
                out_insts.push(IrInst {
                    id: Some(n_hi),
                    op: InstOp::Call { paramattr, flags, fn_ty, callee, args: vec![op_arg, hi_sel] },
                });
                out_insts.push(IrInst { id: Some(total), op: InstOp::Bin { a: n, b: n_hi, op: BIN_ADD, flags: None } });
            }
        }
    }

    let Item::Block { items: module_items, .. } = &mut top[module_idx] else {
        return None;
    };

    // Pass 6: append any new i32 constants to CONSTANTS_BLOCK and assign new value IDs.
    if !added_consts.is_empty() {
        let Item::Block { items: const_items, .. } = &mut module_items[const_block_idx] else {
            return None;
        };
        const_items.push(Item::Record { code: 1, ops: vec![i32_ty] });
        for &v in &added_consts {
            const_items.push(Item::Record { code: 4, ops: vec![encode_signed(i64::from(v as i32))] });
        }
    }
    let new_base = old_base + added_consts.len() as u32;
    let mut new_ids: HashMap<Val, u32> = HashMap::with_capacity(out_insts.len());
    let mut cur_id = new_base;
    for inst in &out_insts {
        if let Some(id) = inst.id {
            new_ids.insert(id, cur_id);
            cur_id += 1;
        }
    }

    let resolve = |v: Val| -> Option<u32> {
        let v = match v {
            Val::Old(id) => replace.get(&id).copied().unwrap_or(Val::Old(id)),
            Val::RawOld(id) => Val::Old(id),
            other => other,
        };
        match v {
            Val::Old(id) if id < old_base => Some(id),
            Val::Old(id) => new_ids.get(&Val::Old(id)).copied(),
            Val::RawOld(id) => new_ids.get(&Val::Old(id)).copied(),
            Val::NewConst(idx) => Some(old_base + idx),
            Val::NewInst(idx) => new_ids.get(&Val::NewInst(idx)).copied(),
        }
    };

    // Pass 7: re-encode FUNCTION_BLOCK records with new relative value IDs.
    let new_func_items = encode_function(num_blocks, &out_insts, new_base, resolve)?;
    // What was written says the same as what was meant, and every value it names is there.
    let (_, again) = decode_function(&new_func_items, new_base, &func_ret_void)?;
    if !same_function(&again, &out_insts, cur_id, resolve) {
        return None;
    }

    if let Item::Block { items, .. } = &mut module_items[func_block_idx] {
        *items = new_func_items;
    }

    let out = write_bitcode(&top);
    (parse_bitcode(&out)? == top).then_some(out)
}

/// The instructions of a function block whose first value is `base`, and how many basic blocks it has. `None`: something in it is not known here.
fn decode_function(func_items: &[Item], base: u32, func_ret_void: &HashMap<u64, bool>) -> Option<(u64, Vec<IrInst>)> {
    let Some(Item::Record { code: 1, ops: decl_ops }) = func_items.first() else {
        return None;
    };
    let num_blocks = *decl_ops.first()?;

    let mut insts: Vec<IrInst> = Vec::with_capacity(func_items.len());
    let mut next_id = base;
    let abs = |cur: u32, rel: u64| -> Option<Val> {
        let rel = u32::try_from(rel).ok()?;
        cur.checked_sub(rel).map(Val::Old)
    };
    for rec in &func_items[1..] {
        let Item::Record { code, ops } = rec else { return None };
        let (produces, op) = match *code {
            2 => (
                true,
                InstOp::Bin {
                    a: abs(next_id, *ops.first()?)?,
                    b: abs(next_id, *ops.get(1)?)?,
                    op: *ops.get(2)?,
                    flags: ops.get(3).copied(),
                },
            ),
            3 => (true, InstOp::Cast { v: abs(next_id, *ops.first()?)?, ty: *ops.get(1)?, op: *ops.get(2)? }),
            10 => {
                if !ops.is_empty() {
                    return None;
                }
                (false, InstOp::Ret)
            }
            11 => match ops.as_slice() {
                [t] => (false, InstOp::Br(*t)),
                [t, f, c] => (false, InstOp::CondBr { t: *t, f: *f, cond: abs(next_id, *c)? }),
                _ => return None,
            },
            16 => {
                let ty = *ops.first()?;
                if (ops.len() - 1) % 2 != 0 {
                    return None;
                }
                let mut incoming = Vec::with_capacity((ops.len() - 1) / 2);
                for pair in ops[1..].chunks_exact(2) {
                    let delta = decode_signed(pair[0]);
                    let val_id = i64::from(next_id).checked_sub(delta)?;
                    let val_id = u32::try_from(val_id).ok()?;
                    incoming.push((Val::Old(val_id), pair[1]));
                }
                (true, InstOp::Phi { ty, incoming })
            }
            20 => (
                true,
                InstOp::Load {
                    ptr: abs(next_id, *ops.first()?)?,
                    ty: *ops.get(1)?,
                    align: *ops.get(2)?,
                    volatile: *ops.get(3)?,
                },
            ),
            26 => (true, InstOp::ExtractVal { agg: abs(next_id, *ops.first()?)?, idx: *ops.get(1)? }),
            28 => (true, InstOp::Cmp2 { a: abs(next_id, *ops.first()?)?, b: abs(next_id, *ops.get(1)?)?, pred: *ops.get(2)? }),
            29 => (
                true,
                InstOp::Select {
                    t: abs(next_id, *ops.first()?)?,
                    f: abs(next_id, *ops.get(1)?)?,
                    cond: abs(next_id, *ops.get(2)?)?,
                },
            ),
            34 => {
                let paramattr = *ops.first()?;
                let flags = *ops.get(1)?;
                if flags & (1 << 15) == 0 {
                    return None;
                }
                let fn_ty = *ops.get(2)?;
                let callee = abs(next_id, *ops.get(3)?)?;
                let mut args = Vec::with_capacity(ops.len() - 4);
                for &raw in &ops[4..] {
                    args.push(abs(next_id, raw)?);
                }
                let is_void = *func_ret_void.get(&fn_ty)?;
                (!is_void, InstOp::Call { paramattr, flags, fn_ty, callee, args })
            }
            38 => (
                true,
                InstOp::AtomicRmw {
                    ptr: abs(next_id, *ops.first()?)?,
                    val: abs(next_id, *ops.get(1)?)?,
                    rest: [*ops.get(2)?, *ops.get(3)?, *ops.get(4)?, *ops.get(5)?],
                },
            ),
            43 => {
                let inbounds = *ops.first()?;
                let ty = *ops.get(1)?;
                let ptr = abs(next_id, *ops.get(2)?)?;
                let mut indices = Vec::with_capacity(ops.len() - 3);
                for &raw in &ops[3..] {
                    indices.push(abs(next_id, raw)?);
                }
                (true, InstOp::Gep { inbounds, ty, ptr, indices })
            }
            44 => (
                false,
                InstOp::Store {
                    ptr: abs(next_id, *ops.first()?)?,
                    val: abs(next_id, *ops.get(1)?)?,
                    align: *ops.get(2)?,
                    volatile: *ops.get(3)?,
                },
            ),
            46 => (
                true,
                InstOp::CmpXchg {
                    ptr: abs(next_id, *ops.first()?)?,
                    cmp: abs(next_id, *ops.get(1)?)?,
                    new: abs(next_id, *ops.get(2)?)?,
                    rest: [*ops.get(3)?, *ops.get(4)?, *ops.get(5)?, *ops.get(6)?, *ops.get(7)?],
                },
            ),
            _ => return None,
        };
        let id = if produces {
            let id = Val::Old(next_id);
            next_id += 1;
            Some(id)
        } else {
            None
        };
        insts.push(IrInst { id, op });
    }
    Some((num_blocks, insts))
}

/// The function block of `insts`, whose first value is `base`.
fn encode_function(num_blocks: u64, insts: &[IrInst], base: u32, resolve: impl Fn(Val) -> Option<u32>) -> Option<Vec<Item>> {
    let mut items = Vec::with_capacity(insts.len() + 1);
    items.push(Item::Record { code: 1, ops: vec![num_blocks] });
    let mut enc_id = base;
    let rel = |cur: u32, v: Val| -> Option<u64> {
        let a = resolve(v)?;
        cur.checked_sub(a).filter(|&d| d > 0).map(u64::from)
    };
    for inst in insts {
        let rec = match &inst.op {
            InstOp::Bin { a, b, op, flags } => {
                let mut ops = vec![rel(enc_id, *a)?, rel(enc_id, *b)?, *op];
                if let Some(f) = flags {
                    ops.push(*f);
                }
                Item::Record { code: 2, ops }
            }
            InstOp::Cast { v, ty, op } => Item::Record { code: 3, ops: vec![rel(enc_id, *v)?, *ty, *op] },
            InstOp::Ret => Item::Record { code: 10, ops: Vec::new() },
            InstOp::Br(t) => Item::Record { code: 11, ops: vec![*t] },
            InstOp::CondBr { t, f, cond } => Item::Record { code: 11, ops: vec![*t, *f, rel(enc_id, *cond)?] },
            InstOp::Phi { ty, incoming } => {
                let mut ops = Vec::with_capacity(1 + incoming.len() * 2);
                ops.push(*ty);
                for &(v, bb) in incoming {
                    let a = resolve(v)?;
                    ops.push(encode_signed(i64::from(enc_id) - i64::from(a)));
                    ops.push(bb);
                }
                Item::Record { code: 16, ops }
            }
            InstOp::Load { ptr, ty, align, volatile } => {
                Item::Record { code: 20, ops: vec![rel(enc_id, *ptr)?, *ty, *align, *volatile] }
            }
            InstOp::ExtractVal { agg, idx } => Item::Record { code: 26, ops: vec![rel(enc_id, *agg)?, *idx] },
            InstOp::Cmp2 { a, b, pred } => Item::Record { code: 28, ops: vec![rel(enc_id, *a)?, rel(enc_id, *b)?, *pred] },
            InstOp::Select { t, f, cond } => {
                Item::Record { code: 29, ops: vec![rel(enc_id, *t)?, rel(enc_id, *f)?, rel(enc_id, *cond)?] }
            }
            InstOp::Call { paramattr, flags, fn_ty, callee, args } => {
                let mut ops = Vec::with_capacity(4 + args.len());
                ops.extend([*paramattr, *flags, *fn_ty, rel(enc_id, *callee)?]);
                for &arg in args {
                    ops.push(rel(enc_id, arg)?);
                }
                Item::Record { code: 34, ops }
            }
            InstOp::AtomicRmw { ptr, val, rest } => {
                let mut ops = vec![rel(enc_id, *ptr)?, rel(enc_id, *val)?];
                ops.extend_from_slice(rest);
                Item::Record { code: 38, ops }
            }
            InstOp::Gep { inbounds, ty, ptr, indices } => {
                let mut ops = Vec::with_capacity(3 + indices.len());
                ops.extend([*inbounds, *ty, rel(enc_id, *ptr)?]);
                for &idx in indices {
                    ops.push(rel(enc_id, idx)?);
                }
                Item::Record { code: 43, ops }
            }
            InstOp::Store { ptr, val, align, volatile } => {
                Item::Record { code: 44, ops: vec![rel(enc_id, *ptr)?, rel(enc_id, *val)?, *align, *volatile] }
            }
            InstOp::CmpXchg { ptr, cmp, new, rest } => {
                let mut ops = vec![rel(enc_id, *ptr)?, rel(enc_id, *cmp)?, rel(enc_id, *new)?];
                ops.extend_from_slice(rest);
                Item::Record { code: 46, ops }
            }
        };
        items.push(rec);
        if inst.id.is_some() {
            enc_id += 1;
        }
    }
    Some(items)
}

/// The values an instruction takes.
fn operands(op: &InstOp) -> Vec<Val> {
    match op {
        InstOp::Bin { a, b, .. } | InstOp::Cmp2 { a, b, .. } => vec![*a, *b],
        InstOp::Cast { v, .. } => vec![*v],
        InstOp::Ret | InstOp::Br(_) => Vec::new(),
        InstOp::CondBr { cond, .. } => vec![*cond],
        InstOp::Phi { incoming, .. } => incoming.iter().map(|i| i.0).collect(),
        InstOp::Load { ptr, .. } => vec![*ptr],
        InstOp::ExtractVal { agg, .. } => vec![*agg],
        InstOp::Select { t, f, cond } => vec![*t, *f, *cond],
        InstOp::Call { callee, args, .. } => [*callee].into_iter().chain(args.iter().copied()).collect(),
        InstOp::AtomicRmw { ptr, val, .. } | InstOp::Store { ptr, val, .. } => vec![*ptr, *val],
        InstOp::Gep { ptr, indices, .. } => [*ptr].into_iter().chain(indices.iter().copied()).collect(),
        InstOp::CmpXchg { ptr, cmp, new, .. } => vec![*ptr, *cmp, *new],
    }
}

/// Whether `read`, which was read back, is `meant`: the same instructions with the same values, all of them below `end`.
fn same_function(read: &[IrInst], meant: &[IrInst], end: u32, resolve: impl Fn(Val) -> Option<u32>) -> bool {
    read.len() == meant.len()
        && read.iter().zip(meant).all(|(read, meant)| {
            let (r, m) = (operands(&read.op), operands(&meant.op));
            std::mem::discriminant(&read.op) == std::mem::discriminant(&meant.op)
                && read.old_id() == meant.id.and_then(|id| resolve_own(id, &resolve))
                && r.len() == m.len()
                && r.iter().zip(m).all(|(&r, m)| matches!(r, Val::Old(id) if id < end && resolve(m) == Some(id)))
        })
}

/// The number of the value an instruction makes, not of what stands for it now.
fn resolve_own(id: Val, resolve: impl Fn(Val) -> Option<u32>) -> Option<u32> {
    resolve(if let Val::Old(id) = id { Val::RawOld(id) } else { id })
}

/// Rebuilds a DXBC container from its parts and signs it as the translator does.
fn rebuild_container(parts: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let first = 32 + 4 * parts.len();
    let total = first + parts.iter().map(|(_, data)| 8 + data.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"DXBC");
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(parts.len() as u32).to_le_bytes());
    let mut offset = first as u32;
    for (_, data) in parts {
        out.extend_from_slice(&offset.to_le_bytes());
        offset += (8 + data.len()) as u32;
    }
    for (fourcc, data) in parts {
        out.extend_from_slice(fourcc);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }
    let digest = container_digest(&out);
    out[4..20].copy_from_slice(&digest);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vcrr_shader::emit::validator::Validator;

    /// Builds a complete, validator-clean PS 6.6 DXIL container in unabbreviated LLVM 3.7 bitcode
    /// (matching `vcrr-shader`'s exact output format) for each wave-ballot pattern.
    pub(crate) fn synthetic_pixel_container(pattern: &str) -> Vec<u8> {
        // Types:
        //   0: void
        //   1: i32
        //   2: i1
        //   3: i8
        //   4: float
        //   5: i64
        //   6: %dx.types.fouri32 = type { i32, i32, i32, i32 }
        //   7: [2 x i32]
        //   8: void ()
        //   9: %dx.types.fouri32 (i32, i1)          -- dx.op.waveActiveBallot
        //  10: i32 (i32, i32)                       -- dx.op.unaryBits.i32
        //  11: void (i32, i32, i32, i8, float)      -- dx.op.storeOutput.f32
        //  12: i32 (i32)                            -- dx.op.waveGetLaneIndex
        // Functions:
        //   0: @main (ty 8, body)
        //   1: @dx.op.waveActiveBallot (ty 9, attr 2)
        //   2: @dx.op.unaryBits.i32 (ty 10, attr 1)
        //   3: @dx.op.storeOutput.f32 (ty 11, attr 2)
        //   4: @dx.op.waveGetLaneIndex (ty 12, attr 3)
        // Constants (ids 5..):
        //   5: i32 0
        //   6: i32 1
        //   7: i32 5   (storeOutput)
        //   8: i32 6   (sm 6.6 / valver 1.6)
        //   9: i32 9   (f32 comp)
        //  10: i32 16  (SV_Target kind)
        //  11: i32 31  (countbits / mask 31)
        //  12: i32 32  (firstbitlow / 32)
        //  13: i32 111 (waveGetLaneIndex)
        //  14: i32 116 (waveActiveBallot)
        //  15: i32 -1
        //  16: i8 0
        //  17: float 0.0
        //  18: float 1.0
        //  19: i1 true (-1)
        //  20: i64 (1 << 19) (WAVE_OPS flag)
        //  21: [2 x i32] [i32 0, i32 1] (viewIdState: 0 input scalars, 1 output scalar)
        let mut w = BitWriter::default();
        w.enter(MODULE_BLOCK, 3);
        w.record(1, &[1]);

        w.enter(9, 3);
        w.record(3, &[1, 0xFFFF_FFFF, 0, 18, 0, 20]);
        w.record(3, &[2, 0xFFFF_FFFF, 0, 18]);
        w.record(3, &[3, 0xFFFF_FFFF, 0, 18, 0, 21]);
        w.exit_block();
        w.enter(10, 3);
        for id in 1..=3 {
            w.record(2, &[id]);
        }
        w.exit_block();

        w.enter(TYPE_BLOCK, 4);
        w.record(1, &[14]);
        w.record(2, &[]); // 0: void
        w.record(7, &[32]); // 1: i32
        w.record(7, &[1]); // 2: i1
        w.record(7, &[8]); // 3: i8
        w.record(3, &[]); // 4: float
        w.record(7, &[64]); // 5: i64
        w.record(19, &b"dx.types.fouri32".iter().map(|&b| u64::from(b)).collect::<Vec<_>>());
        w.record(20, &[0, 1, 1, 1, 1]); // 6: { i32, i32, i32, i32 }
        w.record(11, &[2, 1]); // 7: [2 x i32]
        w.record(21, &[0, 0]); // 8: void ()
        w.record(21, &[0, 6, 1, 2]); // 9: fouri32 (i32, i1)
        w.record(21, &[0, 1, 1, 1]); // 10: i32 (i32, i32)
        w.record(21, &[0, 0, 1, 1, 1, 3, 4]); // 11: void (i32, i32, i32, i8, float)
        w.record(21, &[0, 1, 1]); // 12: i32 (i32)
        w.record(8, &[8, 0]); // 13: void ()*
        w.exit_block();

        w.record(2, &b"dxil-ms-dx".iter().map(|&b| u64::from(b)).collect::<Vec<_>>());
        w.record(
            3,
            &b"e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
                .iter()
                .map(|&b| u64::from(b))
                .collect::<Vec<_>>(),
        );
        let uses_unary_bits = matches!(pattern, "countbits" | "firstbitlow" | "mbcnt");
        // Functions:
        //   0: @main (ty 8, body)
        //   1: @dx.op.waveActiveBallot (ty 9, attr 2)
        //   2: @dx.op.storeOutput.f32 (ty 11, attr 2)
        //   3: @dx.op.waveGetLaneIndex (ty 12, attr 3)
        //   4 (optional): @dx.op.unaryBits.i32 (ty 10, attr 1)
        let fn_store: u32 = 2;
        let fn_lane: u32 = 3;
        let fn_unary: u32 = 4;
        let base_c: u32 = if uses_unary_bits { 5 } else { 4 };
        let c_0 = base_c;
        let c_1 = base_c + 1;
        let c_5 = base_c + 2;
        let c_6 = base_c + 3;
        let c_9 = base_c + 4;
        let _c_16 = base_c + 5;
        let c_31 = base_c + 6;
        let c_32 = base_c + 7;
        let c_111 = base_c + 8;
        let c_116 = base_c + 9;
        let c_neg1 = base_c + 10;
        let c_i8_0 = base_c + 11;
        let c_i8_1 = base_c + 12;
        let c_i8_9 = base_c + 13;
        let c_i8_16 = base_c + 14;
        let c_f0 = base_c + 15;
        let c_f1 = base_c + 16;
        let c_true = base_c + 17;
        let c_flags = base_c + 18;
        let c_view = base_c + 19;

        // Functions 0..base_c
        w.record(8, &[8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.record(8, &[9, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.record(8, &[11, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.record(8, &[12, 0, 1, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        if uses_unary_bits {
            w.record(8, &[10, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        }

        // Constants base_c..base_c+20
        w.enter(CONSTANTS_BLOCK, 4);
        w.record(1, &[1]); // i32
        for v in [0i64, 1, 5, 6, 3, 16, 31, 32, 111, 116, -1] {
            w.record(4, &[encode_signed(v)]);
        }
        w.record(1, &[3]); // i8
        for v in [0i64, 1, 9, 16] {
            w.record(4, &[encode_signed(v)]);
        }
        w.record(1, &[4]); // float
        w.record(6, &[0.0f32.to_bits() as u64]);
        w.record(6, &[1.0f32.to_bits() as u64]);
        w.record(1, &[2]); // i1
        w.record(4, &[encode_signed(-1)]);
        w.record(1, &[5]); // i64
        w.record(4, &[encode_signed(1i64 << 19)]);
        w.record(1, &[7]); // [2 x i32]
        w.record(7, &[u64::from(c_0), u64::from(c_1)]);
        w.exit_block();

        let md_str = |w: &mut BitWriter, s: &str| {
            w.record(1, &s.bytes().map(u64::from).collect::<Vec<_>>());
        };
        let md_val = |w: &mut BitWriter, ty: u64, v: u64| w.record(2, &[ty, v]);
        let md_node = |w: &mut BitWriter, ops: &[Option<u64>]| {
            let enc: Vec<u64> = ops.iter().map(|o| o.map_or(0, |m| m + 1)).collect();
            w.record(3, &enc);
        };
        w.enter(METADATA_BLOCK, 3);
        md_val(&mut w, 7, u64::from(c_view)); // 0: [2 x i32] [0, 1]
        md_node(&mut w, &[Some(0)]); // 1: dx.viewIdState
        // Output signature element 0: SV_Target0, float, 1 row x 1 col at row 0, col 0, usage mask 1
        md_val(&mut w, 1, u64::from(c_0)); // 2: i32 0
        md_str(&mut w, "SV_Target"); // 3
        md_val(&mut w, 3, u64::from(c_i8_9)); // 4: i8 9 (f32)
        md_val(&mut w, 3, u64::from(c_i8_16)); // 5: i8 16 (SV_Target)
        md_node(&mut w, &[Some(2)]); // 6: !{i32 0} (index)
        md_val(&mut w, 3, u64::from(c_i8_0)); // 7: i8 0 (interp / startCol)
        md_val(&mut w, 1, u64::from(c_1)); // 8: i32 1 (rows / usage mask)
        md_val(&mut w, 3, u64::from(c_i8_1)); // 9: i8 1 (cols)
        md_val(&mut w, 1, u64::from(c_9)); // 10: i32 3 (usage tag)
        md_node(&mut w, &[Some(10), Some(8)]); // 11: !{i32 3, i32 1} (usage)
        md_node(&mut w, &[Some(2), Some(3), Some(4), Some(5), Some(6), Some(7), Some(8), Some(9), Some(2), Some(7), Some(11)]); // 12: output elem
        md_node(&mut w, &[Some(12)]); // 13: outputs list
        md_node(&mut w, &[None, Some(13), None]); // 14: signatures = {null, outputs, null}
        md_val(&mut w, 5, u64::from(c_flags)); // 15: i64 WAVE_OPS
        md_node(&mut w, &[Some(2), Some(15)]); // 16: props = {0, WAVE_OPS}
        md_val(&mut w, 13, 0); // 17: @main (ty 13: void ()*, id 0)
        md_str(&mut w, "main"); // 18
        md_node(&mut w, &[Some(17), Some(18), Some(14), None, Some(16)]); // 19: entry
        md_str(&mut w, "vcrr"); // 20
        md_node(&mut w, &[Some(20)]); // 21: llvm.ident
        md_val(&mut w, 1, u64::from(c_6)); // 22: i32 6
        md_node(&mut w, &[Some(8), Some(22)]); // 23: !{1, 6}
        md_str(&mut w, "ps"); // 24
        md_node(&mut w, &[Some(24), Some(22), Some(22)]); // 25: !{"ps", 6, 6}
        let named = |w: &mut BitWriter, name: &str, nodes: &[u64]| {
            w.record(4, &name.bytes().map(u64::from).collect::<Vec<_>>());
            w.record(10, nodes);
        };
        named(&mut w, "dx.viewIdState", &[1]);
        named(&mut w, "llvm.ident", &[21]);
        named(&mut w, "dx.version", &[23]);
        named(&mut w, "dx.valver", &[23]);
        named(&mut w, "dx.shaderModel", &[25]);
        named(&mut w, "dx.entryPoints", &[19]);
        w.exit_block();

        w.enter(METADATA_BLOCK, 3);
        for (id, kind) in [
            "dbg", "tbaa", "prof", "fpmath", "range", "tbaa.struct", "invariant.load", "alias.scope",
            "noalias", "nontemporal", "llvm.mem.parallel_loop_access", "nonnull", "dereferenceable",
            "dereferenceable_or_null",
        ]
        .into_iter()
        .enumerate()
        {
            let mut ops = vec![id as u64];
            ops.extend(kind.bytes().map(u64::from));
            w.record(6, &ops);
        }
        w.exit_block();

        w.enter(VALUE_SYMTAB_BLOCK, 4);
        let mut syms: Vec<(u64, &str)> = vec![
            (0, "main"),
            (1, "dx.op.waveActiveBallot"),
            (u64::from(fn_store), "dx.op.storeOutput.f32"),
            (u64::from(fn_lane), "dx.op.waveGetLaneIndex"),
        ];
        if uses_unary_bits {
            syms.push((u64::from(fn_unary), "dx.op.unaryBits.i32"));
        }
        for (id, name) in syms {
            let mut ops = vec![id];
            ops.extend(name.bytes().map(u64::from));
            w.record(1, &ops);
        }
        w.exit_block();

        w.enter(FUNCTION_BLOCK, 4);
        w.record(1, &[1]); // 1 basic block
        let mut id = c_view + 1;
        let rel = |cur: u32, v: u32| u64::from(cur - v);
        // %lane = call i32 @dx.op.waveGetLaneIndex(111)
        let lane = id;
        w.record(34, &[0, 1 << 15, 12, rel(id, fn_lane), rel(id, c_111)]);
        id += 1;
        // %bit = and i32 %lane, 1
        let bit = id;
        w.record(2, &[rel(id, lane), rel(id, c_1), BIN_AND]);
        id += 1;
        // %cond = icmp ne i32 %bit, 0
        let cond = id;
        w.record(28, &[rel(id, bit), rel(id, c_0), PRED_NE]);
        id += 1;
        // %b = call fouri32 @dx.op.waveActiveBallot(116, %cond)
        let b = id;
        w.record(34, &[0, 1 << 15, 9, rel(id, 1), rel(id, c_116), rel(id, cond)]);
        id += 1;
        // %lo = extractvalue %b, 0
        let lo = id;
        w.record(26, &[rel(id, b), 0]);
        id += 1;

        let out_f = match pattern {
            "cmp_zero" => {
                let c = id;
                w.record(28, &[rel(id, lo), rel(id, c_0), PRED_NE]);
                id += 1;
                let s = id;
                w.record(29, &[rel(id, c_f1), rel(id, c_f0), rel(id, c)]);
                id += 1;
                s
            }
            "cmp_two" => {
                let b2 = id;
                w.record(34, &[0, 1 << 15, 9, rel(id, 1), rel(id, c_116), rel(id, c_true)]);
                id += 1;
                let lo2 = id;
                w.record(26, &[rel(id, b2), 0]);
                id += 1;
                let eq = id;
                w.record(28, &[rel(id, lo), rel(id, lo2), PRED_EQ]);
                id += 1;
                let s = id;
                w.record(29, &[rel(id, c_f1), rel(id, c_f0), rel(id, eq)]);
                id += 1;
                s
            }
            "countbits" => {
                let cnt = id;
                w.record(34, &[0, 1 << 15, 10, rel(id, fn_unary), rel(id, c_31), rel(id, lo)]);
                id += 1;
                let f = id;
                w.record(3, &[rel(id, cnt), 4, 6]); // uitofp
                id += 1;
                f
            }
            "firstbitlow" => {
                let fl = id;
                w.record(34, &[0, 1 << 15, 10, rel(id, fn_unary), rel(id, c_32), rel(id, lo)]);
                id += 1;
                let f = id;
                w.record(3, &[rel(id, fl), 4, 6]);
                id += 1;
                f
            }
            "mbcnt" => {
                let sh = id;
                w.record(2, &[rel(id, lane), rel(id, c_31), BIN_AND]); // lane & 31
                id += 1;
                let m0 = id;
                w.record(2, &[rel(id, c_1), rel(id, sh), 7]); // 1 << sh
                id += 1;
                let m1 = id;
                w.record(2, &[rel(id, m0), rel(id, c_1), 1]); // m0 - 1
                id += 1;
                let full = id;
                w.record(28, &[rel(id, lane), rel(id, c_32), 35]); // lane >= 32 (IUGE)
                id += 1;
                let mask = id;
                w.record(29, &[rel(id, c_neg1), rel(id, m1), rel(id, full)]); // select(full, -1, m1)
                id += 1;
                let masked = id;
                w.record(2, &[rel(id, lo), rel(id, mask), BIN_AND]);
                id += 1;
                let cnt = id;
                w.record(34, &[0, 1 << 15, 10, rel(id, fn_unary), rel(id, c_31), rel(id, masked)]);
                id += 1;
                let f = id;
                w.record(3, &[rel(id, cnt), 4, 6]);
                id += 1;
                f
            }
            "already_both" => {
                let hi = id;
                w.record(26, &[rel(id, b), 1]);
                id += 1;
                let both = id;
                w.record(2, &[rel(id, lo), rel(id, hi), BIN_OR]);
                id += 1;
                let c = id;
                w.record(28, &[rel(id, both), rel(id, c_0), PRED_NE]);
                id += 1;
                let s = id;
                w.record(29, &[rel(id, c_f1), rel(id, c_f0), rel(id, c)]);
                id += 1;
                s
            }
            _ => unreachable!(),
        };
        // storeOutput(5, 0, 0, i8 0, %out_f)
        w.record(34, &[0, 1 << 15, 11, rel(id, fn_store), rel(id, c_5), rel(id, c_0), rel(id, c_0), rel(id, c_i8_0), rel(id, out_f)]);
        w.record(10, &[]);
        w.exit_block();
        w.exit_block();

        let bc = w.finish();
        let mut dxil = Vec::with_capacity(24 + bc.len());
        dxil.extend_from_slice(&0x0000_0066u32.to_le_bytes()); // PS 6.6 (kind = 0)
        dxil.extend_from_slice(&(((24 + bc.len()) / 4) as u32).to_le_bytes());
        dxil.extend_from_slice(b"DXIL");
        dxil.extend_from_slice(&0x0000_0106u32.to_le_bytes());
        dxil.extend_from_slice(&16u32.to_le_bytes());
        dxil.extend_from_slice(&(bc.len() as u32).to_le_bytes());
        dxil.extend_from_slice(&bc);

        let sfi0 = 0x4000u64.to_le_bytes(); // SHADER_FEATURE_WAVE_OPS
        let isg1 = [0u32, 8].map(u32::to_le_bytes).concat();
        // OSG1: 1 element SV_Target0 (sv=64, comp=3 float, row=0, mask=1, rw=!1 & 0xf = 0xe)
        let mut osg1 = [1u32, 8].map(u32::to_le_bytes).concat();
        for v in [0u32, 40, 0, 64, 3, 0] {
            osg1.extend_from_slice(&v.to_le_bytes());
        }
        osg1.extend_from_slice(&[1, 0x0e, 0, 0, 0, 0, 0, 0]);
        osg1.extend_from_slice(b"SV_Target\0");
        // PSV0 (PSVRuntimeInfo2, 48 bytes: PS, 0 in, 1 out, 1 out vec, 0 bindings, 1 sig element)
        let mut psv0 = Vec::new();
        psv0.extend_from_slice(&48u32.to_le_bytes()); // info size
        let mut info = [0u8; 48];
        info[20..24].copy_from_slice(&u32::MAX.to_le_bytes()); // max wave
        info[29] = 1; // outputs
        info[32] = 1; // out_vectors
        psv0.extend_from_slice(&info);
        psv0.extend_from_slice(&0u32.to_le_bytes()); // 0 resource bindings
        psv0.extend_from_slice(&4u32.to_le_bytes()); // string table size (4 bytes)
        psv0.extend_from_slice(&[0u8; 4]);
        psv0.extend_from_slice(&1u32.to_le_bytes()); // 1 index
        psv0.extend_from_slice(&0u32.to_le_bytes());
        psv0.extend_from_slice(&16u32.to_le_bytes()); // sig element size
        psv0.extend_from_slice(&0u32.to_le_bytes()); // name offset ""
        psv0.extend_from_slice(&0u32.to_le_bytes()); // index offset 0
        psv0.extend_from_slice(&[1, 0, 1 | 0x40, 16, 3, 0, 0, 0]); // rows=1, start=0, cols=1|alloc, kind=16, comp=3, interp=0

        rebuild_container(&[(*b"SFI0", &sfi0), (*b"ISG1", &isg1), (*b"OSG1", &osg1), (*b"PSV0", &psv0), (*b"DXIL", &dxil)])
    }

    fn count_extracts(container: &[u8]) -> (usize, usize) {
        let parsed = Container::parse(container).unwrap();
        let dxil = parsed.part(FourCC::DXIL).unwrap().data;
        let bc_len = u32::from_le_bytes(dxil[20..24].try_into().unwrap()) as usize;
        let bc = &dxil[24..24 + bc_len];
        let Some(Item::Block { items, .. }) = parse_bitcode(bc).unwrap().pop() else { panic!("no module") };
        let mut lo = 0;
        let mut hi = 0;
        for item in items {
            if let Item::Block { id: FUNCTION_BLOCK, items: finsts, .. } = item {
                for rec in finsts {
                    if let Item::Record { code: 26, ops } = rec {
                        if ops.get(1) == Some(&0) {
                            lo += 1;
                        } else if ops.get(1) == Some(&1) {
                            hi += 1;
                        }
                    }
                }
            }
        }
        (lo, hi)
    }

    #[test]
    fn all_single_word_ballot_patterns_gain_the_upper_word_and_are_idempotent() {
        for pattern in ["cmp_zero", "cmp_two", "countbits", "firstbitlow", "mbcnt"] {
            let before = synthetic_pixel_container(pattern);
            let (lo0, hi0) = count_extracts(&before);
            assert!(lo0 >= 1 && hi0 == 0, "{pattern}: before=({lo0}, {hi0})");
            let patched = look_at_both_ballot_words(&before).unwrap_or_else(|| panic!("{pattern} was not patched"));
            let (lo1, hi1) = count_extracts(&patched);
            assert_eq!((lo1, hi1), (lo0, lo0), "{pattern}: after=({lo1}, {hi1})");
            // Running again is a no-op because both words are now extracted.
            assert_eq!(look_at_both_ballot_words(&patched), None, "{pattern} must be idempotent");
        }
        // Already reading both words: untouched.
        let already = synthetic_pixel_container("already_both");
        assert_eq!(look_at_both_ballot_words(&already), None);
    }

    /// What another implementation of the container's hash (MD5 with the bit count at the front of a last block with room for it) says of a
    /// container that has this many bytes behind its first twenty.
    #[test]
    fn a_container_is_signed_as_direct3d_checks_it() {
        const SAID: [(usize, &str); 8] = [
            (64, "f3671e3527a9fe4382ffd2af89578dab"),
            (119, "a22a1a44e9457dc3d5533cd6e634b9e4"),
            (120, "bb2020eccd98c419a3b8caa317d5ce7d"),
            (127, "ac0daecdc73eabd80cc8f0d8871aec35"),
            (128, "88ad4798e0c71be66e2913f39b25c28e"),
            (183, "ddf0d47b912515fa440e0f051323b30e"),
            (184, "385bb4ceb8adbc90deeeb3847e9bbc23"),
            (1000, "3bc2c114b98660173724a4b9146f6979"),
        ];
        for (len, said) in SAID {
            // One part, whose size makes the rest of the container that long: 12 bytes of header, 4 of the table, 8 of the part's own header.
            let data: Vec<u8> = (0..len - 24).map(|i| (i * 131 + 17) as u8).collect();
            let made = rebuild_container(&[(*b"TEST", &data)]);
            assert_eq!(made.len(), 20 + len);
            assert_eq!(made[4..20].iter().map(|b| format!("{b:02x}")).collect::<String>(), said, "{len} bytes");
        }
    }

    /// A container the translator itself wrote and signed (its shader for the console's rectangles) comes out of here byte for byte, digest and
    /// all, whether its last block has room for the bit count or not; and so does its bitcode.
    #[test]
    fn a_container_of_the_translator_is_built_the_same() {
        let mut room = [false; 2];
        for (others, letters) in (0..14u32).flat_map(|n| [1, 9, 17, 25, 33].map(|l| (n, l))) {
            // A vertex program's outputs: the position, and so many more.
            let mut osg1 = [1 + others, 8].map(u32::to_le_bytes).concat();
            let names = 8 + 32 * (1 + others);
            for i in 0..=others {
                let (name, index, value) = if i == 0 { (names, 0, 1u32) } else { (names + 12, i, 0) };
                for v in [0, name, index, value, 3, i] {
                    osg1.extend_from_slice(&v.to_le_bytes());
                }
                osg1.extend_from_slice(&[15, 0, 0, 0, 0, 0, 0, 0]);
            }
            osg1.extend_from_slice(b"SV_Position\0");
            osg1.extend(std::iter::repeat_n(b'T', letters).chain([0]));
            let theirs = vcrr_shader::emit::rect_list_gs(&rebuild_container(&[(*b"OSG1", &osg1)]), None).unwrap();
            let parsed = Container::parse(&theirs).unwrap();
            let dxil = parsed.part(FourCC::DXIL).unwrap().data;
            assert!(with_program(&parsed, dxil) == theirs, "{others} {letters}");
            assert_eq!(write_bitcode(&parse_bitcode(&dxil[24..]).unwrap()), dxil[24..]);
            room[usize::from((theirs.len() - 20) % 64 < 56)] = true;
        }
        assert_eq!(room, [true; 2], "one of the two endings was not seen");
    }

    /// The same with what Microsoft's compiler signed: the programs of ours this was built with.
    #[test]
    fn a_container_of_the_compiler_is_built_the_same() {
        let mut room = [0; 2];
        for file in std::fs::read_dir(env!("OUT_DIR")).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "dxil")) {
            let code = std::fs::read(file).unwrap();
            let parsed = Container::parse(&code).unwrap();
            assert!(with_program(&parsed, parsed.part(FourCC::DXIL).unwrap().data) == code);
            room[usize::from((code.len() - 20) % 64 < 56)] += 1;
        }
        assert!(room.iter().all(|&n| n > 0), "{room:?}");
    }

    /// Bitcode that was cut or has other bits is left alone or, where it still says something, patched; nothing stops.
    #[test]
    fn broken_bitcode_is_no_panic() {
        let whole = synthetic_pixel_container("mbcnt");
        let parsed = Container::parse(&whole).unwrap();
        let dxil = parsed.part(FourCC::DXIL).unwrap().data;
        let bitcode = &dxil[24..];
        for len in 0..bitcode.len() {
            assert_eq!(patch_bitcode(&bitcode[..len]), None, "{len}");
        }
        for bit in 0..8 * bitcode.len() {
            let mut other = bitcode.to_vec();
            other[bit / 8] ^= 1 << (bit % 8);
            let _ = patch_bitcode(&other);
        }
        // A record that says it has 2^60 values.
        let mut w = BitWriter::default();
        w.enter(MODULE_BLOCK, 3);
        w.emit(3, 3);
        w.vbr(1, 6);
        w.vbr(1 << 60, 6);
        w.exit_block();
        assert_eq!(parse_bitcode(&w.finish()), None);
        // Blocks in blocks without an end.
        let mut w = BitWriter::default();
        (0..100_000).for_each(|_| w.enter(MODULE_BLOCK, 3));
        (0..100_000).for_each(|_| w.exit_block());
        assert_eq!(parse_bitcode(&w.finish()), None);
    }

    /// A container that would not come out as it was is not changed.
    #[test]
    fn what_is_not_the_translators_is_left_alone() {
        let good = synthetic_pixel_container("cmp_zero");
        assert!(look_at_both_ballot_words(&good).is_some());
        let mut signed_otherwise = good.clone();
        signed_otherwise[4] ^= 1;
        assert_eq!(look_at_both_ballot_words(&signed_otherwise), None);
        let parsed = Container::parse(&good).unwrap();
        let mut parts: Vec<_> = parsed.parts.iter().map(|p| (p.fourcc.0, p.data)).collect();
        parts.insert(0, (*b"HASH", &[0; 20]));
        assert!(look_at_both_ballot_words(&rebuild_container(&parts)).is_some(), "as the translator writes it");
        parts[0].1 = &[1; 20];
        assert_eq!(look_at_both_ballot_words(&rebuild_container(&parts)), None);
        // Bytes behind the bitcode.
        let dxil = [parsed.part(FourCC::DXIL).unwrap().data, &[0; 4]].concat();
        assert_eq!(look_at_both_ballot_words(&with_program(&parsed, &dxil)), None);
    }

    #[test]
    fn non_pixel_stage_is_never_touched() {
        let mut cs = synthetic_pixel_container("cmp_zero");
        let parsed = Container::parse(&cs).unwrap();
        let dxil = parsed.part(FourCC::DXIL).unwrap().data;
        let mut new_dxil = dxil.to_vec();
        // Change shader kind from 0 (Pixel) to 5 (Compute).
        new_dxil[0..4].copy_from_slice(&((5u32 << 16) | 0x60).to_le_bytes());
        cs = rebuild_container(&[(*b"DXIL", &new_dxil)]);
        assert_eq!(look_at_both_ballot_words(&cs), None);
    }

    /// Validates every patched pattern with Microsoft's real `dxil.dll` (`IDxcValidator`).
    #[test]
    fn patched_pixel_shaders_pass_dxil_validator() {
        let Some(dxil_path) = Validator::default_path() else { return };
        let mut validator = Validator::load(Some(&dxil_path)).expect("load dxil.dll");
        for pattern in ["cmp_zero", "cmp_two", "countbits", "firstbitlow", "mbcnt"] {
            let mut before = synthetic_pixel_container(pattern);
            validator.validate(&mut before).unwrap_or_else(|e| panic!("unpatched {pattern} invalid: {e}"));
            let mut patched = look_at_both_ballot_words(&before).unwrap_or_else(|| panic!("{pattern} not patched"));
            validator.validate(&mut patched).unwrap_or_else(|e| panic!("patched {pattern} rejected by dxil.dll: {e}"));
        }
    }
}
