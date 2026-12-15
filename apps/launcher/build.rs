//! Draws the launcher's icon (a blue rounded square with a white play mark) into
//! `icons/icon.ico` before `tauri-build` embeds it: the repository keeps no binary images, so
//! the icon is made from these few lines at every build. `icons/` is git-ignored.

use std::path::Path;

/// The sizes Windows asks for: title bar and taskbar (16-48) and Explorer's large views (256).
const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
    std::fs::create_dir_all(&dir).expect("creating icons/");
    let ico = ico(&SIZES.map(|s| (s, draw(s))));
    let path = dir.join("icon.ico");
    if std::fs::read(&path).ok().as_deref() != Some(&ico[..]) {
        std::fs::write(&path, ico).expect("writing icons/icon.ico");
    }
    println!("cargo:rerun-if-changed=build.rs");
    tauri_build::build();
}

/// Straight (not premultiplied) RGBA rows, top row first, drawn on a 32x32 grid.
fn draw(size: u32) -> Vec<[u8; 4]> {
    const SUB: u32 = 4; // 4x4 samples a pixel
    let scale = 32.0 / size as f32;
    let mut out = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut cover, mut rgb) = (0.0f32, [0.0f32; 3]);
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let x = (px as f32 + (sx as f32 + 0.5) / SUB as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SUB as f32) * scale;
                    if !in_rounded_square(x, y) {
                        continue;
                    }
                    // Top (#4aa3ff) to bottom (#0a6cf0).
                    let t = (y / 32.0).clamp(0.0, 1.0);
                    let mut c = [lerp(74.0, 10.0, t), lerp(163.0, 108.0, t), lerp(255.0, 240.0, t)];
                    if in_play(x, y) {
                        c = [255.0, 255.0, 255.0];
                    }
                    cover += 1.0;
                    for (acc, ch) in rgb.iter_mut().zip(c) {
                        *acc += ch;
                    }
                }
            }
            let n = (SUB * SUB) as f32;
            if cover == 0.0 {
                out.push([0, 0, 0, 0]);
            } else {
                let px = rgb.map(|v| (v / cover).round() as u8);
                out.push([px[0], px[1], px[2], (cover / n * 255.0).round() as u8]);
            }
        }
    }
    out
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The 30x30 square at (1,1) with corners of radius 8 (the squircle-like look of app icons).
fn in_rounded_square(x: f32, y: f32) -> bool {
    let (lo, hi, r) = (1.0, 31.0, 8.0);
    if !(lo..=hi).contains(&x) || !(lo..=hi).contains(&y) {
        return false;
    }
    let cx = x.clamp(lo + r, hi - r);
    let cy = y.clamp(lo + r, hi - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// A play triangle pointing right, (12.5, 9.5) (12.5, 22.5) (23, 16), with its edges pulled in
/// by a hair so small sizes stay crisp.
fn in_play(x: f32, y: f32) -> bool {
    let (ax, ay, bx, by, cx, cy) = (12.5f32, 9.5f32, 12.5f32, 22.5f32, 23.0f32, 16.0f32);
    let side = |px: f32, py: f32, qx: f32, qy: f32| (qx - px) * (y - py) - (qy - py) * (x - px);
    let (d1, d2, d3) = (side(ax, ay, bx, by), side(bx, by, cx, cy), side(cx, cy, ax, ay));
    (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0) || (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0)
}

/// An .ico of 32-bit bitmaps (each a BITMAPINFOHEADER, the pixels bottom row first in BGRA,
/// then an all-clear AND mask).
fn ico(images: &[(u32, Vec<[u8; 4]>)]) -> Vec<u8> {
    let mut head = Vec::new();
    let mut body = Vec::new();
    head.extend_from_slice(&[0, 0, 1, 0]);
    head.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let data_start = 6 + 16 * images.len();
    for (size, pixels) in images {
        let mask_row = size.div_ceil(32) * 4;
        let mut bmp = Vec::new();
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&size.to_le_bytes());
        bmp.extend_from_slice(&(size * 2).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(size * size * 4 + mask_row * size).to_le_bytes());
        bmp.extend_from_slice(&[0; 16]);
        for row in pixels.chunks(*size as usize).rev() {
            for [r, g, b, a] in row {
                bmp.extend_from_slice(&[*b, *g, *r, *a]);
            }
        }
        bmp.resize(bmp.len() + (mask_row * size) as usize, 0);

        let dim = if *size >= 256 { 0 } else { *size as u8 };
        head.extend_from_slice(&[dim, dim, 0, 0]);
        head.extend_from_slice(&1u16.to_le_bytes());
        head.extend_from_slice(&32u16.to_le_bytes());
        head.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        head.extend_from_slice(&((data_start + body.len()) as u32).to_le_bytes());
        body.extend_from_slice(&bmp);
    }
    head.extend_from_slice(&body);
    head
}
