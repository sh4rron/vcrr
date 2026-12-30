//! Whether the processor holds the frame rate back, by what NVIDIA's driver reports of the frames ([`super::reflex`]).
//!
//! From VCRR's `crates/vcrr-gpu/src/reflex.rs` (GPL-3.0-or-later), whose rules and numbers these are. Its driver's sleep has nothing to give where the
//! processor is the limit, and costs frames all the same. How long threads wait for the card does not tell: the sleep keeps the line in front of the card
//! short, so nobody waits even with the card at its limit. How much of the time from frame to frame the card worked does.
use std::ffi::c_void;

/// `NV_LATENCY_RESULT_PARAMS_V1::FrameReport`: what the driver saw of one frame, by the number its markers carried.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Report {
    frame: u64,
    /// The input, and where simulation, submission, present, driver and queue began and ended.
    others: [u64; 11],
    began: u64,
    done: u64,
    /// From the one to the other without the gaps between.
    worked_us: u32,
    /// From the end of the frame before to this one's.
    took_us: u32,
    rest: [u64; 15],
}

const REPORTS: usize = 64;

/// `NV_LATENCY_RESULT_PARAMS_V1`: the newest frame that is done comes last, and all are zero until there are enough.
#[repr(C)]
pub(super) struct Results {
    pub(super) version: u32,
    reports: [Report; REPORTS],
    rest: [u64; 4],
}

pub(super) type Ask = unsafe extern "C" fn(*mut c_void, *mut Results) -> i32;

const NONE: Report = Report { frame: 0, others: [0; 11], began: 0, done: 0, worked_us: 0, took_us: 0, rest: [0; 15] };
const _: () = assert!(size_of::<Report>() == 240 && size_of::<Results>() == 8 + REPORTS * 240 + 32 && std::mem::offset_of!(Report, worked_us) == 112);

impl Report {
    fn timed(&self) -> bool {
        self.began != 0 && self.done > self.began && self.worked_us != 0
    }
}

/// Frames from one look at the reports to the next, all of which have to be good; and the most the share is a mean of.
const EACH: usize = 4;
const SHARED: usize = 16;
/// How far the newest report may be behind the last frame that was presented.
const LATE: u64 = 32;

/// How much of the time the card worked, in percent, and of which frame the newest report is. `None`: they do not say. Another program's markers (an
/// overlay's, with numbers above `issued`) may stand between ours; what it had the card do counts too. Frames up to `since` are of before the mode was
/// given; those above `presented` are still on their way.
fn busy(reports: &[Report; REPORTS], since: u64, presented: u64, issued: u64) -> Option<(u64, u64)> {
    let own: Vec<&Report> = reports.iter().filter(|r| r.frame > since && r.frame <= presented).collect();
    let foreign = || reports.iter().filter(|r| r.frame > issued);
    let mixed = foreign().next().is_some();
    let mut from = own.len().checked_sub(EACH)?;
    let timed = |r: &Report| r.timed() && (mixed || r.took_us != 0);
    // (With another's between them the time a frame took is counted from the other's end: here from our own.)
    let follows = |a: &Report, b: &Report| a.frame < b.frame && (!mixed || a.done < b.done);
    if !own[from..].iter().all(|r| timed(r)) || !own[from..].windows(2).all(|two| follows(two[0], two[1])) {
        return None;
    }
    while from > 0 && own.len() - from < SHARED + usize::from(mixed) && timed(own[from - 1]) && follows(own[from - 1], own[from]) {
        from -= 1;
    }
    let (first, last) = (own[from], own[own.len() - 1]);
    let counted = &own[from + usize::from(mixed)..];
    let time = if mixed { last.done - first.done } else { counted.iter().map(|r| u64::from(r.took_us)).sum() };
    let theirs = foreign().filter(|r| r.timed() && r.done > first.done && r.done <= last.done && !counted.iter().any(|own| own.done == r.done));
    let worked: u64 = counted.iter().copied().chain(theirs).map(|r| u64::from(r.worked_us)).sum();
    (presented - last.frame <= LATE).then(|| ((worked * 100 / time.max(1)).min(100), last.frame))
}

/// What a frame waited for, in microseconds.
#[derive(Clone, Copy, Default)]
pub(super) struct Load {
    /// Inside its present, which stands while the line is full.
    pub(super) present: u64,
    /// For its turn, where frames are held to a rate.
    pub(super) paced: u64,
}

/// Frames in a row that let a stretch without the sleep begin (longer than [`SHARED`]: one long frame lowers every share it is part of), and the most.
const CALM: u32 = 32;
const CALM_MOST: u32 = 128;
/// As many in a row with a busy card end it, which is the fourth look that shows one.
const BUSY: u32 = 3 * EACH as u32 + 1;
/// One that the card ends before so many frames doubles what the next one takes.
const SHORT: u32 = 240;
/// So many more calm frames than busy ones with the sleep halve it again.
const EASES: u32 = 128;
/// Below the first a stretch may begin, from the second on it ends: the card's share in percent, a mean present and a wait in microseconds.
const SHARE: [u64; 2] = [88, 96];
const PRESENT: [u64; 2] = [2_000, 5_000];
const WAIT: [u64; 2] = [500, 2_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keeps {
    Unknown,
    Card,
    Present,
    /// Says nothing of the card.
    Rate,
}

/// Tells the stretches in which the processor is the limit.
pub(super) struct Bound {
    presents: [u64; EACH],
    at: usize,
    calm: u32,
    need: u32,
    busy: u32,
    eased: u32,
    /// Frames of the stretch that lasts.
    without: Option<u32>,
}

impl Bound {
    const fn new() -> Bound {
        Bound { presents: [0; EACH], at: 0, calm: 0, need: CALM, busy: 0, eased: 0, without: None }
    }

    /// What speaks for the sleep. (While a stretch lasts a busy card has to last too, a wait has not.)
    fn keeps(&self, load: Load, share: Option<u64>) -> Option<Keeps> {
        let now = usize::from(self.without.is_some());
        let Some(share) = share else { return Some(Keeps::Unknown) };
        let present = self.presents.iter().sum::<u64>() / EACH as u64;
        let waits = if present >= PRESENT[now] { Some(Keeps::Present) } else { (load.paced >= WAIT[now]).then_some(Keeps::Rate) };
        if share < SHARE[now] || waits.is_none() && now == 1 && self.busy < BUSY { waits } else { Some(Keeps::Card) }
    }

    /// A frame was presented; `share`: how busy the card is, if that is known. Whether the processor is the limit from now on, where that changes.
    fn frame(&mut self, load: Load, share: Option<u64>) -> Option<bool> {
        self.presents[self.at] = load.present;
        self.at = (self.at + 1) % EACH;
        self.busy = if share.is_some_and(|s| s >= SHARE[1]) { self.busy.saturating_add(1) } else { 0 };
        let keeps = self.keeps(load, share);
        let Some(frames) = self.without else {
            self.calm = if keeps.is_none() { self.calm + 1 } else { 0 };
            match keeps {
                None => self.eased += 1,
                Some(Keeps::Card) => self.eased = self.eased.saturating_sub(1),
                Some(_) => {}
            }
            if self.eased >= EASES {
                (self.eased, self.need) = (0, (self.need / 2).max(CALM));
            }
            if self.calm < self.need {
                return None;
            }
            (self.calm, self.without) = (0, Some(0));
            return Some(true);
        };
        let Some(why) = keeps else {
            let frames = frames.saturating_add(1);
            self.without = Some(frames);
            if frames >= SHORT {
                self.need = CALM;
            }
            return None;
        };
        if why != Keeps::Rate && frames < SHORT {
            self.need = (self.need * 2).min(CALM_MOST);
        }
        (self.eased, self.without) = (0, None);
        Some(false)
    }
}

/// [`Bound`] with the reports it goes by, for as long as the driver is in one mode.
pub(super) struct Watch {
    /// Which one that is ([`super::reflex`] counts them).
    epoch: u64,
    since: u64,
    bound: Bound,
    /// The card's share, and of which frame the report was.
    share: Option<(u64, u64)>,
    next: usize,
    /// (Large for the stack of a thread.)
    results: Results,
    /// Looks at the reports, and those that said something, since the last line.
    looks: [u32; 2],
}

impl Watch {
    pub(super) const fn new() -> Watch {
        let results = Results { version: 0, reports: [NONE; REPORTS], rest: [0; 4] };
        Watch { epoch: 0, since: 0, bound: Bound::new(), share: None, next: 0, results, looks: [0; 2] }
    }

    /// Frame `presented` was presented, `issued` is the last number given. `epoch`: of the mode, which began behind the number `since`. Whether the processor
    /// is the limit from now on, where that changes. `ask`: the driver, which says 0 when it has written them.
    pub(super) fn frame(&mut self, load: Load, [epoch, since]: [u64; 2], [presented, issued]: [u64; 2], ask: impl FnOnce(&mut Results) -> i32) -> Option<bool> {
        if self.epoch != epoch {
            (self.epoch, self.since, self.bound, self.share, self.next) = (epoch, since, Bound::new(), None, 0);
        }
        if self.next == 0 {
            self.next = EACH;
            self.look(presented, issued, ask);
        }
        self.next -= 1;
        // (An old one says nothing any more, also between two looks.)
        let share = self.share.filter(|s| presented.wrapping_sub(s.1) <= LATE).map(|s| s.0);
        self.bound.frame(load, share)
    }

    fn look(&mut self, presented: u64, issued: u64, ask: impl FnOnce(&mut Results) -> i32) {
        self.results.reports.fill(NONE);
        self.looks[0] += 1;
        let read = (ask(&mut self.results) == 0).then(|| busy(&self.results.reports, self.since, presented, issued.max(presented))).flatten();
        // A stretch only begins with reports that go on; one that lasts may outlast a look without a new one.
        let goes_on = read.is_some_and(|(_, newest)| self.share.is_none_or(|s| newest > s.1) || self.bound.without.is_some());
        self.share = read.filter(|_| goes_on);
        self.looks[1] += u32::from(self.share.is_some());
    }

    /// What it goes by, and how many looks said something since the last call.
    pub(super) fn line(&mut self) -> String {
        let [looks, good] = std::mem::take(&mut self.looks);
        let share = self.share.map_or("nobody knows how much of the time".into(), |s| format!("{} % of the time", s.0));
        format!("the card works {share} ({good} of {looks} looks at the driver's reports said so); the processor is {}the limit", if self.bound.without.is_some() { "" } else { "not " })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Load = Load { present: 400, paced: 0 };

    /// Reports up to frame `newest`, each `worked` of 25,000 microseconds.
    fn reports(newest: u64, worked: u32) -> [Report; REPORTS] {
        std::array::from_fn(|i| {
            let frame = newest + 1 + i as u64 - REPORTS as u64;
            let done = 1_000_000 + frame * 25_000;
            Report { frame, began: done - 24_500, done, worked_us: worked, took_us: 25_000, ..NONE }
        })
    }

    fn until(b: &mut Bound, load: Load, share: u64, most: u32) -> Option<(u32, bool)> {
        (1..=most).find_map(|n| b.frame(load, Some(share)).map(|to| (n, to)))
    }

    #[test]
    fn the_share_is_what_the_card_worked_of_the_time() {
        assert_eq!(busy(&reports(200, 8_750), 0, 203, 203), Some((35, 200)));
        assert_eq!(busy(&reports(200, 40_000), 0, 200, 200), Some((100, 200)));
        // Too few of this mode; too old; one without its times; out of order.
        assert_eq!((busy(&reports(200, 5_000), 197, 200, 200), busy(&reports(200, 5_000), 0, 233, 233)), (None, None));
        let mut bad = reports(200, 5_000);
        bad[REPORTS - 2].began = 0;
        assert_eq!(busy(&bad, 0, 200, 200), None);
        let mut bad = reports(200, 5_000);
        bad[REPORTS - 2].frame = 200;
        assert_eq!(busy(&bad, 0, 200, 200), None);
        // Before a bad one nothing counts.
        let mut jitter = reports(200, 5_000);
        jitter[REPORTS - EACH..].iter_mut().for_each(|r| r.worked_us = 25_000);
        assert_eq!(busy(&jitter, 0, 200, 200), Some((40, 200)));
        jitter[REPORTS - EACH - 1].took_us = 0;
        assert_eq!(busy(&jitter, 0, 200, 200), Some((100, 200)));
        // Those on their way are neither done nor another's.
        assert_eq!(busy(&reports(202, 5_000), 0, 200, 202), Some((20, 200)));
    }

    #[test]
    fn an_overlay_between_our_frames_counts_as_work_and_nothing_else() {
        let own = reports(200, 5_000);
        let mut mixed = [NONE; REPORTS];
        for (i, two) in mixed.chunks_exact_mut(2).rev().enumerate() {
            two[0] = Report { frame: 0x5254_5353_0000_0000 + (REPORTS - i) as u64, ..NONE };
            two[1] = Report { took_us: 1, ..own[REPORTS - 1 - i] };
        }
        assert_eq!(busy(&mixed, 0, 203, 203), Some((20, 200)));
        for two in mixed.chunks_exact_mut(2) {
            let done = two[1].done - 5_000;
            two[0] = Report { began: done - 18_000, done, worked_us: 18_000, ..two[0] };
        }
        assert_eq!(busy(&mixed, 196, 200, 200), Some((92, 200)));
        // The same end twice is one piece of work.
        for two in mixed.chunks_exact_mut(2) {
            two[0] = Report { frame: two[0].frame, ..two[1] };
        }
        assert_eq!(busy(&mixed, 0, 200, 200), Some((20, 200)));
    }

    #[test]
    fn the_sleep_goes_where_the_processor_is_the_limit_and_comes_back() {
        let mut b = Bound::new();
        assert_eq!(until(&mut b, FREE, 97, 2000), None);
        assert_eq!(until(&mut b, FREE, 50, 40), Some((CALM, true)));
        // A busy card for a moment, and one for longer.
        assert_eq!(until(&mut b, FREE, 100, BUSY - 1), None);
        assert_eq!(until(&mut b, FREE, 50, 10), None);
        assert_eq!(until(&mut b, FREE, 100, 100), Some((BUSY, false)));
        // It was a short stretch: the next takes twice as long.
        assert_eq!(until(&mut b, FREE, 50, 200), Some((2 * CALM, true)));
        assert_eq!(b.frame(FREE, None), Some(false), "nobody knows");
        // Presents that stand, or frames held to a rate.
        assert_eq!(until(&mut Bound::new(), Load { present: 3_000, paced: 0 }, 50, 1000), None);
        assert_eq!(until(&mut Bound::new(), Load { present: 0, paced: 600 }, 50, 1000), None);
        let mut b = Bound::new();
        assert_eq!((until(&mut b, FREE, 50, 40), b.frame(Load { present: 0, paced: 2_000 }, Some(50))), (Some((CALM, true)), Some(false)));
        assert_eq!(until(&mut b, FREE, 50, 40), Some((CALM, true)), "that said nothing of the card");
    }

    #[test]
    fn reports_that_stand_still_say_nothing() {
        let mut w = Watch::new();
        let present = |w: &mut Watch, epoch, n: u64, newest| {
            w.frame(FREE, [epoch, 0], [n, n], |r| {
                r.reports = reports(newest, 5_000);
                0
            })
        };
        let begins: Vec<u64> = (201..=240).filter(|&n| present(&mut w, 1, n, n - 1) == Some(true)).collect();
        assert_eq!(begins, [232]);
        // The newest stays the same: once it is too old the sleep is back.
        let ends: Vec<u64> = (241..=300).filter(|&n| present(&mut w, 1, n, 239) == Some(false)).collect();
        assert_eq!(ends, [239 + LATE + 1]);
        assert_eq!((301..=400).filter_map(|n| present(&mut w, 1, n, 239)).count(), 0);
        // Another mode begins with nothing, and a driver that refuses says nothing.
        let mut w = Watch::new();
        assert_eq!((1..=200).filter_map(|n| w.frame(FREE, [2, 0], [n, n], |_| -1)).count(), 0);
        assert!(w.line().contains("0 of 50"), "{}", w.line());
    }
}
