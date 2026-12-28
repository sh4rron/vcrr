//! The small performance panel: one line in the style of the others, the frame rate (and with frame
//! generation the rate shown), then unless hidden the frame time and the 1 % low.

use super::super::panels;
use super::canvas::{Align, Canvas};
use super::paint::{O_GREY, O_WHITE, Snapshot};

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small panel, VCRR's: a midnight-slate baby-blue pill showing `VCRR by sh4rron`,
/// native FPS, FG FPS (when active), and frame time in ms.
#[inline(never)]
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = (scale(height) * panels::scale()).clamp(0.55, 2.4);
    const BG_NAVY: [u8; 3] = [11, 15, 23];
    const BABY_BLUE: [u8; 3] = [137, 207, 240];
    const BABY_BLUE_LIGHT: [u8; 3] = [184, 230, 255];
    const BABY_BLUE_DEEP: [u8; 3] = [94, 178, 230];
    const TEXT_ICE: [u8; 3] = [194, 214, 232];
    const STATUS_GREEN: [u8; 3] = [61, 220, 151];
    const STATUS_AMBER: [u8; 3] = [255, 194, 75];
    const STATUS_CORAL: [u8; 3] = [255, 127, 142];

    // Compact groups: native FPS, optional FG FPS (baby blue), and frame time ms.
    let mut groups: Vec<(String, [u8; 3], &str, [u8; 3])> = vec![(format!("{:.0}", s.fps), O_WHITE, "FPS", O_GREY)];
    if s.generation.0 > 1 {
        groups.push((format!("{:.0}", s.screen_fps), BABY_BLUE_LIGHT, "FG", BABY_BLUE));
    }
    groups.push((format!("{:.1}", s.frame_ms), TEXT_ICE, "ms", O_GREY));

    let (h, pad, dot, gap, unit_gap, figure_size, unit_size) = (34.0, 14.0, 3.5, 9.5, 3.5, 14.5, 11.0);
    // Drawn on a wide picture first, then cut to what it took.
    let mut c = Canvas::new((1100.0 * k).ceil() as u32, (h * k).ceil() as u32);
    c.k = k;
    c.sleek = true;
    // The texts' cells: Segoe UI Variable's is about 1.33 of its size; each centred on the capsule.
    let top = |size: f32| (h - size * 1.33) / 2.0;
    let mut items: Vec<(f32, f32, String, [u8; 3], i32, f32)> = Vec::new();
    let mut x = pad + 3.0 + 8.0;
    let mut lines = Vec::new();

    // Brand prefix: "VCRR by sh4rron" in baby blue + hairline divider.
    let w_brand = measure(&mut c, unit_size, 700, "VCRR");
    items.push((x, top(unit_size) + 0.5, "VCRR".to_owned(), BABY_BLUE_LIGHT, 700, unit_size));
    x += w_brand + 4.5;
    let w_by = measure(&mut c, unit_size, 500, "by sh4rron");
    items.push((x, top(unit_size) + 0.5, "by sh4rron".to_owned(), BABY_BLUE, 500, unit_size));
    x += w_by;
    lines.push(x + gap);
    x += gap * 2.0 + 1.0;

    // Health dot right before FPS.
    let dot_x = x + dot;
    let eff_fps = if s.generation.0 > 1 { s.screen_fps } else { s.fps };
    let dot_color = if eff_fps >= 58.0 {
        STATUS_GREEN
    } else if eff_fps >= 40.0 {
        STATUS_AMBER
    } else {
        STATUS_CORAL
    };
    x += dot * 2.0 + 8.0;

    for (i, (value, colour, unit, unit_col)) in groups.iter().enumerate() {
        if i > 0 {
            lines.push(x + gap);
            x += gap * 2.0 + 1.0;
        }
        let w = measure(&mut c, figure_size, 600, value);
        items.push((x, top(figure_size), value.clone(), *colour, 600, figure_size));
        x += w + unit_gap;
        let w = measure(&mut c, unit_size, 500, unit);
        items.push((x, top(unit_size) + 1.2, (*unit).to_owned(), *unit_col, 500, unit_size));
        x += w;
    }
    let width = x + pad;
    c.round_rect(0.5 * k, 0.5 * k, (width - 1.0) * k, (h - 1.0) * k, h / 2.0 * k, BG_NAVY, 0.92, BABY_BLUE, 0.36);
    c.grad_bar(pad * k, (h / 2.0 - 7.5) * k, 3.0 * k, 15.0 * k, 1.5 * k, BABY_BLUE_DEEP, BABY_BLUE_LIGHT, 1.0, None);
    c.dot(dot_x * k, h / 2.0 * k, dot * k, dot_color);
    for line in lines {
        c.round_rect(line * k, (h / 2.0 - 7.0) * k, 1.0 * k, 14.0 * k, 0.5 * k, BABY_BLUE, 0.24, BABY_BLUE, 0.0);
    }
    for (x, y, text, colour, weight, size) in items {
        c.text(x * k, y * k, size * k, weight, colour, 1.0, Align::Left, &text);
    }
    let w = ((width * k).ceil() as u32).min(c.w);
    let hh = c.h;
    let mut out = Canvas::new(w, hh);
    out.k = k;
    for row in 0..hh {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}

/// The width in reference units a text takes, drawn off the picture.
fn measure(c: &mut Canvas, size: f32, weight: i32, text: &str) -> f32 {
    let k = c.k;
    c.text(-1.0e6, -1.0e6, size * k, weight, O_WHITE, 1.0, Align::Left, text) / k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel over a picture-like backdrop, written as `VCRR_PANEL_PREVIEW` (a PNG) to look at
    /// (`cargo test -p vcrr-gpu preview_small_panel -- --ignored`).
    #[test]
    #[ignore = "writes a picture to look at"]
    fn preview_small_panel() {
        let snap = Snapshot {
            fps: 47.0,
            frame_ms: 21.3,
            low1_fps: 38.0,
            generation: (2, false),
            screen_fps: 94.0,
            counted: true,
            height: 1080,
        };
        crate::overlay::panels::set("panel_small_detail", "1");
        let c = paint(&snap, 1080);
        let (w, h) = (c.w + 80, c.h + 60);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                // A sunset: orange to violet, brighter on the right, under the premultiplied panel.
                let t = x as f32 / w as f32;
                let back = [200.0 + 50.0 * t, 110.0 - 40.0 * t, 90.0 + 100.0 * t];
                let (px, py) = (x as i64 - 40, y as i64 - 30);
                let i = ((y * w + x) * 3) as usize;
                for ch in 0..3 {
                    let mut v = back[ch];
                    if px >= 0 && py >= 0 && (px as u32) < c.w && (py as u32) < c.h {
                        let j = ((py as u32 * c.w + px as u32) * 4) as usize;
                        let a = f32::from(c.px[j + 3]) / 255.0;
                        v = f32::from(c.px[j + ch]) + v * (1.0 - a);
                    }
                    rgb[i + ch] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let path = std::env::var("VCRR_PANEL_PREVIEW").unwrap_or_else(|_| "vcrr-panel.png".to_owned());
        std::fs::write(&path, png(w, h, &rgb)).unwrap();
    }

    /// An RGB picture as a PNG, its data in stored (uncompressed) blocks.
    fn png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
        fn crc(bytes: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in bytes {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            let c = crc(&out[start..]);
            out.extend_from_slice(&c.to_be_bytes());
        }
        let mut raw = Vec::new();
        for row in rgb.chunks((w * 3) as usize) {
            raw.push(0);
            raw.extend_from_slice(row);
        }
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (i, b) in blocks.iter().enumerate() {
            z.push(u8::from(i + 1 == blocks.len()));
            z.extend_from_slice(&(b.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
            z.extend_from_slice(b);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&(b << 16 | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }
}
