//! Windows' effective power mode: the one it runs, not the one picked.
//!
//! Windows goes over to its efficiency mode by itself while its energy saver
//! is on, which on Windows 11 24H2 and newer it can be on mains too ("Always
//! use energy saver"). That mode lowers the processor's top clock and its
//! preference for speed, and nothing says so: the settings page goes on
//! naming the mode the player picked, and `GetSystemPowerStatus` that the
//! saver is off. On a Ryzen 7 8845HS on mains it held the clock under 2.5 GHz
//! of 3.8 and the frames the processor could make at 47 a second instead of
//! 57. So the runner's log and the launcher's checks ask for the mode itself.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};

/// `EFFECTIVE_POWER_MODE`: battery saver 0, better battery 1; from 2 on the
/// processor is not held back.
const BALANCED: i32 = 2;

/// The mode Windows told last; negative until it has told one.
static MODE: AtomicI32 = AtomicI32::new(-1);
/// Who hears of every change.
static LISTENER: OnceLock<fn(i32)> = OnceLock::new();

/// What Windows calls `mode`.
pub fn name(mode: i32) -> &'static str {
    match mode {
        0 => "battery saver",
        1 => "best power efficiency",
        2 => "balanced",
        3 => "high performance",
        4 => "best performance",
        5 => "game mode",
        6 => "mixed reality",
        _ => "unknown",
    }
}

/// Whether `mode` holds the processor back on a PC that is on mains, where
/// nothing is gained by it.
fn saves_on_mains(mode: i32, mains: bool) -> bool {
    mains && (0..BALANCED).contains(&mode)
}

/// `SYSTEM_POWER_STATUS.ACLineStatus`: 1 on mains; a PC without a battery
/// says so too.
#[cfg(windows)]
fn on_mains() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: a plain query into our own record, which is all numbers.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 1
    }
}

#[cfg(not(windows))]
fn on_mains() -> bool {
    false
}

#[cfg(windows)]
unsafe extern "system" fn told(mode: i32, _: *const std::ffi::c_void) {
    MODE.store(mode, Ordering::Release);
    if let Some(listener) = LISTENER.get() {
        listener(mode);
    }
}

/// Has Windows tell its effective power mode now and at every change, for as
/// long as the process runs. Windows 10 1809 or newer; nothing on older ones.
#[cfg(windows)]
fn register() {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExA};
    type Register = unsafe extern "system" fn(
        u32,
        unsafe extern "system" fn(i32, *const std::ffi::c_void),
        *const std::ffi::c_void,
        *mut *mut std::ffi::c_void,
    ) -> i32;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: a system library that stays loaded, and a name that ends in a zero.
        let address = unsafe {
            let library =
                LoadLibraryExA(c"powrprof.dll".as_ptr().cast(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if library.is_null() {
                return;
            }
            GetProcAddress(library, c"PowerRegisterForEffectivePowerModeNotifications".as_ptr().cast())
        };
        let Some(address) = address else { return };
        // SAFETY: Windows exports this function with this signature.
        let register = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Register>(address) };
        let mut handle = std::ptr::null_mut();
        // SAFETY: version 2 of the modes, a callback without a context that
        // lives as long as the process, and room for the handle.
        let result = unsafe { register(2, told, std::ptr::null(), &mut handle) };
        if result < 0 {
            tracing::debug!(result, "Windows does not tell its effective power mode");
        }
    });
}

#[cfg(not(windows))]
fn register() {}

/// Has `listener` hear of the mode now and of every change. The first
/// listener of the process stays.
pub fn watch(listener: fn(i32)) {
    let _ = LISTENER.set(listener);
    register();
}

/// Whether `mode` holds the processor back though the PC is on mains.
pub fn held_back(mode: i32) -> bool {
    saves_on_mains(mode, on_mains())
}

/// Whether Windows holds the processor back now though the PC is on mains.
/// Windows tells the mode a moment after it is first asked: it is waited for
/// up to a quarter of a second.
pub fn held_back_now() -> bool {
    register();
    for _ in 0..25 {
        let mode = MODE.load(Ordering::Acquire);
        if mode >= 0 {
            return held_back(mode);
        }
        if cfg!(not(windows)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_saving_modes_on_mains_hold_the_processor_back() {
        let held: Vec<i32> = (-1..8).filter(|&m| saves_on_mains(m, true)).collect();
        assert_eq!(held, [0, 1]);
        assert!((-1..8).all(|m| !saves_on_mains(m, false)));
    }
}
