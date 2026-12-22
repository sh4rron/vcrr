//! Reflex 2 Frame Warp: VCRR does not ship NVIDIA's `nvngx_latewarp.dll`. The player's Download fetches the
//! community GraphicsMods archive that carries it (as other builds' launchers do), and only the file whose SHA-256
//! is [`PIN`] is kept; or the player picks a copy of their own (Add file). It goes into `bin\reflex2` (where
//! `vcrr_gpu::framewarp` looks); Apply turns `frame_warp` on in settings.ini's `[layer]` for the next Play.

use std::path::{Path, PathBuf};

/// The file NGX loads for Reflex 2's late warp (feature 15).
pub const DLL: &str = "nvngx_latewarp.dll";

/// The archive Download fetches, and the SHA-256 of the one library taken from it (NVIDIA's Reflex 2 late warp
/// as The Finals ships it; the same pin other builds' launchers check).
pub const URL: &str = "https://github.com/squatmaster420/GraphicsMods/releases/download/americas/reflex2-latewarp.7z";
pub const PIN: &str = "4cd075c1602458f731480db39c8c84965fb15c36e77c5ecc3304a6c199a893d2";

/// The SHA-256 of `bytes`, as lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The PowerShell command that downloads [`URL`] into `work` and unpacks it there with Windows' own tar.
pub fn fetch_command(work: &Path) -> String {
    let work = work.to_string_lossy().replace('\'', "''");
    format!(
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
         [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Remove-Item -Recurse -Force -LiteralPath '{work}' -ErrorAction SilentlyContinue; \
         New-Item -ItemType Directory -Force -Path '{work}\\x' | Out-Null; \
         Write-Host 'downloading'; \
         Invoke-WebRequest -UseBasicParsing -Uri '{URL}' -OutFile '{work}\\reflex2.7z'; \
         Write-Host 'unpacking'; \
         & tar.exe -xf '{work}\\reflex2.7z' -C '{work}\\x'; \
         if ($LASTEXITCODE -ne 0) {{ throw 'tar could not unpack the archive' }}; \
         Write-Host 'unpacked'"
    )
}

/// After [`fetch_command`]: the unpacked library whose SHA-256 is [`PIN`] put in place; the work folder removed.
pub fn take_fetched(bin: &Path, work: &Path) -> Result<(), String> {
    let found = find(&work.join("x"), 6).ok_or_else(|| "reflex2-not-in-archive".to_string())?;
    let bytes = std::fs::read(&found).map_err(|e| e.to_string())?;
    let result = if sha256(&bytes) != PIN {
        Err("reflex2-checksum".to_string())
    } else if let Some(why) = refuse(DLL, &bytes) {
        Err(why.to_string())
    } else {
        put(bin, &bytes)
    };
    let _ = std::fs::remove_dir_all(work);
    result
}

/// The first `nvngx_latewarp.dll` under `dir`, at most `depth` folders down.
fn find(dir: &Path, depth: usize) -> Option<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    if let Some(hit) = entries.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DLL))) {
        return Some(hit.clone());
    }
    if depth == 0 {
        return None;
    }
    entries.iter().filter(|p| p.is_dir()).find_map(|p| find(p, depth - 1))
}

/// Where `vcrr.exe` looks for the file.
pub fn dir(bin: &Path) -> PathBuf {
    bin.join("reflex2")
}

/// Whether the library is in place.
pub fn installed(bin: &Path) -> bool {
    dir(bin).join(DLL).is_file()
}

/// Whether settings.ini asks for the warp.
pub fn on(ini: &Path) -> bool {
    crate::title::get(ini, "frame_warp").is_some_and(|v| v.eq_ignore_ascii_case("on"))
}

/// Why `bytes` (a file named `name`) is not NVIDIA's late warp library: a Windows DLL (MZ, PE) named
/// `nvngx_latewarp.dll` whose version information names NVIDIA. None where it is.
pub fn refuse(name: &str, bytes: &[u8]) -> Option<&'static str> {
    if !name.eq_ignore_ascii_case(DLL) {
        return Some("reflex2-name");
    }
    not_nvidia(bytes, 256 << 20).map(|dll| if dll { "reflex2-not-nvidia" } else { "reflex2-not-dll" })
}

/// Whether `bytes` are not a Windows DLL (MZ, PE) of at most `most` bytes whose version information names
/// NVIDIA: `Some(true)` for another maker's DLL, `Some(false)` for no DLL at all, none for NVIDIA's.
pub fn not_nvidia(bytes: &[u8], most: usize) -> Option<bool> {
    if bytes.len() < 0x400 || bytes.len() > most || &bytes[..2] != b"MZ" {
        return Some(false);
    }
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap_or_default()) as usize;
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Some(false);
    }
    let nvidia: Vec<u8> = "NVIDIA Corporation".encode_utf16().flat_map(u16::to_le_bytes).collect();
    if !bytes.windows(nvidia.len()).any(|w| w == nvidia) {
        return Some(true);
    }
    None
}

/// Copies `from` into `bin\reflex2` after [`refuse`] lets it through.
pub fn add(bin: &Path, from: &Path) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    let name = from.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if let Some(why) = refuse(name, &bytes) {
        return Err(why.into());
    }
    put(bin, &bytes)
}

/// `bytes` written as `bin\reflex2\nvngx_latewarp.dll`, whole or not at all.
fn put(bin: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = dir(bin);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{DLL}.part"));
    std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, dir.join(DLL)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{refuse, sha256, take_fetched};

    #[test]
    fn a_fetched_library_is_kept_only_with_the_pinned_checksum() {
        let d = std::env::temp_dir().join(format!("vcrr-r2-{}", std::process::id()));
        let (bin, work) = (d.join("bin"), d.join("work"));
        std::fs::create_dir_all(work.join("x").join("reflex2-latewarp")).unwrap();
        std::fs::write(work.join("x").join("reflex2-latewarp").join("nvngx_latewarp.dll"), dll("NVIDIA Corporation")).unwrap();
        assert_eq!(take_fetched(&bin, &work), Err("reflex2-checksum".into()));
        assert!(!bin.join("reflex2").join("nvngx_latewarp.dll").exists() && !work.exists());
        std::fs::create_dir_all(work.join("x")).unwrap();
        assert_eq!(take_fetched(&bin, &work), Err("reflex2-not-in-archive".into()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    fn dll(company: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b.extend(company.encode_utf16().flat_map(u16::to_le_bytes));
        b
    }

    #[test]
    fn only_nvidias_late_warp_library_is_taken() {
        assert_eq!(refuse("nvngx_latewarp.dll", &dll("NVIDIA Corporation")), None);
        assert_eq!(refuse("NVNGX_LATEWARP.DLL", &dll("NVIDIA Corporation")), None);
        assert_eq!(refuse("other.dll", &dll("NVIDIA Corporation")), Some("reflex2-name"));
        assert_eq!(refuse("nvngx_latewarp.dll", &dll("Someone Else")), Some("reflex2-not-nvidia"));
        assert_eq!(refuse("nvngx_latewarp.dll", b"not a dll"), Some("reflex2-not-dll"));
        let mut no_pe = dll("NVIDIA Corporation");
        no_pe[0x80] = b'X';
        assert_eq!(refuse("nvngx_latewarp.dll", &no_pe), Some("reflex2-not-dll"));
    }
}
