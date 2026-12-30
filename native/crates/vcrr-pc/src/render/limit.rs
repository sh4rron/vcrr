//! How much of the card's memory the game may take, and what goes beside it when that is not enough (`docs/PC_RENDER.md`, "A limit for the card's
//! memory").
//!
//! Windows says what it gives us of the card. The player may want the game to stay under less ([`set_most`]). And with [`set_beside`] the textures of the
//! files go into ordinary memory where the card would come nearer than a tenth to that: the card reads them there over the bus, which is slow, but
//! what it draws into and its structures for rays keep their places. (Without it Windows chooses what goes, and brings it back late.)
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::{D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Bytes the player lets the game have (0: what Windows gives).
static MOST: AtomicU64 = AtomicU64::new(0);
static BESIDE: AtomicBool = AtomicBool::new(false);
/// So much stays free under the limit at the least.
const FREE: u64 = 512 << 20;
/// So much of the PC's memory, and of what Windows can promise of it, is left to others.
const OTHERS: u64 = 2 << 30;

/// Published by the files worker from its local DXGI sample, after the player's cap. The other allocators need no driver call or lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pressure {
    Normal,
    Small,
    Tight,
}

const SMALL: u64 = 10 << 30;
static PRESSURE: AtomicU8 = AtomicU8::new(Pressure::Normal as u8);

/// Use the effective budget, including a player's cap. Zero means DXGI has no sample.
pub(super) fn tuned(room: u64) -> bool {
    (1..=(8 << 30)).contains(&room) && trims().tune_8gb
}

/// Match card::trim_short's entry margin for burst checks and unused textures.
pub(super) fn headroom(room: u64, fg: bool) -> u64 {
    if tuned(room) {
        if fg { 1024 << 20 } else { 768 << 20 }
    } else if room <= SMALL {
        1536 << 20
    } else {
        1 << 30
    }
}

impl Pressure {
    /// Reuse the worker's short-memory latch so heap release and cache trimming
    /// enter and leave Tight on the same sample, including the 256 MiB exit margin.
    pub(super) fn sample(room: u64, used: u64, was_short: bool, fg: bool) -> (Self, bool) {
        let tuned = tuned(room);
        let short = super::card::trim_short(was_short, used, room, fg, tuned || super::card::adaptive_trim());
        let tight = if tuned { short } else { room.saturating_sub(used) < headroom(room, fg) };
        let pressure = if room == 0 {
            Self::Normal
        } else if tight {
            Self::Tight
        } else if room <= SMALL {
            Self::Small
        } else {
            Self::Normal
        };
        (pressure, short)
    }

    pub(super) fn publish(self) {
        PRESSURE.store(self as u8, Relaxed);
    }
}

pub(super) fn pressure() -> Pressure {
    match PRESSURE.load(Relaxed) {
        _ if super::card::short() => Pressure::Tight,
        p if p == Pressure::Tight as u8 => Pressure::Tight,
        p if p == Pressure::Small as u8 => Pressure::Small,
        _ => Pressure::Normal,
    }
}

pub(super) struct Trims {
    pub tune_8gb: bool,
    pub cache: bool,
    pub burst: bool,
    pub heaps: bool,
    pub compact: bool,
    pub space: bool,
    pub targets: bool,
}

pub(super) fn trims() -> &'static Trims {
    static TRIMS: OnceLock<Trims> = OnceLock::new();
    TRIMS.get_or_init(|| {
        let on = |name| !std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
        Trims {
            tune_8gb: on("VCRR_PC_8GB_TUNE"),
            cache: on("VCRR_PC_VRAM_CACHE"),
            burst: on("VCRR_PC_VRAM_BURST"),
            heaps: on("VCRR_PC_VRAM_HEAPS"),
            compact: on("VCRR_PC_VRAM_COMPACT"),
            space: on("VCRR_PC_VRAM_SPACE"),
            targets: on("VCRR_PC_VRAM_TARGETS"),
        }
    })
}

/// The game is to stay under so many MiB of the card's memory; none: under what Windows gives it. Counts at once.
pub(crate) fn set_most(mib: Option<u64>) {
    let bytes = mib.unwrap_or(0) << 20;
    if MOST.swap(bytes, Relaxed) != bytes {
        tracing::info!("PC renderer: the card's memory: {}", mib.map_or("as much as Windows gives".into(), |mib| format!("{mib} MiB at the most")));
    }
}

/// Textures of the files go into ordinary memory when the card's comes near its limit. Counts at once.
pub(crate) fn set_beside(on: bool) {
    if BESIDE.swap(on, Relaxed) != on {
        tracing::info!("PC renderer: textures go beside the card when its memory comes near the limit: {}", if on { "yes" } else { "no" });
    }
}

pub(crate) fn beside() -> bool {
    BESIDE.load(Relaxed)
}

/// Of so many bytes that there are, those the game may have.
pub(crate) fn of(bytes: u64) -> u64 {
    match MOST.load(Relaxed) {
        0 => bytes,
        most => bytes.min(most),
    }
}

/// What is left until textures go beside the card (below nought: what is over), with `used` bytes of a limit of `room`.
pub(super) fn left([used, room]: [u64; 2]) -> i64 {
    spill_at(room) as i64 - used as i64
}

fn spill_at(room: u64) -> u64 {
    room.saturating_sub((room / 10).max(FREE))
}

/// Show a separate target only when a cap or the texture placement policy sets one.
pub(super) fn target(budget: u64, room: u64, spill: bool) -> Option<u64> {
    if spill { Some(spill_at(room)) } else { (room < budget).then_some(room) }
}

/// Memory of the PC's own that only the card uses.
pub(super) fn ordinary() -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_CUSTOM,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE,
        MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
        ..Default::default()
    }
}

/// How much of the PC's memory is left, and of what Windows can promise of it: the less of both.
pub(crate) fn ordinary_left() -> Option<u64> {
    // SAFETY: a plain question with a structure that says how large it is.
    let said = unsafe {
        let mut all: MEMORYSTATUSEX = std::mem::zeroed();
        all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut all) != 0).then_some(all)
    };
    said.map(|all| all.ullAvailPhys.min(all.ullAvailPageFile))
}

/// Whether the PC has so many bytes of its memory for the card, with enough left for everybody else.
pub(super) fn ordinary_has(bytes: u64) -> bool {
    ordinary_left().is_some_and(|left| left >= bytes + OTHERS)
}

/// A mapped system heap consumes both Windows commit and the adapter's non-local budget.
/// Only ask on the slow path for a new heap. An unknown budget is no reason to risk paging.
pub(super) fn room_for_tiles(bytes: u64) -> bool {
    ordinary_has(bytes) && super::card::groups().is_some_and(|[_, non_local]| fits_beside(non_local, bytes))
}

fn fits_beside([budget, used]: [u64; 2], bytes: u64) -> bool {
    budget.saturating_sub(used).saturating_sub(FREE) >= bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_tiles_leave_room_in_the_non_local_budget_too() {
        const HEAP: u64 = 4 << 20;
        assert!(fits_beside([FREE + 2 * HEAP, HEAP], HEAP));
        assert!(!fits_beside([FREE + 2 * HEAP, HEAP + 1], HEAP));
        assert!(!fits_beside([0, 0], HEAP));
        assert!(!fits_beside([HEAP, 2 * HEAP], HEAP));
    }

    #[test]
    fn effective_budget_and_actual_headroom_both_count() {
        use Pressure::*;
        const GIB: u64 = 1 << 30;
        let pressure = |room, used, was_short| Pressure::sample(room, used, was_short, false).0;
        assert_eq!(pressure(0, GIB, true), Normal);
        assert_eq!(pressure(8 * GIB, 5 * GIB, false), Small);
        assert_eq!(pressure(8 * GIB, 9 * GIB, false), Tight);
        assert!(!tuned(0));
        assert!(!tuned(8 * GIB + 1));
        assert_eq!(pressure(10 * GIB, 10 * GIB - (1536 << 20), true), Small);
        assert_eq!(pressure(10 * GIB, 9 * GIB, false), Tight);
        for room in [12 * GIB, 16 * GIB, 24 * GIB] {
            assert_eq!(pressure(room, room - GIB, true), Normal);
            assert_eq!(pressure(room, room - GIB + 1, false), Tight);
        }
    }

    #[test]
    fn capped_eight_gib_budgets_recover_only_after_the_exit_margin() {
        use Pressure::*;
        const MIB: u64 = 1 << 20;
        for room in [7400 * MIB, 8 << 30] {
            for (fg, enter) in [(false, 768 * MIB), (true, 1024 * MIB)] {
                let mut short = false;
                let mut sample = |free| {
                    let (pressure, next) = Pressure::sample(room, room - free, short, fg);
                    short = next;
                    pressure
                };
                if !trims().tune_8gb {
                    assert_eq!(headroom(room, fg), 1536 * MIB);
                    assert_eq!(sample(1077 * MIB), Tight);
                    assert_eq!(sample(1536 * MIB), Small);
                    continue;
                }
                assert_eq!(headroom(room, fg), enter);
                assert_eq!(sample(1077 * MIB), Small);
                assert_eq!(sample(enter), Small);
                assert_eq!(sample(enter - 1), Tight);
                assert_eq!(sample(enter), Tight);
                assert_eq!(sample(enter + 256 * MIB - 1), Tight);
                assert_eq!(sample(enter + 256 * MIB), Small);
                assert_eq!(sample(enter + 1), Small);
            }
        }
    }

    #[test]
    fn the_panel_distinguishes_the_cap_and_spill_point_from_the_budget() {
        const GB: u64 = 1 << 30;
        assert_eq!(target(12 * GB, 12 * GB, false), None);
        assert_eq!(target(12 * GB, 10 * GB, false), Some(10 * GB));
        assert_eq!(target(12 * GB, 10 * GB, true), Some(9 * GB));
        assert_eq!(target(4 * GB, 4 * GB, true), Some(4 * GB - FREE));
    }

    #[test]
    fn a_tenth_stays_free_and_half_a_gigabyte_at_the_least() {
        const GIB: u64 = 1 << 30;
        assert_eq!(left([4 * GIB, 10 * GIB]), 5 * GIB as i64);
        assert_eq!(left([4 * GIB, 4 * GIB]), -(FREE as i64));
        assert_eq!(left([GIB, 0]), -(GIB as i64));
    }
}
