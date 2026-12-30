//! More room in the engine's pool of 32-byte records of the card's, the tenth of its 24 small pools, which crowded places empty: 40,000 where the
//! engine has fewer. (The pool of 48-byte records beside it: `record_room.rs`.)
//!
//! The pool lies in a block that is laid out once at the start, so the block becomes 4 MiB longer first; only then does the function that says how
//! large each of the pools is, which all four of its readers ask, answer with the larger number. If the block cannot be had so long, the engine has
//! its own sizes again and nothing is changed.
//!
//! The block's function itself belongs to the renderer (`render::hooks`, `frames_laid_out`), which makes the part before this one larger; so what
//! is taken over here is the one call of it. `VCRR_RECORD_POOL`: `0`, `off`, `false` or `no` leaves the pools as they are, a number between 20,000
//! and 40,000 is how many are wanted.
//!
//! From VCRR (`apps/vcrr/src/poolfix.rs`), after upstream v0.6.3 (GPL-3.0-or-later).
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

use vcrr_game::hooks::Function;

/// The only call of the function that makes the block (`+0x5c5ff00`).
const LAID_OUT: (usize, [u8; 5], usize) = (0x0247_8E22, [0xE8, 0xD9, 0x70, 0x7E, 0x03], 0x05C5_FF00);
/// How long the two parts are to be that it reads: the renderer's, and the one with the pool.
const PARTS: [usize; 2] = [0x0A94_3918, 0x0A94_3920];
/// `(number of the pool) -> how many it has`: `mov rax, [rip + ..]`.
const COUNT: Function = Function { rva: 0x050C_EF10, entry: &[0x48, 0x8B, 0x05, 0xD9, 0xFF, 0xAE, 0x05], rip_relative: &[3] };
const POOL: u32 = 9;
const RECORD: u64 = 32;

const MORE_BYTES: u64 = 4 << 20;
/// Of those, what is left for the pools' alignment.
const SPARE: u64 = 1 << 20;
/// The engine's list of the records it gave back in a frame has so many places, and looks for no end.
const MOST: u32 = 40_000;
const LEAST: u32 = 20_000;

static BASE: OnceLock<usize> = OnceLock::new();
static WANTED: OnceLock<u32> = OnceLock::new();
static LONGER: AtomicBool = AtomicBool::new(false);
static COUNTS: AtomicUsize = AtomicUsize::new(0);

/// How many records `VCRR_RECORD_POOL` asks for: nothing means none of this.
pub(super) fn wanted(value: Option<&str>) -> Option<u32> {
    let value = value.unwrap_or("").trim().to_ascii_lowercase();
    match value.as_str() {
        "" | "1" | "on" | "true" | "auto" | "yes" => Some(MOST),
        "off" | "false" | "no" => None,
        n => match n.parse::<u32>() {
            Ok(0) => None,
            Ok(n) => Some(n.clamp(LEAST, MOST)),
            Err(_) => {
                tracing::warn!("the engine: VCRR_RECORD_POOL={n} is no number of records; {MOST} are made");
                Some(MOST)
            }
        },
    }
}

/// So many where the engine has `has`: never fewer, and no more than fit into what the block got longer by.
fn larger(has: u32, wanted: u32) -> u32 {
    if has == 0 {
        return 0;
    }
    let fits = has.saturating_add(((MORE_BYTES - SPARE) / RECORD) as u32).min(MOST);
    wanted.min(fits).max(has)
}

/// Has `make` make the block with a longer second part, and as it was if that fails. What it answers, and whether the part is longer.
///
/// # Safety
/// The two numbers are the engine's, of which it makes the block on this thread.
unsafe fn with_more(parts: [*mut u64; 2], mut make: impl FnMut() -> u64) -> (u64, bool) {
    // SAFETY: by contract, here and below.
    let was = parts.map(|part| unsafe { part.read_unaligned() });
    if was.contains(&0) || was[1] >> 30 != 0 {
        return (make(), false);
    }
    unsafe { parts[1].write_unaligned(was[1] + MORE_BYTES) };
    let made = make();
    if made as u8 != 0 {
        return (made, true);
    }
    // (The engine has given back what it had of the block. The renderer adds to the first number whenever the block is made.)
    unsafe {
        parts[0].write_unaligned(was[0]);
        parts[1].write_unaligned(was[1]);
    }
    (make(), false)
}

extern "system" fn laid_out() -> u64 {
    let base = *BASE.get().expect("set before this stands in its place");
    // SAFETY: the function that was called here.
    let make = unsafe { std::mem::transmute::<usize, extern "system" fn() -> u64>(base + LAID_OUT.2) };
    // SAFETY: the engine's settings, while it makes the block of them on this thread.
    let (made, longer) = unsafe { with_more(PARTS.map(|part| (base + part) as *mut u64), || make()) };
    if !longer {
        tracing::warn!("the engine: no more room for the card's small records: their pool stays as it was");
    }
    LONGER.store(longer, Release);
    made
}

extern "system" fn count(pool: u32) -> u32 {
    // SAFETY: the function whose place this took.
    let has = unsafe { std::mem::transmute::<usize, extern "system" fn(u32) -> u32>(COUNTS.load(Acquire)) }(pool);
    if pool != POOL || !LONGER.load(Acquire) {
        return has;
    }
    let gets = larger(has, WANTED.get().copied().unwrap_or(0));
    static SAID: AtomicBool = AtomicBool::new(false);
    if gets > has && !SAID.swap(true, Relaxed) {
        tracing::info!("the engine: {gets} of the card's small records where it had {has}");
    }
    gets
}

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    let Some(wanted) = wanted(std::env::var("VCRR_RECORD_POOL").ok().as_deref()) else {
        tracing::info!("the engine: its pools of records stay as they are (VCRR_RECORD_POOL)");
        return Ok(());
    };
    let _ = (BASE.set(base), WANTED.set(wanted));
    // SAFETY: by contract; the bytes are compared.
    unsafe {
        vcrr_loader::call_site(base + LAID_OUT.0, &LAID_OUT.1, laid_out as *const () as usize)
            .map_err(|e| format!("the engine: the block with its pools of records at +{:#x}: {e}", LAID_OUT.0))?;
        super::before(base, &COUNT, count as *const () as usize, &COUNTS, "how large its small pools are")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_says_how_many() {
        assert_eq!([None, Some("1"), Some(" AUTO "), Some("")].map(wanted), [Some(40_000); 4]);
        assert_eq!(["0", "off", " No ", "false"].map(|v| wanted(Some(v))), [None; 4]);
        assert_eq!(["32000", "7", "99999", "many"].map(|v| wanted(Some(v))), [Some(32_000), Some(20_000), Some(40_000), Some(40_000)]);
    }

    #[test]
    fn a_pool_never_shrinks_nor_outgrows_the_block() {
        assert_eq!(larger(0, 40_000), 0);
        assert_eq!(larger(8_000, 40_000), 40_000);
        assert_eq!(larger(20_000, 20_000), 20_000);
        assert_eq!(larger(50_000, 40_000), 50_000);
        assert!(u64::from(larger(1, 40_000) - 1) * RECORD <= MORE_BYTES - SPARE);
    }

    #[test]
    fn a_block_that_cannot_be_longer_is_made_as_it_was() {
        let mut parts = [100u64 << 20, 40 << 20];
        let at = [&raw mut parts[0], &raw mut parts[1]];
        // SAFETY: the test's own numbers; the closures stand for the renderer's part and the engine's.
        let mut seen = Vec::new();
        let answer = unsafe {
            with_more(at, || {
                at[0].write(at[0].read() + 7);
                seen.push((at[0].read(), at[1].read()));
                u64::from(seen.len() == 2)
            })
        };
        assert_eq!(answer, (1, false));
        assert_eq!(seen, [((100 << 20) + 7, 44 << 20), ((100 << 20) + 7, 40 << 20)]);
        // SAFETY: as above.
        assert_eq!(unsafe { with_more(at, || 1) }, (1, true));
        assert_eq!(unsafe { at[1].read() }, 44 << 20);
        // SAFETY: as above.
        unsafe { at[1].write(0) };
        // SAFETY: as above.
        assert_eq!(unsafe { with_more(at, || 1) }, (1, false));
    }

    #[test]
    fn the_call_goes_to_the_function() {
        let to = i32::from_le_bytes(LAID_OUT.1[1..].try_into().unwrap());
        assert_eq!((LAID_OUT.0 + 5).wrapping_add_signed(to as isize), LAID_OUT.2);
    }
}
