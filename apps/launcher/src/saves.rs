//! Save backups: before each start of the game and before an update, the title's saves and
//! settings (`<data_dir>\<title id>\saves` and `storage`, a few MB) are copied into the launcher's
//! data folder; the newest ten are kept, and one click puts one back. They never leave this PC.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

/// What is copied of each title folder: the saves and the title's own stored settings. Not
/// `temp` (crash dumps, hundreds of MB) nor logs.
const PARTS: [&str; 2] = ["saves", "storage"];
/// The title's settings file the menu over the game (F10) writes, kept with the saves.
const SETTINGS: &str = "settings.ini";
const KEEP: usize = 10;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Backup {
    /// The folder name: `<unix time>-<reason>`.
    pub id: String,
    pub unix_time: u64,
    /// "play", "update", "manual" or "restore".
    pub reason: String,
    pub bytes: u64,
}

fn copy_dir(from: &Path, to: &Path) -> Result<u64> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let mut bytes = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            bytes += copy_dir(&entry.path(), &target)?;
        } else {
            bytes += std::fs::copy(entry.path(), &target).with_context(|| format!("copying {}", entry.path().display()))?;
        }
    }
    Ok(bytes)
}

/// Title folders in the data folder: those with a `saves` folder.
fn titles(data: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(data)
        .map(|d| d.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.join("saves").is_dir()).collect())
        .unwrap_or_default()
}

/// Copies the saves into `backups\<now>-<reason>`. `None` when there is nothing to save yet.
pub fn backup(data: &Path, backups: &Path, reason: &str) -> Result<Option<Backup>> {
    let titles = titles(data);
    if titles.is_empty() {
        return Ok(None);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut id = format!("{now}-{reason}");
    let mut n = 1;
    while backups.join(&id).exists() {
        n += 1;
        id = format!("{now}-{reason}-{n}");
    }
    let dir = backups.join(&id);
    let mut bytes = 0;
    for title in &titles {
        let name = title.file_name().unwrap_or_default();
        for part in PARTS {
            if title.join(part).is_dir() {
                bytes += copy_dir(&title.join(part), &dir.join(name).join(part))?;
            }
        }
        if title.join(SETTINGS).is_file() {
            std::fs::create_dir_all(dir.join(name))?;
            bytes += std::fs::copy(title.join(SETTINGS), dir.join(name).join(SETTINGS))?;
        }
    }
    prune(backups);
    Ok(Some(Backup { id, unix_time: now, reason: reason.into(), bytes }))
}

fn prune(backups: &Path) {
    let all = list(backups);
    for old in all.iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(backups.join(&old.id));
    }
}

fn size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| if e.file_type().is_ok_and(|t| t.is_dir()) { size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) })
                .sum()
        })
        .unwrap_or(0)
}

/// The backups, newest first.
pub fn list(backups: &Path) -> Vec<Backup> {
    let mut out: Vec<Backup> = std::fs::read_dir(backups)
        .map(|d| {
            d.filter_map(Result::ok)
                .filter_map(|e| {
                    let id = e.file_name().into_string().ok()?;
                    let (time, reason) = id.split_once('-')?;
                    let reason = reason.split('-').next().unwrap_or(reason).to_string();
                    Some(Backup { unix_time: time.parse().ok()?, reason, bytes: size(&e.path()), id })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.unix_time.cmp(&a.unix_time).then(b.id.cmp(&a.id)));
    out
}

/// Puts backup `id` back. What is there now is backed up first ("restore"), and each title's
/// `saves` and `storage` are replaced as a whole.
pub fn restore(data: &Path, backups: &Path, id: &str) -> Result<()> {
    anyhow::ensure!(!id.contains(['/', '\\', '.']), "bad backup name");
    let from = backups.join(id);
    anyhow::ensure!(from.is_dir(), "no backup {id}");
    backup(data, backups, "restore")?;
    for title in std::fs::read_dir(&from)? {
        let title = title?;
        if title.file_type()?.is_dir() {
            put_title(&title.path(), &data.join(title.file_name()), true)?;
        }
    }
    Ok(())
}


/// Replaces `dst`'s `saves` and `storage` (each as a whole) with `src`'s; with `settings`, also
/// its `settings.ini`. Returns the bytes copied.
fn put_title(src: &Path, dst: &Path, settings: bool) -> Result<u64> {
    let mut bytes = 0;
    for part in PARTS {
        let from = src.join(part);
        if !from.is_dir() {
            continue;
        }
        let to = dst.join(part);
        if to.exists() {
            std::fs::remove_dir_all(&to).with_context(|| format!("removing {}", to.display()))?;
        }
        bytes += copy_dir(&from, &to)?;
    }
    let ini = src.join(SETTINGS);
    if settings && ini.is_file() {
        std::fs::create_dir_all(dst)?;
        bytes += std::fs::copy(&ini, dst.join(SETTINGS))?;
    }
    Ok(bytes)
}

/// Saves another build left on this PC (VODKA, LarpCity's larp, an older VCRR: they all keep
/// them as `<its folder>\data\<title id>\saves` and `storage`).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Found {
    /// The title folder holding `saves`.
    pub dir: PathBuf,
    /// The build's folder name, as the list shows it.
    pub build: String,
    pub files: u64,
    pub bytes: u64,
    /// The newest save file's time, in unix seconds.
    pub newest: u64,
}

/// A title folder's name: the title's id, eight hex digits.
fn is_title_id(dir: &Path) -> bool {
    dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.len() == 8 && n.chars().all(|c| c.is_ascii_hexdigit()))
}

/// (files, bytes, newest modified time) under `dir`.
fn stats(dir: &Path) -> (u64, u64, u64) {
    let mut out = (0, 0, 0);
    let Ok(read) = std::fs::read_dir(dir) else { return out };
    for e in read.filter_map(Result::ok) {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            let (f, b, n) = stats(&e.path());
            out = (out.0 + f, out.1 + b, out.2.max(n));
        } else if let Ok(m) = e.metadata() {
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            out = (out.0 + 1, out.1 + m.len(), out.2.max(at));
        }
    }
    out
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The saves at or under `picked`, which may be another build's folder, its `data` folder, a
/// title folder or its `saves` folder; none of `ours` (this build's data folder) and none
/// without a save file. Newest first.
pub fn find(picked: &Path, ours: &Path) -> Vec<Found> {
    let mut picked = picked.to_path_buf();
    if picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case("saves")) {
        picked.pop();
    }
    let children = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).map(|d| d.filter_map(|e| Some(e.ok()?.path())).collect()).unwrap_or_default()
    };
    let mut candidates = vec![picked.clone()];
    candidates.extend(children(&picked));
    candidates.extend(children(&picked.join("data")));
    let mut out: Vec<Found> = Vec::new();
    for dir in candidates {
        if !is_title_id(&dir) || !dir.join("saves").is_dir() || out.iter().any(|f| same(&f.dir, &dir)) {
            continue;
        }
        if dir.parent().is_some_and(|p| same(p, ours)) {
            continue;
        }
        let (files, bytes, newest) = stats(&dir.join("saves"));
        if files == 0 {
            continue;
        }
        let up = dir.parent();
        let build = match up {
            Some(p) if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("data")) => p.parent(),
            other => other,
        }
        .and_then(|p| p.file_name())
        .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
        out.push(Found { dir, build, files, bytes, newest });
    }
    out.sort_by(|a, b| b.newest.cmp(&a.newest));
    out
}

/// Saves of the builds beside this one (the folders next to the package folder `here`).
pub fn beside(here: &Path, ours: &Path) -> Vec<Found> {
    let Some(parent) = here.parent() else { return Vec::new() };
    let mut out: Vec<Found> = std::fs::read_dir(parent)
        .map(|d| {
            d.filter_map(Result::ok)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !same(&e.path(), here))
                .flat_map(|e| find(&e.path().join("data"), ours))
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.newest.cmp(&a.newest));
    out
}

/// Takes another build's saves (`from`, a title folder `find` gave) into this build's data
/// folder. What is there now is backed up first ("import"). The other build's `settings.ini`
/// stays behind: its switches are its own.
pub fn import(data: &Path, backups: &Path, from: &Path) -> Result<()> {
    anyhow::ensure!(is_title_id(from) && from.join("saves").is_dir(), "no saves in {}", from.display());
    let name = from.file_name().context("title folder")?;
    let to = data.join(name);
    anyhow::ensure!(!same(from, &to), "these are this build's own saves");
    backup(data, backups, "import")?;
    put_title(from, &to, false)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backs_up_and_restores() {
        let d = tempfile::tempdir().unwrap();
        let (data, backups) = (d.path().join("data"), d.path().join("backups"));
        assert_eq!(backup(&data, &backups, "play").unwrap(), None);
        let saves = data.join("TITLE").join("saves").join("slot");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("1"), "first").unwrap();
        std::fs::create_dir_all(data.join("TITLE").join("temp")).unwrap();
        std::fs::write(data.join("TITLE").join("temp").join("big.dmp"), "dump").unwrap();
        let b = backup(&data, &backups, "play").unwrap().unwrap();
        assert_eq!(b.bytes, 5);
        assert!(!backups.join(&b.id).join("TITLE").join("temp").exists());
        std::fs::write(saves.join("1"), "second").unwrap();
        restore(&data, &backups, &b.id).unwrap();
        assert_eq!(std::fs::read_to_string(saves.join("1")).unwrap(), "first");
        let all = list(&backups);
        assert_eq!(all.len(), 2);
        assert_eq!(all.iter().filter(|b| b.reason == "restore").count(), 1);
        assert!(restore(&data, &backups, "../x").is_err());
    }

    #[test]
    fn keeps_ten() {
        let d = tempfile::tempdir().unwrap();
        let (data, backups) = (d.path().join("data"), d.path().join("backups"));
        std::fs::create_dir_all(data.join("T").join("saves")).unwrap();
        for _ in 0..12 {
            backup(&data, &backups, "play").unwrap();
        }
        assert_eq!(list(&backups).len(), KEEP);
    }

    /// Another build's folder laid out as VODKA and larp keep it.
    fn other_build(root: &Path, name: &str, save: &str) -> PathBuf {
        let title = root.join(name).join("data").join("7952987A");
        std::fs::create_dir_all(title.join("saves").join("slot")).unwrap();
        std::fs::write(title.join("saves").join("slot").join("1"), save).unwrap();
        std::fs::create_dir_all(title.join("storage")).unwrap();
        std::fs::write(title.join("storage").join("profile"), "theirs").unwrap();
        std::fs::write(title.join(SETTINGS), "their switches").unwrap();
        title
    }

    #[test]
    fn finds_another_builds_saves_from_any_folder_the_player_picks() {
        let d = tempfile::tempdir().unwrap();
        let ours = d.path().join("VCRR").join("data");
        std::fs::create_dir_all(ours.join("7952987A").join("saves")).unwrap();
        std::fs::write(ours.join("7952987A").join("saves").join("mine"), "x").unwrap();
        let title = other_build(d.path(), "vodka-win64", "abc");
        std::fs::create_dir_all(d.path().join("empty-build").join("data").join("7952987A").join("saves")).unwrap();
        for picked in [d.path().join("vodka-win64"), title.parent().unwrap().to_path_buf(), title.clone(), title.join("saves")] {
            let found = find(&picked, &ours);
            assert_eq!(found.len(), 1, "from {}", picked.display());
            assert_eq!((found[0].build.as_str(), found[0].files, found[0].bytes), ("vodka-win64", 1, 3));
            assert!(same(&found[0].dir, &title));
        }
        // Our own saves are never offered, nor a build without a save file.
        assert!(find(&d.path().join("VCRR"), &ours).is_empty());
        assert!(find(&d.path().join("empty-build"), &ours).is_empty());
        let beside = beside(&d.path().join("VCRR"), &ours);
        assert_eq!(beside.iter().map(|f| f.build.as_str()).collect::<Vec<_>>(), ["vodka-win64"]);
    }

    #[test]
    fn imports_saves_and_storage_after_a_backup_and_leaves_their_settings() {
        let d = tempfile::tempdir().unwrap();
        let (data, backups) = (d.path().join("VCRR").join("data"), d.path().join("backups"));
        let mine = data.join("7952987A");
        std::fs::create_dir_all(mine.join("saves").join("old")).unwrap();
        std::fs::write(mine.join("saves").join("old").join("1"), "mine").unwrap();
        std::fs::write(mine.join(SETTINGS), "our switches").unwrap();
        let title = other_build(d.path(), "larp", "theirs");
        import(&data, &backups, &title).unwrap();
        assert_eq!(std::fs::read_to_string(mine.join("saves").join("slot").join("1")).unwrap(), "theirs");
        assert!(!mine.join("saves").join("old").exists(), "saves are replaced as a whole");
        assert_eq!(std::fs::read_to_string(mine.join("storage").join("profile")).unwrap(), "theirs");
        assert_eq!(std::fs::read_to_string(mine.join(SETTINGS)).unwrap(), "our switches");
        let all = list(&backups);
        assert_eq!(all.iter().map(|b| b.reason.as_str()).collect::<Vec<_>>(), ["import"]);
        // The backup holds what was there, so a restore brings it back.
        restore(&data, &backups, &all[0].id).unwrap();
        assert_eq!(std::fs::read_to_string(mine.join("saves").join("old").join("1")).unwrap(), "mine");
        // Not our own saves, and not a folder that is no title's.
        assert!(import(&data, &backups, &mine).is_err());
        assert!(import(&data, &backups, d.path()).is_err());
    }
}
