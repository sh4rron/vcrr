//! The file of a player's achievements: `<data>/<title>/achievements.json`, VCRR's own (`vcrr-hle` `achievements.rs`, GPL-3.0-or-later).
//!
//! Everything in it that is not ours to change (numbers beyond the game's 54, whether an entry was taken over) is written back as it was. A file that
//! cannot be read is never written over; one that is no such file is put aside first. Without one, `achievements.txt` beside it is taken over, which
//! others' changes to the game keep, and is left as it is.
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::{News, WORTH, json, seconds};

/// The one for all the others.
const ALL: u32 = 1000;
/// Numbers beyond this are none.
const HIGHEST: u32 = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) percent: u8,
    /// When it was got (seconds since 1970); nought: not yet, or nobody knows.
    pub(super) got: u64,
    /// It was there before anybody counted.
    imported: bool,
}

impl Entry {
    pub(super) fn is_got(&self) -> bool {
        self.percent >= 100
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Progress {
    /// The game's, by number less one.
    pub(super) all: [Entry; WORTH.len()],
    /// What the file has of others, by number.
    others: BTreeMap<u32, Entry>,
    /// What the save had already has been told.
    pub(super) seeded: bool,
}

impl Default for Progress {
    fn default() -> Self {
        Progress { all: [Entry::default(); WORTH.len()], others: BTreeMap::new(), seeded: false }
    }
}

impl Progress {
    fn entry(&mut self, number: u32) -> Option<&mut Entry> {
        match number {
            0 => None,
            n if n as usize <= WORTH.len() => Some(&mut self.all[n as usize - 1]),
            n if n <= HIGHEST => Some(self.others.entry(n).or_default()),
            _ => None,
        }
    }

    /// The game says that `number` is at `percent`. (It never goes back.)
    pub(super) fn apply(&mut self, number: u32, percent: u32, now: u64) -> News {
        let quiet = !self.seeded;
        let Some(entry) = (number as usize).checked_sub(1).and_then(|i| self.all.get_mut(i)).filter(|_| percent <= 100) else { return News::Nothing };
        let before = entry.percent;
        if percent as u8 <= before {
            return News::Nothing;
        }
        entry.percent = percent as u8;
        if quiet {
            entry.imported = true;
        } else if percent == 100 {
            (entry.got, entry.imported) = (now.max(1), false);
        }
        if percent < 100 {
            return if percent as u8 / 25 > before / 25 { News::Step } else { News::Kept };
        }
        let all = self.all.iter().all(Entry::is_got) && !self.others.get(&ALL).is_some_and(Entry::is_got);
        if all {
            self.others.insert(ALL, Entry { percent: 100, got: if quiet { 0 } else { now.max(1) }, imported: quiet });
        }
        News::Got { all }
    }

    fn text(&self, title: u32) -> String {
        let own = self.all.iter().enumerate().map(|(i, e)| (i as u32 + 1, e)).filter(|(_, e)| **e != Entry::default());
        let line = |(number, e): (u32, &Entry)| {
            let got = if e.got == 0 { "null".to_owned() } else { e.got.to_string() };
            format!("    \"{number}\": {{ \"percent\": {}, \"unlocked_at\": {got}, \"imported\": {} }}", e.percent.min(100), e.imported)
        };
        let lines: Vec<String> = own.chain(self.others.iter().map(|(n, e)| (*n, e))).map(line).collect();
        let entries = if lines.is_empty() { "{}".to_owned() } else { format!("{{\n{}\n  }}", lines.join(",\n")) };
        format!("{{\n  \"schema\": 1,\n  \"title_id\": \"{title:08X}\",\n  \"seeded_quiet_import\": {},\n  \"entries\": {entries}\n}}\n", self.seeded)
    }

    fn of(text: &str) -> Option<Progress> {
        let root = json::parse(text).ok()?;
        let root = root.as_object()?;
        if root.get("schema")?.as_i64() != Some(1) {
            return None;
        }
        let mut progress = Progress { seeded: root.get("seeded_quiet_import").and_then(json::Value::as_bool).unwrap_or(false), ..Progress::default() };
        for (number, value) in root.get("entries")?.as_object()? {
            let Some(value) = value.as_object() else { continue };
            let percent = match value.get("percent") {
                Some(json::Value::Int(n)) => (*n).clamp(0, 100) as u8,
                // (Not got before it is got.)
                Some(json::Value::Float(n)) => n.clamp(0.0, 100.0).floor() as u8,
                _ => continue,
            };
            let got = value.get("unlocked_at").and_then(json::Value::as_i64).and_then(|n| u64::try_from(n).ok()).unwrap_or(0);
            let imported = value.get("imported").and_then(json::Value::as_bool).unwrap_or(false);
            if let Some(entry) = number.parse().ok().and_then(|n| progress.entry(n)) {
                *entry = Entry { percent, got, imported };
            }
        }
        Some(progress)
    }

    /// `<number> <percent>` a line, what else is there is passed over; of two for the same one the better counts.
    fn of_lines(text: &str) -> Progress {
        let mut progress = Progress::default();
        for line in text.lines() {
            let mut words = line.trim_start_matches('\u{feff}').split_whitespace();
            let mut number = || words.next()?.parse::<u32>().ok();
            let (Some(n), Some(percent)) = (number(), number()) else { continue };
            if let Some(entry) = progress.entry(n) {
                *entry = Entry { percent: entry.percent.max(percent.min(100) as u8), got: 0, imported: true };
            }
        }
        progress
    }

    pub(super) fn read(file: &Path) -> Result<Progress, String> {
        match std::fs::read(file) {
            Ok(bytes) => {
                if let Some(progress) = std::str::from_utf8(&bytes).ok().and_then(Progress::of) {
                    return Ok(progress);
                }
                let aside = put_aside(file).ok_or_else(|| format!("{} is no such file, and cannot be put aside", file.display()))?;
                tracing::warn!("achievements: {} is no such file; it is {} now, and the list begins anew", file.display(), aside.display());
                Ok(Progress::default())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let others = file.with_extension("txt");
                let progress = std::fs::read_to_string(&others).map(|text| Progress::of_lines(&text)).unwrap_or_default();
                if progress != Progress::default() {
                    tracing::info!("achievements: taken over from {}", others.display());
                }
                Ok(progress)
            }
            // (It would be written over.)
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    pub(super) fn write(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = file.with_extension(format!("json.{}.new", std::process::id()));
        let written = std::fs::File::create(&new).and_then(|mut to| {
            to.write_all(self.text(crate::title::ID).as_bytes())?;
            to.sync_all()
        });
        let done = written.and_then(|()| std::fs::rename(&new, file));
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        done
    }
}

fn put_aside(file: &Path) -> Option<PathBuf> {
    let now = seconds();
    let of = |n: u32| file.with_extension(if n == 0 { format!("json.corrupt-{now}") } else { format!("json.corrupt-{now}-{n}") });
    let aside = (0..1000).map(of).find(|path| !path.exists())?;
    std::fs::rename(file, &aside).ok().map(|()| aside)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As VCRR's classic way writes it.
    const FILE: &str = "{\n  \"schema\": 1,\n  \"title_id\": \"7952987A\",\n  \"seeded_quiet_import\": true,\n  \"entries\": {\n    \
        \"1\": { \"percent\": 100, \"unlocked_at\": 1797494461, \"imported\": false },\n    \
        \"2\": { \"percent\": 100, \"unlocked_at\": null, \"imported\": true },\n    \
        \"34\": { \"percent\": 74, \"unlocked_at\": null, \"imported\": false },\n    \
        \"77\": { \"percent\": 5, \"unlocked_at\": null, \"imported\": false }\n  }\n}\n";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("vcrr-achievements-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_file_is_vcrrs_to_the_byte() {
        let mut p = Progress::of(FILE).unwrap();
        assert_eq!(p.text(0x7952_987A), FILE);
        assert!(p.all[1].is_got() && p.all[1].got == 0, "got, and nobody knows when");
        assert_eq!(p.apply(34, 20, 55), News::Nothing, "it never goes back");
        assert_eq!((p.apply(34, 75, 1), p.apply(34, 76, 1)), (News::Step, News::Kept));
        assert_eq!((p.apply(34, 100, 456), p.apply(34, 100, 500)), (News::Got { all: false }, News::Nothing));
        assert_eq!(p.all[33], Entry { percent: 100, got: 456, imported: false });
        // What there is none of, or no percent.
        assert!([0, 55, 77, u32::MAX].iter().all(|&n| p.apply(n, 100, 1) == News::Nothing) && p.apply(3, 101, 1) == News::Nothing);
        let empty = Progress::default();
        assert!(empty.text(1).contains("\"entries\": {}\n"));
        assert_eq!(Progress::of(&empty.text(1)), Some(empty));
        assert_eq!((Progress::of("{}"), Progress::of("no")), (None, None));
    }

    #[test]
    fn what_the_save_had_already_is_taken_over() {
        let mut p = Progress::default();
        assert_eq!(p.apply(3, 100, 9), News::Got { all: false });
        assert_eq!(p.all[2], Entry { percent: 100, got: 0, imported: true });
        p.seeded = true;
        for number in 1..=54 {
            let all = number == 54;
            assert_eq!(p.apply(number, 100, 9), if number == 3 { News::Nothing } else { News::Got { all } });
        }
        assert_eq!(p.others[&ALL], Entry { percent: 100, got: 9, imported: false });
    }

    #[test]
    fn it_is_written_and_read_again() {
        let folder = folder("kept");
        let file = folder.join("achievements.json");
        std::fs::write(folder.join("achievements.txt"), "\u{feff}1\t100\n# external\n14 40\nx 3\n").unwrap();
        let mut p = Progress::read(&file).unwrap();
        assert_eq!((p.all[0].percent, p.all[13].percent, p.all[13].imported), (100, 40, true));
        p.apply(7, 30, 1);
        p.write(&file).unwrap();
        p.apply(7, 100, 9);
        p.write(&file).unwrap();
        assert_eq!(Progress::read(&file).unwrap(), p);
        // One that is broken is put aside, not lost.
        std::fs::write(&file, "{ half").unwrap();
        assert_eq!(Progress::read(&file).unwrap(), Progress::default());
        let names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert!(names.len() == 2 && names.iter().any(|name| name.starts_with("achievements.json.corrupt-")), "{names:?}");
        // One that cannot be read is no empty one.
        std::fs::create_dir(&file).unwrap();
        assert!(Progress::read(&file).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
