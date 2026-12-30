//! `VCRR_DSTORAGE_LOW_IO_PRIO=1`: what is read ahead of its time, and is no texture, is read at Windows' low rank for the disk, so other programs'
//! reads go first. Off since VCRR 0.5: at speed the lights of far buildings came late with it. Not under Wine, which knows no such rank. From
//! VCRR's `crates/vcrr-hle/src/modules/dstorage.rs` (GPL-3.0-or-later).
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{FILE_IO_PRIORITY_HINT_INFO, FileIoPriorityHintInfo, IoPriorityHintLow, SetFileInformationByHandle};

thread_local! {
    static NOW: Cell<bool> = const { Cell::new(false) };
}

fn asked(says: Option<&str>) -> bool {
    says.map(str::trim).is_some_and(|v| v != "0" && !v.eq_ignore_ascii_case("off"))
}

/// What this thread reads from here on goes behind other programs' (`urgent`: somebody waits for it).
pub(super) fn next(urgent: bool, texture: bool) {
    static ON: OnceLock<bool> = OnceLock::new();
    let on = *ON.get_or_init(|| asked(std::env::var("VCRR_DSTORAGE_LOW_IO_PRIO").ok().as_deref()) && !crate::panels::f1::base::rig::on_wine());
    NOW.set(on && !urgent && !texture);
}

pub(super) fn now() -> bool {
    NOW.get()
}

/// Give a new low-priority handle its rank. If Windows refuses, it reads as any other.
pub(super) fn lower(handle: HANDLE) {
    #[repr(C, align(8))]
    struct Aligned(FILE_IO_PRIORITY_HINT_INFO);
    let hint = Aligned(FILE_IO_PRIORITY_HINT_INFO { PriorityHint: IoPriorityHintLow });
    // SAFETY: the handle, and a structure as Windows wants it.
    let taken = unsafe { SetFileInformationByHandle(handle, FileIoPriorityHintInfo, (&raw const hint.0).cast(), size_of_val(&hint.0) as u32) } != 0;
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        // SAFETY: a plain question.
        let error = if taken { 0 } else { unsafe { GetLastError() } };
        tracing::info!(taken, error, "files: what is read ahead goes behind other programs' reads (VCRR_DSTORAGE_LOW_IO_PRIO)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_asks_for_it_reads_at_the_low_rank() {
        assert_eq!([None, Some("0"), Some("off"), Some("1"), Some(" on ")].map(asked), [false, false, false, true, true]);
        // (Not asked for here.)
        next(false, false);
        assert!(!now());
    }
}
