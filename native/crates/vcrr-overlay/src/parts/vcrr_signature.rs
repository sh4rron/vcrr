//! VCRR's signature midnight-slate & baby-blue (`#89CFF0`) in-game visuals:
//! - F9 1x compact pill: `VCRR by sh4rron | FPS | FG | ms`
//! - F9 2x detail card: `VCRR by sh4rron` with frametime graph, lows, GPU/RAM/pipelines, VRAM & pools
//! - Pipeline loading card: split-badge `VCRR by sh4rron` + animated 5-bar baby-blue equalizer + Gen-Z lines
//! - F10 header brand badge: frosted baby-blue `VCRR by sh4rron` pill (no external bitmap logo)
//!
//! Painted off-present on the overlay worker thread into premultiplied RGBA only when figures change;
//! 0.000 ms GPU/CPU cost when hidden.

use super::canvas::{Canvas, FontStyle, Rect, TextAlign};
use super::theme::rgba;
use super::vcrr_perf::PerfSnapshot;

// Signature VCRR midnight-slate & baby-blue palette.
pub(crate) const BG_NAVY: [u8; 3] = [11, 15, 23];
pub(crate) const CARD_BG: [u8; 3] = [19, 26, 38];
pub(crate) const BADGE_BG: [u8; 3] = [20, 32, 46];
pub(crate) const TRACK_BG: [u8; 3] = [21, 30, 42];
pub(crate) const BABY_BLUE: [u8; 3] = [137, 207, 240];       // #89CFF0
pub(crate) const BABY_BLUE_LIGHT: [u8; 3] = [184, 230, 255]; // #B8E6FF
pub(crate) const BABY_BLUE_SOFT: [u8; 3] = [154, 214, 247];  // #9AD6F7
pub(crate) const BABY_BLUE_DEEP: [u8; 3] = [94, 178, 230];   // #5EB2E6
pub(crate) const TEXT_WHITE: [u8; 3] = [244, 249, 255];
pub(crate) const TEXT_ICE: [u8; 3] = [194, 214, 232];
pub(crate) const TEXT_MUTED: [u8; 3] = [132, 156, 178];
pub(crate) const STATUS_GREEN: [u8; 3] = [61, 220, 151];
pub(crate) const STATUS_AMBER: [u8; 3] = [255, 194, 75];
pub(crate) const STATUS_CORAL: [u8; 3] = [255, 127, 142];

const REF_H: f32 = 941.0;

fn hud_scale(out_h: u32, panel_percent: u32) -> f32 {
    let base = (out_h as f32 / REF_H).max(0.5);
    (base * (panel_percent as f32 / 100.0)).clamp(0.55, 2.4)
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

fn text_y_centered(cy: f32, style: FontStyle, size: f32, text: &str) -> f32 {
    cy - Canvas::measure_text(style, size, text).1 * 0.5
}

/// Draws the frosted baby-blue `VCRR by sh4rron` pill badge used in the F10 menu header.
/// Returns the badge rect in canvas pixels.
pub(crate) fn paint_brand_badge(canvas: &mut Canvas, x: f32, cy: f32, scale: f32) -> Rect {
    let s = scale;
    let bar_w = 3.0 * s;
    let bar_h = 16.0 * s;
    let vcrr_sz = 14.5 * s;
    let by_sz = 12.0 * s;
    let (vw, vh) = Canvas::measure_text(FontStyle::UiBold, vcrr_sz, "VCRR");
    let (bw, bh) = Canvas::measure_text(FontStyle::UiSemi, by_sz, "by sh4rron");
    let pad_x = 12.0 * s;
    let h = 30.0 * s;
    let w = pad_x + bar_w + 8.0 * s + vw + 6.0 * s + bw + pad_x;
    let rect = Rect::new(x, cy - h * 0.5, w, h);

    canvas.fill_rounded_rect(rect, h * 0.5, rgba(BADGE_BG, 232));
    canvas.stroke_rounded_rect(rect, h * 0.5, (1.1 * s).max(1.0), rgba(BABY_BLUE, 108));

    let bar = Rect::new(rect.x + pad_x, cy - bar_h * 0.5, bar_w, bar_h);
    canvas.fill_rounded_rect_grad_v(bar, bar_w * 0.5, rgba(BABY_BLUE_LIGHT, 255), rgba(BABY_BLUE_DEEP, 255));

    let tx = bar.right() + 8.0 * s;
    canvas.draw_text(tx, cy - vh * 0.5, FontStyle::UiBold, vcrr_sz, rgba(TEXT_WHITE, 255), TextAlign::Left, "VCRR");
    canvas.draw_text(
        tx + vw + 6.0 * s,
        cy - bh * 0.5 + 0.5 * s,
        FontStyle::UiSemi,
        by_sz,
        rgba(BABY_BLUE_LIGHT, 250),
        TextAlign::Left,
        "by sh4rron",
    );
    rect
}

/// F9 1x compact pill: `VCRR by sh4rron | ● 37 FPS | 74 FG | 27.0 ms`.
pub(crate) fn paint_compact_pill(
    snap: &PerfSnapshot,
    out_w: u32,
    out_h: u32,
    panel_percent: u32,
) -> Option<(Canvas, u32)> {
    let k = hud_scale(out_h, panel_percent);
    let h = 34.0;
    let pad = 14.0;
    let dot_r = 3.5;
    let gap = 9.5;
    let unit_gap = 4.0;
    let fig_sz = 14.5 * k;
    let unit_sz = 11.5 * k;
    let brand_sz = 12.0 * k;

    let fps_val = snap.fps.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let ms_val = snap.frame_ms.map_or_else(|| "--".to_owned(), |v| format!("{v:.1}"));
    let mut groups: Vec<(String, [u8; 3], &str, [u8; 3])> = vec![(fps_val, TEXT_WHITE, "FPS", TEXT_MUTED)];
    if let Some(fg) = snap.fg_shown_fps.filter(|&v| v.is_finite() && v > 0.0) {
        groups.push((format!("{fg:.0}"), BABY_BLUE_LIGHT, "FG", BABY_BLUE));
    }
    groups.push((ms_val, TEXT_ICE, "ms", TEXT_MUTED));

    let (w_vcrr, _) = Canvas::measure_text(FontStyle::UiBold, brand_sz, "VCRR");
    let (w_by, _) = Canvas::measure_text(FontStyle::UiSemi, unit_sz, "by sh4rron");

    // Measure total pill width in pixels.
    let mut x = (pad + 3.0 + 8.0) * k;
    let mut dividers: Vec<f32> = Vec::new();
    let vcrr_x = x;
    x += w_vcrr + 5.0 * k;
    let by_x = x;
    x += w_by;
    dividers.push(x + gap * k);
    x += (gap * 2.0 + 1.0) * k;

    let dot_cx = x + dot_r * k;
    x += (dot_r * 2.0 + 8.0) * k;

    struct MetricDraw<'a> {
        vx: f32,
        ux: f32,
        val: String,
        vcol: [u8; 3],
        unit: &'a str,
        ucol: [u8; 3],
    }
    let mut metrics: Vec<MetricDraw<'_>> = Vec::with_capacity(groups.len());
    for (i, (val, vcol, unit, ucol)) in groups.into_iter().enumerate() {
        if i > 0 {
            dividers.push(x + gap * k);
            x += (gap * 2.0 + 1.0) * k;
        }
        let vx = x;
        let (vw, _) = Canvas::measure_text(FontStyle::Numeric, fig_sz, &val);
        x += vw + unit_gap * k;
        let ux = x;
        let (uw, _) = Canvas::measure_text(FontStyle::UiSemi, unit_sz, unit);
        x += uw;
        metrics.push(MetricDraw { vx, ux, val, vcol, unit, ucol });
    }

    let pill_w = (x + pad * k).ceil();
    let pill_h = (h * k).ceil();
    let cw = (pill_w as u32 + 2).min(out_w);
    let ch = (pill_h as u32 + 2).min(out_h);
    if cw < 64 || ch < 16 {
        return None;
    }

    let mut c = Canvas::new(cw, ch);
    let shell = Rect::new(0.5, 0.5, (cw as f32 - 1.0).max(1.0), (ch as f32 - 1.0).max(1.0));
    let cy = shell.center_y();
    let radius = shell.h * 0.5;
    let op = super::panel_opacity();
    let shell_a = (255.0 * op).round().clamp(0.0, 255.0) as u8;
    let border_a = (92.0 * op.clamp(0.35, 1.0)).round().clamp(0.0, 255.0) as u8;

    c.fill_rounded_rect(shell, radius, rgba(BG_NAVY, shell_a));
    c.stroke_rounded_rect(shell, radius, (1.1 * k).max(1.0), rgba(BABY_BLUE, border_a));

    // Left vertical baby-blue accent bar.
    let bar = Rect::new(pad * k, cy - 7.5 * k, 3.0 * k, 15.0 * k);
    c.fill_rounded_rect_grad_v(bar, 1.5 * k, rgba(BABY_BLUE_LIGHT, 255), rgba(BABY_BLUE_DEEP, 255));

    // Brand text: "VCRR by sh4rron".
    c.draw_text(
        vcrr_x,
        text_y_centered(cy, FontStyle::UiBold, brand_sz, "VCRR"),
        FontStyle::UiBold,
        brand_sz,
        rgba(BABY_BLUE_LIGHT, 255),
        TextAlign::Left,
        "VCRR",
    );
    c.draw_text(
        by_x,
        text_y_centered(cy, FontStyle::UiSemi, unit_sz, "by sh4rron") + 0.4 * k,
        FontStyle::UiSemi,
        unit_sz,
        rgba(BABY_BLUE, 250),
        TextAlign::Left,
        "by sh4rron",
    );

    // Health dot right before FPS.
    let eff_fps = snap.fg_shown_fps.or(snap.fps).unwrap_or(60.0);
    c.fill_circle(dot_cx, cy, dot_r * k, rgba(health_color(eff_fps), 255));

    // Hairline vertical dividers.
    for dx in dividers {
        c.fill_rounded_rect(
            Rect::new(dx, cy - 7.0 * k, (1.0 * k).max(1.0), 14.0 * k),
            0.5 * k,
            rgba(BABY_BLUE, 62),
        );
    }

    // Figures & units.
    for m in metrics {
        c.draw_text(
            m.vx,
            text_y_centered(cy, FontStyle::Numeric, fig_sz, &m.val),
            FontStyle::Numeric,
            fig_sz,
            rgba(m.vcol, 255),
            TextAlign::Left,
            &m.val,
        );
        c.draw_text(
            m.ux,
            text_y_centered(cy, FontStyle::UiSemi, unit_sz, m.unit) + 0.8 * k,
            FontStyle::UiSemi,
            unit_sz,
            rgba(m.ucol, 245),
            TextAlign::Left,
            m.unit,
        );
    }

    let inset = (16.0 * k).round() as u32;
    Some((c, inset))
}

/// F9 2x expanded detail card: `VCRR by sh4rron` midnight-slate & baby-blue telemetry dashboard.
pub(crate) fn paint_detail_card(
    snap: &PerfSnapshot,
    out_w: u32,
    out_h: u32,
    panel_percent: u32,
) -> Option<(Canvas, u32)> {
    const CARD_W: f32 = 396.0;
    const PAD: f32 = 16.0;
    const RADIUS: f32 = 18.0;

    let mut k = hud_scale(out_h, panel_percent);
    let inner = CARD_W - 2.0 * PAD;
    let has_pools = snap.vram.as_ref().is_some_and(|v| !v.pools.is_empty());
    let has_limiter = snap.limiter.is_some();
    let card_h = 358.0 + if has_pools { 58.0 } else { 0.0 } + if has_limiter { 36.0 } else { 0.0 };

    // Ensure the card always fits within output dimensions.
    let max_k_w = (out_w.saturating_sub(32) as f32) / CARD_W;
    let max_k_h = (out_h.saturating_sub(32) as f32) / card_h;
    k = k.min(max_k_w).min(max_k_h).max(0.45);

    let cw = (CARD_W * k).ceil() as u32;
    let ch = (card_h * k).ceil() as u32;
    if cw < 120 || ch < 120 || cw > out_w || ch > out_h {
        return None;
    }

    let mut c = Canvas::new(cw, ch);
    let shell = Rect::new(0.5, 0.5, (cw as f32 - 1.0).max(1.0), (ch as f32 - 1.0).max(1.0));
    let op = super::panel_opacity();
    let fade = |base: u8| ((f32::from(base) * op).round().clamp(0.0, 255.0)) as u8;
    let fade_border = |base: u8| ((f32::from(base) * op.clamp(0.35, 1.0)).round().clamp(0.0, 255.0)) as u8;
    c.fill_rounded_rect(shell, RADIUS * k, rgba(BG_NAVY, fade(255)));
    c.stroke_rounded_rect(shell, RADIUS * k, (1.1 * k).max(1.0), rgba(BABY_BLUE, fade_border(88)));

    // Left-anchored top baby-blue gradient bar.
    c.fill_rounded_rect_grad_h(
        Rect::new(PAD * k, 1.5 * k, (inner * 0.48) * k, 2.5 * k),
        1.25 * k,
        rgba(BABY_BLUE_DEEP, 245),
        rgba(BABY_BLUE_LIGHT, 245),
    );

    // Header: frosted baby-blue "VCRR by sh4rron" pill + "F9" tag.
    let vcrr_sz = 12.0 * k;
    let by_sz = 11.0 * k;
    let (vw, _) = Canvas::measure_text(FontStyle::UiBold, vcrr_sz, "VCRR");
    let (bw, _) = Canvas::measure_text(FontStyle::UiSemi, by_sz, "by sh4rron");
    let badge_w = vw + bw + 25.0 * k;
    let badge_r = Rect::new(PAD * k, 13.0 * k, badge_w, 22.0 * k);
    c.fill_rounded_rect(badge_r, 11.0 * k, rgba(BABY_BLUE, 38));
    c.stroke_rounded_rect(badge_r, 11.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 108));
    let bcy = badge_r.center_y();
    c.draw_text(
        badge_r.x + 10.0 * k,
        text_y_centered(bcy, FontStyle::UiBold, vcrr_sz, "VCRR"),
        FontStyle::UiBold,
        vcrr_sz,
        rgba(TEXT_WHITE, 255),
        TextAlign::Left,
        "VCRR",
    );
    c.draw_text(
        badge_r.x + 10.0 * k + vw + 5.0 * k,
        text_y_centered(bcy, FontStyle::UiSemi, by_sz, "by sh4rron") + 0.4 * k,
        FontStyle::UiSemi,
        by_sz,
        rgba(BABY_BLUE_LIGHT, 255),
        TextAlign::Left,
        "by sh4rron",
    );

    let f9_sz = 10.5 * k;
    let (f9_tw, _) = Canvas::measure_text(FontStyle::UiBold, f9_sz, "F9");
    let f9_w = f9_tw + 16.0 * k;
    let f9_r = Rect::new((CARD_W - PAD) * k - f9_w, 14.0 * k, f9_w, 20.0 * k);
    c.fill_rounded_rect(f9_r, 10.0 * k, rgba(CARD_BG, fade(242)));
    c.stroke_rounded_rect(f9_r, 10.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, fade_border(76)));
    c.draw_text(
        f9_r.x + f9_r.w * 0.5,
        text_y_centered(f9_r.center_y(), FontStyle::UiBold, f9_sz, "F9"),
        FontStyle::UiBold,
        f9_sz,
        rgba(BABY_BLUE, 255),
        TextAlign::Center,
        "F9",
    );

    // Header separator hairline.
    c.fill_rounded_rect(Rect::new(PAD * k, 42.0 * k, inner * k, (1.0 * k).max(1.0)), 0.5 * k, rgba(BABY_BLUE, 42));

    // Hero FPS + FG pill + frametime row.
    let eff_fps = snap.fg_shown_fps.or(snap.fps);
    let dot_col = eff_fps.map_or(TEXT_MUTED, health_color);
    let hero_cy = 67.5 * k;
    c.fill_circle((PAD + 4.5) * k, hero_cy, 4.0 * k, rgba(dot_col, 255));

    let fps_str = snap.fps.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let fps_sz = 27.0 * k;
    let (fps_w, _) = Canvas::measure_text(FontStyle::Numeric, fps_sz, &fps_str);
    let fps_x = (PAD + 15.0) * k;
    c.draw_text(
        fps_x,
        text_y_centered(hero_cy, FontStyle::Numeric, fps_sz, &fps_str),
        FontStyle::Numeric,
        fps_sz,
        rgba(TEXT_WHITE, 255),
        TextAlign::Left,
        &fps_str,
    );

    let unit_x = fps_x + fps_w + 5.0 * k;
    let unit_sz = 11.0 * k;
    let (unit_w, _) = Canvas::measure_text(FontStyle::UiSemi, unit_sz, "FPS");
    c.draw_text(
        unit_x,
        hero_cy + 1.0 * k,
        FontStyle::UiSemi,
        unit_sz,
        rgba(TEXT_MUTED, 245),
        TextAlign::Left,
        "FPS",
    );

    if let Some(fg) = snap.fg_shown_fps.filter(|&v| v.is_finite() && v > 0.0) {
        let fg_text = format!("{fg:.0} FG");
        let fg_sz = 11.5 * k;
        let (fg_tw, _) = Canvas::measure_text(FontStyle::Numeric, fg_sz, &fg_text);
        let pill_x = unit_x + unit_w + 10.0 * k;
        let pill_r = Rect::new(pill_x, 57.5 * k, fg_tw + 16.0 * k, 21.0 * k);
        c.fill_rounded_rect(pill_r, 10.5 * k, rgba(BABY_BLUE, 46));
        c.stroke_rounded_rect(pill_r, 10.5 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 128));
        c.draw_text(
            pill_r.x + pill_r.w * 0.5,
            text_y_centered(pill_r.center_y(), FontStyle::Numeric, fg_sz, &fg_text),
            FontStyle::Numeric,
            fg_sz,
            rgba(BABY_BLUE_LIGHT, 255),
            TextAlign::Center,
            &fg_text,
        );
    }

    let ms_str = snap.frame_ms.map_or_else(|| "-- ms".to_owned(), |v| format!("{v:.1} ms"));
    let ms_sz = 17.5 * k;
    c.draw_text(
        (CARD_W - PAD) * k,
        text_y_centered(hero_cy, FontStyle::Numeric, ms_sz, &ms_str),
        FontStyle::Numeric,
        ms_sz,
        rgba(BABY_BLUE_LIGHT, 255),
        TextAlign::Right,
        &ms_str,
    );

    // Framed frametime graph card (y = 88..162).
    let g_rect = Rect::new(PAD * k, 88.0 * k, inner * k, 74.0 * k);
    c.fill_rounded_rect(g_rect, 10.0 * k, rgba(CARD_BG, fade(242)));
    c.stroke_rounded_rect(g_rect, 10.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, fade_border(56)));
    paint_frametime_bars(&mut c, &snap.frame_times_ms, PAD, 88.0, inner, 74.0, k);

    // Row 1: 3 uniform cards (1% LOW, 0.1% LOW, LONGEST) at y = 170..220.
    let gap = 8.0;
    let stat_w = (inner - 2.0 * gap) / 3.0;
    let (low1, low1_c) = match snap.low_1pct_ms.filter(|&v| v.is_finite() && v > 0.01) {
        Some(ms) => {
            let f1 = 1000.0 / ms;
            (format!("{f1:.0} fps"), health_color(f1))
        }
        None => ("--".to_owned(), TEXT_MUTED),
    };
    let low01 = match snap.low_01pct_ms.filter(|&v| v.is_finite() && v > 0.01) {
        Some(ms) => format!("{:.0} fps", 1000.0 / ms),
        None => "--".to_owned(),
    };
    let longest = match snap.longest_ms.filter(|&v| v.is_finite() && v > 0.01) {
        Some(ms) if ms < 99.95 => format!("{ms:.1} ms"),
        Some(ms) => format!("{ms:.0} ms"),
        None => "--".to_owned(),
    };
    let row1 = [("1% LOW", low1, low1_c), ("0.1% LOW", low01, TEXT_WHITE), ("LONGEST", longest, TEXT_ICE)];
    for (i, (label, val, col)) in row1.iter().enumerate() {
        let cx = PAD + (stat_w + gap) * i as f32;
        paint_stat_card(&mut c, cx, 170.0, stat_w, 50.0, label, val, *col, k, op);
    }

    // Row 2: 3 uniform cards (GPU, RAM, PIPELINES) at y = 228..278.
    let gpu_val = match (snap.gpu_busy_pct, snap.gpu_copied_mb) {
        (Some(b), _) if b.is_finite() => format!("{b:.0}%"),
        (None, Some(mb)) if mb.is_finite() => format!("{mb:.0} MB/f"),
        _ => "--".to_owned(),
    };
    let ram_val = match snap.ram_used_gb.filter(|&v| v.is_finite() && v > 0.0) {
        Some(gb) => format!("{gb:.1} GB"),
        None => "--".to_owned(),
    };
    let making_q = snap.pipelines_making + snap.pipelines_queued;
    let pipe_val = if making_q > 0 {
        format!("{} (+{making_q})", snap.pipelines_total)
    } else {
        format!("{}", snap.pipelines_total)
    };
    let row2 = [("GPU", gpu_val, TEXT_WHITE), ("RAM", ram_val, TEXT_WHITE), ("PIPELINES", pipe_val, TEXT_ICE)];
    for (i, (label, val, col)) in row2.iter().enumerate() {
        let cx = PAD + (stat_w + gap) * i as f32;
        paint_stat_card(&mut c, cx, 228.0, stat_w, 50.0, label, val, *col, k, op);
    }

    // VRAM meter section (y = 287..318).
    let vy = 287.0;
    c.draw_text(PAD * k, vy * k, FontStyle::UiBold, 10.5 * k, rgba(BABY_BLUE, 255), TextAlign::Left, "VRAM");
    let (vram_text, vram_frac, vram_col) = match &snap.vram {
        Some(v) if v.budget_bytes > 0 => {
            let used = v.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let budget = v.budget_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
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
    c.draw_text(
        (CARD_W - PAD) * k,
        (vy - 0.5) * k,
        FontStyle::Numeric,
        11.5 * k,
        rgba(TEXT_WHITE, 255),
        TextAlign::Right,
        &vram_text,
    );

    let bar_r = Rect::new(PAD * k, (vy + 18.0) * k, inner * k, 8.0 * k);
    c.fill_rounded_rect(bar_r, 4.0 * k, rgba(TRACK_BG, fade(250)));
    c.stroke_rounded_rect(bar_r, 4.0 * k, (0.9 * k).max(1.0), rgba(BABY_BLUE, fade_border(42)));
    if vram_frac > 0.0 {
        let fw = (bar_r.w * vram_frac).max(8.0 * k).min(bar_r.w);
        let right_col = if vram_col == BABY_BLUE { BABY_BLUE_LIGHT } else { vram_col };
        c.fill_rounded_rect_grad_h(
            Rect::new(bar_r.x, bar_r.y, fw, bar_r.h),
            4.0 * k,
            rgba(vram_col, 255),
            rgba(right_col, 255),
        );
    }

    // Optional 2x2 VRAM pools card.
    let mut next_y = 324.0;
    if let Some(vram) = &snap.vram
        && !vram.pools.is_empty()
    {
        let py = 322.0;
        let ph = 50.0;
        let pr = Rect::new(PAD * k, py * k, inner * k, ph * k);
        c.fill_rounded_rect(pr, 10.0 * k, rgba(CARD_BG, fade(224)));
        c.stroke_rounded_rect(pr, 10.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, fade_border(46)));
        let half = (inner - 20.0) * 0.5;
        for (idx, pool) in vram.pools.iter().take(4).enumerate() {
            let col_i = idx % 2;
            let row_i = idx / 2;
            let px = PAD + 10.0 + col_i as f32 * (half + 10.0);
            let ry = py + 8.0 + row_i as f32 * 19.0;
            c.fill_circle((px + 3.0) * k, (ry + 6.5) * k, 2.8 * k, rgba(pool.color, 255));
            let short = shorten_pool(pool.name);
            c.draw_text(
                (px + 10.0) * k,
                ry * k,
                FontStyle::Ui,
                10.5 * k,
                rgba(TEXT_ICE, 242),
                TextAlign::Left,
                short,
            );
            let sz = format_bytes_short(pool.bytes);
            c.draw_text(
                (px + half - 6.0) * k,
                ry * k,
                FontStyle::Numeric,
                10.5 * k,
                rgba(TEXT_WHITE, 255),
                TextAlign::Right,
                &sz,
            );
        }
        next_y = 380.0;
    }

    // Optional limiter alert strip (only when advisor flags a real issue).
    if let Some(lim) = &snap.limiter {
        let lr = Rect::new(PAD * k, next_y * k, inner * k, 28.0 * k);
        let accent = if lim.is_memory { STATUS_CORAL } else { BABY_BLUE };
        c.fill_rounded_rect(lr, 8.0 * k, rgba(accent, 32));
        c.stroke_rounded_rect(lr, 8.0 * k, (1.0 * k).max(1.0), rgba(accent, 115));
        let msg = format!("{}: {}", lim.tag, lim.headline);
        c.draw_text_ellipsis(
            lr.x + 10.0 * k,
            text_y_centered(lr.center_y(), FontStyle::UiSemi, 10.5 * k, &msg),
            lr.w - 20.0 * k,
            FontStyle::UiSemi,
            10.5 * k,
            rgba(TEXT_WHITE, 250),
            &msg,
        );
        next_y += 36.0;
    }

    // Bottom status pill (upscaler + FG + resolution).
    let pill_h = 24.0;
    let fr = Rect::new(PAD * k, next_y * k, inner * k, pill_h * k);
    c.fill_rounded_rect(fr, 9.0 * k, rgba(CARD_BG, fade(235)));
    c.stroke_rounded_rect(fr, 9.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, fade_border(56)));
    let fg_on = snap.fg_shown_fps.is_some();
    let status_dot = if fg_on { STATUS_GREEN } else { BABY_BLUE };
    c.fill_circle((PAD + 11.0) * k, fr.center_y(), 3.2 * k, rgba(status_dot, 255));

    let mut parts: Vec<String> = Vec::new();
    if let Some(ref up) = snap.upscaler
        && !up.is_empty()
    {
        if snap.ray_reconstruction {
            parts.push(format!("{up} RR"));
        } else {
            parts.push(up.clone());
        }
    }
    if fg_on {
        let name = snap.fg_backend.as_deref().unwrap_or("FG");
        if let Some(mult) = snap.fg_multiplier.filter(|&m| m >= 1.5) {
            parts.push(format!("{name} {:.0}x", mult.round()));
        } else {
            parts.push(format!("{name} FG"));
        }
    } else {
        parts.push("Frame Gen off".to_owned());
    }
    if let Some((ow, oh)) = snap.output_size {
        parts.push(format!("{ow}x{oh}"));
    }
    let footer = parts.join("  |  ");
    c.draw_text_ellipsis(
        (PAD + 21.0) * k,
        text_y_centered(fr.center_y(), FontStyle::Ui, 10.8 * k, &footer),
        (inner - 28.0) * k,
        FontStyle::Ui,
        10.8 * k,
        rgba(TEXT_ICE, 242),
        &footer,
    );

    let inset = (16.0 * k).round() as u32;
    Some((c, inset))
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
    op: f32,
) {
    let r = Rect::new(x * k, y * k, w * k, h * k);
    let bg_a = (240.0 * op).round().clamp(0.0, 255.0) as u8;
    let bd_a = (56.0 * op.clamp(0.35, 1.0)).round().clamp(0.0, 255.0) as u8;
    c.fill_rounded_rect(r, 10.0 * k, rgba(CARD_BG, bg_a));
    c.stroke_rounded_rect(r, 10.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, bd_a));
    c.draw_text(
        (x + 10.0) * k,
        (y + 8.0) * k,
        FontStyle::UiBold,
        9.6 * k,
        rgba(BABY_BLUE, 242),
        TextAlign::Left,
        label,
    );
    let max_val_w = (w - 16.0).max(20.0) * k;
    let mut val_sz = 13.5 * k;
    let (tw, _) = Canvas::measure_text(FontStyle::Numeric, val_sz, value);
    if tw > max_val_w && tw > 0.0 {
        val_sz = (val_sz * (max_val_w / tw)).max(9.0 * k);
    }
    let val_y = (y + 25.0) * k + (13.5 * k - val_sz) * 0.45;
    c.draw_text(
        (x + 10.0) * k,
        val_y,
        FontStyle::Numeric,
        val_sz,
        rgba(value_color, 255),
        TextAlign::Left,
        value,
    );
}

fn paint_frametime_bars(c: &mut Canvas, times: &[f32], x: f32, y: f32, w: f32, h: f32, k: f32) {
    let left_label_w = 32.0;
    let plot_x = x + left_label_w + 6.0;
    let plot_w = (w - left_label_w - 14.0).max(20.0);
    let plot_top = y + 8.0;
    let plot_h = h - 16.0;
    let plot_bottom = plot_top + plot_h;

    let mut sorted: Vec<f32> = times.iter().copied().filter(|v| v.is_finite() && *v > 0.0).collect();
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
        c.fill_hline(plot_x * k, gy * k, plot_w * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 52));
        c.draw_text(
            (x + 7.0) * k,
            (gy - 5.5) * k,
            FontStyle::Numeric,
            9.2 * k,
            rgba(TEXT_MUTED, 240),
            TextAlign::Left,
            label,
        );
    }

    if times.is_empty() {
        return;
    }
    let bar_pitch = 3.5;
    let max_bars = (plot_w / bar_pitch).floor().max(1.0) as usize;
    let shown = times.len().min(max_bars);
    let slice = &times[times.len() - shown..];
    let start_x = plot_x + plot_w - shown as f32 * bar_pitch;
    let hitch = (median * 1.45).max(20.0);
    for (i, &ms) in slice.iter().enumerate() {
        if !ms.is_finite() || ms <= 0.0 {
            continue;
        }
        let bh = ((ms / range).clamp(0.0, 1.0) * plot_h).max(2.0);
        let bx = start_x + i as f32 * bar_pitch;
        let col = if ms > hitch { STATUS_CORAL } else { BABY_BLUE_LIGHT };
        c.fill_rounded_rect(
            Rect::new(bx * k, (plot_bottom - bh) * k, (2.3 * k).max(1.0), bh * k),
            1.0 * k,
            rgba(col, 230),
        );
    }
}

fn shorten_pool(name: &str) -> &str {
    match name {
        "Streamed Textures" | "streamed textures" => "streamed",
        "Texture Objects" | "texture objects" | "Textures" => "textures",
        "Render Targets" | "render targets" => "targets",
        "Geometry" | "geometry pieces" => "geometry",
        "Buffers" | "buffers" => "buffers",
        "Raytracing" | "RT Structures" => "raytracing",
        "Heap Free" | "heaps' free space" => "heap free",
        "Other" | "named by no pool" => "driver/other",
        other => other,
    }
}

fn format_bytes_short(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.1}G")
    } else {
        format!("{}M", bytes >> 20)
    }
}

/// Rotating chill messages during first-time shader/pipeline compilation.
const COMPILE_LINES: [&str; 6] = [
    "hold on bruh, cooking shaders rn... first run may jitter a bit, after ts it's smooth frfr",
    "lowkey compiling pipelines so the city stops stuttering later, trust the process",
    "first launch tax rn... might stutter for a min, next boot is way faster no cap",
    "building shader cache once... zero graphics nerfed, pure fps gains incoming",
    "locking in pipelines... your gpu is gonna thank us in a sec fr",
    "almost cooked... caching these once so gameplay stays butter smooth",
];

const CACHE_LINES: [&str; 3] = [
    "loading your cached shaders... way faster this time frfr",
    "warming up the shader cache rn, almost locked in no cap",
    "speedrunning shader load... hold tight for a sec",
];

fn loading_message(loading_cache: bool, tick: u64) -> &'static str {
    let slot = (tick / 16) as usize;
    if loading_cache {
        CACHE_LINES[slot % CACHE_LINES.len()]
    } else {
        COMPILE_LINES[slot % COMPILE_LINES.len()]
    }
}

/// Signature top-center `VCRR by sh4rron` baby-blue pipeline loading card with animated 5-bar equalizer
/// and rotating Gen-Z text. Hidden immediately once compilation completes (0 FPS cost).
pub(crate) fn paint_loading_card(
    made: u64,
    of: u64,
    loading_cache: bool,
    note: Option<&str>,
    tick: u64,
    out_w: u32,
    out_h: u32,
) -> Option<(Canvas, u32)> {
    const CARD_W: f32 = 620.0;
    const CARD_H: f32 = 104.0;
    const PAD: f32 = 12.0;
    const BADGE_W: f32 = 112.0;
    const RADIUS: f32 = 18.0;

    let mut k = (out_h as f32 / REF_H).clamp(0.55, 2.2);
    let max_k_w = (out_w.saturating_sub(32) as f32) / CARD_W;
    k = k.min(max_k_w).max(0.45);

    let cw = (CARD_W * k).ceil() as u32;
    let ch = (CARD_H * k).ceil() as u32;
    if cw < 240 || ch < 48 || cw > out_w || ch > out_h {
        return None;
    }

    let mut c = Canvas::new(cw, ch);
    let shell = Rect::new(0.5, 0.5, (cw as f32 - 1.0).max(1.0), (ch as f32 - 1.0).max(1.0));
    let op = super::panel_opacity();
    let fade = |base: u8| ((f32::from(base) * op).round().clamp(0.0, 255.0)) as u8;
    let fade_border = |base: u8| ((f32::from(base) * op.clamp(0.35, 1.0)).round().clamp(0.0, 255.0)) as u8;
    c.fill_rounded_rect(shell, RADIUS * k, rgba(BG_NAVY, fade(255)));
    c.stroke_rounded_rect(shell, RADIUS * k, (1.1 * k).max(1.0), rgba(BABY_BLUE, fade_border(88)));

    // Left signature vertical brand block ("VCRR" / "by sh4rron" + 5-bar animated equalizer).
    let bx = PAD;
    let by = PAD;
    let bh = CARD_H - 2.0 * PAD;
    let badge_r = Rect::new(bx * k, by * k, BADGE_W * k, bh * k);
    c.fill_rounded_rect(badge_r, 12.0 * k, rgba(BADGE_BG, 236));
    c.stroke_rounded_rect(badge_r, 12.0 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 72));

    let badge_cx = (bx + BADGE_W * 0.5) * k;
    c.draw_text(badge_cx, (by + 10.0) * k, FontStyle::UiBold, 18.0 * k, rgba(TEXT_WHITE, 255), TextAlign::Center, "VCRR");
    c.draw_text(
        badge_cx,
        (by + 34.0) * k,
        FontStyle::UiSemi,
        10.5 * k,
        rgba(BABY_BLUE_SOFT, 245),
        TextAlign::Center,
        "by sh4rron",
    );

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
        let alpha = ((0.35 + 0.65 * lvl) * 255.0).round() as u8;
        c.fill_rounded_rect(
            Rect::new((eq_x + i as f32 * 8.0) * k, (eq_base - h) * k, 4.0 * k, h * k),
            2.0 * k,
            rgba(col, alpha),
        );
    }

    // Right main telemetry & progress pane.
    let rx = bx + BADGE_W + 16.0;
    let rw = CARD_W - PAD - rx - 4.0;

    let dots = match tick % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    let tag = if loading_cache { "CACHE" } else { "SHADERS" };
    let tag_sz = 10.0 * k;
    let (tag_tw, _) = Canvas::measure_text(FontStyle::UiBold, tag_sz, tag);
    let pill_w = tag_tw + 22.0 * k;
    let pill_r = Rect::new(rx * k, (by + 3.0) * k, pill_w, 19.0 * k);
    c.fill_rounded_rect(pill_r, 9.5 * k, rgba(BABY_BLUE, 42));
    c.stroke_rounded_rect(pill_r, 9.5 * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 108));
    c.fill_circle(pill_r.x + 8.5 * k, pill_r.center_y(), 2.6 * k, rgba(BABY_BLUE_LIGHT, 255));
    c.draw_text(
        pill_r.x + 15.0 * k,
        text_y_centered(pill_r.center_y(), FontStyle::UiBold, tag_sz, tag),
        FontStyle::UiBold,
        tag_sz,
        rgba(BABY_BLUE_LIGHT, 255),
        TextAlign::Left,
        tag,
    );

    let sub = if of > 0 {
        format!("{made} / {of}{dots}")
    } else {
        format!("warming up{dots}")
    };
    c.draw_text(
        pill_r.right() + 10.0 * k,
        text_y_centered(pill_r.center_y(), FontStyle::Numeric, 12.5 * k, &sub),
        FontStyle::Numeric,
        12.5 * k,
        rgba(TEXT_MUTED, 255),
        TextAlign::Left,
        &sub,
    );

    let pct_str = if of > 0 {
        let pct = (made.min(of) * 100) / of;
        format!("{pct}%")
    } else {
        "...".to_owned()
    };
    c.draw_text(
        (rx + rw) * k,
        text_y_centered(pill_r.center_y(), FontStyle::Numeric, 21.0 * k, &pct_str),
        FontStyle::Numeric,
        21.0 * k,
        rgba(BABY_BLUE_LIGHT, 255),
        TextAlign::Right,
        &pct_str,
    );

    // Middle: Glossy baby-blue progress bar with soft leading shimmer & tip dot.
    let bar_y = by + 33.0;
    let bar_h = 10.0;
    let bar_r = Rect::new(rx * k, bar_y * k, rw * k, bar_h * k);
    c.fill_rounded_rect(bar_r, (bar_h * 0.5) * k, rgba(TRACK_BG, 250));
    c.stroke_rounded_rect(bar_r, (bar_h * 0.5) * k, (0.9 * k).max(1.0), rgba(BABY_BLUE, 46));

    let shimmer_t = (tick % 16) as f32 / 15.0;
    if of > 0 {
        let frac = (made as f32 / of as f32).clamp(0.0, 1.0);
        let fill_w = (rw * frac).max(14.0).min(rw);
        let fill_r = Rect::new(rx * k, bar_y * k, fill_w * k, bar_h * k);
        let stops = [
            (0.0, rgba(BABY_BLUE_DEEP, 255)),
            ((shimmer_t * 0.85).clamp(0.1, 0.9), rgba(BABY_BLUE_LIGHT, 255)),
            (1.0, rgba(BABY_BLUE_SOFT, 255)),
        ];
        c.fill_rounded_rect_stops_h(fill_r, (bar_h * 0.5) * k, &stops);
        c.fill_circle(
            (rx + fill_w - bar_h * 0.5) * k,
            (bar_y + bar_h * 0.5) * k,
            3.0 * k,
            rgba(TEXT_WHITE, 192),
        );
    } else {
        let seg_w = 132.0;
        let bounce = if (tick / 16) % 2 == 0 { shimmer_t } else { 1.0 - shimmer_t };
        let seg_x = rx + (rw - seg_w) * bounce;
        let seg_r = Rect::new(seg_x * k, bar_y * k, seg_w * k, bar_h * k);
        c.fill_rounded_rect_grad_h(seg_r, (bar_h * 0.5) * k, rgba(BABY_BLUE_DEEP, 245), rgba(BABY_BLUE_LIGHT, 245));
    }

    // Subtle divider + bottom message (custom note when compiling in-world, else rotating message).
    c.fill_hline(rx * k, (by + 53.0) * k, rw * k, (1.0 * k).max(1.0), rgba(BABY_BLUE, 38));
    let msg = note.filter(|s| !s.is_empty()).unwrap_or_else(|| loading_message(loading_cache, tick));
    c.draw_text_ellipsis(
        rx * k,
        (by + 60.0) * k,
        rw * k,
        FontStyle::Ui,
        11.2 * k,
        rgba(TEXT_ICE, 244),
        msg,
    );

    let inset = (16.0 * k).round() as u32;
    Some((c, inset))
}
