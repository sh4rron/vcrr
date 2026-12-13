//! The player's own copy of the game: found in the folder they pick and recognised by the BLAKE3
//! hash of its executable (`vcrr_game::identify`, the table `vcrr.exe` uses). A build we do not
//! know is "untested", never refused. Nothing of it is copied anywhere.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// The executable `vcrr run` starts.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// Files a complete copy has beside the executable (`vcrr_loader::hooks` names the second when
/// it is missing).
const NEEDED: [&str; 2] = ["MicrosoftGame.config", r"data\ttdb\graphics\ttdb_graphics.ttpf"];

#[derive(Clone, Debug, Serialize)]
pub struct GameCheck {
    /// "supported", "untested", "incomplete" or "missing".
    pub status: &'static str,
    /// The folder with the executable.
    pub dir: PathBuf,
    pub exe: Option<PathBuf>,
    /// The known build's name, for "supported".
    pub build: Option<String>,
    /// Files a complete copy has that are not there.
    pub problems: Vec<String>,
}

/// The executable in `dir`, or in a folder right below it (people often pick the folder above).
pub fn find_exe(dir: &Path) -> Option<PathBuf> {
    let here = dir.join(GAME_EXE);
    if here.is_file() {
        return Some(here);
    }
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join(GAME_EXE))
        .find(|p| p.is_file())
}

pub fn check(dir: &Path) -> GameCheck {
    let Some(exe) = find_exe(dir) else {
        return GameCheck { status: "missing", dir: dir.into(), exe: None, build: None, problems: Vec::new() };
    };
    let folder = exe.parent().unwrap_or(dir).to_path_buf();
    let problems: Vec<String> = NEEDED.iter().filter(|f| !folder.join(f).is_file()).map(|f| (*f).to_string()).collect();
    let build = match hash_file(&exe) {
        Ok(h) => vcrr_game::identify(&h).map(|b| b.label.to_string()),
        Err(e) => {
            return GameCheck { status: "missing", dir: folder, exe: Some(exe), build: None, problems: vec![e.to_string()] };
        }
    };
    let status = match (&build, problems.is_empty()) {
        (_, false) => "incomplete",
        (Some(_), true) => "supported",
        (None, true) => "untested",
    };
    GameCheck { status, dir: folder, exe: Some(exe), build, problems }
}

/// BLAKE3 of a file.
pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut file = std::fs::File::open(path)?;
    hasher.update_reader(&mut file)?;
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_exe_here_or_one_folder_down() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find_exe(dir.path()).is_none());
        let sub = dir.path().join("Copy");
        std::fs::create_dir_all(sub.join(r"data\ttdb\graphics")).unwrap();
        std::fs::write(sub.join(GAME_EXE), b"not a game").unwrap();
        assert_eq!(find_exe(dir.path()), Some(sub.join(GAME_EXE)));
        let checked = check(dir.path());
        assert_eq!((checked.status, checked.problems.len()), ("incomplete", 2));
        assert_eq!(checked.dir, sub);
        std::fs::write(sub.join("MicrosoftGame.config"), b"<Game/>").unwrap();
        std::fs::write(sub.join(r"data\ttdb\graphics\ttdb_graphics.ttpf"), b"").unwrap();
        assert_eq!(check(dir.path()).status, "untested");
    }

    #[test]
    fn an_empty_folder_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(check(dir.path()).status, "missing");
    }
}
