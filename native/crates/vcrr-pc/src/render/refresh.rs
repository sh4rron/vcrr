//! How a present goes with the screen's refreshes: at once, at each refresh (`VCRR_VSYNC=1`), or evenly (`pace`).
//!
//! Frames come out of the card at uneven times, and a screen without a variable rate shows each for as many refreshes as that happens to take. With a
//! pace each frame of the world stays for the same number of them: the present waits for the refresh its frame is due after. One that is late goes at
//! once, and it is counted from there. `auto` begins with as many as come closest to 30 frames a second. When more than a quarter of 192 frames were
//! late, each stays for one more; now and then one fewer is tried, and kept if no more than a sixth is late. From upstream's `refreshpace.rs`
//! (GPL-3.0-or-later).
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::{IDXGIOutput, IDXGISwapChain3};
use windows::core::Interface;

/// Nought: not at all; less: as few as go.
static PACE: AtomicI32 = AtomicI32::new(0);

pub(crate) fn set_pace(refreshes: i32) {
    PACE.store(refreshes.clamp(-1, 64), Relaxed);
}

/// As in vcrr-gpu's host::present_params. The title's sync_interval belongs to its frame cap.
pub(crate) fn interval() -> u32 {
    static ALWAYS: OnceLock<bool> = OnceLock::new();
    u32::from(*ALWAYS.get_or_init(|| super::screen::on("VCRR_VSYNC")))
}

/// Presents are held to the screen's refreshes now, so that how long one takes says nothing of the card.
pub(super) fn holds() -> bool {
    PACE.load(Relaxed) != 0 || interval() != 0 && !super::tickhold::roomy()
}

/// How long the refreshes are that a present of this window waits for (none: it waits for none, or nobody knows).
pub(super) fn waited(window: usize) -> Option<Duration> {
    static LAST: Mutex<Option<(Instant, usize, Option<Duration>)>> = Mutex::new(None);
    let refreshes = interval();
    if refreshes == 0 {
        return None;
    }
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let one = match *last {
        Some((when, of, one)) if of == window && when.elapsed() < Duration::from_secs(5) => one,
        _ => {
            let one = refresh_of(window);
            *last = Some((Instant::now(), window, one));
            one
        }
    };
    one.map(|one| one * refreshes)
}

/// The refresh of the screen a window is on.
pub(super) fn refresh_of(window: usize) -> Option<Duration> {
    let (_, hertz) = mode_of(window)?;
    Some(Duration::from_secs(1) / hertz)
}

/// The name of the screen a window is on, and how often a second it shows a picture, in whole numbers.
pub(super) fn mode_of(window: usize) -> Option<([u16; 32], u32)> {
    use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow};
    // SAFETY: plain questions into structures that say how large they are.
    let mode = unsafe {
        let mut screen: MONITORINFOEXW = std::mem::zeroed();
        screen.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        let monitor = MonitorFromWindow(window as *mut _, MONITOR_DEFAULTTONEAREST);
        (GetMonitorInfoW(monitor, (&raw mut screen).cast()) != 0 && EnumDisplaySettingsW(screen.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0).then_some((screen.szDevice, mode.dmDisplayFrequency))
    };
    // (0 and 1 stand for a rate nobody set.)
    mode.filter(|mode| mode.1 > 1)
}

/// How even it is to be, and has been.
#[derive(Debug, Default)]
struct Count {
    /// A frame stays for so many refreshes.
    refreshes: u32,
    frames: u32,
    late: u32,
    /// Frames until one fewer may be tried, and how long that is after a try that failed.
    hold: u32,
    again: u32,
    tries: bool,
}

impl Count {
    const SOON: u32 = 384;
    const LATER: u32 = 2048;
    const LATEST: u32 = 16384;

    fn from(refreshes: u32) -> Count {
        Count { refreshes, hold: Self::LATER / 2, again: Self::LATER, ..Default::default() }
    }

    /// One more frame. How many refreshes from now on, if that is another number.
    fn frame(&mut self, late: bool) -> Option<u32> {
        self.frames += 1;
        self.late += u32::from(late);
        self.hold = self.hold.saturating_sub(1);
        let fails = self.tries && (self.frames >= 48 && self.late * 3 > self.frames || self.frames >= 192 && self.late * 6 > self.frames);
        let was = self.refreshes;
        if fails {
            self.refreshes += 1;
            self.tries = false;
            self.again = (self.again * 2).min(Self::LATEST);
            self.hold = self.again;
        } else if self.frames >= 192 {
            if self.tries {
                (self.tries, self.again, self.hold) = (false, Self::LATER, Self::SOON);
            } else if self.late * 4 > self.frames && self.refreshes < 64 {
                self.refreshes += 1;
                (self.again, self.hold) = (Self::LATER, Self::SOON);
            } else if self.hold == 0 && self.refreshes > 1 {
                self.refreshes -= 1;
                self.tries = true;
            }
            (self.frames, self.late) = (0, 0);
        }
        if self.refreshes == was {
            return None;
        }
        (self.frames, self.late) = (0, 0);
        Some(self.refreshes)
    }
}

/// The screen a window is on, and what was shown on it last.
struct Paced {
    chain: usize,
    wish: i32,
    /// None: its refreshes cannot be waited for.
    screen: Option<IDXGIOutput>,
    refresh: Duration,
    shown: Option<Instant>,
    count: Count,
}

// SAFETY: an object of DXGI's, which any thread may use; one at a time does, behind the lock.
unsafe impl Send for Paced {}

/// How long a refresh takes: the shortest of a few that are waited for.
fn measured(screen: &IDXGIOutput) -> Option<Duration> {
    let mut last: Option<Instant> = None;
    let mut shortest: Option<Duration> = None;
    for _ in 0..7 {
        // SAFETY: a wait on a live object.
        unsafe { screen.WaitForVBlank() }.ok()?;
        let now = Instant::now();
        // (The first wait begins anywhere; one that ends at once was none.)
        let took = last.replace(now).map(|last| now - last).filter(|took| *took > Duration::from_micros(500));
        shortest = shortest.into_iter().chain(took).min();
    }
    shortest
}

impl Paced {
    fn new(chain: &IDXGISwapChain3, wish: i32) -> Paced {
        // SAFETY: a plain question.
        let screen = unsafe { chain.GetContainingOutput() }.ok();
        let refresh = screen.as_ref().and_then(measured);
        let refreshes = match (refresh, wish) {
            (Some(refresh), ..0) => (1.0 / 30.0 / refresh.as_secs_f64()).round().max(1.0) as u32,
            _ => wish.max(1) as u32,
        };
        match refresh {
            Some(refresh) => tracing::info!("pace: each frame stays for {refreshes} refreshes of {refresh:?}{}", if wish < 0 { ", until more or fewer go better" } else { "" }),
            None => tracing::warn!("pace: the screen's refreshes cannot be waited for: frames are shown as they come"),
        }
        let (screen, refresh) = (screen.filter(|_| refresh.is_some()), refresh.unwrap_or_default());
        Paced { chain: chain.as_raw() as usize, wish, screen, refresh, shown: None, count: Count::from(refreshes) }
    }

    /// Waits until the frame is due. Whether it is paced at all.
    fn wait(&mut self, world: bool) -> bool {
        let Some(screen) = &self.screen else { return false };
        let (Some(shown), true) = (self.shown, world) else {
            // (Menus and the pictures while the game loads go at once.)
            self.shown = world.then(Instant::now);
            return true;
        };
        let (due, half, ready) = (shown + self.refresh * self.count.refreshes, self.refresh / 2, Instant::now());
        for _ in 0..self.count.refreshes + 2 {
            if Instant::now() + half >= due {
                break;
            }
            // SAFETY: a wait on a live object.
            if unsafe { screen.WaitForVBlank() }.is_err() {
                self.screen = None;
                return false;
            }
        }
        self.shown = Some(Instant::now());
        super::pace::kept_back(ready.elapsed());
        let before = self.count.refreshes;
        if self.wish < 0
            && let Some(now) = self.count.frame(ready > due + half)
        {
            tracing::info!("pace: each frame stays for {now} refreshes and no longer for {before}: {:.1} a second", 1.0 / (self.refresh.as_secs_f64() * f64::from(now)));
        }
        true
    }
}

/// Before a present; `drawn`: all draws so far. Whether the present is to be one that cannot tear.
pub(super) fn wait(chain: &IDXGISwapChain3, drawn: u64) -> bool {
    static NOW: Mutex<Option<Paced>> = Mutex::new(None);
    static DRAWN: AtomicU64 = AtomicU64::new(0);
    /// (Menus and the pictures while the game loads have fewer draws.)
    const WORLD: u64 = 200;
    let world = drawn.saturating_sub(DRAWN.swap(drawn, Relaxed)) >= WORLD;
    let wish = PACE.load(Relaxed);
    let mut now = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    if wish == 0 {
        *now = None;
        return false;
    }
    if now.as_ref().is_none_or(|p| (p.chain, p.wish) != (chain.as_raw() as usize, wish)) {
        *now = Some(Paced::new(chain, wish));
    }
    now.as_mut().is_some_and(|p| p.wait(world))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So many frames of which every `nth` is late (0: none): what came of it last.
    fn frames(c: &mut Count, n: u32, nth: u32) -> Option<u32> {
        (1..=n).filter_map(|i| c.frame(nth > 0 && i % nth == 0)).last()
    }

    #[test]
    fn lasting_lateness_adds_a_refresh_and_a_quiet_stretch_tries_one_fewer() {
        let mut c = Count::from(8);
        assert_eq!(frames(&mut c, 192, 3), Some(9));
        // Too early to try one fewer; then it is tried, and holds.
        assert_eq!(frames(&mut c, 192, 0), None);
        assert_eq!(frames(&mut c, 192, 0), Some(8));
        assert!(c.tries);
        assert_eq!(frames(&mut c, 192, 0), None);
        assert!(!c.tries);
        // The next one does not hold: back at once, and longer until the next try.
        assert_eq!(frames(&mut c, 384, 0), Some(7));
        assert_eq!(frames(&mut c, 48, 2), Some(8));
        assert_eq!((c.hold, c.again), (4096, 4096));
        // A few late frames are no lasting lateness.
        assert_eq!(frames(&mut c, 192, 19), None);
    }

    #[test]
    fn a_present_waits_only_for_the_launchers_vsync() {
        assert_eq!(interval(), u32::from(super::super::screen::on("VCRR_VSYNC")));
    }
}
