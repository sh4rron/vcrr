//! Packs the launcher's icon, VCRR's logo (`docs/assets/vcrr-logo.webp`) on a dark rounded
//! square, from `docs/assets/icon/icon-<size>.png` into `icons/icon.ico` before `tauri-build` embeds it.
//! The .ico holds the PNGs as they are (Windows Vista and later read PNG entries).
//! `icons/` is git-ignored.

use std::path::Path;

/// The sizes Windows asks for: title bar and taskbar (16-48) and Explorer's large views (256).
const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("icons");
    std::fs::create_dir_all(&dir).expect("creating icons/");
    let pngs = SIZES.map(|s| {
        let path = root.join("../../docs/assets/icon").join(format!("icon-{s}.png"));
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
    });
    let ico = ico(&pngs);
    let path = dir.join("icon.ico");
    if std::fs::read(&path).ok().as_deref() != Some(&ico[..]) {
        std::fs::write(&path, ico).expect("writing icons/icon.ico");
    }
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=vcrr-launcher=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build();
}

/// An .ico of PNG entries; each entry's size comes from its PNG header (IHDR width and height).
fn ico(pngs: &[Vec<u8>]) -> Vec<u8> {
    let mut head = vec![0, 0, 1, 0];
    head.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len();
    for png in pngs {
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.len() > 24, "not a PNG");
        let dim = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        let byte = |v: u32| if v >= 256 { 0 } else { v as u8 };
        head.extend_from_slice(&[byte(dim(16)), byte(dim(20)), 0, 0]);
        head.extend_from_slice(&1u16.to_le_bytes());
        head.extend_from_slice(&32u16.to_le_bytes());
        head.extend_from_slice(&(png.len() as u32).to_le_bytes());
        head.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += png.len();
    }
    for png in pngs {
        head.extend_from_slice(png);
    }
    head
}
