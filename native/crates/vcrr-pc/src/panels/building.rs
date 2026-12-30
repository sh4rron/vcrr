//! What the player sees while the picture stands still because the driver has pipelines to make: where a world is entered for the first time, one frame
//! waits for hundreds. The renderer cannot say so itself, for it draws nothing then. So this is a small window of its own over the game's, with a
//! thread of its own ([`turns`]). It hears neither keys nor pointer, and never comes to the front.
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::f1::i18n;
use super::page::{ACCENT, How, Page, QUIET, TEXT};
use super::waiting;

/// How often it is looked how far it is.
pub(crate) const LOOK: Duration = Duration::from_millis(250);
/// So many looks in a row draws waited before the window comes, and none did before it goes.
const COMES: u32 = 4;
const GOES: u32 = 4;

/// What the renderer knows, each from the start on but the first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Counts {
    /// Threads of the engine's whose draw waits for its pipeline now.
    pub standing: u64,
    /// How long draws waited, in microseconds (each when its wait is over).
    pub waited: u64,
    /// Pipelines the driver compiled, and those it only had to be given back.
    pub compiled: u64,
    pub loaded: u64,
}

/// What stands in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Says {
    /// They are compiled. Else they are there already, and only go to the card.
    builds: bool,
    done: u64,
}

#[derive(Default)]
struct Looks {
    frame: u64,
    last: Counts,
    /// What was there when draws began to wait.
    began: Counts,
    /// Looks in a row of which draws waited in each, and in none.
    waits: u32,
    quiet: u32,
    shown: Option<Says>,
}

impl Looks {
    /// One look: what is to be seen now, if anything.
    fn look(&mut self, now: Counts, frame: u64) -> Option<Says> {
        // Waits add up across recording threads, even while the game runs. Only count consecutive
        // samples in the same engine frame. Many short waits in one stalled frame still count.
        let stalled = self.frame == frame;
        self.frame = frame;
        let waits = stalled && (now.standing > 0 || now.waited.saturating_sub(self.last.waited) >= LOOK.as_micros() as u64 / 2);
        if waits {
            if self.waits == 0 && self.shown.is_none() {
                self.began = self.last;
            }
            (self.waits, self.quiet) = (self.waits + 1, 0);
        } else {
            (self.waits, self.quiet) = (0, self.quiet + 1);
        }
        // The renderer samples made and from_disk separately. Their difference can briefly go backwards.
        let compiled = now.compiled.saturating_sub(self.last.compiled);
        let loaded = now.loaded.saturating_sub(self.last.loaded);
        self.last = now;
        if self.waits >= COMES || (self.shown.is_some() && self.quiet < GOES) {
            // (One that takes long counts as compiled: what is there already never does.)
            let builds = if compiled + loaded == 0 { self.shown.is_none_or(|s| s.builds) } else { compiled > 0 };
            let done = (now.compiled + now.loaded).saturating_sub(self.began.compiled + self.began.loaded);
            self.shown = Some(Says { builds, done });
        } else {
            self.shown = None;
        }
        self.shown
    }
}

const SIZE_OF: [f32; 2] = [30.0, 7.4];

fn page(says: Says) -> Page {
    const MARGIN: f32 = 1.6;
    const ROOM: f32 = SIZE_OF[0] - 2.0 * MARGIN;
    let mut page = Page::wide(SIZE_OF[0]);
    page.more(SIZE_OF[1]);
    page.covers = 1.0;
    page.fill([0.0, 0.0], [0.32, SIZE_OF[1]], ACCENT);
    let head = if says.builds { "VCRR by sh4rron  |  SHADERS" } else { "VCRR by sh4rron  |  CACHE" };
    let msg = if says.builds {
        "hold on bruh, cooking shaders rn... first time takes a min, after ts it's faster frfr"
    } else {
        "loading your cached shaders... way faster this time frfr"
    };
    let _ = i18n::text("building.build");
    page.words([MARGIN, 0.8], [ROOM, 1.8], head, How::of(ACCENT).em(1.18).bold());
    page.words([MARGIN, 2.7], [ROOM, 2.7], msg, How::of(QUIET).em(0.92).wrap());
    page.words([MARGIN, 5.5], [ROOM, 1.4], format!("{} pipelines ready", says.done), How::of(TEXT));
    page
}

/// Whether the player wants to see it, and the bar of the start ([`super::vcrr`]). (`VCRR_HIDE_PIPELINE_BANNER=1`, the launcher's Hide Pipeline
/// Banner, or `VCRR_PIPELINE_BANNER`: off or 0 for both, startup for the bar alone. The names are VCRR's, for the bar it draws over the picture.)
fn wanted(hidden: Option<&str>, banner: Option<&str>) -> [bool; 2] {
    let is = |value: Option<&str>, names: &[&str]| value.is_some_and(|v| names.iter().any(|n| v.trim().eq_ignore_ascii_case(n)));
    let any = !is(hidden, &["1", "on", "true", "yes"]) && !is(banner, &["off", "0"]);
    // Keep only VCRR's top-center baby-blue loading card by default (matching v0.6.1).
    // The secondary floating popup only opens when explicitly requested via `VCRR_PIPELINE_BANNER=all`.
    let popup = any && is(banner, &["all", "popup"]);
    [popup, any]
}

fn asked() -> [bool; 2] {
    static ASKED: std::sync::OnceLock<[bool; 2]> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let of = |name| std::env::var(name).ok();
        wanted(of("VCRR_HIDE_PIPELINE_BANNER").as_deref(), of("VCRR_PIPELINE_BANNER").as_deref())
    })
}

/// Whether the bar of the start is wanted.
pub(super) fn at_start() -> bool {
    asked()[1]
}

/// Looks for ever, and shows and hides the window. `each` is asked at every look.
pub(crate) fn turns(each: &mut dyn FnMut() -> Counts) -> ! {
    let [wanted, _] = asked();
    let progress = !std::env::var("VCRR_PC_PIPELINE_BANNER_PROGRESS").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
    let mut looks = Looks::default();
    let mut window: Option<HWND> = None;
    let mut painted = None;
    loop {
        std::thread::sleep(LOOK);
        let counts = each();
        let frame = crate::render::frames::now();
        let says = looks.look(counts, if progress { frame } else { 0 }).filter(|_| wanted && in_front());
        if let (Some(says), None) = (says, window) {
            window = make();
            painted = None;
            tracing::info!(frame, standing = counts.standing, "the picture waits for pipelines: the player is told so ({} so far)", says.done);
        }
        let Some(w) = window else { continue };
        match says {
            Some(says) if painted != Some(says) => {
                painted = Some(says);
                waiting::put(w, &page(says), waiting::em(w));
                // SAFETY: this thread's window.
                unsafe { ShowWindow(w, SW_SHOWNOACTIVATE) };
            }
            Some(_) => {}
            None => {
                // SAFETY: as above.
                unsafe { DestroyWindow(w) };
                window = None;
            }
        }
        // SAFETY: messages for this thread's windows, with room for one.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
    }
}

/// Whether the player looks at the game. (Windows puts one of its own in the place of a window that has not answered for a while.)
fn in_front() -> bool {
    // SAFETY: plain questions, with room for the answer.
    unsafe {
        let front = GetForegroundWindow();
        let mut class = [0u16; 16];
        let n = GetClassNameW(front, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        !front.is_null() && (crate::system::window::handle() == Some(front as usize) || String::from_utf16_lossy(&class[..n]) == "Ghost")
    }
}

fn make() -> Option<HWND> {
    let class: Vec<u16> = "vcrr-building".encode_utf16().chain([0]).collect();
    // SAFETY: plain creations, with texts that have an end; the window belongs to this thread.
    unsafe {
        let module = GetModuleHandleW(null());
        let of = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(procedure), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        // (It may be there from the last time.)
        RegisterClassExW(&of);
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(crate::system::window::handle().map_or(null_mut(), |w| w as HWND), &mut r);
        let more = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(more, class.as_ptr(), class.as_ptr(), WS_POPUP, r.left, r.top, 1, 1, null_mut(), null_mut(), module, null());
        if window.is_null() {
            return None;
        }
        // (How large everything is shown is the screen's, so the window is there first.)
        let [w, h] = SIZE_OF.map(|n| (n * waiting::em(window)).ceil() as i32);
        let at = [(r.left + r.right - w) / 2, r.bottom - h - (r.bottom - r.top) / 12];
        SetWindowPos(window, null_mut(), at[0], at[1], 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        Some(window)
    }
}

extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: as Windows gave them.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_hides_vcrrs_bar_does_not_see_this_either() {
        for [hidden, banner] in [[None, None], [Some("0"), Some("")], [None, Some("on")]] {
            assert_eq!(wanted(hidden, banner), [true; 2]);
        }
        for [hidden, banner] in [[Some("1"), None], [Some("on"), Some("startup")], [None, Some("off")], [None, Some("0")]] {
            assert_eq!(wanted(hidden, banner), [false; 2], "nor the bar of the start");
        }
        assert_eq!(wanted(None, Some(" Startup")), [false, true]);
    }

    #[test]
    fn it_comes_when_the_picture_stands_and_goes_when_that_is_over() {
        let mut l = Looks::default();
        let quiet = Counts { waited: 9_000_000, compiled: 10, loaded: 50, standing: 0 };
        l.last = quiet;
        assert_eq!(l.look(quiet, 0), None);
        // A short wait, as during play, is not worth a window.
        let waits = Counts { standing: 1, ..quiet };
        assert_eq!([l.look(waits, 0), l.look(waits, 0), l.look(quiet, 0)], [None; 3]);
        // A long one is, and what is only given back is not called building.
        assert_eq!([l.look(waits, 0), l.look(waits, 0), l.look(waits, 0)], [None; 3]);
        assert_eq!(l.look(Counts { compiled: 13, ..waits }, 0), Some(Says { builds: true, done: 3 }));
        assert_eq!(l.look(Counts { compiled: 13, loaded: 90, ..waits }, 0), Some(Says { builds: false, done: 43 }));
        // A moment between two waits does not take it away.
        let after = Counts { compiled: 13, loaded: 90, ..quiet };
        assert!([l.look(after, 0), l.look(after, 0), l.look(after, 0)].iter().all(Option::is_some));
        assert_eq!(l.look(after, 0), None);
        // Many short ones after another count like a long one.
        let mut now = after;
        for n in 1..=COMES {
            now.waited += 200_000;
            assert_eq!(l.look(now, 0).is_some(), n == COMES);
        }
    }

    #[test]
    fn waits_across_moving_frames_are_not_a_frozen_picture() {
        let mut looks = Looks::default();
        let mut now = Counts::default();
        for frame in 1..=20 {
            now.waited += 200_000;
            now.standing = frame % 3;
            now.loaded += 10;
            assert_eq!(looks.look(now, frame), None);
        }
        // One frame really does wait, with several pipelines coming from disk.
        for n in 1..=COMES {
            now.loaded += 1;
            let shown = looks.look(now, 20);
            assert_eq!(shown, (n == COMES).then_some(Says { builds: false, done: u64::from(n) }));
        }
        // Activity on other threads must not keep the warning up once frames resume.
        for n in 1..=GOES {
            now.waited += 300_000;
            assert_eq!(looks.look(now, 20 + u64::from(n)).is_some(), n < GOES);
        }
    }

    #[test]
    fn separately_sampled_cache_counts_can_cross() {
        let mut looks = Looks::default();
        let mut now = Counts { compiled: 10, standing: 1, ..Counts::default() };
        for _ in 0..COMES {
            looks.look(now, 0);
        }
        now.compiled -= 1;
        now.loaded += 1;
        assert_eq!(looks.look(now, 0), Some(Says { builds: false, done: 10 }));
    }

    #[test]
    fn it_says_which_of_the_two_it_is() {
        for builds in [true, false] {
            let page = page(Says { builds, done: 312 });
            let text = page.text().join("|");
            assert!(text.contains("312") && !text.contains("building."), "{text}");
            let ([w, h], texels) = super::super::paint::paint(&page, 24.0).unwrap();
            // (To be looked at.)
            if let Ok(path) = std::env::var("VCRR_TEST_PICTURE") {
                let rgb: Vec<u8> = texels.iter().flat_map(|t| [(t >> 16) as u8, (t >> 8) as u8, *t as u8]).collect();
                std::fs::write(format!("{path}.{builds}"), [format!("P6 {w} {h} 255\n").as_bytes(), &rgb].concat()).unwrap();
            }
        }
    }
}
