//! Is graphics preparation done for what will run? Without it the game is held at its menu the
//! first time while every listed pipeline is made, and what was never made stutters in play.
//!
//! The preparation is `vcrr run ... --execute` with `VCRR_PRELOAD=1` (the pipeline preload run):
//! it makes the pipelines earlier runs and the seed list beside vcrr.exe name, writes their blobs
//! and leaves before any input. Ready means all of: the launcher's note of a finished preparation
//! (`prepared.json`) is for this exact vcrr.exe (its BLAKE3: the translator is built into it) and
//! this cache folder, the graphics driver is the one it ran with (the driver keeps its own
//! compiled copies), and `cache\shaders` and `cache\pipelines` are still there.

use std::path::Path;

use serde::{Deserialize, Serialize};

const CACHE_FOLDERS: [&str; 2] = ["shaders", "pipelines"];
const NOTE: &str = "prepared.json";
const PARTIAL: &str = "prepare-partial.json";

/// The launcher's note of a finished preparation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Note {
    /// BLAKE3 of vcrr.exe (hex).
    pub vcrr: String,
    /// The graphics driver version then ("" when not known).
    pub driver: String,
    /// The cache folder it filled.
    pub cache: String,
    pub unix_time: u64,
    /// How long it took, in seconds (for the next one's estimate).
    #[serde(default)]
    pub seconds: u64,
}

/// A preparation that stopped before the end.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Partial {
    pub vcrr: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    Ready,
    /// `reason`: "first", "new_version", "new_driver", "cache_cleared" or "no_vcrr".
    Needed { reason: &'static str },
    /// Stopped part way: the next preparation goes on from there (what is made is kept).
    Interrupted,
}

impl State {
    pub fn ready(&self) -> bool {
        *self == State::Ready
    }
}

/// What is looked at.
pub struct Seen<'a> {
    /// The package's cache folder.
    pub cache: &'a Path,
    /// BLAKE3 of vcrr.exe (hex).
    pub vcrr: Option<&'a str>,
    /// The graphics driver version now ("" when not known).
    pub driver: &'a str,
    /// The launcher's data folder.
    pub data: &'a Path,
}

fn non_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?)?;
    std::fs::rename(tmp, path)
}

pub fn note(data: &Path) -> Option<Note> {
    read(&data.join(NOTE))
}

fn same_path(a: &str, b: &Path) -> bool {
    a.eq_ignore_ascii_case(&b.to_string_lossy())
}

pub fn state(seen: &Seen) -> State {
    let Some(hash) = seen.vcrr.filter(|h| !h.is_empty()) else {
        return State::Needed { reason: "no_vcrr" };
    };
    let cached = CACHE_FOLDERS.iter().all(|f| non_empty(&seen.cache.join(f)));
    if read::<Partial>(&seen.data.join(PARTIAL)).is_some_and(|p| p.vcrr == hash) {
        return State::Interrupted;
    }
    match note(seen.data) {
        Some(n) if n.vcrr != hash => State::Needed { reason: "new_version" },
        Some(n) if !cached || !same_path(&n.cache, seen.cache) => State::Needed { reason: "cache_cleared" },
        Some(n) if !n.driver.is_empty() && !seen.driver.is_empty() && n.driver != seen.driver => State::Needed { reason: "new_driver" },
        Some(_) => State::Ready,
        None => State::Needed { reason: "first" },
    }
}

/// A preparation finished: noted with the driver it ran with and the cache it filled; any
/// partial note goes.
pub fn finished(data: &Path, vcrr: &str, driver: &str, cache: &Path, seconds: u64) -> std::io::Result<()> {
    let _ = std::fs::remove_file(data.join(PARTIAL));
    let unix_time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let note = Note { vcrr: vcrr.into(), driver: driver.into(), cache: cache.to_string_lossy().into_owned(), unix_time, seconds };
    write(&data.join(NOTE), &note)
}

/// A preparation stopped before the end.
pub fn stopped(data: &Path, vcrr: &str) -> std::io::Result<()> {
    write(&data.join(PARTIAL), &Partial { vcrr: vcrr.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef";
    const OTHER: &str = "fedcba9876543210fedcba9876543210";

    struct Rig {
        _dir: tempfile::TempDir,
        cache: std::path::PathBuf,
        data: std::path::PathBuf,
    }

    impl Rig {
        fn new() -> Rig {
            let dir = tempfile::tempdir().unwrap();
            let (cache, data) = (dir.path().join("cache"), dir.path().join("data"));
            for d in [&cache, &data] {
                std::fs::create_dir_all(d).unwrap();
            }
            Rig { _dir: dir, cache, data }
        }
        fn fill_cache(&self) {
            for f in CACHE_FOLDERS {
                std::fs::create_dir_all(self.cache.join(f)).unwrap();
                std::fs::write(self.cache.join(f).join("x"), "x").unwrap();
            }
        }
        fn state(&self, driver: &str) -> State {
            state(&Seen { cache: &self.cache, vcrr: Some(HASH), driver, data: &self.data })
        }
    }

    #[test]
    fn nothing_yet_is_a_first_preparation() {
        let r = Rig::new();
        r.fill_cache();
        assert_eq!(r.state("600.00"), State::Needed { reason: "first" });
    }

    #[test]
    fn a_finished_preparation_is_ready() {
        let r = Rig::new();
        r.fill_cache();
        finished(&r.data, HASH, "600.00", &r.cache, 240).unwrap();
        assert_eq!(r.state("600.00"), State::Ready);
        assert_eq!(note(&r.data).unwrap().seconds, 240);
    }

    #[test]
    fn another_driver_needs_it_again() {
        let r = Rig::new();
        r.fill_cache();
        finished(&r.data, HASH, "600.00", &r.cache, 1).unwrap();
        assert_eq!(r.state("610.12"), State::Needed { reason: "new_driver" });
        // An unknown driver now is not taken as a change.
        assert_eq!(r.state(""), State::Ready);
    }

    #[test]
    fn a_cleared_or_other_cache_needs_it_again() {
        let r = Rig::new();
        finished(&r.data, HASH, "600.00", &r.cache, 1).unwrap();
        assert_eq!(r.state("600.00"), State::Needed { reason: "cache_cleared" });
        r.fill_cache();
        finished(&r.data, HASH, "600.00", &r.data, 1).unwrap();
        assert_eq!(r.state("600.00"), State::Needed { reason: "cache_cleared" });
    }

    #[test]
    fn a_new_vcrr_needs_it_again() {
        let r = Rig::new();
        r.fill_cache();
        finished(&r.data, OTHER, "600.00", &r.cache, 1).unwrap();
        assert_eq!(r.state("600.00"), State::Needed { reason: "new_version" });
    }

    #[test]
    fn a_stopped_preparation_goes_on_and_finishing_clears_it() {
        let r = Rig::new();
        r.fill_cache();
        finished(&r.data, HASH, "600.00", &r.cache, 1).unwrap();
        stopped(&r.data, HASH).unwrap();
        assert_eq!(r.state("600.00"), State::Interrupted);
        stopped(&r.data, OTHER).unwrap();
        assert_eq!(r.state("600.00"), State::Ready);
        stopped(&r.data, HASH).unwrap();
        finished(&r.data, HASH, "600.00", &r.cache, 1).unwrap();
        assert!(!r.data.join(PARTIAL).exists());
        assert!(r.state("600.00").ready());
    }

    #[test]
    fn no_vcrr_is_never_ready() {
        let r = Rig::new();
        let s = state(&Seen { cache: &r.cache, vcrr: None, driver: "", data: &r.data });
        assert_eq!(s, State::Needed { reason: "no_vcrr" });
    }
}
