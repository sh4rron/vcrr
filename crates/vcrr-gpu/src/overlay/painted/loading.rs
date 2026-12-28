//! Animated top-center loading banner shown only while shaders and pipelines
//! compile or load from cache. Hidden immediately once ready so gameplay pays
//! zero GPU or CPU cost.

use super::canvas::{Align, Canvas};
use super::small;

const CARD_W: f32 = 588.0;
const CARD_H: f32 = 104.0;
const PAD_X: f32 = 18.0;
const RADIUS: f32 = 16.0;

const BG_DARK: [u8; 3] = [13, 11, 20];
const TRACK_DARK: [u8; 3] = [38, 33, 54];
const BORDER_CYAN: [u8; 3] = [79, 227, 240];
const TEXT_WHITE: [u8; 3] = [247, 242, 238];
const TEXT_MUTED: [u8; 3] = [189, 180, 200];
const TEXT_DIM: [u8; 3] = [149, 140, 163];
const ACCENT_CYAN: [u8; 3] = [79, 227, 240];
const ACCENT_SUNSET: [u8; 3] = [255, 162, 122];
const ACCENT_MAGENTA: [u8; 3] = [255, 95, 162];

/// Rotating chill messages during first-time shader/pipeline compilation.
/// Pure ASCII so Windows GDI always renders crisp glyphs with zero missing boxes.
const COMPILE_LINES: [&str; 6] = [
    "hold on bruh, cooking shaders rn... first time takes a min, after ts it's way faster frfr",
    "lowkey compiling pipelines so the city stops stuttering later, trust the process",
    "first launch tax rn... grab a drink, next boot is way faster no cap",
    "building the shader cache once... zero graphics nerfed, pure fps gains incoming",
    "locking in the pipelines... your gpu is gonna thank us in a sec fr",
    "almost cooked... caching these once so gameplay stays butter smooth",
];

/// Rotating chill messages when loading already-cached pipelines.
const CACHE_LINES: [&str; 3] = [
    "loading your cached shaders... way faster this time frfr",
    "warming up the shader cache rn, almost locked in no cap",
    "speedrunning shader load... hold tight for a sec",
];

/// Picks the rotating line for `tick` (at 250 ms per tick, rotates every ~4 s).
pub(super) fn message_for(loading_cache: bool, tick: u64) -> &'static str {
    let slot = (tick / 16) as usize;
    if loading_cache {
        CACHE_LINES[slot % CACHE_LINES.len()]
    } else {
        COMPILE_LINES[slot % COMPILE_LINES.len()]
    }
}

/// Paints the animated `VCRR by sh4rron` pipeline loading card for a screen `height` pixels tall.
#[inline(never)]
pub(super) fn paint(made: u64, of: u64, loading_cache: bool, tick: u64, height: u32) -> Canvas {
    let k = small::scale(height).clamp(0.55, 2.4);
    let w_px = (CARD_W * k).ceil() as u32;
    let h_px = (CARD_H * k).ceil() as u32;
    let mut c = Canvas::new(w_px, h_px);
    c.k = k;
    c.sleek = true;

    // Rounded dark obsidian glass card with crisp cyan-tinted edge.
    c.round_rect(
        0.5 * k,
        0.5 * k,
        (CARD_W - 1.0) * k,
        (CARD_H - 1.0) * k,
        RADIUS * k,
        BG_DARK,
        0.92,
        BORDER_CYAN,
        0.26,
    );

    // Subtle top gradient accent strip.
    c.grad_bar(
        PAD_X * k,
        1.5 * k,
        (CARD_W - 2.0 * PAD_X) * k,
        2.5 * k,
        1.25 * k,
        ACCENT_SUNSET,
        ACCENT_CYAN,
        0.90,
        None,
    );

    // Animated 3-dot wave pulse on the left of the header.
    let dot_colors = [ACCENT_CYAN, ACCENT_SUNSET, ACCENT_MAGENTA];
    let phase = (tick % 6) as usize;
    for (i, &col) in dot_colors.iter().enumerate() {
        let active = phase == i || phase == (i + 1) % 6;
        let radius = if phase == i { 3.6 } else { 2.8 };
        let alpha = if phase == i {
            1.0
        } else if active {
            0.55
        } else {
            0.22
        };
        c.dot_alpha((PAD_X + 4.0 + i as f32 * 10.0) * k, 25.0 * k, radius * k, col, alpha);
    }

    // Left brand: "VCRR by sh4rron".
    let brand_x = PAD_X + 36.0;
    let vcrr_w = c.text(brand_x * k, 15.0 * k, 15.5 * k, 700, TEXT_WHITE, 1.0, Align::Left, "VCRR") / k;
    c.text(
        (brand_x + vcrr_w + 6.0) * k,
        17.0 * k,
        13.0 * k,
        600,
        ACCENT_CYAN,
        0.95,
        Align::Left,
        "by sh4rron",
    );

    // Right status + animated dots + progress counter.
    let dots = match tick % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    let verb = if loading_cache { "Loading cache" } else { "Compiling shaders" };
    let counter = if of > 0 {
        let pct = (made.min(of) * 100) / of;
        format!("{made} / {of} ({pct}%)")
    } else {
        "starting".to_owned()
    };
    let status = format!("{verb}{dots}");
    let status_w = measure(&mut c, 12.0, 500, &status);
    let count_w = measure(&mut c, 13.0, 600, &counter);
    let right_edge = CARD_W - PAD_X;
    c.text(
        (right_edge - count_w) * k,
        16.5 * k,
        13.0 * k,
        600,
        TEXT_WHITE,
        1.0,
        Align::Left,
        &counter,
    );
    c.text(
        (right_edge - count_w - 10.0 - status_w) * k,
        17.5 * k,
        12.0 * k,
        500,
        TEXT_DIM,
        1.0,
        Align::Left,
        &status,
    );

    // Animated gradient progress bar with sliding shimmer highlight.
    let bar_x = PAD_X;
    let bar_y = 47.0;
    let bar_w = CARD_W - 2.0 * PAD_X;
    let bar_h = 8.0;
    c.round_rect(
        bar_x * k,
        bar_y * k,
        bar_w * k,
        bar_h * k,
        (bar_h * 0.5) * k,
        TRACK_DARK,
        0.95,
        TEXT_WHITE,
        0.08,
    );
    let shimmer_t = (tick % 16) as f32 / 15.0;
    if of > 0 {
        let frac = (made as f32 / of as f32).clamp(0.0, 1.0);
        let fill_w = (bar_w * frac).max(14.0).min(bar_w);
        let shimmer_x = (bar_x - 36.0 + (fill_w + 72.0) * shimmer_t) * k;
        c.grad_bar(
            bar_x * k,
            bar_y * k,
            fill_w * k,
            bar_h * k,
            (bar_h * 0.5) * k,
            ACCENT_CYAN,
            ACCENT_MAGENTA,
            1.0,
            Some((shimmer_x, 38.0 * k)),
        );
    } else {
        // Indeterminate neon glider before the first batch count arrives.
        let seg_w = 148.0;
        let bounce = if (tick / 16) % 2 == 0 { shimmer_t } else { 1.0 - shimmer_t };
        let seg_x = bar_x + (bar_w - seg_w) * bounce;
        c.grad_bar(
            seg_x * k,
            bar_y * k,
            seg_w * k,
            bar_h * k,
            (bar_h * 0.5) * k,
            ACCENT_CYAN,
            ACCENT_SUNSET,
            0.95,
            Some(((seg_x + seg_w * 0.5) * k, 40.0 * k)),
        );
    }

    // Bottom rotating chill message with crisp cyan chevron prefix.
    let msg = message_for(loading_cache, tick);
    let arrow_w = c.text(PAD_X * k, 69.0 * k, 12.0 * k, 700, ACCENT_CYAN, 0.95, Align::Left, ">>") / k;
    c.text(
        (PAD_X + arrow_w + 7.0) * k,
        69.0 * k,
        12.0 * k,
        500,
        TEXT_MUTED,
        0.95,
        Align::Left,
        msg,
    );

    c
}

fn measure(c: &mut Canvas, size: f32, weight: i32, text: &str) -> f32 {
    let k = c.k;
    c.text(-1.0e6, -1.0e6, size * k, weight, TEXT_WHITE, 1.0, Align::Left, text) / k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_loading_message_is_plain_ascii_and_fits_the_card() {
        let mut c = Canvas::new((CARD_W * 1.15).ceil() as u32, (CARD_H * 1.15).ceil() as u32);
        c.k = 1.15;
        c.sleek = true;
        let max_msg_w = CARD_W - 2.0 * PAD_X - 24.0;
        for msg in COMPILE_LINES.iter().chain(CACHE_LINES.iter()) {
            assert!(msg.is_ascii(), "non-ASCII glyph risks missing-box tofu in GDI: {msg}");
            assert!(!msg.contains('\u{2014}'), "no em dash: {msg}");
            let w = measure(&mut c, 12.0, 500, msg);
            assert!(w <= max_msg_w, "message overflows card ({w:.1} > {max_msg_w:.1}): {msg}");
        }
    }

    #[test]
    fn messages_rotate_across_ticks_and_canvas_renders_cleanly() {
        assert_ne!(message_for(false, 0), message_for(false, 16));
        assert_ne!(message_for(true, 0), message_for(true, 16));
        let c = paint(420, 1200, false, 7, 1440);
        assert!(c.w > 400 && c.h > 80);
        assert!(c.px.iter().skip(3).step_by(4).any(|&a| a > 200));
        let indet = paint(0, 0, false, 3, 1080);
        assert!(indet.w > 400 && indet.h > 80);
    }

    #[test]
    #[ignore = "writes a preview PNG of the loading banner"]
    fn preview_loading_banner() {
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
        let c = paint(420, 1200, false, 6, 1080);
        let (w, h) = (c.w + 80, c.h + 60);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = x as f32 / w as f32;
                let back = [24.0 + 30.0 * t, 18.0 + 16.0 * t, 42.0 + 36.0 * t];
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
        let path = std::env::var("VCRR_LOADING_PREVIEW").unwrap_or_else(|_| "loading-preview.png".to_owned());
        std::fs::write(&path, out).unwrap();
    }
}
