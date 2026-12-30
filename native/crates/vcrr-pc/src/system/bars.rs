//! A window that covers a screen of another shape than its pictures keeps their shape, with black beside it (docs/PC_SYSTEM.md, "The window").
//!
//! The window is as large as there is room for in the middle of the screen, and a black one of ours lies behind it over all of it. Both stand above the
//! taskbar while the game is in front, and like any other window when it is not. Bars of a hundredth of the screen and less are left out: so little more
//! width or height is not seen, a line of black would be.
//!
//! From VCRR's `crates/vcrr-gpu/src/host.rs` (GPL-3.0-or-later; `fit_aspect`, `fit_borderless`), with its switches: `VCRR_BORDERLESS_STRETCH=1` fills the
//! screen whatever the shape. `VCRR_BORDERLESS_COMPOSED=1` lets the window end a line above the screen's edge, so that Windows puts the desktop
//! together itself (`VCRR_BORDERLESS_EXACT=1` comes before it).
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::AtomicIsize;
use std::sync::atomic::Ordering::{Acquire, Release};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, FillRect, GetStockObject, HDC};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

/// Neither moved nor sized, nor in front of what the player uses.
const ORDER_ONLY: SET_WINDOW_POS_FLAGS = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;

/// The black window, once there was need of it, and the game's that lies before it.
static BLACK: AtomicIsize = AtomicIsize::new(0);
static BEFORE_IT: AtomicIsize = AtomicIsize::new(0);

struct Asked {
    stretch: bool,
    a_line_short: bool,
}

fn asked() -> &'static Asked {
    static ASKED: OnceLock<Asked> = OnceLock::new();
    ASKED.get_or_init(|| {
        let on = |name: &str| std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        // (Wine takes a window for one over the whole screen only if it is.)
        let wine = crate::panels::f1::base::rig::on_wine();
        Asked { stretch: wine || on("VCRR_BORDERLESS_STRETCH"), a_line_short: !wine && on("VCRR_BORDERLESS_COMPOSED") && !on("VCRR_BORDERLESS_EXACT") }
    })
}

/// Where a window lies that covers a screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Lies {
    /// Left, top, right, bottom.
    pub at: [i32; 4],
    /// There is black beside it.
    pub bars: bool,
    /// The taskbar would show otherwise.
    pub above_all: bool,
}

/// `picture`: the size of what it shows.
pub(super) fn lies(screen: [i32; 4], picture: [i32; 2]) -> Lies {
    let how = asked();
    let at = if how.stretch { screen } else { fits(screen, picture) };
    let bars = at != screen;
    let short = how.a_line_short && !bars && at[3] - at[1] > 1;
    Lies { at: [at[0], at[1], at[2], at[3] - i32::from(short)], bars, above_all: bars || short }
}

fn fits(screen: [i32; 4], picture: [i32; 2]) -> [i32; 4] {
    let [left, top, right, bottom] = screen;
    let (width, height) = (i64::from(right - left), i64::from(bottom - top));
    let [w, h] = picture.map(i64::from);
    if width <= 0 || height <= 0 || w <= 0 || h <= 0 {
        return screen;
    }
    let (across, down) = (width * h, height * w);
    if across < down {
        let high = (across + w / 2) / w;
        if (height - high) * 100 > height {
            let top = top + ((height - high) / 2) as i32;
            return [left, top, right, top + high as i32];
        }
    } else {
        let wide = (down + h / 2) / h;
        if (width - wide) * 100 > width {
            let left = left + ((width - wide) / 2) as i32;
            return [left, top, left + wide as i32, bottom];
        }
    }
    screen
}

fn black() -> Option<HWND> {
    let window = BLACK.load(Acquire);
    (window != 0).then_some(window as HWND)
}

/// It does nothing; whoever clicks on it gets the game.
unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_ERASEBKGND {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: valid HDC from WM_ERASEBKGND and our own window handle.
        unsafe {
            if GetClientRect(window, &mut rect) != 0 {
                FillRect(wparam as HDC, &rect, GetStockObject(BLACK_BRUSH));
            }
        }
        return 1;
    }
    if message == WM_MOUSEACTIVATE {
        // SAFETY: a plain wish.
        unsafe { SetForegroundWindow(BEFORE_IT.load(Acquire) as HWND) };
        return MA_NOACTIVATE as LRESULT;
    }
    // SAFETY: as Windows gave them.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// On the thread of the game's window, which sees to its messages.
fn make() -> Option<HWND> {
    // SAFETY: a class and a window of ours; the brush is Windows' own.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hbrBackground: GetStockObject(BLACK_BRUSH),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("vcrr-bars"),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&class);
        let (more, class) = (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.lpszClassName);
        let window = CreateWindowExW(more, class, w!(""), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, std::ptr::null());
        if !window.is_null() {
            super::comfort::borderless_clean(window, true);
        }
        BLACK.store(window as isize, Release);
        (!window.is_null()).then_some(window)
    }
}

/// Lays the black over the screen, right behind the game's window.
pub(super) fn show(game: HWND, screen: [i32; 4]) {
    BEFORE_IT.store(game as isize, Release);
    let Some(black) = black().or_else(make) else { return };
    let [left, top, right, bottom] = screen;
    // SAFETY: ours and the game's, on their thread.
    unsafe { SetWindowPos(black, game, left, top, right - left, bottom - top, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER) };
}

pub(super) fn hide() {
    // SAFETY: ours, on its thread.
    black().inspect(|&black| _ = unsafe { ShowWindow(black, SW_HIDE) });
}

/// The black is there again, behind the game's window. (Not moved: the game's was not either.)
pub(super) fn back(game: HWND) {
    // SAFETY: as in `show`.
    black().inspect(|&black| _ = unsafe { SetWindowPos(black, game, 0, 0, 0, 0, ORDER_ONLY | SWP_SHOWWINDOW) });
}

/// The game's window stands above the taskbar, or no longer, and the black with it.
pub(super) fn above_all(game: HWND, above: bool) {
    // SAFETY: as in `show`.
    unsafe {
        if !above {
            black().inspect(|&black| _ = SetWindowPos(black, HWND_NOTOPMOST, 0, 0, 0, 0, ORDER_ONLY));
        }
        SetWindowPos(game, if above { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, ORDER_ONLY);
        if above {
            black().inspect(|&black| {
                if IsWindowVisible(black) != 0 {
                    SetWindowPos(black, game, 0, 0, 0, 0, ORDER_ONLY);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_shape_in_the_middle_of_the_screen() {
        // 16:9 on a screen of its shape, on wide ones, on ones of 16:10 and 4:3, and on one that lies elsewhere.
        assert_eq!(fits([0, 0, 3840, 2160], [2560, 1440]), [0, 0, 3840, 2160]);
        assert_eq!(fits([0, 0, 3440, 1440], [3840, 2160]), [440, 0, 3000, 1440]);
        assert_eq!(fits([0, 0, 5120, 1440], [1920, 1080]), [1280, 0, 3840, 1440]);
        assert_eq!(fits([0, 0, 2560, 1600], [2560, 1440]), [0, 80, 2560, 1520]);
        assert_eq!(fits([-1600, 200, 0, 1400], [1280, 720]), [-1600, 350, 0, 1250]);
        // A wide one on an ordinary screen.
        assert_eq!(fits([0, 0, 2560, 1440], [3440, 1440]), [0, 184, 2560, 1256]);
        // So little that it would only be a line, and what nobody knows.
        assert_eq!(fits([0, 0, 1360, 768], [1920, 1080]), [0, 0, 1360, 768]);
        assert_eq!(fits([0, 0, 1366, 768], [1920, 1080]), [0, 0, 1366, 768]);
        assert_eq!(fits([0, 0, 1920, 1080], [0, 0]), [0, 0, 1920, 1080]);
        assert_eq!(fits([0, 0, 0, 0], [1920, 1080]), [0, 0, 0, 0]);
    }

    #[test]
    fn the_black_lies_behind_the_games_window() {
        // SAFETY: a window of the test's own, which is never shown, and plain questions.
        unsafe {
            let none = null_mut();
            let game = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 40, 40, 10, 10, none, none, none, std::ptr::null());
            assert!(!game.is_null());
            show(game, [30, 30, 62, 62]);
            let black = black().unwrap();
            let mut at = std::mem::zeroed();
            GetWindowRect(black, &mut at);
            assert_eq!([at.left, at.top, at.right, at.bottom], [30, 30, 62, 62]);
            assert!(IsWindowVisible(black) != 0 && GetForegroundWindow() != black);
            assert_eq!(GetWindow(game, GW_HWNDNEXT), black);
            let highest = |window| GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            above_all(game, true);
            back(game);
            assert!(highest(game) && highest(black) && GetWindow(game, GW_HWNDNEXT) == black);
            above_all(game, false);
            assert!(!highest(game) && !highest(black));
            hide();
            assert_eq!(IsWindowVisible(black), 0);
            DestroyWindow(black);
            DestroyWindow(game);
            BLACK.store(0, Release);
        }
    }
}
