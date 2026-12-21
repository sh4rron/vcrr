//! `options.ini` of the package folder: the file `series-s.cmd` and `series-x.cmd` start the game
//! with (`package/bin/options.ps1` reads and writes it). The launcher keeps the same file, so a
//! start from either `.cmd` file after the launcher, or the other way round, uses the same game
//! folder, frame-rate cap, output size and stream budget.
//!
//! The rules here are `options.ps1`'s: `key = value` lines, `;` or `#` starts a comment, a key
//! left out has its default, a folder's value is the rest of its line as written (quotes taken
//! off), any other value ends where a comment starts and is lower-cased. A write replaces the
//! key's line and keeps every other line and comment.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The output sizes the game has a display mode for (`$Resolutions` in `options.ps1`).
pub const RESOLUTIONS: [&str; 10] = [
    "3840x2160", "5120x1440", "3440x1440", "3840x1200", "2560x1600", "2560x1440", "1920x1200", "1920x1080", "1664x936", "1280x720",
];
pub const FRAME_RATES: [&str; 3] = ["30", "40", "60"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Options {
    /// The game's folder, the one with `game_scarlett_master.exe` ("" when not set).
    pub game_dir: String,
    /// `default` (`data\` in the package folder) or a folder.
    pub data_dir: String,
    /// `30`, `40` or `60`.
    pub frame_rate: String,
    /// `default` or one of [`RESOLUTIONS`].
    pub resolution: String,
    /// `default` or a number of MB.
    pub stream_budget: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            game_dir: String::new(),
            data_dir: "default".into(),
            frame_rate: "default".into(),
            resolution: "default".into(),
            stream_budget: "default".into(),
        }
    }
}

const KEYS: [&str; 5] = ["game_dir", "data_dir", "frame_rate", "resolution", "stream_budget"];
const FOLDERS: [&str; 2] = ["game_dir", "data_dir"];

impl Options {
    fn get_mut(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "game_dir" => &mut self.game_dir,
            "data_dir" => &mut self.data_dir,
            "frame_rate" => &mut self.frame_rate,
            "resolution" => &mut self.resolution,
            "stream_budget" => &mut self.stream_budget,
            _ => return None,
        })
    }

    /// The `VCRR_*` switches these options start vcrr.exe with, as `launch.ps1` sets them: a
    /// number fixes the frame-rate cap, a size the output size; `default` leaves each alone.
    pub fn env(&self) -> Vec<(String, String)> {
        let mut env = Vec::new();
        if self.frame_rate != "default" {
            env.push(("VCRR_FRAME_RATE".to_string(), self.frame_rate.clone()));
        }
        if self.resolution != "default" {
            env.push(("VCRR_RESOLUTION".to_string(), self.resolution.clone()));
        }
        env
    }

    /// The problems `options.ps1` would refuse the file for (empty: it starts).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.frame_rate != "default" && !FRAME_RATES.contains(&self.frame_rate.as_str()) {
            out.push(format!("frame_rate is default, 30, 40 or 60, not {}", self.frame_rate));
        }
        if self.resolution != "default" && !RESOLUTIONS.contains(&self.resolution.as_str()) {
            out.push(format!("resolution is default or one of {}, not {}", RESOLUTIONS.join(", "), self.resolution));
        }
        if !valid_budget(&self.stream_budget) {
            out.push(format!("stream_budget is default or a number of MB (as 2000), not {}", self.stream_budget));
        }
        out
    }

    /// The folder for the game's saves and settings (`Resolve-DataDir`): `data\` of the package
    /// folder by default; a path that is not whole is taken from the package folder.
    pub fn data_folder(&self, here: &Path) -> PathBuf {
        if self.data_dir.is_empty() || self.data_dir == "default" {
            return here.join("data");
        }
        let p = PathBuf::from(&self.data_dir);
        if p.is_absolute() { p } else { here.join(p) }
    }
}

/// `default` or 1 to 7 digits not starting with 0 (`^(default|[1-9][0-9]{0,6})$`).
pub fn valid_budget(v: &str) -> bool {
    v == "default" || (!v.is_empty() && v.len() <= 7 && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit()))
}

/// The file's text without a UTF-8 byte order mark.
fn text(ini: &Path) -> Option<String> {
    let bytes = std::fs::read(ini).ok()?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// Reads `ini` (defaults for what it leaves out, and for a file that is not there). Unknown keys
/// are reported, as `options.ps1` refuses them.
pub fn read(ini: &Path) -> (Options, Vec<String>) {
    let mut opt = Options::default();
    let mut problems = Vec::new();
    if let Some(text) = text(ini) {
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            let Some((k, v)) = t.split_once('=') else {
                problems.push(format!("not an option: {line}"));
                continue;
            };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            let value = if FOLDERS.contains(&k.as_str()) {
                v.trim_matches('"').to_string()
            } else {
                v.split([';', '#']).next().unwrap_or_default().trim().to_ascii_lowercase()
            };
            match opt.get_mut(&k) {
                Some(slot) => *slot = value,
                None => problems.push(format!("not an option: {line}")),
            }
        }
    }
    if opt.data_dir.is_empty() {
        opt.data_dir = "default".into();
    }
    problems.extend(opt.problems());
    (opt, problems)
}

/// Writes `key = value` in place of the key's line (the last one, as `Set-Option` does), every
/// other line kept; a key the file does not have goes at its end. UTF-8, as `options.ps1` reads
/// it; a byte order mark the file had is kept.
pub fn set(ini: &Path, key: &str, value: &str) -> std::io::Result<()> {
    if !KEYS.contains(&key) {
        return Err(std::io::Error::other(format!("not an option: {key}")));
    }
    let raw = std::fs::read(ini).ok();
    let bom = raw.as_deref().is_none_or(|b| b.starts_with(b"\xEF\xBB\xBF"));
    let old = text(ini).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    let at = lines.iter().rposition(|l| {
        let t = l.trim_start();
        t.len() > key.len() && t[..key.len()].eq_ignore_ascii_case(key) && t[key.len()..].trim_start().starts_with('=')
    });
    let new = format!("{key} = {value}");
    match at {
        Some(i) => lines[i] = new,
        None => lines.push(new),
    }
    let mut out = if bom { "\u{feff}".to_string() } else { String::new() };
    out.push_str(&lines.join("\r\n"));
    out.push_str("\r\n");
    if let Some(dir) = ini.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = ini.with_extension("ini.tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(tmp, ini)
}

/// The game folder an older package kept in `game-dir.txt` (its first line), for a package
/// folder whose `options.ini` has none yet.
pub fn legacy_game_dir(here: &Path) -> Option<String> {
    let t = text(&here.join("game-dir.txt"))?;
    let first = t.lines().next()?.trim().trim_matches('"').trim();
    (!first.is_empty()).then(|| first.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_as_options_ps1_does() {
        let d = tempfile::tempdir().unwrap();
        let ini = d.path().join("options.ini");
        std::fs::write(
            &ini,
            "\u{feff}; comment\r\ngame_dir = D:\\Games\\My #1 Copy\r\nFrame_Rate = 40 ; cap\r\nresolution = 1920X1080\r\n",
        )
        .unwrap();
        let (o, problems) = read(&ini);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(o.game_dir, r"D:\Games\My #1 Copy");
        assert_eq!((o.frame_rate.as_str(), o.resolution.as_str()), ("40", "1920x1080"));
        assert_eq!((o.data_dir.as_str(), o.stream_budget.as_str()), ("default", "default"));
    }

    /// The launcher passes the picked frame-rate cap on: without it a 40 picked there played at
    /// the title's own 30.
    #[test]
    fn the_picked_frame_rate_and_size_reach_vcrr() {
        let o = Options { frame_rate: "40".into(), resolution: "1920x1080".into(), ..Options::default() };
        assert_eq!(
            o.env(),
            vec![("VCRR_FRAME_RATE".to_string(), "40".to_string()), ("VCRR_RESOLUTION".to_string(), "1920x1080".to_string())]
        );
        assert!(Options::default().env().is_empty());
    }

    #[test]
    fn a_missing_file_is_the_defaults() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(read(&d.path().join("none.ini")), (Options::default(), Vec::new()));
    }

    #[test]
    fn bad_values_and_keys_are_problems() {
        let d = tempfile::tempdir().unwrap();
        let ini = d.path().join("options.ini");
        std::fs::write(&ini, "frame_rate = 45\nstream_budget = 0300\nfoo = 1\n").unwrap();
        assert_eq!(read(&ini).1.len(), 3);
        assert!(valid_budget("3300") && valid_budget("default") && !valid_budget("") && !valid_budget("12345678"));
    }

    #[test]
    fn writes_in_place_and_keeps_comments() {
        let d = tempfile::tempdir().unwrap();
        let ini = d.path().join("options.ini");
        std::fs::write(&ini, "\u{feff}; keep me\r\ngame_dir =\r\nframe_rate = 60\r\n").unwrap();
        set(&ini, "game_dir", r"E:\Ünïcode Games\Copy").unwrap();
        set(&ini, "resolution", "2560x1440").unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert!(text.starts_with("\u{feff}; keep me\r\ngame_dir = E:\\Ünïcode Games\\Copy\r\nframe_rate = 60\r\n"));
        assert!(text.ends_with("resolution = 2560x1440\r\n"));
        assert_eq!(read(&ini).0.game_dir, r"E:\Ünïcode Games\Copy");
        assert!(set(&ini, "nope", "1").is_err());
    }

    #[test]
    fn the_frame_rate_is_left_to_the_game_menu_by_default() {
        let mut o = Options::default();
        assert_eq!(o.frame_rate, "default");
        assert!(o.problems().is_empty());
        o.frame_rate = "60".into();
        assert!(o.problems().is_empty());
        o.frame_rate = "45".into();
        assert_eq!(o.problems().len(), 1);
    }

    #[test]
    fn data_folders() {
        let here = Path::new(r"D:\VCRR");
        let mut o = Options::default();
        assert_eq!(o.data_folder(here), here.join("data"));
        o.data_dir = r"..\saves".into();
        assert_eq!(o.data_folder(here), here.join(r"..\saves"));
    }

    #[test]
    fn the_old_game_dir_txt() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(legacy_game_dir(d.path()), None);
        std::fs::write(d.path().join("game-dir.txt"), "\u{feff}D:\\Games\\Copy\r\n").unwrap();
        assert_eq!(legacy_game_dir(d.path()).as_deref(), Some(r"D:\Games\Copy"));
    }
}
