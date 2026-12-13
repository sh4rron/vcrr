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
        if !title.file_type()?.is_dir() {
            continue;
        }
        for part in PARTS {
            let src = title.path().join(part);
            if !src.is_dir() {
                continue;
            }
            let dst = data.join(title.file_name()).join(part);
            if dst.exists() {
                std::fs::remove_dir_all(&dst).with_context(|| format!("removing {}", dst.display()))?;
            }
            copy_dir(&src, &dst)?;
        }
        let ini = title.path().join(SETTINGS);
        if ini.is_file() {
            std::fs::create_dir_all(data.join(title.file_name()))?;
            std::fs::copy(&ini, data.join(title.file_name()).join(SETTINGS))?;
        }
    }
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
}
