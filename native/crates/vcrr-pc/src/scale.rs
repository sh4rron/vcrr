//! How large the title draws its world under its own temporal upscaler (`VCRR_PC_SCALE`).
//!
//! The title draws at two thirds of the output's width and height and leaves the rest to an upscaler of its own: a number in the code that
//! sets that upscaler up. A console that shows 3840x2160 draws 2560x1440 that way; a PC that shows 2560x1440 gets 1706x960. With
//! `VCRR_PC_SCALE=1` it draws every pixel of the output, and its upscaler is left with what it does besides, the smoothing of edges. The
//! title makes its targets for the number it finds, so it is changed before the title runs.
//!
//! As in VCRR's vcrr-hle settings, `scaling_mode` goes to the title's ratio field alone. It must not also change this upscaler or ask for a second reset.
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

use vcrr_game::hooks::Function;

/// The upscaler's settings: `mov dword ptr [rcx + 0x90], 0.6667`, in the image of the one build the crate knows.
const SETTING: usize = 0x28F_1E78;
const TWO_THIRDS: f32 = f32::from_bits(0x3F2A_AAAB);
/// What the title itself cuts a scale to.
const LEAST: f32 = 0.2;

/// The instruction that sets `scale`.
fn sets(scale: f32) -> [u8; 10] {
    let mut code = [0xC7, 0x81, 0x90, 0, 0, 0, 0, 0, 0, 0];
    code[6..].copy_from_slice(&scale.to_bits().to_le_bytes());
    code
}

/// What `VCRR_PC_SCALE` asks for; `None`: the title's own.
fn asked(value: Option<&str>) -> Result<Option<f32>, String> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    match value.parse::<f32>() {
        Ok(scale) if (LEAST..=1.0).contains(&scale) => Ok(Some(scale)),
        _ => Err(format!("VCRR_PC_SCALE={value}: a scale is a number from {LEAST} to 1")),
    }
}

/// The default for the output size and an optional explicit override, both known at start.
static OTHERWISE: AtomicU32 = AtomicU32::new(TWO_THIRDS.to_bits());
static FIXED: AtomicU32 = AtomicU32::new(0);

/// How large the title is to draw under its own upscaler, as the bits of a number.
pub(crate) fn wished() -> u32 {
    match FIXED.load(Relaxed) {
        0 => OTHERWISE.load(Relaxed),
        scale => scale,
    }
}

/// The title's upscaler is asked how large to draw: `(upscaler, *width, *height, output's width, output's height)`. It takes the number at its 0x90.
const SIZES: Function = Function { rva: 0x7E_9440, entry: &[0xC5, 0xFA, 0x10, 0x81, 0x90, 0x00, 0x00, 0x00], rip_relative: &[] };
/// `(upscaler) -> f32`: the least the title draws. The larger of that and the number is at its 0x94 ([`SETTING`]'s function puts it there).
const LEAST_DRAWN: usize = 0x1FB_4300;
static SIZE: AtomicUsize = AtomicUsize::new(0);
static LEAST_AT: AtomicUsize = AtomicUsize::new(0);

extern "system" fn size(upscaler: usize, width: *mut i32, height: *mut i32, of_width: i32, of_height: i32) -> i32 {
    let scale = f32::from_bits(crate::render::upscaler::own_part());
    let [is, most] = [0x90, 0x94].map(|at| (upscaler + at) as *mut f32);
    // SAFETY: the title's upscaler, whose own functions write these two so, on the thread that asks it; the functions are the title's, called as it does.
    unsafe {
        if is.read() != scale {
            let least: extern "system" fn(usize) -> f32 = std::mem::transmute(LEAST_AT.load(Acquire));
            is.write(scale);
            most.write(least(upscaler).max(scale));
            tracing::info!("the title draws its world at {scale:.3} of the output's width and height from now on");
        }
        let title: extern "system" fn(usize, *mut i32, *mut i32, i32, i32) -> i32 = std::mem::transmute(SIZE.load(Acquire));
        title(upscaler, width, height, of_width, of_height)
    }
}

/// Only a native scale override or a non-console output needs the size hook.
///
/// # Safety
/// The image at `base` is the build this crate is for, mapped, and none of its code runs yet.
pub unsafe fn install(base: usize) -> Result<(), String> {
    if let Some(scale) = asked(std::env::var("VCRR_PC_SCALE").ok().as_deref())? {
        FIXED.store(scale.to_bits(), Relaxed);
    }
    // (In a picture of a size that is not the title's own, upstream has it draw every pixel. Beyond pixel 4096 of a row it lights nothing.)
    if let Some((w, _)) = crate::settings::output().filter(|&(w, h)| !vcrr_game::settings::title_lists(w, h)) {
        OTHERWISE.store((4096.0 / w.max(4096) as f32).to_bits(), Relaxed);
    } else if FIXED.load(Relaxed) == 0 {
        return Ok(());
    }
    LEAST_AT.store(base + LEAST_DRAWN, Release);
    // SAFETY: the caller's; the bytes are compared first.
    unsafe { vcrr_loader::detour(base + SIZES.rva, SIZES.entry, SIZES.rip_relative, size as *const () as usize, &SIZE) }.map_err(|e| format!("the title's scale: {e}"))?;
    let scale = f32::from_bits(wished());
    if scale == TWO_THIRDS {
        return Ok(());
    }
    // SAFETY: the caller's; the bytes are compared first.
    unsafe { vcrr_loader::patch(base + SETTING, &sets(TWO_THIRDS), &sets(scale)) }.map_err(|e| format!("the title's scale: {e}"))?;
    tracing::info!("the title draws its world at {scale} of the output's width and height (its own: {TWO_THIRDS})");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_scale_the_title_keeps_is_taken() {
        assert_eq!(asked(None), Ok(None));
        assert_eq!(asked(Some("  ")), Ok(None));
        assert_eq!(asked(Some(" 1 ")), Ok(Some(1.0)));
        assert_eq!(asked(Some("0.77")), Ok(Some(0.77)));
        for wrong in ["1.5", "0", "0.1", "-1", "NaN", "inf", "full"] {
            assert!(asked(Some(wrong)).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_instruction_is_the_title_s_with_another_number() {
        assert_eq!(sets(TWO_THIRDS), [0xC7, 0x81, 0x90, 0x00, 0x00, 0x00, 0xAB, 0xAA, 0x2A, 0x3F]);
        assert_eq!(sets(1.0), [0xC7, 0x81, 0x90, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3F]);
    }
}
