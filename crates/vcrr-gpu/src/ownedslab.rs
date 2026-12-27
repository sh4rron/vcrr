//! Host copies of memory the GPU owns outside the title's alias pool
//! (`crate::shadow`'s owned and uploaded `DEFAULT` copies), placed in shared
//! 4-8 MiB lifetime-segregated reusable heaps (`VCRR_OWNED_SLABS`, on by
//! default; `0` commits each on its own).
//!
//! Small (`<= 48 KiB`) ReBAR `Taken`/`Uploaded` buffers continue using
//! `crate::directslab`. This module covers the remaining `DEFAULT` buffers up
//! to `1 MiB` (`Owned` copies, `48 KiB..1 MiB` `Uploaded` copies, and `Taken`
//! readback buffers `<= 1 MiB`) so they avoid per-buffer
//! `CreateCommittedResource` kernel stalls and reuse freed 64 KiB slots
//! instead of pinning fragmented 16 MiB bump heaps.
//!
//! Safety invariants:
//! 1. **Fence-gated slot retirement:** Each placed buffer carries a private
//!    COM `SlotTag` whose final release routes its `Slot` through
//!    `crate::host::retire`. Freed ranges are never returned to a heap's free
//!    list while any in-flight GPU submission could still access those bytes.
//! 2. **Multi-queue copy zero-fill ordering:** Reused ranges queue a copy-queue
//!    `CopyBufferRegion` clear (`PENDING_ZEROS`) before the resource is handed
//!    out. `Host::flush_slab_zeros` flushes pending clears ahead of uploads
//!    and orders both `GRAPHICS` and `COMPUTE` queues behind `copy_fence`.

use crate::directslab::FreeRuns;
use std::ffi::c_void;
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};
use std::sync::{Mutex, OnceLock};

use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_DEFAULT, ID3D12Heap, ID3D12Resource,
};

/// Maximum buffer size eligible for placement (`1 MiB`).
pub(crate) const LARGEST: u64 = 1 << 20;
/// D3D12 placed-buffer alignment (`64 KiB`).
const ALIGN: u64 = 1 << 16;
/// Growth slack past twice live copy bytes (`may_grow`).
const SLACK: u64 = 64 << 20;

/// `VCRR_OWNED_SLABS` (on unless an off word).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| vcrr_core::switch::on_unless_off("VCRR_OWNED_SLABS"))
}

/// Live copy bytes, published heap bytes, and in-flight reserved heap bytes.
#[derive(Default)]
struct Counts {
    live: AtomicU64,
    kept: AtomicU64,
    reserved: AtomicU64,
}

static COUNTS: Counts = Counts {
    live: AtomicU64::new(0),
    kept: AtomicU64::new(0),
    reserved: AtomicU64::new(0),
};

/// A heap's share of `Counts::kept`/`Counts::reserved`, credited on drop.
struct Book {
    counts: &'static Counts,
    capacity: u64,
    published: bool,
}

impl Drop for Book {
    fn drop(&mut self) {
        if self.published {
            self.counts.kept.fetch_sub(self.capacity, Relaxed);
        }
        self.counts.reserved.fetch_sub(self.capacity, Relaxed);
    }
}

/// Whether one more heap may be made for a copy of `size` bytes, with `live`
/// bytes of copies alive and `kept` bytes of heaps reserved/kept.
fn may_grow(live: u64, kept: u64, size: u64, capacity: u64) -> bool {
    kept.saturating_add(capacity)
        <= live
            .saturating_add(size)
            .saturating_mul(2)
            .saturating_add(SLACK)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PoolKind {
    Owned = 0,
    Uploaded = 1,
}

struct ReuseHeap<H> {
    id: u64,
    heap: H,
    size: u64,
    zeroed_hwm: u64,
    free: FreeRuns,
    live_bytes: u64,
    free_bytes: u64,
    empty_since: Option<u64>,
    _book: Book,
}

impl<H> ReuseHeap<H> {
    fn candidate(&self, bytes: u64, can_zero: bool) -> Option<u64> {
        if self.size - self.zeroed_hwm >= bytes {
            return Some(self.zeroed_hwm);
        }
        if !can_zero {
            return None;
        }
        self.free.candidate(bytes)
    }

    fn take(&mut self, offset: u64, bytes: u64) -> bool {
        let needs_zero = offset < self.zeroed_hwm;
        if needs_zero {
            self.free.take_at(offset, bytes);
        } else {
            self.zeroed_hwm += bytes;
        }
        self.empty_since = None;
        self.live_bytes += bytes;
        self.free_bytes -= bytes;
        needs_zero
    }

    fn give(&mut self, offset: u64, bytes: u64) {
        self.free.give(offset, bytes);
        self.live_bytes -= bytes;
        self.free_bytes += bytes;
        if self.live_bytes == 0 {
            self.empty_since = Some(crate::host::moment());
        }
    }
}

struct ReuseSlabs<H> {
    pools: Mutex<[Vec<ReuseHeap<H>>; 2]>,
    counts: &'static Counts,
    over_budget: fn() -> bool,
}

static REUSE_SLABS: ReuseSlabs<ID3D12Heap> = ReuseSlabs::new(&COUNTS, crate::cardmem::tight_over_budget);

fn reuse_capacity(tight: bool) -> u64 {
    if tight { 4 << 20 } else { 8 << 20 }
}

impl<H> ReuseSlabs<H> {
    const fn new(counts: &'static Counts, over_budget: fn() -> bool) -> Self {
        Self { pools: Mutex::new([Vec::new(), Vec::new()]), counts, over_budget }
    }

    fn sweep(&self, idle: impl Fn(u64) -> bool) {
        let mut gone = Vec::new();
        let Ok(mut pools) = self.pools.try_lock() else { return };
        for pool in pools.iter_mut() {
            let mut i = 0;
            while i < pool.len() {
                if pool[i].empty_since.is_some_and(&idle) {
                    gone.push(pool.swap_remove(i));
                } else {
                    i += 1;
                }
            }
        }
        drop(pools);
        drop(gone);
    }
}

impl<H: Clone> ReuseSlabs<H> {
    fn allocate(
        &'static self,
        pool: PoolKind,
        size: u64,
        capacity: u64,
        can_zero: bool,
        make: impl FnOnce(u64) -> Option<H>,
    ) -> Option<Slot<H>> {
        if size == 0 || size > LARGEST {
            return None;
        }
        let bytes = size.next_multiple_of(ALIGN);
        let counts = self.counts;
        let place = |heaps: &mut Vec<ReuseHeap<H>>| {
            // Fullest-heap-first drains sparse heaps so they empty and release.
            let (h, offset) = heaps
                .iter_mut()
                .filter(|h| h.free_bytes >= bytes)
                .filter_map(|h| h.candidate(bytes, can_zero).map(|at| (h, at)))
                .min_by_key(|(h, _)| h.free_bytes)?;
            let needs_zero = h.take(offset, bytes);
            counts.live.fetch_add(bytes, Relaxed);
            Some(Slot { slabs: self, pool, heap: h.heap.clone(), heap_id: h.id, offset, bytes, needs_zero })
        };
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = place(&mut pools[pool as usize]) {
            return Some(hit);
        }
        if !may_grow(counts.live.load(Relaxed), counts.reserved.load(Relaxed), bytes, capacity) {
            return None;
        }
        counts.reserved.fetch_add(capacity, Relaxed);
        let mut book = Book { counts, capacity, published: false };
        drop(pools);
        let heap = make(capacity)?;
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[pool as usize];
        if let Some(hit) = place(heaps) {
            drop(pools);
            drop(heap);
            return Some(hit);
        }
        counts.kept.fetch_add(capacity, Relaxed);
        book.published = true;
        heaps.push(ReuseHeap {
            id: crate::host::fresh_id(),
            heap,
            size: capacity,
            zeroed_hwm: 0,
            free: FreeRuns::default(),
            live_bytes: 0,
            free_bytes: capacity,
            empty_since: None,
            _book: book,
        });
        place(heaps)
    }
}

/// Moved into the COM `SlotTag` on successful placement. Failed resource
/// creation (before any GPU queue can observe the resource) drops the `Slot`
/// synchronously. Once attached to a resource, `SlotTag::release` routes this
/// `Slot` through `crate::host::retire` so the range cannot be reused or
/// cleared while GPU submissions remain in flight.
struct Slot<H: 'static> {
    slabs: &'static ReuseSlabs<H>,
    pool: PoolKind,
    heap: H,
    heap_id: u64,
    offset: u64,
    bytes: u64,
    needs_zero: bool,
}

impl<H> Drop for Slot<H> {
    fn drop(&mut self) {
        let mut pools = self.slabs.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[self.pool as usize];
        let Some(index) = heaps.iter().position(|h| h.id == self.heap_id) else { return };
        heaps[index].give(self.offset, self.bytes);
        self.slabs.counts.live.fetch_sub(self.bytes, Relaxed);
        if heaps[index].live_bytes != 0 {
            return;
        }
        let other = heaps.iter().position(|h| h.id != self.heap_id && h.live_bytes == 0);
        let gone = other.is_some().then(|| heaps.swap_remove(index));
        drop(pools);
        drop(gone);
        if !(self.slabs.over_budget)() {
            return;
        }
        // Reclaim the last empty spare when tight and over budget, querying
        // cardmem outside the pool lock to preserve lock ordering.
        let mut pools = self.slabs.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[self.pool as usize];
        let spare = heaps.iter().position(|h| h.live_bytes == 0).map(|i| heaps.swap_remove(i));
        drop(pools);
        drop(spare);
    }
}

const SLOT_TAG_GUID: GUID = GUID::from_u128(0x5a91_6b22_1939_4f86_a8da_561b_e265_cd84);

#[repr(C)]
struct SlotTag<H: 'static> {
    methods: &'static IUnknown_Vtbl,
    refs: AtomicU32,
    retire: fn(Slot<H>),
    slot: Slot<H>,
}

impl<H: Send + Sync> SlotTag<H> {
    const METHODS: IUnknown_Vtbl = IUnknown_Vtbl {
        QueryInterface: Self::query,
        AddRef: Self::add_ref,
        Release: Self::release,
    };

    fn unknown(slot: Slot<H>) -> IUnknown {
        Self::unknown_with(slot, crate::host::retire)
    }

    fn unknown_with(slot: Slot<H>, retire: fn(Slot<H>)) -> IUnknown {
        let tag = Box::new(Self {
            methods: &Self::METHODS,
            refs: AtomicU32::new(1),
            retire,
            slot,
        });
        // SAFETY: repr(C) with the IUnknown vtable first, one owned reference.
        unsafe { IUnknown::from_raw(Box::into_raw(tag).cast()) }
    }

    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        use windows::Win32::Foundation::{E_NOINTERFACE, E_POINTER, S_OK};
        if out.is_null() {
            return E_POINTER;
        }
        // SAFETY: the caller supplies a live tag and interface pointers.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Self::add_ref(this);
                *out = this;
                return S_OK;
            }
            *out = std::ptr::null_mut();
        }
        E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live tag of this vtable's type.
        unsafe { &*this.cast::<Self>() }.refs.fetch_add(1, Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: this call consumes one owned tag reference.
        let left = unsafe { &*this.cast::<Self>() }.refs.fetch_sub(1, AcqRel) - 1;
        if left == 0 {
            // SAFETY: last reference to the Box allocated by unknown.
            let tag = unsafe { Box::from_raw(this.cast::<Self>()) };
            // Slot owns both the range and the heap. A new copy-queue clear
            // must wait for every in-flight submission that could still read
            // or write these bytes.
            (tag.retire)(tag.slot);
        }
        left
    }
}

static ZERO_SOURCE: OnceLock<Option<ID3D12Resource>> = OnceLock::new();
static PENDING_ZEROS: Mutex<Vec<(ID3D12Resource, u64)>> = Mutex::new(Vec::new());
static ZEROS_WAITING: AtomicBool = AtomicBool::new(false);

pub(crate) fn zero_source() -> Option<&'static ID3D12Resource> {
    ZERO_SOURCE
        .get_or_init(|| {
            let buffer = crate::host::host()?.uav_buffer(crate::hostmem::Pool::Copies, LARGEST)?;
            crate::host::name(&buffer, || "copy slab zero source".to_owned());
            Some(buffer)
        })
        .as_ref()
}

fn queue_zero<T: Clone>(
    pending: &Mutex<Vec<(T, u64)>>,
    waiting: &AtomicBool,
    needs_zero: bool,
    dst: &T,
    size: u64,
) {
    if needs_zero {
        let mut queue = pending.lock().unwrap_or_else(|e| e.into_inner());
        queue.push((dst.clone(), size));
        waiting.store(true, Release);
    }
}

pub(crate) fn zeros_waiting() -> bool {
    ZEROS_WAITING.load(Acquire)
}

pub(crate) fn take_pending_zeros() -> Vec<(ID3D12Resource, u64)> {
    let mut queue = PENDING_ZEROS.lock().unwrap_or_else(|e| e.into_inner());
    ZEROS_WAITING.store(false, Release);
    std::mem::take(&mut *queue)
}

/// Called by the once-per-second host sweep.
pub(crate) fn sweep() {
    if !enabled() {
        return;
    }
    let Some(f) = crate::cardmem::figures_readonly().filter(|f| f.budget != 0) else {
        return;
    };
    let (ms, frames) = if f.used > f.target() {
        (2_000, 60)
    } else if f.tight_budget() {
        (10_000, 300)
    } else {
        return;
    };
    let idle = |stamp| crate::host::long_ago(stamp, ms, frames);
    REUSE_SLABS.sweep(|stamp| f.over_budget() || idle(stamp));
}

impl PoolKind {
    fn place(self, heap: &ID3D12Heap, offset: u64, size: u64) -> Option<ID3D12Resource> {
        let host = crate::host::host()?;
        match self {
            Self::Owned => host.owned_title_buffer(size, Some((heap, offset))),
            Self::Uploaded => host.uav_buffer_from(heap, offset, size),
        }
    }
}

/// Places a `DEFAULT` buffer of `size` bytes (`<= 1 MiB`) in a reusable copy
/// slab; `None` falls back to a committed allocation.
pub(crate) fn buffer(size: u64, pool: PoolKind) -> Option<ID3D12Resource> {
    if !enabled() || size == 0 || size > LARGEST {
        return None;
    }
    let tight = crate::cardmem::tight_budget();
    let slot = REUSE_SLABS.allocate(
        pool,
        size,
        reuse_capacity(tight),
        !matches!(ZERO_SOURCE.get(), Some(None)),
        make,
    )?;
    let needs_zero = slot.needs_zero;
    if needs_zero {
        zero_source()?;
    }
    let buffer = pool.place(&slot.heap, slot.offset, size)?;
    let unknown = SlotTag::unknown(slot);
    // SAFETY: the resource retains the tag through its final COM release.
    if let Err(error) = unsafe { buffer.SetPrivateDataInterface(&SLOT_TAG_GUID, &unknown) } {
        std::mem::forget(unknown);
        tracing::warn!(%error, "copy slab tag refused, retiring slot permanently");
        return None;
    }
    // Queue zeroing before returning so any later submission observes
    // `zeros_waiting() == true`.
    queue_zero(&PENDING_ZEROS, &ZEROS_WAITING, needs_zero, &buffer, size);
    crate::host::note_buffer("unordered access", &buffer, size);
    Some(buffer)
}

fn make(capacity: u64) -> Option<ID3D12Heap> {
    let host = crate::host::host()?;
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: capacity,
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { host.device.CreateHeap(&desc, &mut heap) };
    let Some(heap) = made.as_ref().ok().and(heap) else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(
                error = ?made.err(),
                "host copies: no heap to place them in: each is made on its own (said once)"
            )
        });
        return None;
    };
    crate::hostmem::heap(crate::hostmem::Pool::Copies, &heap);
    crate::residency::set_heap(&host.device, &heap, crate::residency::Priority::Elevated);
    crate::host::name(&heap, || "GPU buffer copies".to_owned());
    tracing::debug!(
        live_mb = COUNTS.live.load(Relaxed) >> 20,
        kept_mb = (COUNTS.kept.load(Relaxed) + capacity) >> 20,
        "host copies: a heap made for buffer copies"
    );
    Some(heap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts() -> &'static Counts {
        Box::leak(Box::default())
    }

    fn reusable<H>(over: fn() -> bool) -> &'static ReuseSlabs<H> {
        Box::leak(Box::new(ReuseSlabs::new(counts(), over)))
    }

    fn slot(slabs: &'static ReuseSlabs<u64>, pool: PoolKind, bytes: u64) -> Slot<u64> {
        slabs
            .allocate(pool, bytes, 4 * ALIGN, true, |_| Some(crate::host::fresh_id()))
            .unwrap()
    }

    #[test]
    fn growth_stays_within_twice_the_live_bytes_plus_slack() {
        assert!(may_grow(0, 0, ALIGN, SLACK));
        assert!(!may_grow(0, ALIGN, 0, SLACK));
        assert!(may_grow(ALIGN, SLACK, 0, 2 * ALIGN));
        assert!(!may_grow(ALIGN, SLACK, 0, 2 * ALIGN + 1));
        assert!(may_grow(u64::MAX, u64::MAX, u64::MAX, 1));
    }

    #[test]
    fn reused_slot_queues_zero_and_virgin_slot_does_not() {
        let slabs = reusable(|| false);
        let pending = Mutex::new(Vec::new());
        let waiting = AtomicBool::new(false);
        let first = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        let id = first.heap_id;
        drop(first);
        let tail = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        assert_eq!((tail.heap_id, tail.offset), (id, 2 * ALIGN));
        queue_zero(&pending, &waiting, tail.needs_zero, &tail.offset, tail.bytes);
        assert!(!waiting.load(Acquire));
        assert!(
            slabs
                .allocate(PoolKind::Owned, ALIGN, 4 * ALIGN, false, |_| None)
                .is_none()
        );
        let reused = slot(slabs, PoolKind::Owned, ALIGN);
        assert_eq!((reused.heap_id, reused.offset), (id, 0));
        queue_zero(&pending, &waiting, reused.needs_zero, &reused.offset, reused.bytes);
        assert!(waiting.load(Acquire));
        assert_eq!(*pending.lock().unwrap(), [(0, ALIGN)]);
        let split = slot(slabs, PoolKind::Owned, ALIGN);
        assert_eq!((split.heap_id, split.offset, split.needs_zero), (id, ALIGN, true));
    }

    #[test]
    fn slot_tag_retires_before_reuse_until_gpu_fence_signals() {
        static PENDING_RETIRE: Mutex<Vec<Slot<u64>>> = Mutex::new(Vec::new());
        fn fake_retire(slot: Slot<u64>) {
            PENDING_RETIRE.lock().unwrap().push(slot);
        }

        let slabs = reusable(|| false);
        let a = slot(slabs, PoolKind::Owned, ALIGN);
        let b = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        let c = slot(slabs, PoolKind::Owned, ALIGN);
        let id = b.heap_id;

        let resource = SlotTag::unknown_with(b, fake_retire);
        let descriptor = resource.cast::<IUnknown>().unwrap();
        let list_ref = descriptor.clone();
        drop((a, c, resource, descriptor));

        assert_eq!(slabs.counts.live.load(Relaxed), 2 * ALIGN);
        assert!(
            slabs
                .allocate(PoolKind::Owned, 2 * ALIGN, 4 * ALIGN, true, |_| None)
                .is_none()
        );

        drop(list_ref);
        assert_eq!(PENDING_RETIRE.lock().unwrap().len(), 1);
        assert_eq!(slabs.counts.live.load(Relaxed), 2 * ALIGN);
        assert!(
            slabs
                .allocate(PoolKind::Owned, 2 * ALIGN, 4 * ALIGN, true, |_| None)
                .is_none()
        );

        let retired = std::mem::take(&mut *PENDING_RETIRE.lock().unwrap());
        drop(retired);
        assert_eq!(slabs.counts.live.load(Relaxed), 0);

        let big = slot(slabs, PoolKind::Owned, 4 * ALIGN);
        assert_eq!((big.heap_id, big.offset, big.needs_zero), (id, 0, true));
    }

    #[test]
    fn over_budget_reclaims_last_empty_spare() {
        let slabs = reusable(|| true);
        let s = slot(slabs, PoolKind::Uploaded, ALIGN);
        assert_eq!(slabs.counts.kept.load(Relaxed), 4 * ALIGN);
        drop(s);
        assert_eq!(slabs.counts.kept.load(Relaxed), 0);
        assert_eq!(slabs.counts.live.load(Relaxed), 0);
    }
}
