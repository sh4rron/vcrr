//! Where things are: the package folder (`options.ini`, `cache\`, `data\`, `logs\`), its `bin\`
//! with `vcrr.exe` and the DLSS, Streamline and FSR folders, and the launcher's own data.
//!
//! The launcher is meant to sit in the package folder, beside `series-s.cmd` and `series-x.cmd`
//! (`<package>\vcrr-launcher.exe`, `<package>\bin\vcrr.exe`); beside `vcrr.exe` in `bin\` works
//! too. `--package <folder>` names the package folder instead (test runs, a build out of the
//! repository).

use std::path::{Path, PathBuf};

/// The marker at the root of the source tree (`vcrr_core::policy::ROOT_MARKER`): nothing made
/// from the game is written below it.
const ROOT_MARKER: &str = ".vcrr-root";

#[derive(Clone, Debug)]
pub struct Places {
    /// The package folder: `options.ini`, `cache\`, `data\`, `logs\`; `vcrr.exe` runs from here.
    pub here: PathBuf,
    /// The folder with `vcrr.exe` (and `dlss\`, `streamline\`, `fsr\`).
    pub bin: PathBuf,
    /// `vcrr.exe`, when found.
    pub vcrr: Option<PathBuf>,
    /// `vcrr-native.exe`, `vcrr_native.dll`, and `vcrr-pack.exe` for VCRR Native mode.
    pub vcrr_native: Option<PathBuf>,
    pub vcrr_native_dll: Option<PathBuf>,
    pub vcrr_pack: Option<PathBuf>,
    /// The launcher's settings, logs, save backups and update downloads.
    pub data: PathBuf,
    /// The source tree the package folder is in (a build out of the repository): no updates then.
    pub source_tree: Option<PathBuf>,
}

impl Places {
    pub fn find() -> Places {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let named = package_arg(std::env::args_os().skip(1));
        Places::at(exe_dir, named)
    }

    /// The places for a launcher in `exe_dir`, with `named` as the package folder when given.
    pub fn at(exe_dir: PathBuf, named: Option<PathBuf>) -> Places {
        let (here, bin) = match named {
            Some(here) => {
                let bin = here.join("bin");
                (here, bin)
            }
            None if exe_dir.join("bin").join("vcrr.exe").is_file() => (exe_dir.clone(), exe_dir.join("bin")),
            // Beside vcrr.exe in bin\: the package folder is the one above.
            None if exe_dir.join("vcrr.exe").is_file() && exe_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) => {
                (exe_dir.parent().map_or_else(|| exe_dir.clone(), Path::to_path_buf), exe_dir.clone())
            }
            None => (exe_dir.clone(), exe_dir.join("bin")),
        };
        let vcrr = [bin.join("vcrr.exe"), exe_dir.join("vcrr.exe")].into_iter().find(|p| p.is_file());
        let vcrr_native = [bin.join("vcrr-native.exe"), exe_dir.join("vcrr-native.exe")].into_iter().find(|p| p.is_file());
        let vcrr_native_dll = [bin.join("vcrr_native.dll"), exe_dir.join("vcrr_native.dll")].into_iter().find(|p| p.is_file());
        let vcrr_pack = [bin.join("vcrr-pack.exe"), exe_dir.join("vcrr-pack.exe")].into_iter().find(|p| p.is_file());
        let source_tree = here.ancestors().find(|d| d.join(ROOT_MARKER).is_file()).map(Path::to_path_buf);
        let data = here.join("launcher-data");
        Places { here, bin, vcrr, vcrr_native, vcrr_native_dll, vcrr_pack, data, source_tree }
    }

    pub fn native_available(&self) -> bool {
        self.vcrr_native.is_some() && self.vcrr_native_dll.is_some() && self.vcrr_pack.is_some()
    }

    pub fn vcrr_game(&self) -> PathBuf {
        self.bin.join("vcrr-game.exe")
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    pub fn options_ini(&self) -> PathBuf {
        self.here.join("options.ini")
    }

    /// `cache\` of the package (`VCRR_CACHE_DIR` as `launch.ps1` sets it).
    pub fn cache(&self) -> PathBuf {
        self.here.join("cache")
    }

    /// `logs\play.log` of the package: the log `launch.ps1` writes and `vcrr zip-logs` reads.
    pub fn play_log(&self) -> PathBuf {
        self.here.join("logs").join("play.log")
    }
}

/// `--package <folder>` (or `--package=<folder>`) among the arguments.
pub fn package_arg(args: impl Iterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        let text = a.to_string_lossy();
        if text == "--package" {
            return args.next().map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
        }
        if let Some(v) = text.strip_prefix("--package=") {
            return (!v.is_empty()).then(|| PathBuf::from(v));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_folder_by_where_vcrr_exe_is() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("VCRR");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin").join("vcrr.exe"), b"").unwrap();
        // Beside series-s.cmd.
        let p = Places::at(root.clone(), None);
        assert_eq!((p.here.as_path(), p.bin.as_path()), (root.as_path(), root.join("bin").as_path()));
        assert_eq!(p.vcrr, Some(root.join("bin").join("vcrr.exe")));
        assert_eq!(p.data, root.join("launcher-data"));
        // In bin\ beside vcrr.exe.
        let p = Places::at(root.join("bin"), None);
        assert_eq!(p.here, root);
        assert!(p.vcrr.is_some());
    }

    #[test]
    fn the_package_argument() {
        let args = ["--x", "--package", r"D:\VCRR"].map(std::ffi::OsString::from);
        assert_eq!(package_arg(args.into_iter()), Some(PathBuf::from(r"D:\VCRR")));
        let args = [r"--package=E:\p"].map(std::ffi::OsString::from);
        assert_eq!(package_arg(args.into_iter()), Some(PathBuf::from(r"E:\p")));
        assert_eq!(package_arg(std::iter::empty()), None);
    }
}
