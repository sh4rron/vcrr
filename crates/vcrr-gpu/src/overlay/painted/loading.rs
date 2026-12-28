//! Animated top-center loading banner shown only while shaders and pipelines
//! compile or load from cache. Hidden immediately once ready so gameplay pays
//! zero GPU or CPU cost.

use super::canvas::{Align, Canvas};
use super::small;

const CARD_W: f32 = 620.0;
const CARD_H: f32 = 104.0;
const PAD: f32 = 12.0;
const BADGE_W: f32 = 112.0;
const RADIUS: f32 = 18.0;

// Signature midnight-slate & baby-blue palette.
const BG_NAVY: [u8; 3] = [11, 15, 23];
const BADGE_BG: [u8; 3] = [20, 32, 46];
const TRACK_BG: [u8; 3] = [21, 30, 42];
const BABY_BLUE: [u8; 3] = [137, 207, 240];       // #89CFF0
const BABY_BLUE_LIGHT: [u8; 3] = [184, 230, 255]; // #B8E6FF
const BABY_BLUE_SOFT: [u8; 3] = [154, 214, 247];  // #9AD6F7
const BABY_BLUE_DEEP: [u8; 3] = [104, 184, 232];  // #68B8E8
const TEXT_WHITE: [u8; 3] = [244, 249, 255];
const TEXT_ICE: [u8; 3] = [194, 214, 232];
const TEXT_MUTED: [u8; 3] = [132, 156, 178];

/// Rotating chill messages during first-time shader/pipeline compilation.
/// Pure ASCII so Windows GDI always renders crisp glyphs with zero missing boxes.
const COMPILE_LINES: [&str; 6] = [
    "hold on bruh, cooking shaders rn... first time takes a min, after ts it's faster frfr",
    "lowkey compiling pipelines so the city stops stuttering later, trust the process",
    "first launch tax rn... grab a drink, next boot is way faster no cap",
    "building shader cache once... zero graphics nerfed, pure fps gains incoming",
    "locking in pipelines... your gpu is gonna thank us in a sec fr",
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

/// Paints the animated split-badge `VCRR by sh4rron` baby-blue pipeline loading card.
#[inline(never)]
pub(super) fn paint(made: u64, of: u64, loading_cache: bool, tick: u64, height: u32) -> Canvas {
    let k = small::scale(height).clamp(0.55, 2.4);
    let w_px = (CARD_W * k).ceil() as u32;
    let h_px = (CARD_H * k).ceil() as u32;
    let mut c = Canvas::new(w_px, h_px);
    c.k = k;
    c.sleek = true;

    // Outer midnight-slate frosted shell with crisp baby-blue hairline border.
    c.round_rect(
        0.5 * k,
        0.5 * k,
        (CARD_W - 1.0) * k,
        (CARD_H - 1.0) * k,
        RADIUS * k,
        BG_NAVY,
        0.92,
        BABY_BLUE,
        0.34,
    );

    // Left signature vertical brand block ("VCRR" / "by sh4rron" + animated equalizer bars).
    let bx = PAD;
    let by = PAD;
    let bh = CARD_H - 2.0 * PAD;
    c.round_rect(
        bx * k,
        by * k,
        BADGE_W * k,
        bh * k,
        12.0 * k,
        BADGE_BG,
        0.92,
        BABY_BLUE,
        0.28,
    );
    let vcrr_w = measure(&mut c, 18.0, 700, "VCRR");
    c.text(
        (bx + (BADGE_W - vcrr_w) * 0.5) * k,
        (by + 10.0) * k,
        18.0 * k,
        700,
        TEXT_WHITE,
        1.0,
        Align::Left,
        "VCRR",
    );
    let by_w = measure(&mut c, 10.5, 600, "by sh4rron");
    c.text(
        (bx + (BADGE_W - by_w) * 0.5) * k,
        (by + 34.0) * k,
        10.5 * k,
        600,
        BABY_BLUE_SOFT,
        0.95,
        Align::Left,
        "by sh4rron",
    );

    // Animated 5-bar baby-blue equalizer pulse at the bottom of the brand block.
    const BAR_PATTERNS: [[f32; 5]; 6] = [
        [0.45, 0.90, 0.60, 0.35, 0.70],
        [0.75, 0.55, 1.00, 0.65, 0.40],
        [0.50, 0.35, 0.70, 0.95, 0.55],
        [0.35, 0.70, 0.45, 0.60, 1.00],
        [0.65, 1.00, 0.55, 0.40, 0.65],
        [0.90, 0.65, 0.40, 0.75, 0.50],
    ];
    let bars = BAR_PATTERNS[(tick % 6) as usize];
    let eq_w = 5.0 * 4.0 + 4.0 * 4.0;
    let eq_x = bx + (BADGE_W - eq_w) * 0.5;
    let eq_base = by + bh - 10.0;
    let eq_max_h = 13.0;
    for (i, &lvl) in bars.iter().enumerate() {
        let h = (eq_max_h * lvl).max(3.0);
        let col = if lvl >= 0.85 { BABY_BLUE_LIGHT } else { BABY_BLUE };
        c.round_rect(
            (eq_x + i as f32 * 8.0) * k,
            (eq_base - h) * k,
            4.0 * k,
            h * k,
            2.0 * k,
            col,
            0.35 + 0.65 * lvl,
            col,
            0.0,
        );
    }

    // Right main telemetry & progress pane.
    let rx = bx + BADGE_W + 16.0;
    let rw = CARD_W - PAD - rx - 4.0;

    // Top row: compact baby-blue status pill + pipeline count on left, big baby-blue % on right.
    let dots = match tick % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    let tag = if loading_cache { "CACHE" } else { "SHADERS" };
    let tag_text_w = measure(&mut c, 10.0, 700, tag);
    let pill_w = tag_text_w + 22.0;
    c.round_rect(
        rx * k,
        (by + 3.0) * k,
        pill_w * k,
        19.0 * k,
        9.5 * k,
        BABY_BLUE,
        0.16,
        BABY_BLUE,
        0.42,
    );
    c.dot((rx + 8.5) * k, (by + 12.5) * k, 2.6 * k, BABY_BLUE_LIGHT);
    c.text(
        (rx + 15.0) * k,
        (by + 5.5) * k,
        10.0 * k,
        700,
        BABY_BLUE_LIGHT,
        1.0,
        Align::Left,
        tag,
    );

    let sub = if of > 0 {
        format!("{made} / {of}{dots}")
    } else {
        format!("warming up{dots}")
    };
    c.text(
        (rx + pill_w + 10.0) * k,
        (by + 4.5) * k,
        12.5 * k,
        500,
        TEXT_MUTED,
        1.0,
        Align::Left,
        &sub,
    );

    let pct_str = if of > 0 {
        let pct = (made.min(of) * 100) / of;
        format!("{pct}%")
    } else {
        "...".to_owned()
    };
    let pct_w = measure(&mut c, 21.0, 700, &pct_str);
    c.text(
        (rx + rw - pct_w) * k,
        (by - 1.0) * k,
        21.0 * k,
        700,
        BABY_BLUE_LIGHT,
        1.0,
        Align::Left,
        &pct_str,
    );

    // Middle: Glossy baby-blue progress bar with soft ice shimmer.
    let bar_y = by + 33.0;
    let bar_h = 10.0;
    c.round_rect(
        rx * k,
        bar_y * k,
        rw * k,
        bar_h * k,
        (bar_h * 0.5) * k,
        TRACK_BG,
        0.98,
        BABY_BLUE,
        0.18,
    );
    let shimmer_t = (tick % 16) as f32 / 15.0;
    if of > 0 {
        let frac = (made as f32 / of as f32).clamp(0.0, 1.0);
        let fill_w = (rw * frac).max(14.0).min(rw);
        let shimmer_x = (rx - 40.0 + (fill_w + 80.0) * shimmer_t) * k;
        c.grad_bar(
            rx * k,
            bar_y * k,
            fill_w * k,
            bar_h * k,
            (bar_h * 0.5) * k,
            BABY_BLUE_DEEP,
            BABY_BLUE_LIGHT,
            1.0,
            Some((shimmer_x, 42.0 * k)),
        );
        // Subtle glowing tip dot right at the leading edge of the progress fill.
        c.dot_alpha(
            (rx + fill_w - bar_h * 0.5) * k,
            (bar_y + bar_h * 0.5) * k,
            3.0 * k,
            TEXT_WHITE,
            0.75,
        );
    } else {
        let seg_w = 132.0;
        let bounce = if (tick / 16) % 2 == 0 { shimmer_t } else { 1.0 - shimmer_t };
        let seg_x = rx + (rw - seg_w) * bounce;
        c.grad_bar(
            seg_x * k,
            bar_y * k,
            seg_w * k,
            bar_h * k,
            (bar_h * 0.5) * k,
            BABY_BLUE_DEEP,
            BABY_BLUE_LIGHT,
            0.95,
            Some(((seg_x + seg_w * 0.5) * k, 36.0 * k)),
        );
    }

    // Subtle divider + bottom rotating Gen Z message.
    c.round_rect(
        rx * k,
        (by + 53.0) * k,
        rw * k,
        1.0 * k,
        0.5 * k,
        BABY_BLUE,
        0.14,
        BABY_BLUE,
        0.0,
    );
    let msg = message_for(loading_cache, tick);
    c.text(
        rx * k,
        (by + 60.0) * k,
        11.2 * k,
        500,
        TEXT_ICE,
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
        let max_msg_w = CARD_W - PAD - (PAD + BADGE_W + 16.0) - 4.0;
        for msg in COMPILE_LINES.iter().chain(CACHE_LINES.iter()) {
            assert!(msg.is_ascii(), "non-ASCII glyph risks missing-box tofu in GDI: {msg}");
            assert!(!msg.contains('\u{2014}'), "no em dash: {msg}");
            let w = measure(&mut c, 11.2, 500, msg);
            assert!(w <= max_msg_w, "message overflows card ({w:.1} > {max_msg_w:.1}): {msg}");
        }
    }

    #[test]
    fn messages_rotate_across_ticks_and_canvas_renders_cleanly() {
        assert_ne!(message_for(false, 0), message_for(false, 16));
        assert_ne!(message_for(true, 0), message_for(true, 16));
        let c = paint(5307, 7237, false, 6, 1440);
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
        let c = paint(5307, 7237, false, 7, 1080);
        let (w, h) = (c.w + 80, c.h + 60);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = x as f32 / w as f32;
                let back = [18.0 + 16.0 * t, 22.0 + 20.0 * t, 34.0 + 26.0 * t];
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
