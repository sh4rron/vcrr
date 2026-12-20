//! DLSS's, Streamline's and FSR's libraries beside `vcrr.exe` (`bin\dlss`, `bin\streamline`,
//! `bin\fsr`): NVIDIA's and AMD's own files, which the package carries. A launcher that builds
//! vcrr.exe from source and starts it from elsewhere leaves them out, and then DLSS silently does
//! not load: the launcher says so before Play, and fetches them with `package/bin/libraries.ps1`
//! (its pinned versions and SHA-256 sums), never on its own.

use std::path::Path;

use serde::Serialize;

/// The sets and their files, as `Get-LibrarySets` in `package/bin/libraries.ps1` lists them (a
/// test reads that file, so the two cannot drift apart).
pub const SETS: [(&str, &[&str]); 4] = [
    ("dlss", &["nvngx_dlss.dll", "nvngx_dlssd.dll"]),
    ("streamline", &["sl.interposer.dll", "sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlssg.dll"]),
    ("fsr", &["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll"]),
    ("xess", &["libxess.dll", "libxess_fg.dll", "libxell.dll"]),
];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct LibSet {
    /// "dlss", "streamline", "fsr" or "xess".
    pub name: &'static str,
    /// The files of the set that are not in its folder.
    pub missing: Vec<&'static str>,
}

impl LibSet {
    pub fn found(&self) -> bool {
        self.missing.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Libs {
    pub sets: Vec<LibSet>,
    /// `libraries.ps1` is in `bin\`: the missing ones can be fetched.
    pub can_fetch: bool,
}

impl Libs {
    pub fn get(&self, name: &str) -> Option<&LibSet> {
        self.sets.iter().find(|s| s.name == name)
    }
}

pub fn check(bin: &Path) -> Libs {
    let sets = SETS
        .iter()
        .map(|(name, files)| LibSet { name, missing: files.iter().copied().filter(|f| !bin.join(name).join(f).is_file()).collect() })
        .collect();
    Libs { sets, can_fetch: bin.join("libraries.ps1").is_file() }
}

/// The PowerShell command that downloads the missing sets with `libraries.ps1`'s own
/// `Get-UpscalerLibraries`, its questions answered yes (a function named `Read-Host` comes
/// before the cmdlet of that name).
pub fn fetch_command(bin: &Path) -> String {
    let bin = bin.to_string_lossy().replace('\'', "''");
    format!(
        "$ErrorActionPreference = 'Continue'; . '{bin}\\libraries.ps1'; function Read-Host {{ param($Prompt) Write-Host \"$Prompt y\"; 'y' }}; Get-UpscalerLibraries '{bin}'"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_per_set() {
        let d = tempfile::tempdir().unwrap();
        let libs = check(d.path());
        assert!(!libs.sets.iter().any(LibSet::found) && !libs.can_fetch);
        assert_eq!(libs.get("dlss").unwrap().missing, vec!["nvngx_dlss.dll", "nvngx_dlssd.dll"]);
        std::fs::create_dir_all(d.path().join("dlss")).unwrap();
        std::fs::write(d.path().join("dlss").join("nvngx_dlss.dll"), b"").unwrap();
        std::fs::write(d.path().join("dlss").join("nvngx_dlssd.dll"), b"").unwrap();
        assert!(check(d.path()).get("dlss").unwrap().found());
    }

    #[test]
    fn the_sets_are_those_of_libraries_ps1() {
        let ps1 = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../package/bin/libraries.ps1")).unwrap();
        for (name, files) in SETS {
            assert!(ps1.contains(&format!("name  = '{name}'")) || ps1.contains(&format!("name    = '{name}'")), "{name}");
            for f in files {
                assert!(ps1.contains(&format!("'{f}'")), "{f} is not in libraries.ps1");
            }
        }
        assert!(ps1.contains("function Get-UpscalerLibraries([string]$Bin)"));
    }

    #[test]
    fn the_fetch_command_quotes_the_folder() {
        assert!(fetch_command(Path::new(r"D:\It's\bin")).contains(r"'D:\It''s\bin\libraries.ps1'"));
    }
}
