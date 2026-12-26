//! The order the recorders take a frame's tasks in.
//!
//! The render thread registers the tasks' lists in the title's order: it
//! waits for the first task, registers it, waits for the second, and so on.
//! A task that ends last holds back all that is registered behind it, and
//! the render thread then does that alone, with every recorder idle: 4.7 ms
//! of a 33 ms frame in the city, where the tasks in the middle of the order
//! (short, so taken last) ended last.
//!
//! So a task's rank is its own length and the time of the registrations
//! from it on ([`by_finish`]): the time from its beginning to the frame's
//! end, if nothing else held it up. Both are measured as the title runs.
//!
//! The pages lists are recorded into are counted: with none left a task
//! stands still until the render thread comes to it, and only then gets all
//! it asks for. Were every recorder on such a task while an earlier one has
//! not begun, the frame would never end. So one recorder always keeps to the
//! title's order ([`next`]).

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use vcrr_game::subrender::Subrender;

/// The most places of the title's array of tasks that are looked at.
const PLACES: usize = 128;

/// Where the title keeps the records of a frame's tasks, their size, and the
/// place in one of the batch its recording left.
static RECORDS: AtomicUsize = AtomicUsize::new(0);
static RECORD: AtomicUsize = AtomicUsize::new(0);
const BATCH_AT: usize = 0x10;

/// The tasks of the frame, and the first not registered yet.
static TASKS: AtomicUsize = AtomicUsize::new(0);
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The places of the tasks the recorders are on, a bit each.
static RUNNING: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// What the registration of the task at each place takes, in nanoseconds: a
/// running mean of the last frames.
static REGISTRATION: [AtomicU32; PLACES] = [const { AtomicU32::new(0) }; PLACES];

pub(super) fn start(s: &Subrender, base: usize) {
    RECORD.store(s.async_contexts.task, Relaxed);
    RECORDS.store(base + s.async_contexts.tasks, Relaxed);
}

/// The place of the record `task` in the title's order.
pub(super) fn place(task: usize) -> Option<usize> {
    let (records, record) = (RECORDS.load(Relaxed), RECORD.load(Relaxed));
    let place = task.checked_sub(records)?.checked_div(record)?;
    (place < PLACES).then_some(place)
}

/// The tasks at the places `first` to `last` are handed to the recorders;
/// place 0 begins a frame.
pub(super) fn handed_out(first: usize, last: usize) {
    if first == 0 {
        NEXT.store(0, Relaxed);
        TASKS.store(0, Relaxed);
        for half in 0..2 {
            RUNNING[half].store(0, Relaxed);
        }
    }
    TASKS.fetch_max(last + 1, Relaxed);
}

/// The render thread's registration of one task's batch, timed until dropped.
pub(crate) struct Registering(usize, Instant);

/// The registration of `batch` begins, if it is that of a task: the title
/// also registers batches of its own while it registers a task's.
pub(crate) fn registering(batch: usize) -> Option<Registering> {
    let (records, record) = (RECORDS.load(Relaxed), RECORD.load(Relaxed));
    let (next, tasks) = (NEXT.load(Relaxed), TASKS.load(Relaxed));
    let place = (next..tasks).find(|place| {
        // SAFETY: a record of the title's array, which it filled before it
        // handed the frame's tasks out.
        let left: usize = unsafe { ((records + place * record + BATCH_AT) as *const usize).read_volatile() };
        left != 0 && batch.wrapping_sub(left) < 0x40
    })?;
    NEXT.store(place + 1, Relaxed);
    Some(Registering(place, Instant::now()))
}

impl Drop for Registering {
    fn drop(&mut self) {
        let took = u32::try_from(self.1.elapsed().as_nanos()).unwrap_or(u32::MAX).min(5_000_000);
        let mean = &REGISTRATION[self.0];
        let before = mean.load(Relaxed);
        mean.store(if before == 0 { took } else { before - before / 8 + took / 8 }, Relaxed);
    }
}

/// For each place, the microseconds of the registrations from it to the last
/// handed out.
pub(super) fn behind() -> [u32; PLACES] {
    let mut all = [0; PLACES];
    let mut sum = 0;
    for place in (0..TASKS.load(Relaxed)).rev() {
        sum += REGISTRATION[place].load(Relaxed);
        all[place] = sum / 1000;
    }
    all
}

/// Puts `tasks` (a record, its length in microseconds, its place in the
/// queue) in the order they are taken in: the longest way to the frame's end
/// first, and the title's order among equals.
pub(super) fn by_finish(tasks: &mut [(usize, u32, u8)], behind: impl Fn(usize) -> u32) {
    for task in tasks.iter_mut() {
        task.1 += behind(task.0);
    }
    tasks.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
}

/// A recorder takes the task at `place`; under the queue's lock.
pub(super) fn taken(place: usize) {
    RUNNING[place / 64].fetch_or(1 << (place % 64), Relaxed);
}

/// The recording of the task at `place` is over.
pub(super) fn done(place: usize) {
    RUNNING[place / 64].fetch_and(!(1 << (place % 64)), Relaxed);
}

/// How many tasks are being recorded whose place is after `place`.
pub(super) fn running_after(place: usize) -> usize {
    let all = u128::from(RUNNING[1].load(Relaxed)) << 64 | u128::from(RUNNING[0].load(Relaxed));
    (all >> place >> 1).count_ones() as usize
}

/// Which of the `waiting` tasks (their places, and whether they can begin,
/// in the order they are to be taken in) one of `threads` recorders takes.
pub(super) fn next(waiting: &[(usize, bool)], running_after: impl Fn(usize) -> usize, threads: usize) -> usize {
    let Some((earliest, &(place, _))) = waiting.iter().enumerate().min_by_key(|(_, task)| task.0) else { return 0 };
    if running_after(place) + 1 >= threads {
        return earliest;
    }
    waiting.iter().position(|task| task.1).unwrap_or(earliest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_recorder_keeps_to_the_titles_order() {
        // Places 9, 4 and 7 wait in this order; six others run after place 4.
        let waiting = [(9, true), (4, true), (7, true)];
        assert_eq!(next(&waiting, |_| 5, 7), 0);
        assert_eq!(next(&waiting, |place| if place == 4 { 6 } else { 0 }, 7), 1);
        // Also when the earliest cannot begin yet: what it waits for is running.
        assert_eq!(next(&[(9, true), (4, false)], |_| 6, 7), 1);
    }

    #[test]
    fn a_task_that_cannot_begin_is_stepped_over_while_another_can() {
        assert_eq!(next(&[(9, false), (4, false), (7, true)], |_| 0, 7), 2);
        assert_eq!(next(&[(9, false), (4, false)], |_| 0, 7), 1);
    }

    #[test]
    fn a_running_task_is_after_the_places_below_its_own_only() {
        for place in [3, 63, 64, 127] {
            taken(place);
        }
        assert_eq!([0, 3, 62, 63, 64, 126, 127].map(running_after), [4, 3, 3, 2, 1, 1, 0]);
        for place in [3, 63, 64, 127] {
            done(place);
        }
        assert_eq!(running_after(0), 0);
    }

    #[test]
    fn a_short_task_with_much_behind_it_goes_before_a_longer_one_at_the_end() {
        // Records 0 to 3 in the title's order; 5 ms are registered behind the first two.
        let behind = [5_000, 4_900, 300, 100];
        let mut tasks = [(0, 200, 0), (1, 1_000, 1), (2, 4_000, 2), (3, 9_000, 3)];
        by_finish(&mut tasks, |record| behind[record]);
        assert_eq!(tasks.map(|t| t.0), [3, 1, 0, 2]);
    }

    #[test]
    fn with_no_registration_measured_the_longest_goes_first_and_equals_keep_their_order() {
        let mut tasks = [(0, 10, 0), (1, 0, 1), (2, 700, 2), (3, 0, 3), (4, 700, 4)];
        by_finish(&mut tasks, |_| 0);
        assert_eq!(tasks.map(|t| t.0), [2, 4, 0, 1, 3]);
    }
}
