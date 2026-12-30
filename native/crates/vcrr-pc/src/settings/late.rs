//! One thing of the engine's settings that does not come by itself, seen to once a frame, where the engine asks whether its settings are to change. As
//! VCRR does it in `vcrr-hle` `settings.rs`. (How far things keep their detail is another: [`crate::engine::draw_distance`].)
//!
//! * **The first picture in HDR** is sometimes too dark, because the engine missed its first HDR settings; giving it the same ones again changes
//!   nothing. So after two seconds of the world the black level goes one step on for a moment, and back ([`Step`]). `VCRR_HDR_REFRESH=0`: not.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::*};

/// Where the moment with another black level stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(super) enum Step {
    /// It has not come yet.
    Waits,
    /// The engine was given the level one step off.
    Given,
    Done,
}

static STEP: AtomicU8 = AtomicU8::new(Step::Waits as u8);
static FROM: AtomicU32 = AtomicU32::new(0);

pub(super) fn step_is() -> Step {
    match STEP.load(Acquire) {
        0 => Step::Waits,
        1 => Step::Given,
        _ => Step::Done,
    }
}

pub(super) fn step_goes(to: Step) {
    STEP.store(to as u8, Release);
}

/// The level beside this one, of 0 to 100.
fn beside(level: u32) -> u32 {
    if level < 100 { level + 1 } else { level - 1 }
}

/// The step begins from this level: the one to give.
pub(super) fn off(level: u32) -> u32 {
    FROM.store(level, Relaxed);
    beside(level)
}

/// The engine has this level by now: the one to give back, unless somebody changed it or it never took ours.
pub(super) fn back(level: u32) -> Option<u32> {
    let from = FROM.load(Relaxed);
    (level == beside(from)).then_some(from)
}

/// While the step is under way the level in a block stays as it was given.
pub(super) fn keeps(level: f64) -> bool {
    step_is() == Step::Given && level == f64::from(beside(FROM.load(Relaxed)))
}

pub(super) fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| !std::env::var("VCRR_HDR_REFRESH").is_ok_and(|v| ["0", "off", "false", "no"].contains(&v.trim().to_ascii_lowercase().as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_goes_one_step_and_back_unless_somebody_changed_it() {
        assert_eq!((beside(0), beside(50), beside(100)), (1, 51, 99));
        assert_eq!(off(50), 51);
        assert_eq!([back(51), back(50), back(70)], [Some(50), None, None]);
    }
}
