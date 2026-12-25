//! Windows' effective power mode, told in the log.
//!
//! The mode a user picks is not always the one Windows runs: it goes over to
//! its efficiency mode by itself, for one while it takes the user for away.
//! That mode lowers the processor's top clock and its preference for speed.
//! On a Ryzen 7 8845HS on mains it held the clock under 2.5 GHz of 3.8 and the
//! frames the processor could make at 47 a second instead of 57, with the
//! settings page still saying "Best performance". So the log says which mode
//! runs, each time it changes.

use std::ffi::c_void;

/// `EFFECTIVE_POWER_MODE`: battery saver 0, better battery 1; from 2 on the
/// processor is not held back.
const BALANCED: i32 = 2;

fn name(mode: i32) -> &'static str {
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
fn held_back(mode: i32, mains: bool) -> bool {
    mains && (0..BALANCED).contains(&mode)
}

/// `SYSTEM_POWER_STATUS.ACLineStatus`: 1 on mains; a PC without a battery
/// says so too.
fn on_mains() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: a plain query into our own record, which is all numbers.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 1
    }
}

unsafe extern "system" fn changed(mode: i32, _: *const c_void) {
    let mode_name = name(mode);
    if held_back(mode, on_mains()) {
        tracing::warn!(
            mode = mode_name,
            "Windows holds the processor back though the PC is on mains: its effective power mode is not the one picked in Settings (it does so while it takes the user for away)"
        );
    } else {
        tracing::info!(mode = mode_name, "Windows' effective power mode");
    }
}

/// Has Windows say its effective power mode now and at every change, for as
/// long as the process runs. Windows 10 1809 or newer; nothing on older ones.
pub fn watch() {
    type Register = unsafe extern "system" fn(
        u32,
        unsafe extern "system" fn(i32, *const c_void),
        *const c_void,
        *mut *mut c_void,
    ) -> i32;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Some(address) = crate::host::function("powrprof.dll", "PowerRegisterForEffectivePowerModeNotifications") else {
            return;
        };
        // SAFETY: Windows exports this function with this signature.
        let register = unsafe { std::mem::transmute::<usize, Register>(address) };
        let mut handle = std::ptr::null_mut();
        // SAFETY: version 2 of the modes, a callback without a context that
        // lives as long as the process, and room for the handle.
        let result = unsafe { register(2, changed, std::ptr::null(), &mut handle) };
        if result < 0 {
            tracing::debug!(result, "Windows does not tell its effective power mode");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_saving_modes_on_mains_hold_the_processor_back() {
        let held: Vec<i32> = (-1..8).filter(|&m| held_back(m, true)).collect();
        assert_eq!(held, [0, 1]);
        assert!((-1..8).all(|m| !held_back(m, false)));
    }
}
