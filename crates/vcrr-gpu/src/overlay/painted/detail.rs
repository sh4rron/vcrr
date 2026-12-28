//! Live F9 2x expanded performance card, painted off-thread in the signature
//! midnight-slate & baby-blue `VCRR by sh4rron` theme and blended in one
//! scissored triangle for near-zero GPU cost (0.000 ms when hidden).

use super::canvas::{Align, Canvas};
use super::small;

const CARD_W: f32 = 396.0;
const CARD_H: f32 = 416.0;
const PAD: f32 = 16.0;
const RADIUS: f32 = 18.0;

const BG_NAVY: [u8; 3] = [11, 15, 23];
const CARD_BG: [u8; 3] = [19, 26, 38];
const TRACK_BG: [u8; 3] = [24, 34, 48];
const BABY_BLUE: [u8; 3] = [137, 207, 240];
const BABY_BLUE_LIGHT: [u8; 3] = [184, 230, 255];
const BABY_BLUE_DEEP: [u8; 3] = [94, 178, 230];
const TEXT_WHITE: [u8; 3] = [244, 249, 255];
const TEXT_ICE: [u8; 3] = [194, 214, 232];
const TEXT_MUTED: [u8; 3] = [132, 156, 178];
const STATUS_GREEN: [u8; 3] = [61, 220, 151];
const STATUS_AMBER: [u8; 3] = [255, 194, 75];
const STATUS_CORAL: [u8; 3] = [255, 127, 142];

/// Live performance figures captured 4x/sec while F9 2x is open.
#[derive(Clone)]
pub(crate) struct DetailSnapshot {
    pub(crate) fps: Option<f32>,
    pub(crate) frame_ms: Option<f32>,
    pub(crate) fg_fps: Option<f32>,
    pub(crate) fg_factor: u32,
    pub(crate) fg_name: &'static str,
    pub(crate) upscaler: &'static str,
    pub(crate) framewarp: Option<String>,
    pub(crate) times: Vec<f32>,
    pub(crate) lows: Option<[f32; 3]>,
    pub(crate) gpu_busy: Option<f32>,
    pub(crate) copied_mb: Option<f32>,
    pub(crate) commit_gb: f64,
    pub(crate) vram: Option<(f64, f64, f64)>,
    pub(crate) pools: Vec<(String, String, [u8; 3])>,
    pub(crate) pipelines: u64,
    pub(crate) compiling: Option<(u64, u64)>,
}

fn health_color(fps: f32) -> [u8; 3] {
    if fps >= 58.0 {
        STATUS_GREEN
    } else if fps >= 40.0 {
        STATUS_AMBER
    } else {
        STATUS_CORAL
    }
}

/// Paints the expanded F9 2x `VCRR by sh4rron` detail card for a screen `height` pixels tall.
#[inline(never)]
pub(super) fn paint(s: &DetailSnapshot, height: u32) -> Canvas {
    let k = (small::scale(height) * super::super::panels::scale()).clamp(0.55, 2.4);
    let inner = CARD_W - 2.0 * PAD;
    let has_pools = !s.pools.is_empty();
    let card_h = if has_pools { CARD_H } else { CARD_H - 58.0 };
    let mut c = Canvas::new((CARD_W * k).ceil() as u32, (card_h * k).ceil() as u32);
    c.k = k;
    c.sleek = true;

    // Outer midnight-slate frosted shell with crisp baby-blue border.
    c.round_rect(
        0.5 * k,
        0.5 * k,
        (CARD_W - 1.0) * k,
        (card_h - 1.0) * k,
        RADIUS * k,
        BG_NAVY,
        0.92,
        BABY_BLUE,
        0.34,
    );

    // Signature left-anchored top baby-blue gradient bar.
    c.grad_bar(
        PAD * k,
        1.5 * k,
        (inner * 0.48) * k,
        2.5 * k,
        1.25 * k,
        BABY_BLUE_DEEP,
        BABY_BLUE_LIGHT,
        0.95,
        None,
    );

    // Brand header strip: frosted baby-blue "VCRR by sh4rron" pill + "F9" tag.
    let vw = measure(&mut c, 11.5, 700, "VCRR");
    let bw = measure(&mut c, 11.0, 600, "by sh4rron");
    let badge_w = vw + bw + 24.0;
    c.round_rect(
        PAD * k,
        13.0 * k,
        badge_w * k,
        22.0 * k,
        11.0 * k,
        BABY_BLUE,
        0.15,
        BABY_BLUE,
        0.42,
    );
    c.text((PAD + 10.0) * k, 16.5 * k, 11.5 * k, 700, TEXT_WHITE, 1.0, Align::Left, "VCRR");
    c.text(
        (PAD + 10.0 + vw + 5.0) * k,
        17.0 * k,
        11.0 * k,
        600,
        BABY_BLUE_LIGHT,
        1.0,
        Align::Left,
        "by sh4rron",
    );

    let f9_w = measure(&mut c, 10.5, 700, "F9") + 16.0;
    c.round_rect(
        (CARD_W - PAD - f9_w) * k,
        14.0 * k,
        f9_w * k,
        20.0 * k,
        10.0 * k,
        CARD_BG,
        0.95,
        BABY_BLUE,
        0.30,
    );
    c.text(
        (CARD_W - PAD - f9_w + 8.0) * k,
        17.0 * k,
        10.5 * k,
        700,
        BABY_BLUE,
        1.0,
        Align::Left,
        "F9",
    );

    // Header separator hairline.
    c.round_rect(PAD * k, 42.0 * k, inner * k, 1.0 * k, 0.5 * k, BABY_BLUE, 0.16, BABY_BLUE, 0.0);

    // Hero FPS + FG pill + Frame time row.
    let eff_fps = s.fg_fps.or(s.fps);
    let dot_col = eff_fps.map_or(TEXT_MUTED, health_color);
    c.dot((PAD + 4.5) * k, 67.5 * k, 4.0 * k, dot_col);
    let fps_str = s.fps.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let fps_w = c.text((PAD + 15.0) * k, 49.0 * k, 27.0 * k, 700, TEXT_WHITE, 1.0, Align::Left, &fps_str) / k;
    let unit_x = PAD + 15.0 + fps_w + 5.0;
    let unit_w = c.text(unit_x * k, 65.0 * k, 11.0 * k, 600, TEXT_MUTED, 1.0, Align::Left, "FPS") / k;

    if let Some(fg) = s.fg_fps {
        let fg_text = format!("{fg:.0} FG");
        let fg_tw = measure(&mut c, 11.5, 700, &fg_text);
        let pill_x = unit_x + unit_w + 10.0;
        let pill_w = fg_tw + 16.0;
        c.round_rect(
            pill_x * k,
            58.0 * k,
            pill_w * k,
            21.0 * k,
            10.5 * k,
            BABY_BLUE,
            0.18,
            BABY_BLUE,
            0.50,
        );
        c.text((pill_x + 8.0) * k, 61.0 * k, 11.5 * k, 700, BABY_BLUE_LIGHT, 1.0, Align::Left, &fg_text);
    }

    let ms_str = s.frame_ms.map_or_else(|| "-- ms".to_owned(), |v| format!("{v:.1} ms"));
    let ms_w = measure(&mut c, 17.5, 700, &ms_str);
    c.text(
        (CARD_W - PAD - ms_w) * k,
        56.0 * k,
        17.5 * k,
        700,
        BABY_BLUE_LIGHT,
        1.0,
        Align::Left,
        &ms_str,
    );

    // Framed frametime graph card (y = 88..162).
    let gx = PAD;
    let gy = 88.0;
    let gw = inner;
    let gh = 74.0;
    c.round_rect(gx * k, gy * k, gw * k, gh * k, 10.0 * k, CARD_BG, 0.95, BABY_BLUE, 0.22);
    paint_graph(&mut c, s, gx, gy, gw, gh, k);

    // Row 1: 3 uniform cards (1% LOW, 0.1% LOW, LONGEST) at y = 170..222.
    let gap = 8.0;
    let cw = (inner - 2.0 * gap) / 3.0;
    let (low1, low1_c, low01, longest) = match s.lows {
        Some([one, tenth, max_ms]) => {
            let f1 = 1000.0 / one.max(0.001);
            let f01 = 1000.0 / tenth.max(0.001);
            (
                format!("{f1:.0} fps"),
                health_color(f1),
                format!("{f01:.0} fps"),
                if max_ms < 99.95 { format!("{max_ms:.1} ms") } else { format!("{max_ms:.0} ms") },
            )
        }
        None => ("--".to_owned(), TEXT_MUTED, "--".to_owned(), "--".to_owned()),
    };
    let row1 = [
        ("1% LOW", low1, low1_c),
        ("0.1% LOW", low01, TEXT_WHITE),
        ("LONGEST", longest, TEXT_ICE),
    ];
    for (i, (label, val, col)) in row1.iter().enumerate() {
        let cx = PAD + (cw + gap) * i as f32;
        paint_stat_card(&mut c, cx, 170.0, cw, 50.0, label, val, *col, k);
    }

    // Row 2: 3 uniform cards (GPU, COMMIT, PIPELINES) at y = 228..278.
    let gpu_val = match (s.gpu_busy, s.copied_mb) {
        (Some(b), _) => format!("{b:.0}%"),
        (None, Some(mb)) => format!("{mb:.0} MB/f"),
        (None, None) => "--".to_owned(),
    };
    let commit_val = format!("{:.1} GB", s.commit_gb);
    let pipe_val = match s.compiling {
        Some((making, queued)) if making + queued > 0 => format!("{} (+{})", s.pipelines, making + queued),
        _ => format!("{}", s.pipelines),
    };
    let row2 = [
        ("GPU", gpu_val, TEXT_WHITE),
        ("COMMIT", commit_val, TEXT_WHITE),
        ("PIPELINES", pipe_val, TEXT_ICE),
    ];
    for (i, (label, val, col)) in row2.iter().enumerate() {
        let cx = PAD + (cw + gap) * i as f32;
        paint_stat_card(&mut c, cx, 228.0, cw, 50.0, label, val, *col, k);
    }

    // VRAM meter section (y = 286..318).
    let vy = 287.0;
    c.text(PAD * k, vy * k, 10.5 * k, 700, BABY_BLUE, 1.0, Align::Left, "VRAM");
    let (vram_text, vram_frac, vram_col) = match s.vram {
        Some((used, _target, budget)) if budget > 0.0 => {
            let frac = (used / budget).clamp(0.0, 1.0) as f32;
            let pct = (used / budget * 100.0).round();
            let col = if frac > 0.93 {
                STATUS_CORAL
            } else if frac > 0.85 {
                STATUS_AMBER
            } else {
                BABY_BLUE
            };
            (format!("{used:.1} / {budget:.1} GB  ({pct:.0}%)"), frac, col)
        }
        _ => ("-- / -- GB".to_owned(), 0.0, BABY_BLUE),
    };
    let vt_w = measure(&mut c, 11.5, 600, &vram_text);
    c.text((CARD_W - PAD - vt_w) * k, (vy - 0.5) * k, 11.5 * k, 600, TEXT_WHITE, 1.0, Align::Left, &vram_text);

    let bar_y = vy + 18.0;
    c.round_rect(PAD * k, bar_y * k, inner * k, 8.0 * k, 4.0 * k, TRACK_BG, 0.98, BABY_BLUE, 0.16);
    if vram_frac > 0.0 {
        let fw = (inner * vram_frac).max(8.0).min(inner);
        let right_col = if vram_col == BABY_BLUE { BABY_BLUE_LIGHT } else { vram_col };
        c.grad_bar(PAD * k, bar_y * k, fw * k, 8.0 * k, 4.0 * k, vram_col, right_col, 1.0, None);
    }

    // Compact 2x2 top VRAM pools card (y = 322..372) when pools are available.
    let mut footer_y = 324.0;
    if has_pools {
        let py = 322.0;
        let ph = 50.0;
        c.round_rect(PAD * k, py * k, inner * k, ph * k, 10.0 * k, CARD_BG, 0.88, BABY_BLUE, 0.18);
        let half = (inner - 20.0) * 0.5;
        for (idx, (name, sz, col)) in s.pools.iter().take(4).enumerate() {
            let col_i = idx % 2;
            let row_i = idx / 2;
            let px = PAD + 10.0 + col_i as f32 * (half + 10.0);
            let ry = py + 8.0 + row_i as f32 * 19.0;
            c.dot((px + 3.0) * k, (ry + 7.5) * k, 2.8 * k, *col);
            let short = shorten_pool(name);
            c.text((px + 10.0) * k, ry * k, 10.5 * k, 500, TEXT_ICE, 0.95, Align::Left, short);
            let sw = measure(&mut c, 10.5, 600, sz);
            c.text((px + half - 6.0 - sw) * k, ry * k, 10.5 * k, 600, TEXT_WHITE, 1.0, Align::Left, sz);
        }
        footer_y = 380.0;
    }

    // Bottom status pill (upscaler + FG + Frame Warp).
    let pill_h = 24.0;
    c.round_rect(PAD * k, footer_y * k, inner * k, pill_h * k, 9.0 * k, CARD_BG, 0.92, BABY_BLUE, 0.22);
    let fg_on = s.fg_factor > 1;
    let status_dot = if fg_on { STATUS_GREEN } else { BABY_BLUE };
    c.dot((PAD + 11.0) * k, (footer_y + pill_h * 0.5) * k, 3.2 * k, status_dot);
    let mut parts: Vec<String> = Vec::new();
    if !s.upscaler.is_empty() {
        parts.push(s.upscaler.to_owned());
    }
    if fg_on {
        let name = if s.fg_name.is_empty() { "FG" } else { s.fg_name };
        parts.push(format!("{name} {}x", s.fg_factor));
    } else {
        parts.push("Frame Gen off".to_owned());
    }
    if let Some(ref fw) = s.framewarp {
        parts.push(fw.clone());
    }
    let footer = parts.join("  |  ");
    c.text(
        (PAD + 21.0) * k,
        (footer_y + 4.5) * k,
        10.8 * k,
        500,
        TEXT_ICE,
        0.95,
        Align::Left,
        &footer,
    );

    c
}

fn shorten_pool(name: &str) -> &str {
    match name {
        "streamed textures" => "streamed",
        "texture objects" => "textures",
        "geometry pieces" => "geometry",
        "alias pool, shared" => "alias pool",
        "named by no pool" => "driver/other",
        "heaps' free space" => "heap free",
        "title memory copies" => "copies",
        "fed graphics heap" => "fed heap",
        "bind scratch, tables" => "descriptors",
        "the smaller ones" => "other pools",
        other => other,
    }
}

fn paint_stat_card(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    value: &str,
    value_color: [u8; 3],
    k: f32,
) {
    c.round_rect(x * k, y * k, w * k, h * k, 10.0 * k, CARD_BG, 0.94, BABY_BLUE, 0.22);
    c.text((x + 10.0) * k, (y + 7.0) * k, 9.8 * k, 700, BABY_BLUE, 0.95, Align::Left, label);
    c.text((x + 10.0) * k, (y + 23.0) * k, 14.0 * k, 600, value_color, 1.0, Align::Left, value);
}

fn paint_graph(c: &mut Canvas, s: &DetailSnapshot, x: f32, y: f32, w: f32, h: f32, k: f32) {
    let left_label_w = 32.0;
    let plot_x = x + left_label_w + 6.0;
    let plot_w = (w - left_label_w - 14.0).max(20.0);
    let plot_top = y + 8.0;
    let plot_h = h - 16.0;
    let plot_bottom = plot_top + plot_h;

    let mut sorted = s.times.clone();
    sorted.sort_by(f32::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(16.6);
    let max_sample = sorted.last().copied().unwrap_or(16.6);
    let range = max_sample.clamp(33.3, 80.0);

    let guides: &[(f32, &str)] = if range > 40.0 {
        &[(33.3, "33.3"), (16.6, "16.6")]
    } else {
        &[(16.6, "16.6"), (8.3, "8.3")]
    };
    for &(ms, label) in guides {
        let gy = plot_bottom - (ms / range).clamp(0.0, 1.0) * plot_h;
        c.round_rect(plot_x * k, gy * k, plot_w * k, 1.0 * k, 0.0, BABY_BLUE, 0.20, BABY_BLUE, 0.0);
        c.text((x + 7.0) * k, (gy - 6.5) * k, 9.5 * k, 500, TEXT_MUTED, 0.95, Align::Left, label);
    }

    if s.times.is_empty() {
        return;
    }
    let bar_pitch = 3.5;
    let max_bars = (plot_w / bar_pitch).floor().max(1.0) as usize;
    let shown = s.times.len().min(max_bars);
    let slice = &s.times[s.times.len() - shown..];
    let start_x = plot_x + plot_w - shown as f32 * bar_pitch;
    let hitch = (median * 1.45).max(20.0);
    for (i, &ms) in slice.iter().enumerate() {
        let bh = ((ms / range).clamp(0.0, 1.0) * plot_h).max(2.0);
        let bx = start_x + i as f32 * bar_pitch;
        let col = if ms > hitch { STATUS_CORAL } else { BABY_BLUE_LIGHT };
        c.round_rect(
            bx * k,
            (plot_bottom - bh) * k,
            2.3 * k,
            bh * k,
            1.0 * k,
            col,
            0.90,
            col,
            0.0,
        );
    }
}

fn measure(c: &mut Canvas, size: f32, weight: i32, text: &str) -> f32 {
    let k = c.k;
    c.text(-1.0e6, -1.0e6, size * k, weight, TEXT_WHITE, 1.0, Align::Left, text) / k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> DetailSnapshot {
        let mut times = Vec::with_capacity(90);
        for i in 0..90 {
            let base = 24.5 + ((i as f32 * 0.3).sin() * 1.4);
            times.push(if i == 42 { 44.0 } else if i == 71 { 38.5 } else { base });
        }
        DetailSnapshot {
            fps: Some(41.0),
            frame_ms: Some(24.4),
            fg_fps: Some(82.0),
            fg_factor: 2,
            fg_name: "DLSS",
            upscaler: "DLSS RR",
            framewarp: None,
            times,
            lows: Some([30.2, 36.8, 44.0]),
            gpu_busy: Some(96.0),
            copied_mb: Some(18.0),
            commit_gb: 18.3,
            vram: Some((5.9, 6.1, 6.5)),
            pools: vec![
                ("streamed textures".into(), "1.4 GB".into(), [86, 156, 255]),
                ("texture objects".into(), "937 MB".into(), [255, 146, 72]),
                ("geometry pieces".into(), "852 MB".into(), [184, 124, 255]),
                ("alias pool, shared".into(), "816 MB".into(), [226, 232, 120]),
            ],
            pipelines: 7227,
            compiling: None,
        }
    }

    #[test]
    fn detail_card_paints_cleanly_with_and_without_pools() {
        let snap = sample_snapshot();
        let c = paint(&snap, 1440);
        assert!(c.w > 350 && c.h > 350);
        assert!(c.px.iter().skip(3).step_by(4).any(|&a| a > 200));

        let mut no_pools = snap;
        no_pools.pools.clear();
        no_pools.fg_fps = None;
        no_pools.fg_factor = 0;
        let c2 = paint(&no_pools, 1080);
        assert!(c2.h < c.h);
    }

    #[test]
    #[ignore = "writes a preview PNG of the live F9 2x detail card"]
    fn preview_detail_panel() {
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
        let c = paint(&sample_snapshot(), 1080);
        let (w, h) = (c.w + 80, c.h + 60);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = x as f32 / w as f32;
                let back = [22.0 + 18.0 * t, 28.0 + 22.0 * t, 44.0 + 28.0 * t];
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
        let path = std::env::var("VCRR_DETAIL_PREVIEW").unwrap_or_else(|_| "detail-preview.png".to_owned());
        std::fs::write(&path, out).unwrap();
    }
}
