//! Graphics preparation's progress, read from the log of the preload run (`VCRR_PRELOAD=1`):
//! the device made, the pipelines of earlier runs queued (`... are queued listed=N`), all of
//! them made (`every queued one is made`), the blobs written (`preload done, leaving`). While it
//! makes them its frame report says every few seconds how many are left (`(N being made)`): the
//! share is what is made of the most seen waiting. Until the first report it moves by time
//! against the last preparation's length when there was one, and is open-ended otherwise.

use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Progress {
    /// "starting", "loading", "building", "saving", "done".
    pub phase: &'static str,
    /// 0..=1 over the whole preparation; `None` while it cannot be told.
    pub fraction: Option<f64>,
    /// The pipelines queued, once known.
    pub pipelines: Option<u64>,
    /// How many of them are still to be made, once a frame report said it.
    pub left: Option<u64>,
    pub elapsed_s: u64,
}

pub struct Tracker {
    phase: &'static str,
    pipelines: Option<u64>,
    left: Option<u64>,
    /// How many the list of earlier runs named.
    listed: Option<u64>,
    /// The largest share shown: the title queues more while the run goes on, the bar never goes back.
    share: f64,
    started: Instant,
    building_since: Option<Instant>,
    /// How long the last preparation took (seconds), for the estimate.
    last: Option<u64>,
}

impl Tracker {
    pub fn new(last_seconds: Option<u64>) -> Tracker {
        Tracker { phase: "starting", pipelines: None, left: None, listed: None, share: 0.0, started: Instant::now(), building_since: None, last: last_seconds.filter(|&s| s >= 10) }
    }

    /// Takes one printed line; true when it changed the progress.
    pub fn line(&mut self, line: &str) -> bool {
        if self.phase == "building" && let Some(left) = being_made(line) {
            let most = self.pipelines.unwrap_or(0).max(left);
            self.pipelines = Some(most);
            self.left = Some(left);
            self.share = self.share.max((most - left) as f64 / most.max(1) as f64);
            return true;
        }
        let rank = |p: &str| ["starting", "loading", "building", "saving", "done"].iter().position(|x| *x == p).unwrap_or(0);
        let (phase, count) = if line.contains("pipelines: preload done, leaving") {
            ("done", None)
        } else if line.contains("pipelines: every queued one is made") {
            ("saving", None)
        } else if line.contains("pipelines: those of the title's creations in earlier runs are queued") {
            ("building", field(line, "listed="))
        } else if line.contains("host device: selected") || line.contains("device: D3D12.X device made") {
            ("loading", None)
        } else {
            return false;
        };
        if rank(phase) < rank(self.phase) {
            return false;
        }
        if phase == "building" && self.building_since.is_none() {
            self.building_since = Some(Instant::now());
        }
        self.phase = phase;
        self.listed = self.listed.or(count);
        self.pipelines = count.or(self.pipelines);
        true
    }

    pub fn progress(&self) -> Progress {
        let fraction = match self.phase {
            "starting" => Some(0.0),
            "loading" => Some(0.04),
            "building" if self.left.is_some() => Some(0.08 + 0.84 * self.share),
            "building" => self.last.map(|last| {
                let t = self.building_since.map_or(Duration::ZERO, |b| b.elapsed()).as_secs_f64();
                0.08 + 0.84 * (t / last as f64).min(0.98)
            }),
            "saving" => Some(0.94),
            _ => Some(1.0),
        };
        Progress { phase: self.phase, fraction, pipelines: self.pipelines, left: self.left, elapsed_s: self.started.elapsed().as_secs() }
    }

    pub fn done(&self) -> bool {
        self.phase == "done"
    }

    /// Whether no earlier run named its pipelines: the title creates its second batch only when
    /// its world loads, so the first loading screen makes those.
    pub fn first(&self) -> bool {
        self.listed == Some(0)
    }

    pub fn elapsed_s(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
}

/// The pipelines a frame report says are still being made (`... without a host pipeline (3593
/// being made), ...` -> 3593).
fn being_made(line: &str) -> Option<u64> {
    let before = &line[..line.find(" being made)")?];
    before[before.rfind('(')? + 1..].parse().ok()
}

/// The number after `name` (`listed=83808 ...` -> 83808).
fn field(line: &str, name: &str) -> Option<u64> {
    let rest = &line[line.find(name)? + name.len()..];
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUEUED: &str = "2026-12-13T05:32:48.074031Z  INFO vcrr_gpu::pipeline::make: pipelines: those of the title's creations in earlier runs are queued listed=83808 queued=83808 quad_mask_variants=658 without_a_stored_shader=0 ms=1627";

    #[test]
    fn walks_through_the_phases() {
        let mut t = Tracker::new(None);
        assert!(!t.line("INFO vcrr_gpu::frame: frame interval: asked by the title interval=16.667ms"));
        assert_eq!(t.progress().phase, "starting");
        assert!(t.line("INFO vcrr_gpu::host: host device: selected high-performance adapter adapter=X vendor=0x10de vram_mb=7956"));
        assert!(t.line(QUEUED));
        let p = t.progress();
        assert_eq!((p.phase, p.pipelines, p.fraction), ("building", Some(83808), None));
        assert!(t.line("INFO vcrr_gpu::pipeline::make: pipelines: every queued one is made, the title gets its input made=84466"));
        // An earlier phase's line after a later one changes nothing.
        assert!(!t.line(QUEUED));
        assert!(t.line("INFO vcrr_gpu::pipeline::make: pipelines: preload done, leaving made=84466 blobs_not_written=0"));
        assert!(t.done());
        assert!(!t.first(), "earlier runs named the whole set");
        assert_eq!(t.progress().fraction, Some(1.0));
    }

    /// A first preparation lists nothing from earlier runs: the counts of the frame reports give
    /// the share, and it never goes back when the title queues more.
    #[test]
    fn the_frame_reports_count_a_first_preparation() {
        let report = |left: u64| {
            format!("INFO vcrr_gpu::host: 123.0 fps, 8.1 ms/frame (0.2 ms preparing: copies 0.0 ms 0.0 MB), 11 draws/frame; dropped per frame: 0 without a host pipeline ({left} being made), 0 indirect executions; the card's busy share unknown (no card clock)")
        };
        let mut t = Tracker::new(Some(240));
        assert!(!t.line(&report(5)), "counts only once the queue is known");
        assert!(t.line(&QUEUED.replace("83808", "0")));
        assert!(t.first(), "the first loading screen makes the second batch");
        assert!(t.line(&report(2000)));
        assert!(t.line(&report(1000)));
        let p = t.progress();
        assert_eq!((p.pipelines, p.left), (Some(2000), Some(1000)));
        assert!((p.fraction.unwrap() - 0.5).abs() < 1e-9);
        assert!(t.line(&report(4000)));
        let p = t.progress();
        assert_eq!((p.pipelines, p.left), (Some(4000), Some(4000)));
        assert!((p.fraction.unwrap() - 0.5).abs() < 1e-9);
        assert!(t.line(&report(0)));
        assert!((t.progress().fraction.unwrap() - 0.92).abs() < 1e-9);
    }

    #[test]
    fn an_estimate_only_from_a_last_preparation() {
        let mut t = Tracker::new(Some(240));
        t.line(QUEUED);
        let f = t.progress().fraction.unwrap();
        assert!((0.08..0.1).contains(&f));
        assert_eq!(field("listed=12 queued=3", "queued="), Some(3));
    }
}
