//! The graphics runtime's background threads, kept out of the title's way.
//!
//! For minutes after pipelines were made or loaded, the driver compiles the shaders in use a
//! second time on the runtime's own threads (`D3D Background Thread N`, six to eight of them on an
//! RTX 4060 Laptop). What it makes is worth having: the same program, made four times in one run,
//! cost up to a third less on the card in each copy from the frame its second version was ready.
//! But left alone the threads took 1.6 processors in play for four minutes and more, and the title
//! ran at 30.5 and 29.5 fps for 31.1 and 32.0.
//!
//! The threads are this process's own, so they are given the last cores and the system's
//! efficiency mode: the work goes on, and ends later. Half a processor goes to them then, and
//! stopping them altogether for three seconds at a time gave 0.2 fps more (median of 21).

use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessAffinityMask, GetThreadId, OpenThread, SetThreadAffinityMask,
    SetThreadInformation, THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED,
    THREAD_POWER_THROTTLING_STATE, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_INFORMATION, ThreadPowerThrottling,
};

/// What the runtime names its background threads, a number behind it.
const NAME: &str = "D3D Background Thread";
/// They are left with one logical processor of so many, two at least (one core of eight).
const SHARE: u32 = 8;
/// The fewest logical processors a machine has for them to be moved: with less, the last ones are
/// too large a part of the title's own.
const LEAST: u32 = 12;

/// The processors, of those the process may use, the background threads are left with: the last
/// ones ([`SHARE`]). `None` where they stay where they are.
fn cores(allowed: usize) -> Option<usize> {
    if allowed.count_ones() < LEAST {
        return None;
    }
    let mut left = allowed;
    while left.count_ones() > (allowed.count_ones() / SHARE).next_multiple_of(2).max(2) {
        left &= left - 1;
    }
    Some(left)
}

type NtGetNextThreadFn = unsafe extern "system" fn(
    process_handle: HANDLE,
    thread_handle: HANDLE,
    desired_access: u32,
    handle_attributes: u32,
    flags: u32,
    new_thread_handle: *mut HANDLE,
) -> i32;

/// Enumerates only this process's threads via `ntdll!NtGetNextThread` so Windows never takes a
/// system-wide Toolhelp thread snapshot (which can stall 100-300 ms on busy machines).
fn threads_nt() -> Option<Vec<u32>> {
    static FN: OnceLock<Option<NtGetNextThreadFn>> = OnceLock::new();
    let next_thread = (*FN.get_or_init(|| unsafe {
        let ntdll = GetModuleHandleA(b"ntdll.dll\0".as_ptr());
        if ntdll.is_null() {
            return None;
        }
        let proc = GetProcAddress(ntdll, b"NtGetNextThread\0".as_ptr())?;
        Some(std::mem::transmute::<_, NtGetNextThreadFn>(proc))
    }))?;

    let mut found = Vec::new();
    let mut cur: HANDLE = std::ptr::null_mut();
    // SAFETY: `cur` is always null or a handle owned by this loop; every handle is closed before return.
    unsafe {
        let proc = GetCurrentProcess();
        loop {
            let mut next: HANDLE = std::ptr::null_mut();
            let status = next_thread(proc, cur, THREAD_QUERY_LIMITED_INFORMATION, 0, 0, &mut next);
            if !cur.is_null() {
                CloseHandle(cur);
            }
            if status != 0 || next.is_null() {
                break;
            }
            let tid = GetThreadId(next);
            if tid != 0 {
                found.push(tid);
            }
            cur = next;
        }
    }
    Some(found)
}

/// Every thread of this process. Prefers `NtGetNextThread` and falls back to Toolhelp.
fn threads() -> Vec<u32> {
    if let Some(found) = threads_nt() {
        return found;
    }
    let mut found = Vec::new();
    // SAFETY: a snapshot opened and closed here, the entry's size given as asked.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let ours = GetCurrentProcessId();
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(snapshot, &mut entry);
        while more != 0 {
            if entry.th32OwnerProcessID == ours {
                found.push(entry.th32ThreadID);
            }
            more = Thread32Next(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    found
}

/// Gives `thread` the processors of `mask` and the efficiency mode. Whether the system did both.
fn settle(thread: u32, mask: usize) -> bool {
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
    };
    // SAFETY: a handle opened and closed here, and `state` outlives the call.
    unsafe {
        let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION | THREAD_SET_INFORMATION, 0, thread);
        if handle.is_null() {
            return false;
        }
        let moved = SetThreadAffinityMask(handle, mask) != 0;
        let slowed =
            SetThreadInformation(handle, ThreadPowerThrottling, (&raw const state).cast(), size_of_val(&state) as u32) != 0;
        CloseHandle(handle);
        moved && slowed
    }
}

/// Starts looking for the runtime's background threads, which it makes as it needs them: every
/// 5 seconds in the first two minutes, every 30 from then on.
pub(crate) fn confine() {
    let (mut allowed, mut system) = (0usize, 0usize);
    // SAFETY: a plain query on this process.
    if unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut allowed, &mut system) } == 0 {
        return;
    }
    let Some(mask) = cores(allowed) else { return };
    let watch = move || {
        let mut seen = std::collections::HashSet::new();
        let mut settled = 0usize;
        for round in 0u32.. {
            std::thread::sleep(std::time::Duration::from_secs(if round < 24 { 5 } else { 30 }));
            let now = threads();
            seen.retain(|t| now.contains(t));
            let before = settled;
            for thread in now {
                // One not named yet is asked again: the runtime names a thread after making it.
                if seen.contains(&thread) {
                    continue;
                }
                let name = crate::stall::name_of(thread);
                if name.is_empty() && round < 24 {
                    continue;
                }
                seen.insert(thread);
                if name.starts_with(NAME) && settle(thread, mask) {
                    settled += 1;
                }
            }
            if settled != before {
                tracing::info!(threads = settled, mask = format_args!("{mask:#x}"), "driver background work: kept to the last cores");
            }
        }
    };
    if let Err(error) = std::thread::Builder::new().name("vcrr-bg-work".into()).spawn(watch) {
        tracing::warn!(%error, "driver background work: left as it is, no thread to watch it");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_cores_are_left_and_small_machines_keep_all() {
        assert_eq!(cores(0xFFFF), Some(0xC000));
        assert_eq!(cores(0xFFF), Some(0xC00));
        assert_eq!(cores(0xFF_FFFF), Some(0xF0_0000));
        assert_eq!(cores(0xFFFF_FFFF), Some(0xF000_0000));
        assert_eq!(cores(0xFF), None);
        assert_eq!(cores(0), None);
        assert_eq!(cores(usize::MAX), Some(0xFF << (usize::BITS - 8)));
    }

    #[test]
    fn a_named_thread_of_this_process_is_found_and_settled() {
        let (say, hear) = std::sync::mpsc::channel();
        let (done, end) = std::sync::mpsc::channel::<()>();
        let made = std::thread::Builder::new()
            .name(format!("{NAME} 0"))
            .spawn(move || {
                // SAFETY: a plain query of the calling thread.
                say.send(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }).unwrap();
                let _ = end.recv();
            })
            .unwrap();
        let id = hear.recv().unwrap();
        assert!(threads_nt().is_some_and(|list| list.contains(&id)));
        assert!(threads().contains(&id));
        assert!(crate::stall::name_of(id).starts_with(NAME));
        let (mut allowed, mut system) = (0usize, 0usize);
        // SAFETY: a plain query on this process.
        assert_ne!(unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut allowed, &mut system) }, 0);
        assert!(settle(id, allowed));
        drop(done);
        made.join().unwrap();
    }
}
