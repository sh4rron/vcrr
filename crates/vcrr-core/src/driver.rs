//! What the PC's graphics driver is, read without loading it.

use std::path::{Path, PathBuf};

/// Whether NVIDIA's driver is installed: its `nvapi64.dll` in `System32`. DLSS frame generation
/// through Streamline needs it, so the game and the launcher pick Streamline as the default frame
/// pacing where it is there.
pub fn nvidia() -> bool {
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    nvidia_in(&system)
}

/// [`nvidia`] for the Windows folder `system`.
pub fn nvidia_in(system: &Path) -> bool {
    system.join("System32").join("nvapi64.dll").is_file()
}

#[cfg(test)]
mod tests {
    #[test]
    fn nvidia_is_its_driver_dll_in_system32() {
        let d = std::env::temp_dir().join(format!("vcrr-driver-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("System32")).unwrap();
        let without = super::nvidia_in(&d);
        std::fs::write(d.join("System32").join("nvapi64.dll"), b"").unwrap();
        let with = super::nvidia_in(&d);
        let _ = std::fs::remove_dir_all(&d);
        assert!(!without);
        assert!(with);
    }
}
