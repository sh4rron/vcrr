//! VCRR's own panels: F9 (off, the thin strip, full), F10 (the settings), the alerts F11 dismisses and the pipelines' progress. They are painted by
//! `vcrr-overlay`, out of the sources of the other way to run the game, so that both look and behave the same.
//!
//! `VCRR_F1_MENU=1` brings the imported menu instead, with its pages for the trainer and more (`docs/F1_MENU.md`).
mod controls;
mod menu;
#[cfg(test)]
pub(super) mod tests;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use vcrr_overlay::overlay::{self, Band, Laid, Panel, Row, Span, Tone, advisor, perf};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos};

use crate::render;

/// The imported menu and its keys (F1, F2, F3, F4) are wanted instead of VCRR's.
pub(super) fn others() -> bool {
    #[cfg(test)]
    if tests::OTHERS.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    static OTHERS: OnceLock<bool> = OnceLock::new();
    *OTHERS.get_or_init(|| std::env::var("VCRR_F1_MENU").is_ok_and(|v| v.trim() == "1"))
}

/// The settings that are the panels' own, whenever one of them changes.
pub(crate) fn settings_are(which: vcrr_game::settings::Target, value: Option<f64>) {
    use vcrr_game::settings::Target;
    match which {
        Target::PanelScale => overlay::ask_panel_scale((value.unwrap_or(1.0) * 100.0).round() as u32),
        Target::PanelOpacity => overlay::ask_panel_opacity((value.unwrap_or(0.8) * 100.0).round() as u32),
        Target::PanelSide => overlay::ask_panel_placement(value.unwrap_or(0.0).round() as u8),
        Target::PerfAlerts => advisor::set_mode(advisor::Mode::from_setting(value)),
        _ => {}
    }
}

// F9 can arrive on another thread. Publish fresh facts before the sampler sees the new mode.
static TOGGLES: AtomicU32 = AtomicU32::new(0);

pub(super) fn more_figures() {
    if super::there_are_any() {
        TOGGLES.fetch_add(1, Relaxed);
        super::changed();
    } else {
        perf::toggle();
    }
}

/// F11: dismisses an alert, or hides and shows the bar that is always there. Whether it did anything: else the key is the game's.
pub(super) fn dismiss() -> bool {
    !others() && advisor::hotkey()
}

/// The mouse button that went down over the window, and the place as parts of the window's width and height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Click {
    pub(super) at: [f32; 2],
    pub(super) right: bool,
}

fn inside(window: HWND) -> Option<[f32; 2]> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: a plain question.
    (unsafe { GetClientRect(window, &mut r) } != 0 && r.right > 0 && r.bottom > 0).then_some([r.right as f32, r.bottom as f32])
}

pub(super) fn click(window: HWND, lparam: isize, right: bool) -> Option<Click> {
    let [w, h] = inside(window)?;
    let at = [f32::from(lparam as u16 as i16) / w, f32::from((lparam >> 16) as u16 as i16) / h];
    Some(Click { at, right })
}

/// Where the mouse is over the game's window.
fn mouse() -> Option<[f32; 2]> {
    let window = crate::system::window::handle()? as HWND;
    let [w, h] = inside(window)?;
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: plain questions, with a place for the answer.
    let known = unsafe { GetCursorPos(&mut at) != 0 && ScreenToClient(window, &mut at) != 0 };
    known.then_some([at.x as f32 / w, at.y as f32 / h])
}

/// The window's dots an inch, and how high it is inside.
fn dots() -> Option<(u32, u32)> {
    let window = crate::system::window::handle()? as HWND;
    // SAFETY: a plain question.
    let dpi = unsafe { GetDpiForWindow(window) };
    Some((dpi, inside(window)?[1] as u32)).filter(|_| dpi > 0)
}

#[derive(Default)]
pub(super) struct VCRR {
    menu: menu::Menu,
    /// When the panels last heard how things stand, and when of the card's work.
    last: Option<Instant>,
    second: Option<Instant>,
    /// Whether the card's work is known, for whoever sees it.
    known: bool,
    starts: Starts,
    size: [u32; 2],
    laid: Vec<Laid>,
}

impl VCRR {
    /// How often it is looked how things stand. (The figures change twice a second.)
    const EVERY: Duration = Duration::from_millis(250);

    /// What is held, by keys and pads. Whether the menu has the input.
    pub(super) fn input(&mut self, held: u32, keys: &[u8]) -> bool {
        let open = self.menu.open;
        let captured = self.menu.poll(held, keys);
        // The panel thread polls F10 after turn(), but before painting this very frame.
        if !open && self.menu.open && self.size[0] != 0 {
            self.refresh(Instant::now(), true);
        }
        captured
    }

    pub(super) fn clicked(&mut self, click: Click) {
        self.menu.click(self.size, click.at, click.right);
    }

    /// How things stand goes to the panels, now and then; what follows the mouse follows it. `size`: of the picture.
    pub(super) fn turn(&mut self, size: [u32; 2], now: Instant) {
        self.size = size;
        if self.menu.drags() {
            // SAFETY: a plain question.
            let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) } < 0;
            self.menu.dragged(size, mouse(), down);
        }
        if size[0] == 0 {
            return;
        }
        self.refresh(now, false);
    }

    fn due(&self, now: Instant, skip: bool, world: bool, visible: bool, mode: advisor::Mode, changed: bool) -> bool {
        if changed {
            return true;
        }
        let Some(last) = self.last else { return true };
        let interval = if !skip || !world || self.starts.active() || self.menu.open || visible || mode == advisor::Mode::Always {
            Self::EVERY
        } else if mode == advisor::Mode::Auto {
            // Even with no alert yet, the advisor samples our VRAM and pipeline counts every tick.
            advisor::TICK
        } else {
            return false;
        };
        now.saturating_duration_since(last) >= interval
    }

    fn refresh(&mut self, now: Instant, menu_opened: bool) {
        static SKIP: OnceLock<bool> = OnceLock::new();
        let toggles = if TOGGLES.load(Relaxed) != 0 { TOGGLES.swap(0, Relaxed) } else { 0 };
        let skip = *SKIP.get_or_init(|| !std::env::var("VCRR_PC_OVERLAY_IDLE_SKIP").is_ok_and(|v| v.trim() == "0"));
        let world = render::frames::world_drawn();
        let due = self.due(now, skip, world, overlay::any_visible(), advisor::mode(), menu_opened || toggles != 0);
        if due {
            self.last = Some(now);
            let mut stands = render::facts::now(self.size, dots());
            let (compiled, standing) = render::compile_activity();
            stands.starting = self.starts.look(
                stands.pipelines[0],
                stands.pipelines[1],
                stands.pipelines[2],
                compiled,
                standing,
                world,
                super::building::at_start(),
            );
            advisor::note_frame_cap(render::frames::most());
            vcrr_overlay::tell(stands);
            for _ in 0..toggles {
                perf::toggle();
            }
        }
        // (Lists have no clock while nobody sees what it says. Asked for, the first answer takes a second.)
        let second = self.second.is_none_or(|at| now.saturating_duration_since(at) >= Duration::from_secs(1));
        if !due && !second {
            return;
        }
        let seen = overlay::shows_busy();
        if second || seen && !self.known {
            self.second = Some(now);
            let busy = if seen || render::card_busy_always() { render::card_busy() } else { None };
            self.known = busy.is_some();
            vcrr_overlay::second(busy);
        }
    }

    /// The panels as they are now, if anything about them is another.
    pub(super) fn painted(&mut self) -> Option<&[Laid]> {
        let laid = overlay::lay(self.size);
        let same = laid.len() == self.laid.len() && laid.iter().zip(&self.laid).all(|(a, b)| a.at == b.at && std::sync::Arc::ptr_eq(&a.image, &b.image));
        if same {
            return None;
        }
        self.laid = laid;
        Some(&self.laid)
    }
}

/// The top-center compiling card: tracks startup shader warming before the world draws,
/// and surfaces live in-world uncached shader compilation bursts (ignoring fast disk cache loads)
/// so players know why first-run frames may briefly jitter. Hides cleanly once idle (0 FPS cost).
#[derive(Default)]
struct Starts {
    /// How many pipelines (startup `made` or in-world `compiled`) existed when the current burst began.
    from: Option<u64>,
    /// Last observed uncached `compiled` count (`made - from_disk`) so cached disk loads never trigger the banner.
    last_compiled: Option<u64>,
    /// Consecutive quiet ticks (250ms each) while visible in-world before hiding.
    quiet_ticks: u8,
    /// Whether the currently shown card is an in-world live compile burst.
    in_world: bool,
    shown: Option<(u64, u64, bool)>,
}

impl Starts {
    /// Startup threshold before the world is drawn.
    const MANY: u64 = 40;
    /// Hold the in-world compiling card briefly (6 * 250ms = 1.5s) after a burst settles
    /// so it does not flicker on/off between consecutive shader draws.
    const HOLD_TICKS: u8 = 6;

    fn active(&self) -> bool {
        self.from.is_some()
    }

    /// Updates and renders the top-center compiling card. Returns true while startup warming is active.
    #[allow(clippy::too_many_arguments)]
    fn look(&mut self, made: u64, making: u64, waiting: u64, compiled: u64, standing: u64, world: bool, seen: bool) -> bool {
        let compiled_delta = self.last_compiled.map_or(0, |prev| compiled.saturating_sub(prev));
        self.last_compiled = Some(compiled);

        if !world {
            self.quiet_ticks = 0;
            self.in_world = false;
            if waiting == 0 || (self.from.is_none() && waiting < Self::MANY) {
                self.from = None;
                if self.shown.take().is_some() {
                    overlay::hide_top();
                }
                return false;
            }
            let from = *self.from.get_or_insert(made);
            let done = made.saturating_sub(from);
            let now = (done, done + waiting, false);
            if seen && self.shown != Some(now) {
                self.shown = Some(now);
                overlay::show_at_top(progress(now.0, now.1, None));
            }
            return true;
        }

        // In-world live compilation: only trigger on real uncached compiles (never fast disk-cache loads),
        // and auto-hide cleanly once idle for HOLD_TICKS.
        let busy = if self.in_world {
            compiled_delta > 0
        } else {
            compiled_delta >= 2 || (compiled_delta >= 1 && (making > 0 || waiting > 0))
        };
        if busy {
            self.quiet_ticks = 0;
            if !self.in_world {
                self.from = Some(compiled.saturating_sub(compiled_delta));
                self.in_world = true;
            }
        } else if self.in_world {
            self.quiet_ticks = self.quiet_ticks.saturating_add(1);
            if self.quiet_ticks >= Self::HOLD_TICKS {
                self.from = None;
                self.in_world = false;
                self.quiet_ticks = 0;
                if self.shown.take().is_some() {
                    overlay::hide_top();
                }
                return false;
            }
        } else {
            self.from = None;
            if self.shown.take().is_some() {
                overlay::hide_top();
            }
            return false;
        }

        let from = *self.from.get_or_insert(compiled);
        let done = compiled.saturating_sub(from);
        let remaining = if standing > 0 || compiled_delta > 0 { making.saturating_add(waiting) } else { 0 };
        let total = done.saturating_add(remaining).max(done).max(1);
        let now = (done, total, true);
        if seen && self.shown != Some(now) {
            self.shown = Some(now);
            overlay::show_at_top(progress(
                now.0,
                now.1,
                Some("Compiling shaders live... may jitter on first run, smooth once cached"),
            ));
        }
        false
    }
}

/// How far it is (`crates/vcrr-gpu/src/pipeline/make.rs`, `progress_panel`).
fn progress(made: u64, of: u64, note: Option<&str>) -> Panel {
    const COLUMNS: u16 = 40;
    let count = format!("{made} / {of}");
    let filled = (made * u64::from(u16::MAX)).checked_div(of).unwrap_or(u64::from(u16::MAX)) as u16;
    let spans = vec![
        Span { column: 0, text: "Compiling pipelines".into(), tone: Tone::Text },
        Span { column: COLUMNS - count.len() as u16, text: count, tone: Tone::Value },
    ];
    let bar = Band::Meter { parts: vec![(filled, overlay::accent_rgb())], mark: None, thick: 4 };
    let mut rows = vec![Row { band: Band::Plain, spans }, Row { band: bar, spans: Vec::new() }];
    if let Some(msg) = note {
        rows.push(Row { band: Band::Plain, spans: vec![Span { column: 0, text: msg.into(), tone: Tone::Dim }] });
    }
    Panel { columns: COLUMNS, rows }
}

#[cfg(test)]
mod polling_tests {
    use super::advisor::Mode::{Always, Auto, Off};
    use super::*;

    #[test]
    fn hidden_panels_keep_only_the_advisors_samples() {
        let mut panels = VCRR::default();
        let now = Instant::now();
        assert!(panels.due(now, true, true, false, Off, false), "first picture");
        panels.last = Some(now);
        let next = now + VCRR::EVERY;
        assert!(!panels.due(now + Duration::from_secs(60), true, true, false, Off, false));
        assert!(!panels.due(next, true, true, false, Auto, false));
        assert!(panels.due(now + advisor::TICK, true, true, false, Auto, false));
        assert!(panels.due(next, true, true, false, Always, false));
        assert!(panels.due(next, true, true, true, Auto, false), "alert showing");
        assert!(panels.due(next, false, true, false, Off, false), "idle skip disabled");
    }

    #[test]
    fn startup_continues_through_the_last_banner_update() {
        let now = Instant::now();
        let mut panels = VCRR { last: Some(now), ..Default::default() };
        let next = now + VCRR::EVERY;
        assert!(panels.due(next, true, false, false, Off, false));
        assert!(panels.starts.look(0, 0, 100, 0, 0, false, false));
        assert!(panels.due(next, true, true, false, Off, false));
        assert!(!panels.starts.look(50, 0, 0, 0, 0, true, false));
        assert!(!panels.due(next, true, true, false, Off, false));
    }

    #[test]
    fn cached_disk_loads_do_not_trigger_in_world_banner() {
        let mut starts = Starts::default();
        // Prime baseline in-world: 0 compiled, 100 loaded from disk.
        assert!(!starts.look(100, 0, 0, 0, 0, true, false));
        assert!(!starts.active());
        // Heavy disk-cache streaming while driving (even if a draw stalls briefly waiting on disk):
        // made jumps +250, standing/making/waiting non-zero, compiled stays 0 -> must NEVER show banner.
        assert!(!starts.look(350, 4, 20, 0, 1, true, false));
        assert!(!starts.active(), "disk cache hits must never trigger the live compiling banner");
        // Real uncached compile burst (+3 compiled) triggers banner and auto-hides after HOLD_TICKS quiet ticks.
        assert!(!starts.look(353, 2, 5, 3, 1, true, false));
        assert!(starts.active());
        for _ in 0..(Starts::HOLD_TICKS - 1) {
            assert!(!starts.look(360, 1, 2, 3, 0, true, false));
            assert!(starts.active());
        }
        assert!(!starts.look(365, 0, 0, 3, 0, true, false));
        assert!(!starts.active(), "banner must auto-hide cleanly once uncached compiles settle");
    }

    #[test]
    fn opening_either_panel_bypasses_the_timer_even_with_the_other_open() {
        let now = Instant::now();
        let mut panels = VCRR { last: Some(now), ..Default::default() };
        assert!(panels.due(now, true, true, false, Off, true), "F9 opens before its first panel is painted");
        assert!(!panels.due(now, true, true, true, Off, false));
        panels.menu.open = true;
        assert!(panels.due(now, true, true, false, Off, true), "F10 opens");
        assert!(panels.due(now, true, true, true, Always, true), "F9 changes with F10 open");
        assert!(panels.due(now + VCRR::EVERY, true, true, false, Off, false));
        panels.menu.open = false;
        assert!(!panels.due(now + VCRR::EVERY, true, true, false, Off, false));
    }
}
