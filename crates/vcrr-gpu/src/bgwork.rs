//! The graphics runtime's background threads, kept out of the title's way.
//!
//! For minutes after pipelines were made or loaded, the driver compiles their shaders a second
//! time on the runtime's own threads (`D3D Background Thread N`, six of them on an RTX 4060
//! Laptop). Twelve minutes into a session on an 8-core laptop they took about 3 of the 11 cores
//! in use, and with them a share of the power the processor and the card divide between them.
//! The runtime can be told to leave that work (`SetBackgroundProcessingMode`), and refuses
//! outside Windows' Developer Mode, which hardly any player has on.
//!
//! The threads are this process's own, so where the runtime refuses, they are given the last
//! cores and the system's efficiency mode instead: the work goes on, and ends later. On that
//! laptop, 14 pairs of phases in random order gave 1.25 ms a frame less with them on its last
//! core (standard error 0.19), 24.5 fps for 23.8.

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessAffinityMask, OpenThread, SetThreadAffinityMask, SetThreadInformation,
    THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE,
    THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_INFORMATION, ThreadPowerThrottling,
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

/// Every thread of this process.
fn threads() -> Vec<u32> {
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
