//! Large pages for our own allocator (`VCRR_LARGE_PAGES`), as VCRR has them (`crates/vcrr-core/src/large_pages.rs`, adapted there from
//! upstream v0.6.3, GPL-3.0-or-later): one stretch of 128 MiB that is there as a whole and stays, given to the allocator as its first.
//!
//! Windows gives such pages only to an account that may lock memory ("Lock pages in memory", which nobody has by himself), and only while there are
//! 2 MiB in a row to be had. Without either the allocator has its usual pages, and nothing is said: that is how it is on nearly every PC.
use std::ffi::{OsStr, c_void};
use std::ptr::{NonNull, null, null_mut};

pub const ENV: &str = "VCRR_LARGE_PAGES";
/// The size of such a page on a PC.
const PAGE: usize = 2 << 20;
/// Four of the allocator's own steps of 32 MiB.
const SIZE: usize = 128 << 20;

/// mimalloc's `mi_manage_os_memory`: where, how many bytes, whether they are there, stay and are nought, the processor's node.
pub type Register = unsafe extern "C" fn(*mut c_void, usize, bool, bool, bool, i32) -> bool;

/// Not said: where the account may. A word nobody knows: off, as in VCRR.
fn wanted(said: Option<&OsStr>) -> bool {
    let Some(said) = said else { return true };
    matches!(said.to_string_lossy().trim().to_ascii_lowercase().as_str(), "auto" | "1" | "on" | "true" | "yes")
}

#[repr(C)]
#[derive(Default)]
struct Luid {
    low: u32,
    high: i32,
}
/// `TOKEN_PRIVILEGES` with one of them.
#[repr(C)]
struct Privileges {
    count: u32,
    luid: Luid,
    attributes: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetLastError() -> u32;
    fn SetLastError(error: u32);
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetLargePageMinimum() -> usize;
    fn VirtualAlloc(address: *const c_void, size: usize, flags: u32, protection: u32) -> *mut c_void;
    fn VirtualFree(address: *mut c_void, size: usize, flags: u32) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
    fn AdjustTokenPrivileges(token: *mut c_void, none: i32, new: *const Privileges, len: u32, before: *mut Privileges, written: *mut u32) -> i32;
}

/// Turns the right to lock memory on for this process, if its account has it.
fn may_lock() -> bool {
    const ADJUST: u32 = 0x20;
    const ENABLED: u32 = 2;
    let mut token = null_mut();
    let name: Vec<u16> = "SeLockMemoryPrivilege\0".encode_utf16().collect();
    let mut luid = Luid::default();
    // SAFETY: plain calls, with a name that has an end and a place for every answer; the token is closed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), ADJUST, &mut token) == 0 {
            return false;
        }
        let there = LookupPrivilegeValueW(null(), name.as_ptr(), &mut luid) != 0 && {
            let wish = Privileges { count: 1, luid, attributes: ENABLED };
            SetLastError(0);
            // (It says yes, too, when the account has no such right: only the error tells.)
            AdjustTokenPrivileges(token, 0, &wish, 0, null_mut(), null_mut()) != 0 && GetLastError() == 0
        };
        CloseHandle(token);
        there
    }
}

/// Gives the allocator its stretch of large pages, if that is wanted and Windows allows it: how many bytes it has.
///
/// # Safety
/// `register` is mimalloc's function of version 3. Where it says no it keeps nothing of the memory.
pub unsafe fn init(register: Register) -> Option<usize> {
    const RESERVE_AND_COMMIT: u32 = 0x3000;
    /// (From the highest addresses down: the low ones are wanted elsewhere.)
    const TOP_DOWN: u32 = 0x10_0000;
    const LARGE: u32 = 0x2000_0000;
    const READ_WRITE: u32 = 4;
    const RELEASE: u32 = 0x8000;
    // SAFETY: plain calls; the memory is ours alone until it is given away, and given back where it is not taken.
    unsafe {
        if !wanted(std::env::var_os(ENV).as_deref()) || GetLargePageMinimum() != PAGE || !may_lock() {
            return None;
        }
        let memory = NonNull::new(VirtualAlloc(null(), SIZE, RESERVE_AND_COMMIT | TOP_DOWN | LARGE, READ_WRITE))?;
        if register(memory.as_ptr(), SIZE, true, true, true, -1) {
            return Some(SIZE);
        }
        VirtualFree(memory.as_ptr(), 0, RELEASE);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_until_somebody_says_otherwise() {
        assert!(wanted(None));
        assert!(["auto", " 1 ", "ON", "true", "yes"].iter().all(|v| wanted(Some(OsStr::new(v)))));
        assert!(["", "0", " Off ", "no", "false", "huh"].iter().all(|v| !wanted(Some(OsStr::new(v)))));
    }

    #[test]
    fn memory_the_allocator_does_not_take_goes_back() {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        static AT: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "C" fn no(at: *mut c_void, bytes: usize, there: bool, stays: bool, nought: bool, node: i32) -> bool {
            assert_eq!((bytes, there, stays, nought, node), (SIZE, true, true, true, -1));
            // SAFETY: the caller's memory.
            unsafe { at.cast::<u64>().write(1) };
            AT.store(at as usize, Relaxed);
            false
        }
        // (Nearly every account has no such right: then nobody is asked.)
        // SAFETY: it keeps nothing.
        assert_eq!(unsafe { init(no) }, None);
        assert_eq!(AT.load(Relaxed) % PAGE, 0);
    }
}
