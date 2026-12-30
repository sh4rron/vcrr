//! TrueKeys, a mouse and keyboard mod its installer puts in the game folder,
//! not in `mods\`: it takes the name of the game's FidelityFX loader and keeps
//! the original beside it under another name. Both engines and the launcher
//! look for it here, so that they agree on whether it is there.
//!
//! What it is known by is from its public source (FiveNine/truekeys,
//! `crates/runtime/src/standin.rs`); that a stand-in is one that differs from
//! the original is from external's launcher, `VCRR_TRUEKEYS` from upstream.

use std::fs;
use std::path::{Path, PathBuf};

/// The game's FidelityFX loader, whose name TrueKeys takes.
pub const LOADER: &str = "amd_fidelityfx_loader_xbox.dll";
/// What it calls the original.
pub const ORIGINAL: &str = "amd_fidelityfx_loader_xbox_original.dll";
/// Its settings, in the same folder.
pub const SETTINGS: &str = "truekeys.ini";
/// `1`: the keyboard and the mouse are TrueKeys', found or not. `0`: they stay
/// VCRR's. Unset, or `auto`: they are its if it is there.
pub const ENV: &str = "VCRR_TRUEKEYS";

/// Larger than any loader: such a file is not read.
const TOO_LARGE: u64 = 64 << 20;

/// What the player asks with [`ENV`]; `None`: nothing, so look for it.
pub fn asked() -> Option<bool> {
    meant(&std::env::var(ENV).ok()?)
}

fn meant(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// TrueKeys in the game's folder: the DLL that stands in for the loader. Without
/// the renamed original (no TrueKeys) this only looks for that one file.
pub fn stand_in(game_dir: &Path) -> Option<PathBuf> {
    if game_dir.as_os_str().is_empty() {
        return None;
    }
    let original = read(&game_dir.join(ORIGINAL))?;
    let path = game_dir.join(LOADER);
    let loader = read(&path)?;
    // (Other mods may keep the original by this name too; require TrueKeys's own marker in the DLL.)
    let its = || loader.windows(8).any(|part| part.eq_ignore_ascii_case(b"truekeys"));
    (loader != original && its()).then_some(path)
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let there = fs::metadata(path).ok()?;
    if !there.is_file() || there.len() == 0 || there.len() > TOO_LARGE {
        return None;
    }
    fs::read(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, files: &[(&str, &[u8])]) -> Self {
            let dir = std::env::temp_dir().join(format!("vcrr-modman-truekeys-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            for (file, bytes) in files {
                fs::write(dir.join(file), bytes).unwrap();
            }
            Self(dir)
        }

        fn found(&self) -> bool {
            let found = stand_in(&self.0);
            assert!(found.as_ref().is_none_or(|path| *path == self.0.join(LOADER)));
            found.is_some()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_stand_in_beside_the_original_is_found() {
        assert!(Folder::new("own", &[(LOADER, b"MZ..truekeys.log.."), (ORIGINAL, b"MZ stock")]).found());
    }

    #[test]
    fn a_game_without_it_has_none() {
        assert!(!Folder::new("stock", &[(LOADER, b"MZ stock")]).found());
        // (A leftover of an uninstalled one, even beside another proxy DLL like OptiScaler.)
        assert!(!Folder::new("left", &[(LOADER, b"MZ stock"), (SETTINGS, b"")]).found());
        assert!(!Folder::new("other-proxy-with-stale-ini", &[(LOADER, b"MZ other proxy"), (ORIGINAL, b"MZ stock"), (SETTINGS, b"")]).found());
        assert!(!Folder::new("same", &[(LOADER, b"MZ truekeys"), (ORIGINAL, b"MZ truekeys"), (SETTINGS, b"")]).found());
        assert!(!Folder::new("alone", &[(ORIGINAL, b"MZ stock"), (SETTINGS, b"")]).found());
        assert!(!Folder::new("empty", &[(LOADER, b""), (ORIGINAL, b"MZ stock"), (SETTINGS, b"")]).found());
        assert!(!Folder::new("another", &[(LOADER, b"MZ another mod"), (ORIGINAL, b"MZ stock")]).found());
        assert_eq!(stand_in(Path::new("")), None);
    }

    #[test]
    fn the_switch_is_read_as_expected() {
        for on in ["1", "on", "TRUE", " yes "] {
            assert_eq!(meant(on), Some(true), "{on}");
        }
        for off in ["0", "off", "False", "no"] {
            assert_eq!(meant(off), Some(false), "{off}");
        }
        for auto in ["", "auto", "2"] {
            assert_eq!(meant(auto), None, "{auto}");
        }
    }
}
