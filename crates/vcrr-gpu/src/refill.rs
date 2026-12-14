//! One creation at a time with a bounded wait, for upload heaps
//! (`crate::heaps`). Ported from VODKA v0.7.0 (skuza-oss/vodka ad61e45),
//! adapted from otormund's vodka #677. Kept apart from the texture events'
//! arena coordination (`crate::texevents`): making an arena can enter this one.

use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

/// Who is making (none: nobody), and a wake-up for those waiting.
pub(crate) struct Refill {
    owner: Mutex<Option<ThreadId>>,
    done: Condvar,
}

impl Refill {
    pub(crate) const fn new() -> Self {
        Self { owner: Mutex::new(None), done: Condvar::new() }
    }

    /// What `take` finds, else what `grow` makes, made by one thread at a
    /// time: one short of room waits (at most `limit`) for the one making
    /// and looks again. `take`'s `Some(None)` is a refusal, its `None` a
    /// miss. `take` must let go of the pool's lock before it returns, and
    /// `grow` install what it makes with its first piece taken. `None`
    /// after a wait that ran out, or on a thread already making (the
    /// caller then commits its buffer, as when no heap can be made).
    pub(crate) fn get_or_grow<T>(
        &self,
        limit: Duration,
        mut take: impl FnMut() -> Option<Option<T>>,
        grow: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if let Some(result) = take() {
            return result;
        }
        let permit = self.begin(limit);
        // Looked at again even after a wait that ran out: a piece may have
        // come back meanwhile.
        if let Some(result) = take() {
            return result;
        }
        let _owner = permit?;
        grow()
    }

    /// The right to make, once the one making (if any) is done, waiting at
    /// most `limit`; `None` past it, or on the thread already making.
    pub(crate) fn begin(&self, limit: Duration) -> Option<Permit<'_>> {
        let me = thread::current().id();
        let owner = self.owner.lock().unwrap_or_else(|e| e.into_inner());
        if *owner == Some(me) {
            return None;
        }
        let (mut owner, _) =
            self.done.wait_timeout_while(owner, limit, |o| o.is_some()).unwrap_or_else(|e| e.into_inner());
        if owner.is_some() {
            return None;
        }
        *owner = Some(me);
        Some(Permit(self))
    }
}

/// The right to make, given up when dropped.
pub(crate) struct Permit<'a>(&'a Refill);

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.owner.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.0.done.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::sync::{Barrier, mpsc};

    /// Long enough never to run out on a loaded machine: the waits below
    /// end at an event, not at the limit.
    const LIMIT: Duration = Duration::from_secs(120);

    #[test]
    fn simultaneous_misses_reuse_the_first_heap() {
        const N: usize = 8;
        let missed = Barrier::new(N);
        let refill = Refill::new();
        let pieces = Mutex::new(Vec::new());
        let allocations = AtomicUsize::new(0);
        let mut offsets = thread::scope(|scope| {
            let workers: Vec<_> = (0..N)
                .map(|_| {
                    scope.spawn(|| {
                        let mut first = true;
                        refill
                            .get_or_grow(
                                LIMIT,
                                || {
                                    let piece = pieces.lock().unwrap().pop();
                                    if first {
                                        first = false;
                                        missed.wait();
                                    }
                                    piece.map(Some)
                                },
                                || {
                                    allocations.fetch_add(1, Relaxed);
                                    // The maker keeps offset 0 and publishes the rest.
                                    pieces.lock().unwrap().extend(1..N);
                                    Some(0)
                                },
                            )
                            .unwrap()
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().unwrap()).collect::<Vec<_>>()
        });
        assert_eq!(allocations.load(Relaxed), 1);
        offsets.sort_unstable();
        assert_eq!(offsets, (0..N).collect::<Vec<_>>());
    }

    #[test]
    fn a_wait_that_runs_out_looks_again_and_leaves_the_owner_alone() {
        let refill = Refill::new();
        let owner = refill.begin(Duration::ZERO).unwrap();
        thread::scope(|scope| {
            scope
                .spawn(|| {
                    let never = || panic!("unexpected second allocation");
                    assert_eq!(refill.get_or_grow(Duration::ZERO, || Some(Some(5)), never), Some(5));
                    let mut attempts = [None, Some(Some(7))].into_iter();
                    assert_eq!(refill.get_or_grow(Duration::ZERO, || attempts.next().unwrap(), never), Some(7));
                    assert_eq!(refill.get_or_grow(Duration::ZERO, || None, never), None);
                    assert!(refill.begin(Duration::ZERO).is_none());
                })
                .join()
                .unwrap();
        });
        drop(owner);
        assert_eq!(refill.get_or_grow(Duration::ZERO, || None, || Some(9)), Some(9));
    }

    #[test]
    fn reentry_and_refusal_do_not_start_another_growth() {
        let refill = Refill::new();
        let made = refill.get_or_grow(
            LIMIT,
            || None,
            || {
                let nested = refill.get_or_grow(LIMIT, || None, || panic!("recursive growth"));
                assert_eq!(nested, None::<usize>);
                assert!(refill.begin(Duration::ZERO).is_none());
                Some(3)
            },
        );
        assert_eq!(made, Some(3));
        assert_eq!(refill.get_or_grow(LIMIT, || Some(None), || panic!("refused")), None::<usize>);
    }

    #[test]
    fn failed_growth_releases_the_next_request() {
        let refill = Refill::new();
        let (tx, rx) = mpsc::channel();
        thread::scope(|scope| {
            let mut next = None;
            let failed = refill.get_or_grow(
                LIMIT,
                || None,
                || {
                    let gate = &refill;
                    next = Some(scope.spawn(move || {
                        gate.get_or_grow(
                            LIMIT,
                            || {
                                tx.send(()).unwrap();
                                None
                            },
                            || Some(1),
                        )
                    }));
                    rx.recv().unwrap();
                    None::<usize>
                },
            );
            assert_eq!(failed, None);
            assert_eq!(next.unwrap().join().unwrap(), Some(1));
        });
    }
}
