//! `VCRR_CAPTURE=<folder>`: pictures of the window for comparisons between builds (`docs/visual-regression.md`), as `frame-<n>.png` of half the size
//! (`VCRR_CAPTURE_FULLRES=1`: of the whole). Those of the frames whose number is a power of two; those `VCRR_CAPTURE_FRAMES` lists, with commas; and
//! when a file `now` appears in the folder, the one two frames later and, with one number in that list, so many in a row. With `VCRR_CAPTURE_WORLD` also
//! each 16th before the first frame of 500 draws, and from that on each eighth (`VCRR_CAPTURE_WORLD_EVERY`) and the 2nd, 6th, 30th and 80th.
//!
//! From VCRR's `crates/vcrr-gpu/src/capture.rs` (GPL-3.0-or-later). What it dumps besides is of its own translation, and in no build a player gets.
//! `VCRR_CAPTURE_SCENE` has nothing to do here: that reads the engine's picture because Windows says nothing of a covered window's, and here the
//! window's buffer is read before it is presented.
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use super::{frames, pictures};

/// A frame with so many draws is one of the world.
const WORLD: u64 = 500;

#[derive(Debug, Default)]
struct Captures {
    list: Vec<u64>,
    /// Frames in a row for one `now`.
    row: u64,
    /// With the world's, each so many.
    every: Option<u64>,
    /// The first frame of those asked for with `now`, and the first of the world.
    now: Option<u64>,
    world: Option<u64>,
}

impl Captures {
    fn new(list: &str, world: bool, every: &str) -> Captures {
        let list: Vec<u64> = list.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        let row = if let [one] = list[..] { one.max(1) } else { 1 };
        let every = world.then(|| every.trim().parse().ok().filter(|&n| n != 0).unwrap_or(8));
        Captures { list, row, every, now: None, world: None }
    }

    /// Whether frame `n` is one of them, with so many draws. `asked`: `now` has just appeared.
    fn wants(&mut self, n: u64, draws: u64, asked: bool) -> bool {
        if asked {
            self.now = Some(n + 2);
        }
        if draws >= WORLD && self.every.is_some() && self.world.is_none() {
            tracing::info!("capture: frame {n} is the world's first, with {draws} draws");
            self.world = Some(n);
        }
        let world = match (self.every, self.world) {
            (None, _) => false,
            (Some(_), None) => n.is_multiple_of(16),
            (Some(every), Some(first)) => n > first && ((n - first).is_multiple_of(every) || [2, 6, 30, 80].contains(&(n - first))),
        };
        let row = self.now.is_some_and(|first| n >= first && n - first < self.row);
        n.is_power_of_two() || self.list.contains(&n) || row || world
    }
}

/// Frame `n` is about to be shown: if it is one of them, [`pictures`] is told to keep it. (Asked twice of a frame, it does so once.)
pub(super) fn look(n: u64) {
    struct Now {
        folder: PathBuf,
        whole: bool,
        captures: Captures,
        last: u64,
        drawn: u64,
    }
    static NOW: OnceLock<Option<Mutex<Now>>> = OnceLock::new();
    let now = NOW.get_or_init(|| {
        let of = |name| std::env::var(name).unwrap_or_default();
        let folder = PathBuf::from(std::env::var_os("VCRR_CAPTURE").filter(|f| !f.is_empty())?);
        if let Err(why) = std::fs::create_dir_all(&folder) {
            tracing::warn!("VCRR_CAPTURE: {} cannot be made: {why}", folder.display());
            return None;
        }
        let captures = Captures::new(&of("VCRR_CAPTURE_FRAMES"), std::env::var_os("VCRR_CAPTURE_WORLD").is_some(), &of("VCRR_CAPTURE_WORLD_EVERY"));
        let whole = !matches!(of("VCRR_CAPTURE_FULLRES").as_str(), "" | "0");
        tracing::info!("capture: pictures of the window go to {}", folder.display());
        Some(Mutex::new(Now { folder, whole, captures, last: u64::MAX, drawn: 0 }))
    });
    let Some(now) = now else { return };
    let mut now = now.lock().unwrap_or_else(PoisonError::into_inner);
    if now.last == n {
        return;
    }
    let drawn = frames::drawn();
    let draws = drawn - std::mem::replace(&mut now.drawn, drawn);
    now.last = n;
    let asked = std::fs::remove_file(now.folder.join("now")).is_ok();
    if now.captures.wants(n, draws, asked) {
        pictures::keep(&now.folder.join(format!("frame-{n}.png")), n, !now.whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(captures: &mut Captures, frames: std::ops::Range<u64>, draws: u64) -> Vec<u64> {
        frames.filter(|&n| captures.wants(n, draws, false)).collect()
    }

    #[test]
    fn powers_of_two_and_those_that_are_listed() {
        assert_eq!(of(&mut Captures::new("", false, ""), 1..70, 900), [1, 2, 4, 8, 16, 32, 64]);
        assert_eq!(of(&mut Captures::new("5, 7,x,40", false, "3"), 1..50, 900), [1, 2, 4, 5, 7, 8, 16, 32, 40]);
    }

    #[test]
    fn a_file_in_the_folder_asks_for_some_in_a_row() {
        let mut one = Captures::new("", false, "");
        assert!(!one.wants(100, 0, true));
        assert_eq!(of(&mut one, 101..127, 0), [102]);
        let mut some = Captures::new("3", false, "");
        assert!(!some.wants(100, 0, true));
        assert_eq!(of(&mut some, 101..127, 0), [102, 103, 104]);
    }

    #[test]
    fn the_worlds_are_counted_from_its_first_frame() {
        let mut captures = Captures::new("", true, "12");
        assert_eq!(of(&mut captures, 33..60, 499), [48]);
        assert_eq!(of(&mut captures, 100..133, 500), [102, 106, 112, 124, 128, 130]);
        // (What is drawn later has no say in it.)
        assert_eq!(of(&mut captures, 133..150, 3), [136, 148]);
    }
}
