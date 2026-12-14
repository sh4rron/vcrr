//! A lock that spins, then yields, and does not sleep in the kernel at
//! once: for short sections taken in bursts by many threads, where a
//! waiter's sleep and wake in the kernel cost more than the section it
//! waited for.
//!
//! Ported from SFL-Larp (Skodar), `crate::heapfeed` `SpinLock`: there the
//! fed graphics heap's announcements (some 11,700 a frame, each holding the
//! lock a fraction of a microsecond) had the recording threads spend ~14 ms
//! a frame in the standard lock's sleeps and wakes (`RtlWaitOnAddress` /
//! `NtAlertThreadByThreadIdEx`) in a CPU sample (2026-12-09). Here an
//! unlock is one store.
//!
//! A waiter spins [`SPINS`] times, then yields its processor; after
//! [`YIELDS`] yields it sleeps a millisecond at a time (the runtime sets the
//! timer to 1 ms, `vcrr_hle` `timeBeginPeriod`), so a holder the system has
//! set aside (one of lower priority) still gets to run.
//!
//! A panic while held lets the lock go (the guard's drop): no poisoning,
//! as the callers' `unwrap_or_else(|e| e.into_inner())` had it.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

const SPINS: u32 = 128;
const YIELDS: u32 = 1000;

// SAFETY: the value is reached only through a guard, and one guard at a
// time exists (`locked`, taken with Acquire and given back with Release),
// so `&SpinLock<T>` hands out `&mut T` to one thread at a time: what
// `Mutex<T>: Sync` asks of `T` (`Send`).
unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        SpinLock { locked: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }

    #[inline]
    pub(crate) fn lock(&self) -> SpinGuard<'_, T> {
        if let Some(guard) = self.try_lock() {
            return guard;
        }
        self.lock_contended()
    }

    #[cold]
    fn lock_contended(&self) -> SpinGuard<'_, T> {
        let mut waited = 0u32;
        loop {
            if let Some(guard) = self.try_lock() {
                return guard;
            }
            waited = waited.saturating_add(1);
            if waited < SPINS {
                std::hint::spin_loop();
            } else if waited < SPINS + YIELDS {
                std::thread::yield_now();
            } else {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }

    /// The lock if it is free now; no wait.
    #[inline]
    pub(crate) fn try_lock(&self) -> Option<SpinGuard<'_, T>> {
        // Read first: a waiter spins on a shared line, not on a write. `then`, not
        // `then_some`: a guard built eagerly and dropped on failure would let go of
        // a lock another thread holds.
        (!self.locked.load(Ordering::Relaxed)
            && self.locked.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_ok())
        .then(|| SpinGuard { lock: self })
    }
}

pub(crate) struct SpinGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<T> std::ops::Deref for SpinGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: this guard is the one that holds the lock.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> std::ops::DerefMut for SpinGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: this guard is the one that holds the lock.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::SpinLock;

    /// Every increment of several threads is kept: one guard at a time.
    #[test]
    fn increments_from_many_threads_all_land() {
        static COUNTER: SpinLock<u64> = SpinLock::new(0);
        const THREADS: u64 = 8;
        const EACH: u64 = 20_000;
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    for _ in 0..EACH {
                        // A read and a write apart: a lost update shows.
                        let mut g = COUNTER.lock();
                        let v = *g;
                        *g = v + 1;
                    }
                });
            }
        });
        assert_eq!(*COUNTER.lock(), THREADS * EACH);
    }

    /// `try_lock` finds the lock taken while a guard lives, and free after.
    #[test]
    fn try_lock_fails_while_held_and_succeeds_after() {
        let lock = SpinLock::new(vec![1u32]);
        {
            let mut g = lock.lock();
            g.push(2);
            assert!(lock.try_lock().is_none());
        }
        let g = lock.try_lock().expect("free after the guard's drop");
        assert_eq!(*g, vec![1, 2]);
    }

    /// A panic while held lets the lock go.
    #[test]
    fn a_panic_while_held_lets_it_go() {
        let lock = SpinLock::new(0u32);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut g = lock.lock();
            *g = 7;
            panic!("while held");
        }));
        assert!(caught.is_err());
        assert_eq!(*lock.try_lock().expect("let go by the unwind"), 7);
    }
}
