//! How much of a frame the card works, for whoever shows what limits the frames (F2, F9, the menu).
//!
//! NVIDIA's driver would say how busy the card was in the last moments. But a pause in those moments (a picture is taken, something is loaded) makes that
//! far too little: 33 % was said between frames of 25 ms with 24 ms of work in each. And the question goes into the driver's kernel part, whose lock the
//! window's present needs as well. So, as in the classic version, the clock is our own: while somebody asks, each of our lists takes the card's time where
//! it begins and where it ends, on every queue that draws or computes, those of generated pictures too; the time in which any of them ran, for each
//! frame, is held against how long frames usually take ([`super::frames::usual`]): one long pause changes neither. While nobody asks, no list has a
//! clock. ([`super::clock`] tells the kinds of work apart, and is for looking into it.)
//!
//! What other programs draw is not in it. `VCRR_CARD_BUSY=driver`: the driver is asked too, once a second, whether anybody sees the figure or not.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;

use super::recorder::Open;
use crate::d3d::err;

/// Lists that have a clock, by their number: the engine's, then the window's.
const LISTS: usize = 2048;
const WINDOWS: usize = 64;
const ALL: usize = LISTS + WINDOWS;
/// So long after the last question there still is one (it comes about twice a second).
const ASKED: Duration = Duration::from_secs(3);
/// An answer is about so many frames at least: the lists of the last ones are not through yet when they are counted.
const FRAMES: u32 = 30;
/// So long after the last work known all before it is known, in milliseconds. (Lists of several queues run beside each other, and the window's are heard
/// of when they are used again.)
const KNOWN: f64 = 250.0;

/// Where a list is with its clock.
const NONE: u8 = 0;
const BEGUN: u8 = 1;
const ENDED: u8 = 2;

struct Work {
    heap: ID3D12QueryHeap,
    answers: ID3D12Resource,
    /// The answers, for the processor.
    seen: usize,
    lists: [AtomicU8; ALL],
    sums: Mutex<Sums>,
    /// Queues that only compute have the same clock.
    one_clock: bool,
}

// SAFETY: D3D12 objects are free-threaded; a list's places are its own.
unsafe impl Send for Work {}
// SAFETY: as above.
unsafe impl Sync for Work {}

/// Of the frames since the last answer.
#[derive(Default)]
struct Sums {
    /// Ticks of a millisecond.
    rate: f64,
    frames: u32,
    busy: u64,
    /// From when to when lists ran that are not counted yet, the first to begin first; and when the last of all was through.
    ran: BinaryHeap<Reverse<(u64, u64)>>,
    newest: u64,
    /// Up to where the card's work is counted (nought: none is yet).
    last: u64,
    answer: Option<f32>,
}

impl Sums {
    /// The card worked from one tick to the other. (Told in any order; what overlaps counts once.)
    fn worked(&mut self, from: u64, to: u64) {
        if from < to {
            self.ran.push(Reverse((from, to)));
            self.newest = self.newest.max(to);
        }
    }

    /// A frame is over.
    fn frame(&mut self) {
        let known = self.newest.saturating_sub((KNOWN * self.rate) as u64);
        while let Some(&Reverse((from, to))) = self.ran.peek().filter(|ran| ran.0.1 <= known) {
            self.ran.pop();
            self.busy += to.saturating_sub(from.max(self.last));
            self.last = self.last.max(to);
        }
        self.frames += u32::from(self.last > 0);
    }

    /// How much of a frame the card works, in percent, if one usually takes `usual`.
    fn share(&mut self, usual: Duration) -> Option<f32> {
        if self.frames >= FRAMES && self.rate > 0.0 && !usual.is_zero() {
            let each = self.busy as f64 / self.rate / f64::from(self.frames);
            self.answer = Some((each / (usual.as_secs_f64() * 1000.0) * 100.0).min(100.0) as f32);
            (self.frames, self.busy) = (0, 0);
        }
        self.answer
    }

    fn forget(&mut self) {
        *self = Sums { rate: self.rate, ..Sums::default() };
    }
}

impl Work {
    fn new(device: &ID3D12Device) -> Result<Work, String> {
        let count = (2 * ALL) as u32;
        let of = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count, NodeMask: 0 };
        let there = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let desc = super::space::buffer_desc(u64::from(count) * 8, D3D12_RESOURCE_FLAG_NONE);
        // SAFETY: plain creations; the descriptions live for the calls. The buffer stays mapped as long as it lives.
        unsafe {
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).map_err(err("a queue to ask"))?;
            let rate = queue.GetTimestampFrequency().map_err(err("the card's clock"))? as f64 / 1000.0;
            let one_clock = one_clock(device, &queue, rate).unwrap_or(false);
            let (mut heap, mut answers): (Option<ID3D12QueryHeap>, Option<ID3D12Resource>) = (None, None);
            device.CreateQueryHeap(&of, &mut heap).map_err(err("timestamps"))?;
            device
                .CreateCommittedResource(&there, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut answers)
                .map_err(err("room for timestamps"))?;
            let (heap, answers) = (heap.ok_or("no timestamps")?, answers.ok_or("no room for timestamps")?);
            let mut seen = std::ptr::null_mut();
            answers.Map(0, None, Some(&mut seen)).map_err(err("timestamps for the processor"))?;
            Ok(Work { heap, answers, seen: seen as usize, lists: [const { AtomicU8::new(NONE) }; ALL], sums: Mutex::new(Sums { rate, ..Sums::default() }), one_clock })
        }
    }

    fn sums(&self) -> MutexGuard<'_, Sums> {
        self.sums.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begins(&self, list: &ID3D12GraphicsCommandList7, number: usize, asked: bool) {
        let Some(is) = self.lists.get(number) else { return };
        is.store(if asked { BEGUN } else { NONE }, Relaxed);
        if asked {
            // SAFETY: a list that is open; a place of its own in the heap.
            unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, 2 * number as u32) };
        }
    }

    fn ends(&self, list: &ID3D12GraphicsCommandList7, number: usize) {
        let Some(is) = self.lists.get(number).filter(|is| is.load(Relaxed) == BEGUN) else { return };
        let first = 2 * number as u32;
        // SAFETY: as above; the answers have a place for each.
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, first + 1);
            list.ResolveQueryData(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, first, 2, &self.answers, u64::from(first) * 8);
        }
        is.store(ENDED, Release);
    }

    fn discarded(&self, number: usize) {
        if let Some(is) = self.lists.get(number) {
            is.store(NONE, Release);
        }
    }

    fn landed(&self, number: usize) {
        if self.lists.get(number).is_some_and(|list| list.swap(NONE, AcqRel) == ENDED) {
            // SAFETY: the answers of this list, which the card has written: the list is through, and is not used again before this call is.
            let [from, to] = unsafe { ((self.seen + 16 * number) as *const [u64; 2]).read_volatile() };
            self.sums().worked(from, to);
        }
    }
}

/// Whether a queue that only computes tells the same time as `queue`, whose clock has `rate` ticks a millisecond.
///
/// # Safety
/// A live device and a queue of it.
unsafe fn one_clock(device: &ID3D12Device, queue: &ID3D12CommandQueue, rate: f64) -> windows::core::Result<bool> {
    let mut a_second = 0;
    // SAFETY: the caller's; plain questions with places for the answers.
    unsafe {
        let other: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COMPUTE, ..Default::default() })?;
        if windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut a_second) == 0 {
            return Ok(false);
        }
        let (mut card, mut here) = ([0u64; 2], [0u64; 2]);
        for (i, queue) in [queue, &other].into_iter().enumerate() {
            queue.GetClockCalibration(&mut card[i], &mut here[i])?;
        }
        let passed = here[1].wrapping_sub(here[0]) as i64 as f64 / a_second as f64 * 1000.0;
        let told = card[1].wrapping_sub(card[0]) as i64 as f64 / rate;
        Ok(other.GetTimestampFrequency()? == queue.GetTimestampFrequency()? && (told - passed).abs() < 1.0)
    }
}

static WORK: OnceLock<Option<Work>> = OnceLock::new();
/// Milliseconds of [`time`] until which there is a question.
static UNTIL: AtomicU64 = AtomicU64::new(0);

fn time() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn asked() -> bool {
    let until = UNTIL.load(Relaxed);
    until > 0 && time() < until
}

fn there() -> Option<&'static Work> {
    WORK.get()?.as_ref()
}

/// A list was opened.
#[inline]
pub(super) fn begins(open: &Open) {
    if let Some(work) = there() {
        work.begins(&open.list, open.number, asked());
    }
}

/// It is closed next.
#[inline]
pub(super) fn ends(open: &Open) {
    if let Some(work) = there() {
        work.ends(&open.list, open.number);
    }
}

/// The card is through with list `number`, which draws (0) or only computes.
#[inline]
pub(super) fn landed(kind: usize, number: usize) {
    if let Some(work) = there().filter(|work| kind == 0 || work.one_clock) {
        work.landed(number);
    }
}

/// The window's list `number`, which was just begun: the card is through with it as it was before. `computes`: it does nothing else.
pub(super) fn window_begins(list: &ID3D12GraphicsCommandList7, number: usize, computes: bool) {
    if let Some(work) = there().filter(|work| number < WINDOWS && (!computes || work.one_clock)) {
        work.landed(LISTS + number);
        work.begins(list, LISTS + number, asked());
    }
}

/// It is closed next.
pub(super) fn window_ends(list: &ID3D12GraphicsCommandList7, number: usize) {
    if let Some(work) = there().filter(|_| number < WINDOWS) {
        work.ends(list, LISTS + number);
    }
}

/// This window recording will never execute. In particular, a failed Close may have marked its query as ended.
pub(super) fn window_discarded(number: usize) {
    if let Some(work) = there().filter(|_| number < WINDOWS) {
        work.discarded(LISTS + number);
    }
}

pub(super) fn frame() {
    if let Some(work) = there() {
        let mut sums = work.sums();
        if asked() { sums.frame() } else { sums.forget() }
    }
}

/// How much of a frame the card works, in percent. Nothing in the first second somebody asks.
pub(super) fn share() -> Option<f32> {
    let device = &super::card::get()?.device;
    UNTIL.store(time() + ASKED.as_millis() as u64, Relaxed);
    let work = WORK.get_or_init(|| Work::new(device).inspect_err(|why| tracing::warn!("PC renderer: the card's work is not timed: {why}")).ok()).as_ref()?;
    work.sums().share(super::frames::usual())
}

/// Whether NVIDIA's driver is asked as well, all the time.
pub(super) fn by_driver() -> bool {
    static DRIVER: OnceLock<bool> = OnceLock::new();
    *DRIVER.get_or_init(|| std::env::var("VCRR_CARD_BUSY").is_ok_and(|v| v.trim() == "driver"))
}

/// Whether there can be no clock of our own on this card. (Nobody knows before the first question.)
pub(super) fn has_none() -> bool {
    WORK.get().is_some_and(Option::is_none)
}

/// How busy the card is, by the driver's word and by our own: a pause makes the driver's too little, and what other programs draw ours.
pub(super) fn busier(driver: Option<f32>, own: Option<f32>) -> Option<f32> {
    driver.into_iter().chain(own).reduce(f32::max)
}

#[cfg(test)]
mod tests {
    use super::super::testgpu::{Gpu, committed};
    use super::*;
    use windows::core::Interface;

    /// Frames of 25 ms with 24 ms of work in each, and a pause of 700 ms: the driver's count said 33 % there.
    #[test]
    fn a_pause_does_not_make_the_card_idle() {
        let mut sums = Sums { rate: 1000.0, ..Sums::default() };
        let usual = Duration::from_micros(25_200);
        let mut now = 1_000_000;
        for frame in 0..FRAMES {
            assert_eq!(sums.share(usual), None);
            // (Two lists, the second begun before the first is over.)
            sums.worked(now, now + 14_000);
            sums.worked(now + 12_000, now + 24_000);
            sums.frame();
            now += if frame == 12 { 700_000 } else { 25_200 };
        }
        // (The first of them were over before any work was known to be all there was.)
        assert_eq!(sums.share(usual), None);
        for _ in 0..FRAMES {
            sums.worked(now, now + 24_000);
            sums.frame();
            now += 25_200;
        }
        let own = sums.share(usual);
        assert!(own.is_some_and(|own| (95.0..96.0).contains(&own)), "{own:?}");
        assert_eq!(busier(Some(33.0), own), own);
        // Until there are enough frames again it stays; a card with little to do says so.
        assert_eq!(sums.share(usual), own);
        for _ in 0..2 {
            sums.share(usual);
            for _ in 0..FRAMES {
                sums.worked(now, now + 6_300);
                sums.frame();
                now += 25_200;
            }
        }
        assert_eq!(sums.share(usual).map(f32::round), Some(25.0));
        assert_eq!((busier(Some(98.0), Some(25.0)), busier(None, Some(25.0)), busier(Some(40.0), None), busier(None, None)), (Some(98.0), Some(25.0), Some(40.0), None));
        sums.forget();
        assert_eq!((sums.share(usual), sums.rate), (None, 1000.0));
    }

    /// Queues beside each other: what runs at the same time counts once, in whatever order it is heard of.
    #[test]
    fn queues_beside_each_other_count_once() {
        let usual = Duration::from_millis(25);
        let share = |late: bool| {
            let mut sums = Sums { rate: 1000.0, ..Sums::default() };
            let mut now = 1_000_000;
            let mut kept = Vec::new();
            for _ in 0..3 * FRAMES {
                sums.worked(now, now + 10_000);
                // (A generated picture: half of it beside the engine's work. Told two frames later, if at all late.)
                kept.push((now + 5_000, now + 15_000));
                if !late || kept.len() > 2 {
                    let (from, to) = kept.remove(0);
                    sums.worked(from, to);
                }
                sums.frame();
                now += 25_000;
            }
            sums.share(usual).unwrap()
        };
        assert!([share(false), share(true)].iter().all(|s| (s - 60.0).abs() < 1.5), "{} {}", share(false), share(true));
    }

    #[test]
    fn a_discarded_window_query_never_reads_the_previous_list() {
        let Some(gpu) = super::super::screen::tests::presentation_test_gpu() else {
            eprintln!("skipped: no D3D12 WARP device for the discarded query test");
            return;
        };
        // Work is local to this test; it never initializes the process-wide clock.
        let work = Work::new(&gpu.device).expect("timestamps");
        let number = LISTS + 1;
        let bytes = 4 << 20;
        let [from, to] = [(); 2].map(|()| committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, bytes, D3D12_RESOURCE_FLAG_NONE));
        gpu.run(|list| {
            work.begins(list, number, true);
            // SAFETY: buffers of this size, used only by this list.
            unsafe { list.CopyBufferRegion(&to, 0, &from, 0, bytes) };
            work.ends(list, number);
        });
        work.landed(number);
        assert_eq!(work.sums().ran.len(), 1, "the earlier, executed list left a real timestamp interval");

        // Record new queries at the same place, without executing them.
        // SAFETY: a newly created list and allocator, never sent to a queue.
        let (allocator, list): (ID3D12CommandAllocator, ID3D12GraphicsCommandList) = unsafe {
            let allocator = gpu.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list = gpu.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            (allocator, list)
        };
        let list: ID3D12GraphicsCommandList7 = list.cast().unwrap();
        work.begins(&list, number, true);
        work.ends(&list, number);
        assert_eq!(work.lists[number].load(Relaxed), ENDED);
        work.discarded(number);
        work.landed(number);
        assert_eq!(work.sums().ran.len(), 1, "the discarded recording did not count the old interval again");
        assert_eq!(work.lists[number].load(Relaxed), NONE);
        drop(list);
        drop(allocator);
    }

    #[test]
    fn a_list_is_timed_from_its_beginning_to_its_end() {
        let Some(gpu) = Gpu::get() else { return };
        let work = Work::new(&gpu.device).expect("timestamps");
        let bytes = 32 << 20;
        let [from, to] = [(); 2].map(|()| committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, bytes, D3D12_RESOURCE_FLAG_NONE));
        let run = |number, asked| {
            gpu.run(|list| {
                let list: ID3D12GraphicsCommandList7 = list.cast().unwrap();
                work.begins(&list, number, asked);
                // SAFETY: buffers of this size; nobody else uses them.
                unsafe { list.CopyBufferRegion(&to, 0, &from, 0, bytes) };
                work.ends(&list, number);
            });
            work.landed(number);
            work.sums().ran.iter().map(|ran| ran.0.1 - ran.0.0).sum::<u64>()
        };
        assert_eq!((run(5, false), run(ALL, true)), (0, 0));
        let one = run(5, true);
        assert!(one > 0 && run(9, true) > one && run(LISTS, true) > one);
        // (It lands once.)
        let before = work.sums().ran.len();
        work.landed(9);
        assert_eq!((work.sums().ran.len(), before), (3, 3));
        // (Queues that compute tell the same time on every card seen so far; where they do not, their lists are left out.)
        eprintln!("one clock: {}", work.one_clock);
        let said = gpu.complaints();
        assert!(said.is_empty(), "{}", said.join(" | "));
    }
}
