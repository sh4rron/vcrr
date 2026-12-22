//! Submit ahead (`VCRR_SUBMIT_AHEAD`, on unless set to an off word): the title's
//! queue submissions, and the queue `Signal` and `Wait` calls it makes while any
//! are still to run, run in the order of its calls on one layer thread
//! (`vcrr-submit-ahead`), so its `ExecuteCommandLists` returns as soon as the
//! host sides of its lists are taken.
//!
//! The title's thread is where it records and sends its frame: with the layer's
//! preparation of each submission (copies, tables, the host's own
//! `ExecuteCommandLists`) on that thread, about 7 ms of its frame went to the
//! calls (Series X, `VCRR_CARD_TIMES`), and the card stood with nothing sent for
//! 8-13 ms a frame waiting for what came behind them.
//!
//! What stays on the title's thread, at `ExecuteCommandLists` ([`crate::queue`]):
//! what reads the title's lists, which it may reset once the call returns: the
//! frame's heap pass list ([`crate::heapahead::before`]), the host sides taken
//! off the lists (`crate::list::detach`, and `crate::list::detach_parts` from the
//! first list cut at a memory value wait) and frame generation's note of an
//! upscaler dispatch. What the queue does with them next (send them to the card,
//! or hold them behind its waits) runs here, behind everything queued before.
//!
//! The title's thread waits until all it queued has run ([`drain`]) at its
//! present, at a queue's last release, at a blocking `SetEventOnCompletion`
//! with no event and at a submission with no queue. Fences still move only when
//! the card has run the work, so the title's own waits keep their order.
//!
//! Off when the host does not send late (`VCRR_GPU_TIMING`), and in diagnostics
//! builds, whose record of the submission order reads the title's lists at the
//! call.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Instant;

/// Calls the line holds at most: past it the title's thread waits for room
/// (counted).
const MOST_QUEUED: usize = 64;

/// Whether submit ahead runs: the switch, on a host that sends late, outside
/// diagnostics builds.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if cfg!(feature = "diagnostics") || !crate::perf_flags::submit_ahead() {
            return false;
        }
        if !crate::host::late() {
            tracing::warn!("submit ahead (VCRR_SUBMIT_AHEAD): needs late sends, and VCRR_GPU_TIMING is set; off");
            return false;
        }
        true
    })
}

/// A call queued for `vcrr-submit-ahead`.
enum Work {
    /// A title submission whose lists' host sides are taken.
    Lists(crate::queue::Ahead),
    /// A queue's `Signal` or `Wait`.
    Call(Box<dyn FnOnce() + Send>),
}

/// The calls not yet run, oldest first, and how many were queued and have run.
struct Line {
    queue: VecDeque<(Work, Instant)>,
    pushed: u64,
    done: u64,
}

static LINE: Mutex<Line> = Mutex::new(Line { queue: VecDeque::new(), pushed: 0, done: 0 });
/// Told when a call is queued.
static GIVEN: Condvar = Condvar::new();
/// Told when a call has run (drains and a title thread waiting for room).
static RAN: Condvar = Condvar::new();
/// [`Line::pushed`] and [`Line::done`] for [`busy`] without the lock (set under it).
static PUSHED: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Whether this thread is `vcrr-submit-ahead`.
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

fn lock() -> std::sync::MutexGuard<'static, Line> {
    LINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether calls queued have not all run yet (never when off).
pub(crate) fn busy() -> bool {
    PUSHED.load(SeqCst) != DONE.load(SeqCst)
}

/// Where the title's thread waited for the line ([`drain`]).
#[derive(Clone, Copy)]
pub(crate) enum Drain {
    Present = 0,
    Fence = 1,
    Release = 2,
    Other = 3,
}

// The counts behind the line ([`line`]), since the last one.
const CALLS: usize = 0;
const LISTS: usize = 1;
const OTHER: usize = 2;
const TAKE_US: usize = 3;
const RUN_US: usize = 4;
const DELAY_US: usize = 5;
const DELAY_MOST_US: usize = 6;
const QUEUED_MOST: usize = 7;
const FULL: usize = 8;
const FULL_US: usize = 9;
const RUNS: usize = 10;
/// Drains that waited and their microseconds, by [`Drain`] (two each).
const DRAINS: usize = 11;
/// Calls begun more than [`LATE_US`] after they were queued.
const LATE: usize = DRAINS + 8;
const N: usize = LATE + 1;

/// A call begun this long after it was queued is counted late ([`LATE`]).
const LATE_US: u64 = 8_000;

static STATS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

fn add(i: usize, n: u64) {
    STATS[i].fetch_add(n, Relaxed);
}

/// Starts `vcrr-submit-ahead` once: false if it could not be started (calls then
/// run where they are made).
fn started() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| match std::thread::Builder::new().name("vcrr-submit-ahead".into()).spawn(worker) {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(error = %e, "submit ahead (VCRR_SUBMIT_AHEAD): no thread for it; calls run on the title's");
            false
        }
    })
}

/// Queues `work` behind every call queued before it.
fn push(work: Work) {
    if !started() {
        run(work);
        return;
    }
    let mut line = lock();
    if line.queue.len() >= MOST_QUEUED {
        let began = Instant::now();
        while line.queue.len() >= MOST_QUEUED {
            line = RAN.wait(line).unwrap_or_else(|e| e.into_inner());
        }
        add(FULL, 1);
        add(FULL_US, began.elapsed().as_micros() as u64);
    }
    line.queue.push_back((work, Instant::now()));
    line.pushed += 1;
    PUSHED.store(line.pushed, SeqCst);
    STATS[QUEUED_MOST].fetch_max(line.queue.len() as u64, Relaxed);
    drop(line);
    GIVEN.notify_one();
}

/// Queues a title submission whose lists' host sides are taken (taking them
/// began at `began`).
pub(crate) fn push_lists(ahead: crate::queue::Ahead, began: Instant) {
    add(CALLS, 1);
    add(LISTS, ahead.lists() as u64);
    push(Work::Lists(ahead));
    add(TAKE_US, began.elapsed().as_micros() as u64);
}

/// Queues a queue's `Signal` or `Wait` behind the calls not yet run ([`busy`]).
pub(crate) fn push_call(call: impl FnOnce() + Send + 'static) {
    add(OTHER, 1);
    push(Work::Call(Box::new(call)));
}

/// Waits until every call queued before now has run. Nothing to do on
/// `vcrr-submit-ahead` itself or with nothing queued.
pub(crate) fn drain(why: Drain) {
    if !busy() || WORKER.get() {
        return;
    }
    wait_all(why);
}

fn wait_all(why: Drain) {
    let began = Instant::now();
    let mut line = lock();
    let target = line.pushed;
    if line.done >= target {
        return;
    }
    while line.done < target {
        line = RAN.wait(line).unwrap_or_else(|e| e.into_inner());
    }
    drop(line);
    add(DRAINS + 2 * why as usize, 1);
    add(DRAINS + 2 * why as usize + 1, began.elapsed().as_micros() as u64);
}

fn run(work: Work) {
    match work {
        Work::Lists(ahead) => ahead.run(),
        Work::Call(call) => call(),
    }
}

/// `vcrr-submit-ahead`: runs the queued calls one at a time, oldest first.
fn worker() {
    WORKER.set(true);
    crate::host::frame_thread();
    // As the title's own submitting thread: what it queued is not held behind
    // bulk work.
    // SAFETY: GetCurrentThread is this thread's pseudo handle.
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    loop {
        let (work, at, ran_count) = {
            let mut line = lock();
            let (mut work, at) = loop {
                if let Some(next) = line.queue.pop_front() {
                    break next;
                }
                line = GIVEN.wait(line).unwrap_or_else(|e| e.into_inner());
            };
            let mut ran_count = 1u64;
            if let Work::Lists(ref mut first) = work {
                while let Some((Work::Lists(next), _)) = line.queue.front() {
                    if !first.can_coalesce(next) {
                        break;
                    }
                    if let Some((Work::Lists(next), _)) = line.queue.pop_front() {
                        first.coalesce(next);
                        ran_count += 1;
                    }
                }
            }
            (work, at, ran_count)
        };
        RAN.notify_all();
        let delay = at.elapsed().as_micros() as u64;
        add(RUNS, ran_count);
        add(DELAY_US, delay);
        STATS[DELAY_MOST_US].fetch_max(delay, Relaxed);
        if delay > LATE_US {
            add(LATE, 1);
        }
        let began = Instant::now();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(work))).is_err() {
            // As at the title's own calls, where nothing may unwind.
            tracing::error!("submit ahead (VCRR_SUBMIT_AHEAD): a queued title call panicked; ending the run");
            std::process::abort();
        }
        add(RUN_US, began.elapsed().as_micros() as u64);
        {
            let mut line = lock();
            line.done += ran_count;
            DONE.store(line.done, SeqCst);
        }
        RAN.notify_all();
    }
}

/// With the frame line: what submit ahead did a frame since the last one.
pub(crate) fn line(frames: f64) {
    if !on() || frames <= 0.0 {
        return;
    }
    let s: [u64; N] = std::array::from_fn(|i| STATS[i].swap(0, Relaxed));
    let per = |v: u64| v as f64 / frames;
    let ms = |us: u64| us as f64 / 1e3 / frames;
    let runs = s[RUNS].max(1);
    let drain = |d: Drain| (per(s[DRAINS + 2 * d as usize]), ms(s[DRAINS + 2 * d as usize + 1]));
    let (present, fence, release, other) =
        (drain(Drain::Present), drain(Drain::Fence), drain(Drain::Release), drain(Drain::Other));
    tracing::info!(
        "submit ahead (VCRR_SUBMIT_AHEAD), a frame over {frames:.0} frames: {:.1} title submissions ({:.1} lists) \
         and {:.1} signals and waits behind them; on the title's threads {:.3} ms taking the lists, {:.3} ms waiting \
         at the present ({:.1}), {:.3} at a fence ({:.1}), {:.3} at a queue's release ({:.1}), {:.3} elsewhere \
         ({:.1}), {:.3} for room in a full line ({:.1}); on vcrr-submit-ahead {:.3} ms running them, begun {:.3} ms \
         after they were queued on average and {:.3} at most, {} begun over 8 ms late; at most {} calls queued",
        per(s[CALLS]),
        per(s[LISTS]),
        per(s[OTHER]),
        ms(s[TAKE_US]),
        present.1,
        present.0,
        fence.1,
        fence.0,
        release.1,
        release.0,
        other.1,
        other.0,
        ms(s[FULL_US]),
        per(s[FULL]),
        ms(s[RUN_US]),
        s[DELAY_US] as f64 / 1e3 / runs as f64,
        s[DELAY_MOST_US] as f64 / 1e3,
        s[LATE],
        s[QUEUED_MOST],
    );
}

#[cfg(test)]
mod tests {
    use super::{Drain, Work, busy, push, wait_all};
    use std::sync::{Arc, Mutex};

    /// Calls run in the order they were queued, past a full line too, and a
    /// drain returns only when all of them have run.
    #[test]
    fn calls_run_in_order_and_a_drain_waits_for_them() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        for i in 0..200u32 {
            let seen = Arc::clone(&seen);
            push(Work::Call(Box::new(move || {
                if i % 50 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                seen.lock().unwrap().push(i);
            })));
        }
        wait_all(Drain::Other);
        assert_eq!(*seen.lock().unwrap(), (0..200).collect::<Vec<_>>());
        assert!(!busy());
    }
}
