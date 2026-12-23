//! The title's async compute contexts, shared by the recording threads'
//! tasks.
//!
//! The title gives each of its five recording threads a graphics and a
//! compute context. Every context has a number of twelve, by which many of
//! its objects have an array, and a queue slot of twelve, whose counter the
//! other queues wait for. With the render thread's context and eight
//! recording threads three numbers and slots are left, so three compute
//! contexts are made, and a task that records into one has it from its begin
//! to its end: the title begins a compute context when a task starts and
//! submits it before the task's graphics work ends, and nothing in it is a
//! thread's.
//!
//! A later task can wait for the earlier ones while it records: the title
//! shares its command memory out in the tasks' order, and only the first task
//! that is not done may always go on. So one context is kept for the first
//! task of that order that still needs one, and a later task takes the last
//! one only where there is no such task.
//!
//! Which tasks those are is learned: a task's function that recorded nothing
//! into the context for [`LEARN`] runs has its thread's spare context from
//! then on, and one of the shared ones again after the run it recorded in. A
//! spare has the number of its thread's graphics context, which no other
//! thread uses at the same time, and the slot of a shared one. So whatever a
//! task records reaches the compute queue, and what other tasks wait for is
//! always signaled.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use vcrr_game::subrender::{AsyncContexts, Subrender};

/// The numbers the title has for its contexts, and the queue slots.
const NUMBERS: usize = 12;
/// The first queue slot of the title's compute contexts; those before it are
/// the graphics contexts' of its five recording threads.
const FIRST_SLOT: usize = 5;
/// Runs of a task's function with a shared context before it goes without.
const LEARN: u32 = 16;
/// A wait for a context as long as this is worth a line in the log.
const PATIENCE: Duration = Duration::from_secs(2);

/// The compute contexts there can be beside `threads` recording threads'
/// graphics contexts and the render thread's.
fn most(threads: usize) -> usize {
    NUMBERS.saturating_sub(1 + threads).min(threads)
}

/// The queue slots left for compute contexts, a bit for each from
/// [`FIRST_SLOT`]: `threads` graphics contexts have the first ones, the
/// render thread's the last.
fn slots(threads: usize) -> u8 {
    (threads.max(FIRST_SLOT)..NUMBERS - 1).fold(0, |bits, slot| bits | 1 << (slot - FIRST_SLOT))
}

/// What is known of a task's function.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Task {
    runs: u32,
    records: bool,
}

impl Task {
    fn needs_one(self) -> bool {
        self.records || self.runs < LEARN
    }

    fn ran(&mut self, recorded: bool) {
        self.records |= recorded;
        self.runs = self.runs.saturating_add(1);
    }
}

/// A task's function, the title's number of the task, and which part of a
/// task we split.
pub(super) type Key = (usize, u32, u8);

/// Whether a task takes one of `free` contexts now: `earlier` says whether a
/// task before it still needs one.
fn takes(free: usize, earlier: impl FnOnce() -> bool) -> bool {
    free > 1 || (free == 1 && !earlier())
}

#[derive(Default)]
struct Free {
    contexts: Vec<usize>,
    /// The records of the tasks that have the others.
    holders: Vec<usize>,
}

struct Pool {
    base: usize,
    at: AsyncContexts,
    threads: usize,
    /// Where the threads' records are now, and a record's size.
    records: (usize, usize),
    /// The calls so far that made a recording thread's compute context.
    calls: AtomicUsize,
    /// The queue slots of the shared contexts, as bits.
    shared: Mutex<Vec<u8>>,
    free: Mutex<Free>,
    back: Condvar,
    tasks: Mutex<HashMap<Key, Task>>,
    lent: AtomicU64,
    spare: AtomicU64,
    waited_us: AtomicU64,
}

static POOL: OnceLock<Pool> = OnceLock::new();

/// Whether the title's async compute has a queue of the host's that runs at
/// the same time as the graphics queue.
pub(super) fn wanted() -> bool {
    vcrr_gpu::compute_queue()
}

/// `homes`: where each of the title's arrays by thread is now
/// ([`Subrender::tables`]).
pub(super) fn start(s: &Subrender, base: usize, homes: &[usize], threads: usize) -> Result<(), String> {
    let at = s.async_contexts;
    let moved = s.tables.iter().zip(homes).find(|(t, _)| t.rva == at.records);
    let (table, &home) = moved.ok_or("the threads' records are none of the moved arrays")?;
    let _ = POOL.set(Pool {
        base,
        at,
        threads,
        records: (home, table.stride),
        calls: AtomicUsize::new(0),
        shared: Mutex::new(Vec::new()),
        free: Mutex::new(Free::default()),
        back: Condvar::new(),
        tasks: Mutex::new(HashMap::new()),
        lent: AtomicU64::new(0),
        spare: AtomicU64::new(0),
        waited_us: AtomicU64::new(0),
    });
    Ok(())
}

/// In place of the call that makes a recording thread's compute context, once
/// for each of them in order: makes the shared ones first, one a call, then
/// the thread's spare, which the title keeps for the thread.
pub(super) extern "system" fn made(a: usize, b: usize, c: usize, d: usize) -> usize {
    let Some(pool) = POOL.get() else { return 0 };
    let make = target(pool.base, &pool.at.make);
    // SAFETY: the function the title's own call names.
    let make = unsafe { std::mem::transmute::<usize, extern "system" fn(usize, usize, usize, usize) -> usize>(make) };
    let thread = pool.calls.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the title's masks of free numbers and slots, which it changes
    // with locked instructions; a thread's record holds its graphics context,
    // made right before this call; both contexts are the title's, whole.
    unsafe {
        let numbers = &*((pool.base + pool.at.numbers) as *const AtomicU16);
        let free_slots = &*((pool.base + pool.at.slots) as *const AtomicU8);
        if thread == 0 {
            free_slots.store(slots(pool.threads), Ordering::Release);
        }
        let mut shared = pool.shared.lock().unwrap_or_else(|e| e.into_inner());
        if thread < most(pool.threads) {
            let context = make(a, b, c, d);
            if context != 0 {
                let slot = ((context + pool.at.slot_at) as *const u8).read() as usize;
                shared.push(1 << (slot - FIRST_SLOT));
                pool.free.lock().unwrap_or_else(|e| e.into_inner()).contexts.push(context);
            }
        }
        if shared.is_empty() {
            return 0;
        }
        let graphics = ((pool.records.0 + thread * pool.records.1 + pool.at.graphics_at) as *const usize).read();
        let number = ((graphics + pool.at.number_at) as *const u32).read();
        let kept = (
            numbers.swap(1 << number, Ordering::AcqRel),
            free_slots.swap(shared[thread % shared.len()], Ordering::AcqRel),
        );
        let spare = make(a, b, c, d);
        numbers.store(kept.0, Ordering::Release);
        free_slots.store(kept.1, Ordering::Release);
        spare
    }
}

fn target(base: usize, call: &vcrr_game::mips::CallSite) -> usize {
    let rel = i32::from_le_bytes([call.bytes[1], call.bytes[2], call.bytes[3], call.bytes[4]]);
    (base + call.rva + 5).wrapping_add_signed(rel as isize)
}

/// Runs the task of `record` with one of the shared compute contexts where it
/// may record into it, else with the thread's `own`. `key`: what tells a
/// record's task from others.
pub(super) fn with(record: usize, key: impl Fn(usize) -> Key, own: usize, task: impl FnOnce(usize) -> u64) -> u64 {
    let Some(pool) = POOL.get() else { return task(own) };
    let mine = key(record);
    let shared = pool.needs_one(mine).then(|| pool.borrow(record, &key));
    let context = shared.unwrap_or(own);
    let result = task(context);
    // SAFETY: a context of the title's, this thread's until it is given back.
    let recorded = context != 0 && unsafe { ((context + pool.at.recorded_at) as *const u8).read() } == 1;
    pool.note(mine, recorded, shared.is_some());
    if let Some(context) = shared {
        let mut free = pool.free.lock().unwrap_or_else(|e| e.into_inner());
        free.contexts.push(context);
        free.holders.retain(|holder| *holder != record);
    }
    // Also without one: a task that is done may have been the one a waiting
    // task let go first.
    pool.back.notify_all();
    result
}

impl Pool {
    fn needs_one(&self, key: Key) -> bool {
        self.tasks.lock().unwrap_or_else(|e| e.into_inner()).get(&key).copied().unwrap_or_default().needs_one()
    }

    /// Whether a task before `record` in the title's order is not done, may
    /// need a context and has none.
    fn earlier_needs_one(&self, record: usize, holders: &[usize], key: &impl Fn(usize) -> Key) -> bool {
        (self.base + self.at.tasks..record).step_by(self.at.task).any(|other| {
            // SAFETY: a record of the title's array, which it filled before
            // this one; its byte is written once, by the task's thread.
            let done = unsafe { ((other + self.at.done_at) as *const u8).read_volatile() } != 0;
            !done && !holders.contains(&other) && self.needs_one(key(other))
        })
    }

    fn borrow(&self, record: usize, key: &impl Fn(usize) -> Key) -> usize {
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        let since = Instant::now();
        let mut waited = false;
        while !takes(free.contexts.len(), || self.earlier_needs_one(record, &free.holders, key)) {
            waited = true;
            let (guard, out) = self.back.wait_timeout(free, PATIENCE).unwrap_or_else(|e| e.into_inner());
            free = guard;
            if out.timed_out() {
                let name = |record: usize| {
                    let k = key(record);
                    format!("{:#x}/{:#x}/{}", k.0.wrapping_sub(self.base), k.1, k.2)
                };
                let holders: Vec<String> = free.holders.iter().map(|&holder| name(holder)).collect();
                tracing::warn!("async compute: task {} has waited {:?} for a compute context; they are with {holders:?}", name(record), since.elapsed());
            }
        }
        if waited {
            self.waited_us.fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
        }
        free.holders.push(record);
        let context = free.contexts.pop().unwrap_or(0);
        drop(free);
        // A task behind this one may take the next now.
        self.back.notify_all();
        context
    }

    fn note(&self, key: Key, recorded: bool, shared: bool) {
        let mut tasks = self.tasks.lock().unwrap_or_else(|e| e.into_inner());
        let task = tasks.entry(key).or_default();
        let before = *task;
        task.ran(recorded);
        if task.records != before.records {
            tracing::debug!(
                "async compute: task {:#x} number {:#x} part {} records into its compute context ({}, run {})",
                key.0.wrapping_sub(self.base), key.1, key.2, if shared { "a shared one" } else { "its thread's spare" }, task.runs
            );
        }
        let runs = if shared { &self.lent } else { &self.spare }.fetch_add(1, Ordering::Relaxed) + 1;
        if shared && runs.is_multiple_of(20_000) {
            tracing::debug!(
                "async compute: {} of {} tasks record into a compute context; {runs} runs with a shared one, {} with a spare, {:.1} ms waited for one in all",
                tasks.values().filter(|t| t.records).count(),
                tasks.len(),
                self.spare.load(Ordering::Relaxed),
                self.waited_us.load(Ordering::Relaxed) as f64 / 1000.0
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contexts_fit_the_titles_numbers() {
        for threads in 1..=8 {
            assert!(1 + threads + most(threads) <= NUMBERS);
        }
        assert_eq!((most(5), most(6), most(7), most(8)), (5, 5, 4, 3));
    }

    /// A shared compute context in the slot of a graphics context of another
    /// thread loses the signals the graphics queue waits for.
    #[test]
    fn no_compute_context_has_the_slot_of_a_graphics_context() {
        assert_eq!((slots(5), slots(6), slots(7), slots(8)), (0x3F, 0x3E, 0x3C, 0x38));
        for threads in 5..=8 {
            assert!(slots(threads).count_ones() as usize >= most(threads));
            assert!((slots(threads).trailing_zeros() as usize) + FIRST_SLOT >= threads);
        }
    }

    #[test]
    fn the_last_context_is_for_the_first_task_that_needs_one() {
        assert!(!takes(0, || false));
        assert!(!takes(1, || true));
        assert!(takes(1, || false));
        assert!(takes(2, || true));
    }

    #[test]
    fn a_task_has_its_threads_spare_only_once_it_is_known() {
        let mut task = Task::default();
        for _ in 0..LEARN {
            assert!(task.needs_one());
            task.ran(false);
        }
        assert!(!task.needs_one());
        task.ran(true);
        assert!(task.needs_one());
        for _ in 0..LEARN {
            task.ran(false);
        }
        assert!(task.needs_one());
    }
}
