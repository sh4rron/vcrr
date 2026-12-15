#[path = "../build_support/icon_res.rs"]
mod icon_res;

use std::path::Path;

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// Walks a `.res`: (type, name, data) of each entry after the empty first one.
fn entries(res: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
    assert_eq!(&res[..8], &[0, 0, 0, 0, 32, 0, 0, 0], "the empty first entry");
    let mut at = 32;
    let mut out = Vec::new();
    while at < res.len() {
        let size = u32_at(res, at) as usize;
        assert_eq!(u32_at(res, at + 4), 32, "header size");
        assert_eq!(u16_at(res, at + 8), 0xFFFF);
        assert_eq!(u16_at(res, at + 12), 0xFFFF);
        let data = res[at + 32..at + 32 + size].to_vec();
        out.push((u16_at(res, at + 10), u16_at(res, at + 14), data));
        at = (at + 32 + size).next_multiple_of(4);
    }
    assert_eq!(at, res.len());
    out
}

#[test]
fn the_shipped_icons_make_one_group_of_png_images_with_their_sizes() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/assets/icon");
    let res = icon_res::icon_res(&dir);
    let all = entries(&res);
    let sizes = icon_res::SIZES;
    assert_eq!(all.len(), sizes.len() + 1);
    for (i, (kind, name, data)) in all[..sizes.len()].iter().enumerate() {
        assert_eq!((*kind, *name), (3, (i + 1) as u16), "RT_ICON {i}");
        assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
        let width = u32::from_be_bytes(data[16..20].try_into().unwrap());
        assert_eq!(width, sizes[i], "icon-{}.png is {width} wide", sizes[i]);
    }
    let (kind, name, group) = &all[sizes.len()];
    assert_eq!((*kind, *name), (14, icon_res::GROUP_ID));
    assert_eq!((u16_at(group, 0), u16_at(group, 2), u16_at(group, 4)), (0, 1, sizes.len() as u16));
    for (i, size) in sizes.iter().enumerate() {
        let e = 6 + 14 * i;
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        assert_eq!((group[e], group[e + 1]), (dim, dim));
        assert_eq!(u32_at(group, e + 8) as usize, all[i].2.len(), "bytes of icon {i}");
        assert_eq!(u16_at(group, e + 12), (i + 1) as u16, "id of icon {i}");
    }
}
