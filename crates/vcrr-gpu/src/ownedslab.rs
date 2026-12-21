//! Copies of memory the GPU owns (`crate::shadow`'s owned copies) outside the
//! title's alias pool, placed in heaps shared by many (`VCRR_OWNED_SLABS`, on
//! by default; `0` commits each on its own as before).
//!
//! Each such copy was a committed buffer of its own: a call into the kernel of
//! 1 to 3 ms on the title's render thread that binds the view asking for it. A
//! frame reset or the world's entry makes hundreds of them at once, a stall of
//! hundreds of milliseconds. Placing a buffer in a heap made already takes
//! microseconds.
//!
//! A copy is placed at the next free offset of the heap made last, and a range
//! is never placed twice: a heap is zeroed when it is made, so a copy starts
//! with zeroed bytes as a committed buffer did. When a copy does not fit, a new
//! heap is made and the last one is let go here: each placed copy holds its
//! heap (`crate::poolheap::hold`), so a heap goes with the last copy in it,
//! after the card is done with that copy. A copy larger than [`LARGEST`] is
//! committed as before, and so is one whose heap or placement the host refuses.
//!
//! **What heaps keep.** A copy that lives on keeps its whole heap, with the
//! ranges of copies gone before it. So the bytes of the copies alive and of
//! the heaps they keep are counted, and a heap is made only while the heaps
//! kept, with it, stay within twice the copies alive and [`SLACK`]
//! ([`may_grow`]). Past that a copy is committed on its own until copies are
//! let go: the heaps kept never pass twice the most bytes of copies alive at
//! once, the slack and the heap being filled.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, ID3D12Heap,
    ID3D12Resource,
};

/// The bytes of a heap.
const HEAP: u64 = 16 << 20;
/// The largest copy placed: one heap holds 16 of them at least.
const LARGEST: u64 = 1 << 20;
/// A buffer's placement alignment.
const ALIGN: u64 = 1 << 16;
/// What the heaps kept may hold past twice the copies alive.
const SLACK: u64 = 64 << 20;

/// `VCRR_OWNED_SLABS` (on unless an off word).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| vcrr_core::switch::on_unless_off("VCRR_OWNED_SLABS"))
}

/// The bytes of copies placed and alive, and of the heaps that hold them
/// (with the one placed in now).
#[derive(Default)]
struct Counts {
    live: AtomicU64,
    kept: AtomicU64,
}

static COUNTS: Counts = Counts { live: AtomicU64::new(0), kept: AtomicU64::new(0) };

/// `[live, kept]` bytes, for the driving line.
pub(crate) fn counts() -> [u64; 2] {
    [COUNTS.live.load(Relaxed), COUNTS.kept.load(Relaxed)]
}

/// A heap's share of `Counts::kept`, given back when the last copy in it and
/// the heap's turn as the one placed in are over.
struct Book {
    counts: &'static Counts,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.counts.kept.fetch_sub(HEAP, Relaxed);
    }
}

/// A copy's place: kept with the copy, it counts the copy's bytes as alive
/// and its heap as kept until the copy is let go.
pub(crate) struct Placed {
    book: Arc<Book>,
    bytes: u64,
}

impl Drop for Placed {
    fn drop(&mut self) {
        self.book.counts.live.fetch_sub(self.bytes, Relaxed);
    }
}

/// Where in a heap whose next free offset is `next` a buffer of `size` bytes
/// goes (the offset, and the next free one after it); `None` if it does not
/// fit.
fn fit(next: u64, size: u64) -> Option<(u64, u64)> {
    let at = next.checked_next_multiple_of(ALIGN)?;
    let end = at.checked_add(size.checked_next_multiple_of(ALIGN)?)?;
    (end <= HEAP).then_some((at, end))
}

/// Whether one more heap may be made for a copy of `size` bytes, with `live`
/// bytes of copies alive and `kept` bytes of heaps kept.
fn may_grow(live: u64, kept: u64, size: u64) -> bool {
    kept.saturating_add(HEAP) <= live.saturating_add(size).saturating_mul(2).saturating_add(SLACK)
}

/// The heap placed in now, and its next free offset.
struct Now<H> {
    heap: H,
    next: u64,
    book: Arc<Book>,
}

/// The heaps copies are placed in, of `H` (a host heap; a stand-in in the
/// tests).
struct Slabs<H> {
    counts: &'static Counts,
    now: Option<Now<H>>,
}

impl<H: Clone> Slabs<H> {
    /// A heap and an offset in it, never placed before, for a buffer of
    /// `size` bytes, made by `make` if the last does not hold it; `None` for
    /// a copy to commit on its own.
    fn place(&mut self, size: u64, make: impl FnOnce() -> Option<H>) -> Option<(H, u64, Placed)> {
        if size == 0 || size > LARGEST {
            return None;
        }
        let bytes = size.next_multiple_of(ALIGN);
        let counts = self.counts;
        if let Some(n) = self.now.as_mut()
            && let Some((at, end)) = fit(n.next, bytes)
        {
            n.next = end;
            counts.live.fetch_add(bytes, Relaxed);
            return Some((n.heap.clone(), at, Placed { book: n.book.clone(), bytes }));
        }
        // The last heap is let go here: the copies in it hold it.
        self.now = None;
        if !may_grow(counts.live.load(Relaxed), counts.kept.load(Relaxed), bytes) {
            return None;
        }
        let heap = make()?;
        counts.kept.fetch_add(HEAP, Relaxed);
        let book = Arc::new(Book { counts });
        let (at, end) = fit(0, bytes)?;
        counts.live.fetch_add(bytes, Relaxed);
        let placed = Placed { book: book.clone(), bytes };
        self.now = Some(Now { heap: heap.clone(), next: end, book });
        Some((heap, at, placed))
    }
}

static SLABS: Mutex<Slabs<ID3D12Heap>> = Mutex::new(Slabs { counts: &COUNTS, now: None });

/// A buffer for a copy of memory the GPU owns, placed with other copies in a
/// fresh range; `None` to commit it on its own.
pub(crate) fn owned_buffer(size: u64) -> Option<(ID3D12Resource, Placed)> {
    if size == 0 || size > LARGEST || !enabled() {
        return None;
    }
    let (heap, offset, placed) = SLABS.lock().unwrap_or_else(|e| e.into_inner()).place(size, make)?;
    let buffer = crate::host::host()?.owned_title_buffer(size, Some((&heap, offset)))?;
    crate::poolheap::hold(&buffer, &heap).then_some((buffer, placed))
}

fn make() -> Option<ID3D12Heap> {
    let host = crate::host::host()?;
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: HEAP,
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
            tracing::warn!(error = ?made.err(), "owned copies: no heap to place them in: each is made on its own (said once)")
        });
        return None;
    };
    crate::hostmem::heap(crate::hostmem::Pool::Copies, &heap);
    crate::host::name(&heap, || "GPU buffer copies".to_owned());
    tracing::debug!(
        live_mb = COUNTS.live.load(Relaxed) >> 20,
        kept_mb = COUNTS.kept.load(Relaxed) >> 20,
        "owned copies: a heap made for them"
    );
    Some(heap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts() -> &'static Counts {
        Box::leak(Box::default())
    }

    #[test]
    fn copies_share_a_heap_and_never_reuse_a_range() {
        let mut slabs = Slabs::<u32> { counts: counts(), now: None };
        let mut made = 0;
        let mut make = || {
            made += 1;
            Some(made)
        };
        let (h1, a, p1) = slabs.place(1000, &mut make).unwrap();
        let (h2, b, p2) = slabs.place(ALIGN + 1, &mut make).unwrap();
        assert_eq!((h1, h2), (1, 1), "one heap for both");
        assert_eq!((a, b), (0, ALIGN), "each range aligned and fresh");
        assert_eq!(slabs.counts.live.load(Relaxed), 3 * ALIGN);
        drop(p1);
        // A freed range is not placed again: the next goes past the last.
        let (_, c, _p3) = slabs.place(ALIGN, &mut make).unwrap();
        assert_eq!(c, 3 * ALIGN);
        drop(p2);
    }

    #[test]
    fn a_full_heap_makes_a_new_one_and_large_copies_are_committed() {
        let mut slabs = Slabs::<u32> { counts: counts(), now: None };
        let mut made = 0;
        let mut make = || {
            made += 1;
            Some(made)
        };
        let mut kept = Vec::new();
        for _ in 0..(HEAP / LARGEST) {
            kept.push(slabs.place(LARGEST, &mut make).unwrap());
        }
        assert!(kept.iter().all(|(h, ..)| *h == 1));
        let (h, at, _p) = slabs.place(ALIGN, &mut make).unwrap();
        assert_eq!((h, at), (2, 0), "a new heap once the last is full");
        assert_eq!(slabs.counts.kept.load(Relaxed), 2 * HEAP);
        assert!(slabs.place(LARGEST + 1, &mut make).is_none());
        assert!(slabs.place(0, &mut make).is_none());
    }

    #[test]
    fn heaps_kept_stay_within_twice_the_copies_alive_and_the_slack() {
        assert!(may_grow(0, 0, ALIGN));
        assert!(may_grow(0, SLACK - HEAP, ALIGN));
        assert!(!may_grow(0, SLACK, ALIGN), "no live copies: only the slack");
        assert!(may_grow(HEAP, SLACK + HEAP, ALIGN));
        // A heap whose copies are all gone gives its bytes back.
        let mut slabs = Slabs::<u32> { counts: counts(), now: None };
        let placed = slabs.place(ALIGN, || Some(7)).unwrap();
        assert_eq!(slabs.counts.kept.load(Relaxed), HEAP);
        slabs.now = None;
        drop(placed);
        assert_eq!(slabs.counts.kept.load(Relaxed), 0);
        assert_eq!(slabs.counts.live.load(Relaxed), 0);
    }

    #[test]
    fn a_refused_heap_commits_on_its_own() {
        let mut slabs = Slabs::<u32> { counts: counts(), now: None };
        assert!(slabs.place(ALIGN, || None).is_none());
        assert_eq!(slabs.counts.kept.load(Relaxed), 0);
        assert_eq!(slabs.counts.live.load(Relaxed), 0);
    }
}
