//! DLSS 5 neural rendering (experimental, RTX 40 and 50 cards): VCRR does not ship `nvngx_dlssnr.dll`. The player
//! picks a copy of their own (Add file); it goes into `bin\dlss5`, where `vcrr_gpu::dlss5` checks it again and runs
//! it. RTX 50 cards take NVIDIA's signed file, RTX 40 cards the one known file ([`PIN_40`]). The switch passes
//! `VCRR_DLSS5=1` at the next Play.

use std::path::{Path, PathBuf};

pub const DLL: &str = "nvngx_dlssnr.dll";
/// The SHA-256 of the one file RTX 40 cards take; `vcrr_gpu::dlss5` checks the same one.
const PIN_40: &str = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed";
/// The largest file taken (NVIDIA's is about 260 MB).
const MOST: usize = 512 << 20;

fn file(bin: &Path) -> PathBuf {
    bin.join("dlss5").join(DLL)
}

pub fn installed(bin: &Path) -> bool {
    file(bin).is_file()
}

/// Whether a card of `rtx_generation` runs it.
pub fn runs_on(nvidia: bool, rtx_generation: Option<u32>) -> bool {
    nvidia && matches!(rtx_generation, Some(4 | 5))
}

/// Why `bytes` (a file named `name`) is not the model for this card; none where it is.
fn refuse(name: &str, bytes: &[u8], rtx_generation: Option<u32>) -> Option<&'static str> {
    if !name.eq_ignore_ascii_case(DLL) {
        return Some("dlss5-name");
    }
    if rtx_generation == Some(4) {
        return (crate::reflex2::sha256(bytes) != PIN_40).then_some("dlss5-not-40");
    }
    crate::reflex2::not_nvidia(bytes, MOST).map(|_| "dlss5-not-nvidia")
}

/// Copies `from` into `bin\dlss5` after [`refuse`] lets it through, whole or not at all.
pub fn add(bin: &Path, from: &Path, rtx_generation: Option<u32>) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    if let Some(why) = refuse(from.file_name().and_then(|n| n.to_str()).unwrap_or_default(), &bytes, rtx_generation) {
        return Err(why.into());
    }
    let to = file(bin);
    std::fs::create_dir_all(bin.join("dlss5")).map_err(|e| e.to_string())?;
    let part = to.with_extension("part");
    std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_card_takes_its_own_model_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut dll = vec![0u8; 0x400];
        dll[..2].copy_from_slice(b"MZ");
        dll[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        dll[0x80..0x84].copy_from_slice(b"PE\0\0");
        let from = dir.path().join(DLL);
        std::fs::write(&from, &dll).unwrap();
        assert_eq!(add(dir.path(), &from, Some(5)), Err("dlss5-not-nvidia".into()));
        assert!(!installed(dir.path()));
        dll.extend("NVIDIA Corporation".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(refuse("other.dll", &dll, Some(5)), Some("dlss5-name"));
        std::fs::write(&from, &dll).unwrap();
        assert_eq!(add(dir.path(), &from, Some(5)), Ok(()));
        assert!(installed(dir.path()));
        // An RTX 40 card takes the one known file, not just any with NVIDIA's name in it.
        assert_eq!(refuse(DLL, &dll, Some(4)), Some("dlss5-not-40"));
        assert!(runs_on(true, Some(5)) && runs_on(true, Some(4)) && !runs_on(true, Some(3)) && !runs_on(false, None));
    }
}
