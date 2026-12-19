//! The settings file's `weather_fix` (the menu's Weather fix row): whether the title's weather
//! hooks (`apps/vcrr` `weather`) are placed. They are placed once, before the title runs, so a
//! change takes effect at the next start. `VCRR_WEATHER_FIX` wins over the file.

use std::sync::atomic::{AtomicU8, Ordering};

/// 0: the file does not say, 1: off, 2: on.
static ASKED: AtomicU8 = AtomicU8::new(0);

/// The file's pick (`None`: default).
pub fn set(on: Option<bool>) {
    let code = match on {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    ASKED.store(code, Ordering::Relaxed);
}

/// What the file asks for, if it says.
pub fn asked() -> Option<bool> {
    match ASKED.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_files_pick_reads_back_and_default_says_nothing() {
        super::set(Some(false));
        assert_eq!(super::asked(), Some(false));
        super::set(Some(true));
        assert_eq!(super::asked(), Some(true));
        super::set(None);
        assert_eq!(super::asked(), None);
    }
}
