//! Two stops the title makes for itself (build 1.0.2.1) where it could go on: the thread is
//! helped past them. Both are an `int3`, which ends the game when no debugger is there.
//!
//! - A frame pool asked at the start before the title's set-up has written it
//!   ([`pool_not_set_up_yet`]): waited for.
//! - The frame-stall watchdog's break ([`stall_break`]): stepped over.

use crate::crash::{module_of, read_memory};
use windows_sys::Win32::Foundation::EXCEPTION_BREAKPOINT;
use windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS;

/// Helps the thread past one of the two: whether it did.
///
/// # Safety
/// `info` is the exception pointers the system passed to the handler, its record and context not null.
pub(crate) unsafe fn recover(info: *mut EXCEPTION_POINTERS) -> bool {
    // SAFETY: as the caller promises.
    unsafe { pool_not_set_up_yet(info) || stall_break(info) }
}

/// The frame-stall watchdog's break: `int3` and the short jump to its normal return.
const STALL_BREAK: (usize, [u8; 2]) = (0x227_9daa, [0xcc, 0xeb]);

/// When three or more frames in a row were slow and none of the jobs it lists explains
/// it, the title's watchdog breaks for a debugger and then returns as if nothing had
/// happened. Cards short of memory stall that way. The break is stepped over, as a
/// debugger would, and said once.
///
/// # Safety
/// `info` is the exception pointers the system passed to the handler.
unsafe fn stall_break(info: *mut EXCEPTION_POINTERS) -> bool {
    // SAFETY: the system passes valid exception pointers.
    let (record, context) = unsafe { (&*(*info).ExceptionRecord, &mut *(*info).ContextRecord) };
    if record.ExceptionCode != EXCEPTION_BREAKPOINT || !is_stall_break(record.ExceptionAddress as usize, module_of, read_memory) {
        return false;
    }
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| tracing::warn!("the title's frame-stall break (int3) was stepped over, as a debugger would"));
    context.Rip = record.ExceptionAddress as u64 + 1;
    true
}

fn is_stall_break(at: usize, site: impl FnOnce(usize) -> Option<String>, read: impl Fn(u64, &mut [u8]) -> bool) -> bool {
    let mut code = [0u8; 2];
    at & 0xffff == STALL_BREAK.0 & 0xffff
        && read(at as u64, &mut code)
        && code == STALL_BREAK.1
        && site(at).is_some_and(|s| s.starts_with(IMAGE) && s.ends_with("+0x2279daa"))
}

/// The image of the one build these places are for.
const IMAGE: &str = "vcrr-image-b99f876b74d4a77f";

/// The break of the frame pools' "no room" in `b99f876b74d4a77f`, the bytes there and
/// the place the function reads a pool's state at, and its bytes.
const POOL_BREAK: (usize, [u8; 5]) = (0x31f50, [0xcc, 0x48, 0x89, 0xe9, 0xe8]);
const POOL_STATE_READ: (usize, [u8; 11]) = (0x31ee0, [0x48, 0x8d, 0x05, 0x59, 0xc4, 0x77, 0x07, 0x4e, 0x8b, 0x34, 0xe0]);
/// Where the function goes on with the state in `r14` (behind the read and the test of
/// its flag, which was set on the way to the break), and the six pools' states.
const POOL_GOES_ON: usize = 0x31ef4;
const POOL_STATES: usize = 0x77a_e340;

/// The title's frame pools hand out memory between a low and a high mark held in one
/// word a pool (`+0x77ae340`), which its set-up (`+0xcc8570`) writes first and each
/// frame's start (`+0x2678548`) again. An allocation reads the word once
/// (`+0x31ee0`); with no room it logs, breaks (`+0x31f50`), waits and compares the
/// same two numbers again, so a debugger that continues it never gets it further.
///
/// At the start a thread can bind a global table, which allocates there, before the
/// set-up on another thread has written the word: it reads 0, no pool at all, and the
/// start ends at the break (seen in about one start in 22 on one PC, with the same stack
/// as players' "Game Init, frame 0" stops). For exactly that, the word read as 0 at
/// that break, this waits until the word is written and has the function go on from
/// behind its read with the word as it is now. A pool that is set up and full is left
/// to the title as before.
///
/// # Safety
/// `info` is the exception pointers the system passed to the handler.
unsafe fn pool_not_set_up_yet(info: *mut EXCEPTION_POINTERS) -> bool {
    // SAFETY: the system passes valid exception pointers.
    let (record, context) = unsafe { (&*(*info).ExceptionRecord, &mut *(*info).ContextRecord) };
    if record.ExceptionCode != EXCEPTION_BREAKPOINT {
        return false;
    }
    let at = record.ExceptionAddress as usize;
    let started = std::time::Instant::now();
    let site = || module_of(at);
    match pool_goes_on(at, context.R12, context.R14, site, read_memory, POOL_WAIT) {
        PoolBreak::Other => false,
        PoolBreak::NeverSetUp => {
            tracing::warn!(pool = context.R12, "the title asked a frame pool that was never set up, and it still is not: its stop stands");
            false
        }
        PoolBreak::GoesOn { state, at } => {
            static TOLD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if TOLD.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 {
                tracing::warn!(
                    pool = context.R12,
                    waited_ms = started.elapsed().as_millis() as u64,
                    "the title asked a frame pool before its set-up had written it: waited for the set-up, and the allocation goes on"
                );
            }
            (context.R14, context.Rip) = (state, at);
            true
        }
    }
}

/// What [`pool_goes_on`] found a breakpoint to be.
#[derive(Debug, PartialEq, Eq)]
enum PoolBreak {
    /// Not the frame pools' break with a pool that was never set up: nothing done.
    Other,
    /// That break, and the pool's word stayed 0 for the whole wait.
    NeverSetUp,
    /// That break, and the word is written now: `r14` takes `state` and the thread
    /// goes on at `at`.
    GoesOn { state: u64, at: u64 },
}

/// [`pool_not_set_up_yet`] for a breakpoint at `at` with the title's `r12` (the pool)
/// and `r14` (its word as the function read it): `site` names the module and offset
/// there ([`module_of`]), `read` reads memory ([`read_memory`]), `most` is how long the
/// word is waited for.
fn pool_goes_on(
    at: usize,
    r12: u64,
    r14: u64,
    site: impl FnOnce() -> Option<String>,
    read: impl Fn(u64, &mut [u8]) -> bool,
    most: std::time::Duration,
) -> PoolBreak {
    // A word that was read as written is a pool with no room: the title's own matter.
    if r14 != 0 || r12 >= 6 {
        return PoolBreak::Other;
    }
    let Some(site) = site() else { return PoolBreak::Other };
    if !site.starts_with(IMAGE) || !site.ends_with("+0x31f50") {
        return PoolBreak::Other;
    }
    let base = at - POOL_BREAK.0;
    let (mut here, mut code) = ([0u8; 5], [0u8; 11]);
    if !read(at as u64, &mut here)
        || here != POOL_BREAK.1
        || !read((base + POOL_STATE_READ.0) as u64, &mut code)
        || code != POOL_STATE_READ.1
    {
        return PoolBreak::Other;
    }
    let word = (base + POOL_STATES + r12 as usize * 8) as u64;
    let state = || {
        let mut bytes = [0u8; 8];
        read(word, &mut bytes).then(|| u64::from_le_bytes(bytes))
    };
    match pool_written(state, most) {
        Some(state) => PoolBreak::GoesOn { state, at: (base + POOL_GOES_ON) as u64 },
        None => PoolBreak::NeverSetUp,
    }
}

/// A pool's word once it is written (not 0), read with `state` a millisecond apart for
/// at most `most`: `None` when it stays 0 that long or cannot be read.
fn pool_written(state: impl Fn() -> Option<u64>, most: std::time::Duration) -> Option<u64> {
    let started = std::time::Instant::now();
    loop {
        match state()? {
            0 if started.elapsed() < most => std::thread::sleep(std::time::Duration::from_millis(1)),
            0 => return None,
            now => return Some(now),
        }
    }
}

/// How long [`pool_not_set_up_yet`] waits for the set-up.
const POOL_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(test)]
mod tests {
    #[test]
    fn the_stall_break_is_stepped_over_and_no_other() {
        use super::is_stall_break;
        let at = 0x7ff8_0000_0000usize + 0x227_9daa;
        let holds = |code: [u8; 2]| move |_: u64, to: &mut [u8]| { to.copy_from_slice(&code); true };
        let here = |_: usize| Some("vcrr-image-b99f876b74d4a77f.dll+0x2279daa".to_owned());
        assert!(is_stall_break(at, here, holds([0xcc, 0xeb])));
        assert!(is_stall_break(at, |_| Some("vcrr-image-b99f876b74d4a77f-p2f9ea84c.dll+0x2279daa".to_owned()), holds([0xcc, 0xeb])));
        // Other code there, memory that cannot be read, another place, another image, no module.
        assert!(!is_stall_break(at, here, holds([0xcc, 0xe8])));
        assert!(!is_stall_break(at, here, |_, _: &mut [u8]| false));
        assert!(!is_stall_break(at + 1, here, holds([0xcc, 0xeb])));
        assert!(!is_stall_break(at, |_| Some("vcrr-image-b99f876b74d4a77f.dll+0x3e49daa".to_owned()), holds([0xcc, 0xeb])));
        assert!(!is_stall_break(at, |_| Some("vcrr-image-0000000000000000.dll+0x2279daa".to_owned()), holds([0xcc, 0xeb])));
        assert!(!is_stall_break(at, |_| None, holds([0xcc, 0xeb])));
    }

    #[test]
    fn a_pool_asked_before_its_set_up_waits_for_the_word_and_no_longer_than_told() {
        use super::pool_written;
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{Duration, Instant};
        // Written already: at once.
        assert_eq!(pool_written(|| Some(0x4000_0000_0000_0000), Duration::ZERO), Some(0x4000_0000_0000_0000));
        // Written by another thread some milliseconds on: the word as it is then.
        let word = std::sync::Arc::new(AtomicU64::new(0));
        let writer = {
            let word = word.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                word.store(0x0010_0000_0000_0000, Ordering::Release);
            })
        };
        assert_eq!(pool_written(|| Some(word.load(Ordering::Acquire)), Duration::from_secs(5)), Some(0x0010_0000_0000_0000));
        writer.join().unwrap();
        // Never written: given up after the time told, not before.
        let started = Instant::now();
        assert_eq!(pool_written(|| Some(0), Duration::from_millis(30)), None);
        assert!(started.elapsed() >= Duration::from_millis(30));
        // Not readable: given up at once.
        assert_eq!(pool_written(|| None, Duration::from_secs(5)), None);
    }

    /// An image as the handler reads it: the break's bytes, the bytes of the read of
    /// the word, and pool 1's word, at `base`.
    fn pool_image(base: usize, word: u64) -> impl Fn(u64, &mut [u8]) -> bool {
        use super::{POOL_BREAK, POOL_STATE_READ, POOL_STATES};
        move |at, buf: &mut [u8]| {
            let at = at as usize;
            let from: &[u8] = if at == base + POOL_BREAK.0 {
                &POOL_BREAK.1
            } else if at == base + POOL_STATE_READ.0 {
                &POOL_STATE_READ.1
            } else if at == base + POOL_STATES + 8 {
                &word.to_le_bytes()
            } else {
                return false;
            };
            buf.copy_from_slice(&from[..buf.len()]);
            true
        }
    }

    #[test]
    fn the_pool_break_goes_on_only_for_a_pool_never_set_up_in_that_image() {
        use super::{POOL_BREAK, POOL_GOES_ON, PoolBreak, pool_goes_on};
        use std::time::Duration;
        let base = 0x7ff8_0000_0000usize;
        let at = base + POOL_BREAK.0;
        let here = || Some("vcrr-image-b99f876b74d4a77f.dll+0x31f50".to_owned());
        let size = 0x0040_0000_0000_0000u64;
        let short = Duration::from_millis(5);
        // The word read as 0 and written since: on with the word, behind the read.
        assert_eq!(
            pool_goes_on(at, 1, 0, here, pool_image(base, size), short),
            PoolBreak::GoesOn { state: size, at: (base + POOL_GOES_ON) as u64 }
        );
        // A patched copy of the image has the same code.
        let patched = || Some("vcrr-image-b99f876b74d4a77f-p2f9ea84c.dll+0x31f50".to_owned());
        assert!(matches!(pool_goes_on(at, 1, 0, patched, pool_image(base, size), short), PoolBreak::GoesOn { .. }));
        // Still 0 after the wait: the stop stands.
        assert_eq!(pool_goes_on(at, 1, 0, here, pool_image(base, 0), short), PoolBreak::NeverSetUp);
        // A pool that was set up and is full (its word was read as written), a pool
        // number there is none of, another place, another image, other code there:
        // not touched, and the module is not even asked for the first two.
        let unasked = || -> Option<String> { panic!("not asked") };
        assert_eq!(pool_goes_on(at, 1, size, unasked, pool_image(base, size), short), PoolBreak::Other);
        assert_eq!(pool_goes_on(at, 6, 0, unasked, pool_image(base, size), short), PoolBreak::Other);
        let elsewhere = || Some("vcrr-image-b99f876b74d4a77f.dll+0x131f50".to_owned());
        assert_eq!(pool_goes_on(at, 1, 0, elsewhere, pool_image(base, size), short), PoolBreak::Other);
        let other = || Some("vcrr-image-0000000000000000.dll+0x31f50".to_owned());
        assert_eq!(pool_goes_on(at, 1, 0, other, pool_image(base, size), short), PoolBreak::Other);
        assert_eq!(pool_goes_on(at, 1, 0, || None, pool_image(base, size), short), PoolBreak::Other);
        assert_eq!(pool_goes_on(at, 1, 0, here, |_, _: &mut [u8]| false, short), PoolBreak::Other);
        // Pool 2's word is not in this image: unreadable, the stop stands.
        assert_eq!(pool_goes_on(at, 2, 0, here, pool_image(base, size), short), PoolBreak::NeverSetUp);
    }

    /// The title's code the handler relies on is where the constants say.
    #[test]
    fn the_pool_break_and_the_place_it_goes_on_from_are_one_function() {
        use super::{POOL_BREAK, POOL_GOES_ON, POOL_STATE_READ};
        // The read of the word, 11 bytes; the test of the flag and its jump, 9; then on.
        assert_eq!(POOL_STATE_READ.0 + POOL_STATE_READ.1.len() + 9, POOL_GOES_ON);
        assert!(POOL_GOES_ON < POOL_BREAK.0 && POOL_BREAK.0 - POOL_GOES_ON < 0x80);
        assert_eq!(POOL_BREAK.1[0], 0xcc);
    }
}
