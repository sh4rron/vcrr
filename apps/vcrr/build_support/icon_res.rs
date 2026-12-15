//! The program's icon as a compiled resource file (`.res`) for MSVC's linker, made from
//! `docs/assets/icon/icon-<size>.png` (VCRR's logo): one RT_ICON per size, holding the PNG as
//! it is (Windows Vista and later read PNG icon images), and the RT_GROUP_ICON (id 1) that
//! Explorer and the taskbar show. No resource compiler is needed: the format is written here.

use std::path::Path;

/// The sizes Windows asks for: title bar and taskbar (16-48) and Explorer's large views (256).
pub const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
/// The group's id; `LoadIconW(module, 1)` finds it.
pub const GROUP_ID: u16 = 1;
const LANG_EN_US: u16 = 0x0409;

/// Reads the PNGs under `dir` and returns the `.res` bytes.
pub fn icon_res(dir: &Path) -> Vec<u8> {
    let pngs: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|s| {
            let path = dir.join(format!("icon-{s}.png"));
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::read(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
        })
        .collect();
    res(&pngs)
}

/// The `.res` of these PNG images: the empty first entry, an RT_ICON for each (ids 1..), then
/// their RT_GROUP_ICON.
pub fn res(pngs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    for (i, png) in pngs.iter().enumerate() {
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.len() > 24, "not a PNG");
        let dim = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        let byte = |v: u32| if v >= 256 { 0 } else { v as u8 };
        let id = (i + 1) as u16;
        entry(&mut out, RT_ICON, id, 0x1010, LANG_EN_US, png);
        group.extend_from_slice(&[byte(dim(16)), byte(dim(20)), 0, 0]);
        group.extend_from_slice(&1u16.to_le_bytes());
        group.extend_from_slice(&32u16.to_le_bytes());
        group.extend_from_slice(&(png.len() as u32).to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut out, RT_GROUP_ICON, GROUP_ID, 0x1030, LANG_EN_US, &group);
    out
}

/// One resource: a 32-byte header with a numeric type and name, then the data padded to
/// four bytes.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, lang: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&name.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&lang.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}
