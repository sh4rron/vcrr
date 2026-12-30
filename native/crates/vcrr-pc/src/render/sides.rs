//! Two ways of doing one thing, taken in turns in one run: `VCRR_PC_RENDER_SIDES=<name>[+<name>..][,<frames>]`.
//!
//! What a change is worth is less than what one start of the game differs from the next. So the way it was before and the way it is now take turns
//! while nothing else changes, some seconds each, and the log has what a frame took on either side. For measuring alone: where nobody asks for it, it
//! costs a look at a word.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// So many frames a turn takes, and so many at its beginning do not count: those on their way were recorded before.
const FRAMES: u32 = 200;
const SETTLES: u32 = 30;
/// The log has a line after so many pairs of turns.
const SAYS: usize = 3;
/// A frame that took so many times what is usual is somebody else's doing.
const ODD: u32 = 3;
/// Where the turns before and behind one differ by more than this part, the scene changed.
const CHANGED: f64 = 0.08;

struct Asked {
    names: Vec<String>,
    frames: u32,
}

fn asked() -> Option<&'static Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    ASKED.get_or_init(|| std::env::var("VCRR_PC_RENDER_SIDES").ok().and_then(|v| read(&v))).as_ref()
}

fn read(said: &str) -> Option<Asked> {
    let (names, frames) = said.split_once(',').unwrap_or((said, ""));
    let names: Vec<_> = names.split('+').map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect();
    let frames = frames.trim().parse().unwrap_or(FRAMES).max(2 * SETTLES);
    (!names.is_empty()).then_some(Asked { names, frames })
}

/// It is the turn of the way things were before.
static BEFORE: AtomicBool = AtomicBool::new(false);

/// Whether what has this name is to be done the way it was before.
#[inline]
pub(super) fn before(name: &str) -> bool {
    BEFORE.load(Relaxed) && asked().is_some_and(|a| a.names.iter().any(|n| n == name))
}

#[derive(Default)]
struct Sides {
    n: u32,
    sum: Duration,
    counted: u32,
    /// What a frame took on average in each turn (milliseconds), now and before, in pairs.
    turns: [Vec<f64>; 2],
    said: usize,
}

impl Sides {
    /// A frame took so long, and usually they take so long; whose turn is it next, and what there is to say.
    fn one(&mut self, took: Duration, usual: Duration, before: bool, frames: u32) -> (bool, Option<String>) {
        self.n += 1;
        if self.n > SETTLES && took <= usual * ODD {
            self.sum += took;
            self.counted += 1;
        }
        if self.n < frames {
            return (before, None);
        }
        self.turns[usize::from(before)].push(self.sum.as_secs_f64() * 1e3 / f64::from(self.counted.max(1)));
        (self.n, self.sum, self.counted) = (0, Duration::ZERO, 0);
        // (One of the old way counts once the new one's behind it is over as well.)
        let pairs = self.turns[0].len().saturating_sub(1).min(self.turns[1].len());
        let says = pairs >= self.said + SAYS;
        if says {
            self.said = pairs;
        }
        (!before, if says { self.line(pairs) } else { None })
    }

    /// (Each turn is held against the mean of those before and behind it: a scene that gets heavier takes both along.)
    fn line(&self, pairs: usize) -> Option<String> {
        let [now, was] = &self.turns;
        let same: Vec<_> = (0..pairs).filter(|&i| (now[i] - now[i + 1]).abs() < CHANGED * now[i]).collect();
        let gains: Vec<f64> = same.iter().map(|&i| was[i] - (now[i] + now[i + 1]) / 2.0).collect();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let gain = mean(&gains);
        let n = same.len();
        let spread = (gains.iter().map(|g| (g - gain).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64 / n.max(1) as f64).sqrt();
        let old = mean(&same.iter().map(|&i| was[i]).collect::<Vec<_>>());
        Some(format!("a frame takes {:.3} ms, before {old:.3}: {gain:+.3} ms saved, give or take {spread:.3}, in {n} pairs of turns ({} more while the scene changed)", old - gain, pairs - n))
    }
}

/// The window has shown a frame of the engine's that took so long.
pub(super) fn shown(took: Duration, usual: Duration) {
    static SIDES: Mutex<Option<Sides>> = Mutex::new(None);
    let Some(asked) = asked() else { return };
    let mut sides = SIDES.lock().unwrap_or_else(|e| e.into_inner());
    let (before, says) = sides.get_or_insert_default().one(took, usual, BEFORE.load(Relaxed), asked.frames);
    BEFORE.store(before, Relaxed);
    if let Some(says) = says {
        tracing::info!("PC renderer: in turns, {}: {says}", asked.names.join("+"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drift_and_a_long_frame_do_not_count_as_a_gain() {
        let a = read("depth + rows, 100").unwrap();
        assert_eq!((a.names, a.frames), (vec!["depth".to_owned(), "rows".to_owned()], 100));
        assert!(read(" ,5").is_none());
        let (mut s, mut before, mut said) = (Sides::default(), false, Vec::new());
        // (While it was loading, frames were short: that is no gain of anybody's.)
        for _ in 0..100 {
            before = s.one(Duration::from_millis(1), Duration::from_millis(1), before, 100).0;
        }
        assert!(before);
        (before, s.turns[0][0]) = (false, 1.0);
        s.turns[1].push(1.0);
        for frame in 0..100 * 25 {
            // (It gets heavier all the time; the old way takes 200 us more; the first frames of a turn are still the other's.)
            let old = if frame % 100 < 5 { !before } else { before };
            let mut took = Duration::from_micros(20_000 + frame / 5 + if old { 200 } else { 0 });
            if frame % 700 == 650 {
                took *= 10;
            }
            let line;
            (before, line) = s.one(took, Duration::from_micros(20_300), before, 100);
            said.extend(line);
        }
        assert_eq!(said.len(), 4);
        assert!(said[3].contains("+0.200 ms saved") && said[3].contains("in 11 pairs") && said[3].contains("(1 more"), "{said:?}");
    }
}
