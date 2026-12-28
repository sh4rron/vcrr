//! The performance panel, in a corner of the output: the title's frame rate and frame time over
//! the last second (with the rate frame generation presents at, while it runs, in brackets after
//! the title's) and a graph of the last frames' times, the same pair for the slowest hundredth and
//! thousandth of the last minute's frames and for its longest frame, how busy the card is and what
//! a frame copies, the process's and the card's memory (the card's as use / the limit of the kept
//! textures / budget), what of the card's memory each of the layer's pools holds
//! (`crate::hostmem`), and the host pipelines made and being made. F9 (`vcrr_hle`'s gameinput)
//! goes through its sizes: small (one line painted by [`super::painted`]: the rate, the frame time
//! and the 1 % low), medium (this panel, as text) and off. Shown from the start with
//! `VCRR_PERF_OVERLAY` (`mini`, or `1` or `medium`). The settings menu, in the middle, shows
//! beside it.
//!
//! Hidden, a present reads one atomic here (and, at most every 50 ms, F9: [`poll_key`]). Shown, each of the title's frames at the host's present
//! notes its time ([`frame`]), and four times a second the panel is made anew from counts kept
//! elsewhere: atomics, the frame line's per-second figures ([`second`]) and the system's memory
//! queries; no lock of the submission path is taken.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The panel's size: off, small or medium.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Small = 1,
    Medium = 2,
}

impl Size {
    pub fn from_setting(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "0" | "off" => Self::Off,
            "mini" | "small" => Self::Small,
            _ => Self::Medium,
        }
    }

    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Small,
            2 => Size::Medium,
            _ => Size::Off,
        }
    }
}

/// Presses of F9 so far (the size is this modulo 3, [`Size::of`]), with the environment's start
/// size; [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = Size::from_setting(&std::env::var("VCRR_PERF_OVERLAY").unwrap_or_default());
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The panel's size now.
pub fn size() -> Size {
    Size::of(toggles())
}

/// Whether F9 is held, as last seen.
static HELD: AtomicBool = AtomicBool::new(false);
static CLASSIC_PINNED: AtomicBool = AtomicBool::new(false);

#[inline(never)]
pub fn toggle_classic_pinned() {
    if bench() || super::ingame::bench() {
        return;
    }
    let pinned = !CLASSIC_PINNED.fetch_xor(true, Ordering::AcqRel);
    super::ingame::hide_hud(pinned);
    set_size(if pinned { Size::Medium } else { Size::Off });
}

/// F9 seen held or not (by the title's input or by [`poll_key`]): a press shows the next size.
#[inline(never)]
pub fn key(held: bool, shift: bool) {
    if HELD.swap(held, Ordering::AcqRel) == held || !held || bench() || super::ingame::bench() {
        return;
    }
    if shift {
        toggle_classic_pinned();
        return;
    }
    if classic_pinned() {
        toggle_classic_pinned();
    }
    if !super::ingame::cycle_hud() {
        toggle();
    }
}

fn bench() -> bool {
    static BENCH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BENCH.get_or_init(|| super::ingame::bench_mode(std::env::vars()))
}

/// F9 read while the game's window has the focus, at most every [`POLL_EVERY_MS`]: the title does not
/// poll its input at every moment (at the start, while it loads), and a press then was lost. (A
/// press is held for longer than that, and the queries are system calls: not made at each present.)
fn poll_key() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
    let last = LAST.load(Ordering::Relaxed);
    if last != 0 && now - last < POLL_EVERY_MS {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0u32;
    // SAFETY: plain queries of the foreground window and the key's state.
    let ours = unsafe {
        let window = foreground_for_legacy_poll();
        !window.is_invalid() && GetWindowThreadProcessId(window, Some(&mut pid)) != 0 && pid == std::process::id()
    };
    if ours {
        // SAFETY: as above.
        let down = |vk| unsafe { GetAsyncKeyState(vk) < 0 };
        let held = down(0x78);
        key(held, held && [0x10, 0xA0, 0xA1].into_iter().any(down));
    }
}

#[inline(never)]
fn foreground_for_legacy_poll() -> windows::Win32::Foundation::HWND {
    if bench() {
        windows::Win32::Foundation::HWND::default()
    } else {
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }
    }
}

static YIELDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn classic_pinned() -> bool {
    CLASSIC_PINNED.load(Ordering::Acquire)
}

pub(super) fn ingame_owns_corner() -> bool {
    super::ingame::usable() && !classic_pinned()
}

fn yields_to_ingame() -> bool {
    let ingame_usable = ingame_owns_corner();
    if YIELDED.swap(ingame_usable, Ordering::AcqRel) != ingame_usable && ingame_usable {
        let _sampler = sampler::lock();
        super::painted::sized(Size::Off);
        super::hide_corner();
    }
    ingame_usable
}

/// The time between two readings of F9 by [`poll_key`].
const POLL_EVERY_MS: u64 = 50;

/// The next size: small, medium, off, and small again.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let _sampler = sampler::lock();
    let now = Size::of(TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1));
    if now == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(now);
}

/// Shows the panel at `size` from now on (the settings menu): as F9 would after enough presses.
pub fn set_size(size: Size) {
    if bench() {
        return;
    }
    let t = toggles();
    let _sampler = sampler::lock();
    let ahead = (size as u32 + 3 - t % 3) % 3;
    TOGGLES.store(t + ahead, Ordering::Release);
    if size == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(size);
}

/// Sessions of the panel so far: one more each time it shows after being off, so that its history
/// starts anew then but not from size to size.
fn session(t: u32) -> u32 {
    // Each round of three presses is one session; the start size counts as the first round's.
    t / 3
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's (one added to each), and whether Streamline presents the generated frames (our presents
/// then count only the title's).
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    if crate::xefg::presents() {
        let shown = crate::xefg::shown_each();
        return if shown > 1 { (shown, "XeSS", false, true) } else { (0, "", false, true) };
    }
    if crate::dlssfg::running() == Some(crate::dlssfg::Generator::Slproxy) {
        let shown = crate::slproxy::shown_each();
        return if shown > 1 { (shown, "Slproxy", false, true) } else { (0, "", false, true) };
    }
    if crate::slfg::live() {
        let n = crate::slfg::shown_per_frame();
        return if n > 1 { (n, "DLSS", false, true) } else { (0, "", false, true) };
    }
    match crate::dlssfg::running() {
        Some(g) => (
            crate::dlssfg::generated_each() + 1,
            g.name(),
            matches!(g, crate::dlssfg::Generator::Fsr | crate::dlssfg::Generator::Ditto),
            false,
        ),
        None => (0, "", false, false),
    }
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent (NaN too while it is not
/// known), and the megabytes of title memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
#[inline(never)]
pub(crate) fn second(busy_percent: Option<f64>, copied_mb: f64) {
    BUSY.store(
        (busy_percent.unwrap_or(f64::NAN) as f32).to_bits(),
        Ordering::Relaxed,
    );
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
}

pub(crate) fn busy_share() -> Option<f32> {
    let percent = f32::from_bits(BUSY.load(Ordering::Relaxed));
    percent.is_finite().then(|| (percent / 100.0).clamp(0.0, 1.0))
}

#[inline(never)]
pub(crate) fn frame() {
    poll_key();
    if bench() || !yields_to_ingame() {
        sampler::frame();
    }
}

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. Both F9
/// panels use the mean duration of the slowest fraction of title frames.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([tail.iter().sum::<f32>() / one as f32, tail[..tenth].iter().sum::<f32>() / tenth as f32, tail[0]])
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, session, toggles};

    const GRAPH_FRAMES: usize = 96;
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// The samples of the presents' count the presented rate is over (the
    /// last second's, at [`REFRESH`]).
    const PRESENT_SAMPLES: usize = 5;

    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`session`] it was started in: shown again, it starts anew.
        session: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first.
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The presents' count at the last refreshes, oldest first.
        presents: VecDeque<(Instant, u64)>,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    #[inline(never)]
    pub(crate) fn frame() {
        let size = Size::of(toggles());
        if size == Size::Off {
            return;
        }
        if size == Size::Small {
            // (The small panel is painted: its record is `painted`'s.)
            super::super::painted::frame(PRESENTS.load(Ordering::Relaxed));
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if Size::of(t) != Size::Medium {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.session != session(t)) {
            *held = Some(Sampler {
                session: session(t),
                last: now,
                times: VecDeque::with_capacity(GRAPH_FRAMES + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            while s.times.len() > GRAPH_FRAMES {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        let snap = s.detail_snapshot();
        super::super::painted::show_detail(snap);
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    /// A size as the pools' rows give it: GB with a decimal from 1 GB on,
    /// else MB.
    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    /// A pool's colour, distinct from the others' on the panel's dark
    /// ground.
    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    /// A pool with less than this on the card has no row of its own.
    const ROW_LEAST: u64 = 64 << 20;

    impl Sampler {
        #[inline(never)]
        fn detail_snapshot(&self) -> super::super::painted::detail::DetailSnapshot {
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let (each, fg_name, _, streamline) = super::generation();
            let fg_fps = if streamline {
                (each > 1 && n > 0).then(|| (n as f32 * 1000.0 / sum) * each as f32)
            } else {
                match (self.presents.front(), self.presents.back()) {
                    (Some(&(t0, c0)), Some(&(t1, c1))) if each > 0 && t1 > t0 => {
                        Some(((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64()) as f32)
                    }
                    _ => None,
                }
            };
            let fps = (n > 0 && sum > 0.0).then(|| n as f32 * 1000.0 / sum);
            let frame_ms = (n > 0).then(|| sum / n as f32);
            let lows = super::frame_lows(self.minute.iter().copied());
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            let gpu_busy = (!busy.is_nan()).then_some(busy);
            let copied_mb = (!copied.is_nan()).then_some(copied);
            let commit_gb = gb(crate::host::private_bytes());
            let (vram, pools) = match crate::host::host().and_then(|h| h.video_memory_groups()) {
                Some(g) => {
                    let budget = g[0][0];
                    let used = g[0][1];
                    let target = crate::cardmem::figures().map_or(budget, |f| f.target());
                    let a = crate::hostmem::now();
                    let mut parts: Vec<(&str, u64, [u8; 3])> = a
                        .largest(Place::Card)
                        .into_iter()
                        .map(|(p, bytes)| (p.name(), bytes, colour(p)))
                        .collect();
                    parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
                    let top_pools = parts
                        .into_iter()
                        .filter(|&(_, b, _)| b >= ROW_LEAST)
                        .take(4)
                        .map(|(name, b, col)| (name.to_owned(), size(b), col))
                        .collect();
                    (Some((gb(used), gb(target), gb(budget))), top_pools)
                }
                None => (None, Vec::new()),
            };
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            let compiling = (waiting > 0).then(|| (making, waiting.saturating_sub(making)));
            let upscaler = match crate::dlss::effective_upscaler() {
                crate::dlss::DLSS => "DLSS",
                crate::dlss::DLSS_RR => "DLSS RR",
                crate::dlss::FSR => "FSR",
                crate::dlss::XESS => "XeSS",
                _ => "Native",
            };
            super::super::painted::detail::DetailSnapshot {
                fps,
                frame_ms,
                fg_fps,
                fg_factor: each,
                fg_name,
                upscaler,
                framewarp: crate::framewarp::status(),
                times: self.times.iter().copied().collect(),
                lows,
                gpu_busy,
                copied_mb,
                commit_gb,
                vram,
                pools,
                pipelines: made + loaded,
                compiling,
            }
        }
    }
}
